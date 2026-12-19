use crate::price::{Price, PriceError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlippageParams {
    pub depth_coefficient: f64,
    pub impact_exponent: f64,
    pub base_slippage: f64,
    pub max_slippage: f64,
}

impl Default for SlippageParams {
    fn default() -> Self {
        Self {
            depth_coefficient: 0.1,
            impact_exponent: 1.5,
            base_slippage: 0.0005, // 0.05%
            max_slippage: 0.1,     // 10%
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlippageResult {
    pub linear_slippage: f64,
    pub quadratic_slippage: f64,
    pub total_slippage: f64,
    pub effective_price_impact: f64,
    pub estimated_execution_price: Price,
    pub volume_buckets: Vec<VolumeBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeBucket {
    pub percentage: f64,
    pub amount: u64,
    pub slippage: f64,
    pub effective_price: Price,
}

#[derive(Debug, Clone)]
pub struct SlippageCalculator {
    params: SlippageParams,
    market_depth_cache: HashMap<String, MarketDepth>,
}

#[derive(Debug, Clone)]
struct MarketDepth {
    total_liquidity: u64,
    depth_levels: Vec<(u64, f64)>, // (amount, slippage_rate)
    last_updated: std::time::SystemTime,
}

impl SlippageCalculator {
    pub fn new(params: SlippageParams) -> Self {
        Self {
            params,
            market_depth_cache: HashMap::new(),
        }
    }

    pub fn calculate_slippage(
        &self,
        trade_amount: u64,
        market_liquidity: u64,
    ) -> Result<SlippageResult, PriceError> {
        if trade_amount == 0 {
            return Err(PriceError::InvalidPrice("Trade amount cannot be zero".to_string()));
        }

        if market_liquidity == 0 {
            return Err(PriceError::InvalidPrice("Market liquidity cannot be zero".to_string()));
        }

        let impact_ratio = trade_amount as f64 / market_liquidity as f64;

        // Linear component (market maker spread widening)
        let linear_slippage = self.params.base_slippage +
            (self.params.depth_coefficient * impact_ratio);

        // Quadratic component (depth exhaustion)
        let quadratic_slippage = self.params.depth_coefficient *
            impact_ratio.powf(self.params.impact_exponent);

        let total_slippage = (linear_slippage + quadratic_slippage)
            .min(self.params.max_slippage);

        let effective_price_impact = total_slippage / 2.0; // Average impact

        // Create volume buckets for progressive execution
        let volume_buckets = self.create_volume_buckets(
            trade_amount,
            market_liquidity,
            total_slippage,
        )?;

        // Calculate weighted average execution price
        let weighted_slippage = volume_buckets.iter()
            .map(|bucket| bucket.slippage * bucket.percentage / 100.0)
            .sum::<f64>();

        let base_price = Price::from_float(1.0, 6)?; // Normalized price
        let execution_price_value = 1.0 + weighted_slippage;
        let estimated_execution_price = Price::from_float(execution_price_value, 6)?;

        Ok(SlippageResult {
            linear_slippage,
            quadratic_slippage,
            total_slippage,
            effective_price_impact,
            estimated_execution_price,
            volume_buckets,
        })
    }

    /// Most chunks `calculate_whale_optimal_chunks` will return. A plan that
    /// needs more is an error, not a truncated list.
    pub const MAX_OPTIMAL_CHUNKS: usize = 1000;

    /// Splits `total_amount` into chunks of at most
    /// `market_liquidity * max_chunk_impact`. When this returns `Ok`, the chunks
    /// add up to `total_amount` and none of them is zero.
    pub fn calculate_whale_optimal_chunks(
        &self,
        total_amount: u64,
        market_liquidity: u64,
        max_chunk_impact: f64,
    ) -> Result<Vec<u64>, PriceError> {
        if total_amount == 0 {
            return Err(PriceError::InvalidPrice("Total amount cannot be zero".to_string()));
        }

        if !max_chunk_impact.is_finite() || max_chunk_impact <= 0.0 || max_chunk_impact > 1.0 {
            return Err(PriceError::InvalidPrice(format!(
                "Max chunk impact must be in (0, 1], got {}",
                max_chunk_impact
            )));
        }

        let max_chunk = (market_liquidity as f64 * max_chunk_impact) as u64;
        if max_chunk == 0 {
            return Err(PriceError::InvalidPrice(
                "Max chunk size rounds to zero for this liquidity and impact".to_string(),
            ));
        }

        let chunks_needed = total_amount.div_ceil(max_chunk);
        if chunks_needed > Self::MAX_OPTIMAL_CHUNKS as u64 {
            return Err(PriceError::InvalidPrice(format!(
                "Order needs {} chunks, more than the limit of {}",
                chunks_needed,
                Self::MAX_OPTIMAL_CHUNKS
            )));
        }

        let mut chunks = Vec::with_capacity(chunks_needed as usize);
        let mut remaining = total_amount;

        while remaining > 0 {
            let chunk_size = remaining.min(max_chunk);
            chunks.push(chunk_size);
            remaining -= chunk_size;
        }

        Ok(chunks)
    }

    /// Average price impact of selling `total_amount` in `time_buckets` equal
    /// slices (the last one takes the remainder). Orders smaller than
    /// `time_buckets` use one bucket per unit, so no slice is empty.
    pub fn estimate_twap_execution_cost(
        &self,
        total_amount: u64,
        market_liquidity: u64,
        time_buckets: u32,
    ) -> Result<f64, PriceError> {
        if time_buckets == 0 {
            return Err(PriceError::InvalidPrice("Time buckets cannot be zero".to_string()));
        }

        if total_amount == 0 {
            return Err(PriceError::InvalidPrice("Total amount cannot be zero".to_string()));
        }

        let buckets = u64::from(time_buckets).min(total_amount);
        let chunk_size = total_amount / buckets;
        let mut total_cost = 0.0;

        for i in 0..buckets {
            let current_amount = if i == buckets - 1 {
                // Last bucket gets remainder
                total_amount - (chunk_size * i)
            } else {
                chunk_size
            };

            let slippage = self.calculate_slippage(current_amount, market_liquidity)?;
            total_cost += slippage.effective_price_impact * (current_amount as f64);
        }

        Ok(total_cost / total_amount as f64)
    }

    fn create_volume_buckets(
        &self,
        trade_amount: u64,
        market_liquidity: u64,
        max_slippage: f64,
    ) -> Result<Vec<VolumeBucket>, PriceError> {
        let bucket_count = 10;
        let chunk_size = trade_amount / bucket_count;
        let mut buckets = Vec::new();
        let mut cumulative_amount = 0u64;

        for i in 0..bucket_count {
            let current_chunk = if i == bucket_count - 1 {
                trade_amount - cumulative_amount
            } else {
                chunk_size
            };

            cumulative_amount += current_chunk;
            let cumulative_impact = cumulative_amount as f64 / market_liquidity as f64;

            // Progressive slippage based on cumulative impact
            let bucket_slippage = self.params.base_slippage +
                (max_slippage - self.params.base_slippage) *
                (cumulative_impact / (trade_amount as f64 / market_liquidity as f64));

            let percentage = (current_chunk as f64 / trade_amount as f64) * 100.0;
            let effective_price = Price::from_float(1.0 + bucket_slippage, 6)?;

            buckets.push(VolumeBucket {
                percentage,
                amount: current_chunk,
                slippage: bucket_slippage,
                effective_price,
            });
        }

        Ok(buckets)
    }

    pub fn update_market_depth(&mut self, symbol: String, depth: MarketDepth) {
        self.market_depth_cache.insert(symbol, depth);
    }

    pub fn get_whale_tier_slippage(&self, amount_usd: u64) -> f64 {
        match amount_usd / Price::PRECISION {
            0..=999_999 => 0.001,          // <$1M: 0.1%
            1_000_000..=9_999_999 => 0.005, // $1M-$10M: 0.5%
            10_000_000..=49_999_999 => 0.015, // $10M-$50M: 1.5%
            50_000_000..=99_999_999 => 0.025, // $50M-$100M: 2.5%
            _ => 0.05,                     // >$100M: 5%
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_whale_slippage_calculation() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        // $10M trade in $100M liquidity pool
        let trade_amount = 10_000_000 * Price::PRECISION;
        let liquidity = 100_000_000 * Price::PRECISION;

        let result = calc.calculate_slippage(trade_amount, liquidity).unwrap();

        assert!(result.total_slippage > 0.0);
        assert!(result.total_slippage < 0.1);
        assert!(result.linear_slippage > 0.0);
        assert!(result.quadratic_slippage > 0.0);
        assert_eq!(result.volume_buckets.len(), 10);
    }

    #[test]
    fn test_extreme_whale_trade() {
        let calc = SlippageCalculator::new(SlippageParams {
            depth_coefficient: 0.2,
            impact_exponent: 1.8,
            base_slippage: 0.001,
            max_slippage: 0.05,
        });

        // $500M trade (sovereign wealth fund size)
        let trade_amount = 500_000_000 * Price::PRECISION;
        let liquidity = 1_000_000_000 * Price::PRECISION; // $1B pool

        let result = calc.calculate_slippage(trade_amount, liquidity).unwrap();

        // Should hit max slippage cap
        assert_eq!(result.total_slippage, 0.05);

        // Progressive buckets should show increasing slippage
        for i in 1..result.volume_buckets.len() {
            assert!(result.volume_buckets[i].slippage >= result.volume_buckets[i-1].slippage);
        }
    }

    #[test]
    fn test_optimal_chunking() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        let total_amount = 100_000_000 * Price::PRECISION; // $100M
        let liquidity = 500_000_000 * Price::PRECISION;    // $500M
        let max_impact = 0.02; // 2% max impact per chunk

        let chunks = calc.calculate_whale_optimal_chunks(
            total_amount,
            liquidity,
            max_impact
        ).unwrap();

        assert!(!chunks.is_empty());

        // Each chunk should respect max impact
        for chunk in &chunks {
            let impact = *chunk as f64 / liquidity as f64;
            assert!(impact <= max_impact + f64::EPSILON);
        }

        // Total should equal original amount
        let total_chunked: u64 = chunks.iter().sum();
        assert_eq!(total_chunked, total_amount);
    }

    #[test]
    fn test_twap_cost_estimation() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        let total_amount = 50_000_000 * Price::PRECISION; // $50M
        let liquidity = 200_000_000 * Price::PRECISION;   // $200M
        let time_buckets = 24; // 24-hour TWAP

        let avg_cost = calc.estimate_twap_execution_cost(
            total_amount,
            liquidity,
            time_buckets
        ).unwrap();

        assert!(avg_cost > 0.0);
        assert!(avg_cost < 0.1); // Should be reasonable for TWAP execution
    }

    #[test]
    fn test_whale_tier_classification() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        assert_eq!(calc.get_whale_tier_slippage(500_000 * Price::PRECISION), 0.001);
        assert_eq!(calc.get_whale_tier_slippage(5_000_000 * Price::PRECISION), 0.005);
        assert_eq!(calc.get_whale_tier_slippage(25_000_000 * Price::PRECISION), 0.015);
        assert_eq!(calc.get_whale_tier_slippage(75_000_000 * Price::PRECISION), 0.025);
        assert_eq!(calc.get_whale_tier_slippage(150_000_000 * Price::PRECISION), 0.05);
    }

    #[test]
    fn test_zero_amount_protection() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        let result = calc.calculate_slippage(0, 1000);
        assert!(matches!(result, Err(PriceError::InvalidPrice(_))));
    }

    #[test]
    fn test_zero_liquidity_protection() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        let result = calc.calculate_slippage(1000, 0);
        assert!(matches!(result, Err(PriceError::InvalidPrice(_))));
    }

    #[test]
    fn test_twap_rejects_zero_buckets() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        let result = calc.estimate_twap_execution_cost(1_000, 1_000_000, 0);
        assert!(matches!(result, Err(PriceError::InvalidPrice(_))));
    }

    #[test]
    fn test_twap_rejects_zero_amount() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        let result = calc.estimate_twap_execution_cost(0, 1_000_000, 24);
        assert!(matches!(result, Err(PriceError::InvalidPrice(_))));
    }

    #[test]
    fn test_twap_order_smaller_than_bucket_count() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        let cost = calc.estimate_twap_execution_cost(5, 1_000_000, 10).unwrap();
        assert!(cost.is_finite());
        assert!(cost > 0.0);

        // Five one-unit slices, whatever the requested bucket count.
        let five_buckets = calc.estimate_twap_execution_cost(5, 1_000_000, 5).unwrap();
        assert_eq!(cost, five_buckets);
    }

    #[test]
    fn test_chunks_reject_invalid_impact() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        for impact in [0.0, -0.01, 1.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let result = calc.calculate_whale_optimal_chunks(1_000, 1_000_000, impact);
            assert!(
                matches!(result, Err(PriceError::InvalidPrice(_))),
                "impact {} should be rejected",
                impact
            );
        }

        let whole_pool = calc.calculate_whale_optimal_chunks(1_000, 1_000_000, 1.0).unwrap();
        assert_eq!(whole_pool, vec![1_000]);
    }

    #[test]
    fn test_chunks_reject_zero_chunk_size() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        // 10 * 0.01 = 0.1 rounds down to a chunk size of 0.
        let result = calc.calculate_whale_optimal_chunks(1_000, 10, 0.01);
        assert!(matches!(result, Err(PriceError::InvalidPrice(_))));

        let no_liquidity = calc.calculate_whale_optimal_chunks(1_000, 0, 0.01);
        assert!(matches!(no_liquidity, Err(PriceError::InvalidPrice(_))));
    }

    #[test]
    fn test_chunks_reject_zero_amount() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        let result = calc.calculate_whale_optimal_chunks(0, 1_000_000, 0.01);
        assert!(matches!(result, Err(PriceError::InvalidPrice(_))));
    }

    #[test]
    fn test_chunks_error_instead_of_truncating() {
        let calc = SlippageCalculator::new(SlippageParams::default());

        // Liquidity 100 at 1% gives chunks of 1, so the limit is 1,000 units.
        let at_limit = calc
            .calculate_whale_optimal_chunks(1_000, 100, 0.01)
            .unwrap();
        assert_eq!(at_limit.len(), SlippageCalculator::MAX_OPTIMAL_CHUNKS);
        assert_eq!(at_limit.iter().sum::<u64>(), 1_000);

        let over_limit = calc.calculate_whale_optimal_chunks(1_001, 100, 0.01);
        assert!(matches!(over_limit, Err(PriceError::InvalidPrice(_))));
    }
}
