use num_bigint::BigUint;
use num_traits::Zero;
use rust_decimal::prelude::*;

use crate::{Price, PriceError, MathError};

pub fn validate_whale_amount(amount: u64) -> Result<(), MathError> {
    if amount == 0 {
        return Err(MathError::invalid_param("amount", "0"));
    }

    if amount > Price::MAX_WHALE_AMOUNT {
        return Err(MathError::invalid_param(
            "amount",
            format!("exceeds maximum of {}", Price::MAX_WHALE_AMOUNT)
        ));
    }

    Ok(())
}

/// `amount / total` in basis points, rounded down.
///
/// Computed in `u128`, so the result is exact for every `u64` input.
pub fn calculate_basis_points(amount: u64, total: u64) -> Result<u64, MathError> {
    if total == 0 {
        return Err(MathError::invalid_param("total", "0"));
    }

    let bp = amount as u128 * 10_000 / total as u128;
    u64::try_from(bp).map_err(|_| MathError::Overflow)
}

pub fn normalize_decimals(amount: u64, from_decimals: u8, to_decimals: u8) -> Result<u64, MathError> {
    if from_decimals > 18 || to_decimals > 18 {
        return Err(MathError::invalid_param("decimals", "exceeds 18"));
    }

    if from_decimals == to_decimals {
        return Ok(amount);
    }

    if from_decimals > to_decimals {
        let divisor = 10u64.pow((from_decimals - to_decimals) as u32);
        Ok(amount / divisor)
    } else {
        let multiplier = 10u64.pow((to_decimals - from_decimals) as u32);
        amount.checked_mul(multiplier)
            .ok_or(MathError::Overflow)
    }
}

pub fn calculate_volume_weighted_price(
    prices: &[Price],
    volumes: &[u64],
) -> Result<Price, MathError> {
    if prices.len() != volumes.len() {
        return Err(MathError::invalid_param(
            "arrays",
            "prices and volumes must have same length"
        ));
    }

    if prices.is_empty() {
        return Err(MathError::invalid_param("arrays", "cannot be empty"));
    }

    // Work on integer mantissas at a common scale. A price (up to 29 digits)
    // times a whale volume (up to 19 digits) does not fit in a `Decimal`, which
    // would silently drop digits, so the sum is kept as an exact `BigUint`.
    let scale = prices.iter().map(|p| p.raw_value().scale()).max().unwrap_or(0);

    let mut total_volume = 0u64;
    let mut weighted_sum = BigUint::zero();

    for (price, &volume) in prices.iter().zip(volumes.iter()) {
        validate_whale_amount(volume)?;

        let value = price.raw_value();
        let mantissa = u128::try_from(value.mantissa())
            .map_err(|_| MathError::invalid_param("price", "cannot be negative"))?;
        let at_common_scale =
            BigUint::from(mantissa) * BigUint::from(10u32).pow(scale - value.scale());
        weighted_sum += at_common_scale * volume;
        total_volume = total_volume.checked_add(volume)
            .ok_or(MathError::Overflow)?;
    }

    if total_volume == 0 {
        return Err(MathError::invalid_param("total_volume", "0"));
    }

    let denominator = BigUint::from(total_volume) * BigUint::from(10u32).pow(scale);
    let vwap = decimal_from_ratio(&weighted_sum, &denominator)?;
    Price::from_decimal(vwap, 6).map_err(MathError::from)
}

/// `numerator / denominator` as a `Decimal` with as many decimal places as fit
/// (up to 28), rounded down at the last place.
fn decimal_from_ratio(numerator: &BigUint, denominator: &BigUint) -> Result<Decimal, MathError> {
    for result_scale in (0..=28u32).rev() {
        let mantissa = numerator * BigUint::from(10u32).pow(result_scale) / denominator;
        if mantissa.bits() <= 96 {
            let mantissa = i128::try_from(mantissa).map_err(|_| MathError::Overflow)?;
            return Ok(Decimal::from_i128_with_scale(mantissa, result_scale).normalize());
        }
    }
    Err(MathError::Overflow)
}

/// Amount saved on `trade_amount` when smart execution slips less than direct
/// execution, rounded down.
///
/// Slippages are fractions of the trade (`0.05` is 5%) as `Decimal`, so the
/// amount is never converted to floating point. Convert an `f64` slippage with
/// `Decimal::from_f64` at the call site.
pub fn calculate_price_impact_savings(
    direct_execution_slippage: Decimal,
    smart_execution_slippage: Decimal,
    trade_amount: u64,
) -> Result<u64, MathError> {
    if smart_execution_slippage < Decimal::ZERO {
        return Err(MathError::invalid_param("slippage", "cannot be negative"));
    }

    if direct_execution_slippage < smart_execution_slippage {
        return Err(MathError::invalid_param(
            "slippage",
            "direct execution cannot be better than smart execution"
        ));
    }

    validate_whale_amount(trade_amount)?;

    let savings_rate = direct_execution_slippage - smart_execution_slippage;
    Decimal::from(trade_amount)
        .checked_mul(savings_rate)
        .and_then(|savings| savings.floor().to_u64())
        .ok_or(MathError::Overflow)
}

/// Base fee Solana charges for each signature on a transaction, in lamports.
pub const SOLANA_BASE_FEE_LAMPORTS_PER_SIGNATURE: u64 = 5_000;

/// Estimates the fee for one Solana transaction, in lamports.
///
/// `fee = num_signatures * 5_000 + ceil(compute_unit_limit * compute_unit_price_micro_lamports / 1_000_000)`
///
/// The first term is the base fee of 5,000 lamports per signature. The second
/// is the optional priority fee: the compute-unit limit requested for the
/// transaction times the compute-unit price in micro-lamports (millionths of a
/// lamport) per compute unit, rounded up to a whole lamport. Pass a price of 0
/// for no priority fee. Returns `MathError::Overflow` if the fee does not fit in
/// a `u64`.
pub fn estimate_solana_fee_lamports(
    num_signatures: u64,
    compute_unit_limit: u32,
    compute_unit_price_micro_lamports: u64,
) -> Result<u64, MathError> {
    let base_fee = u128::from(num_signatures)
        * u128::from(SOLANA_BASE_FEE_LAMPORTS_PER_SIGNATURE);

    let priority_micro_lamports =
        u128::from(compute_unit_limit) * u128::from(compute_unit_price_micro_lamports);
    let priority_fee = priority_micro_lamports.div_ceil(1_000_000);

    let total = base_fee.checked_add(priority_fee).ok_or(MathError::Overflow)?;
    u64::try_from(total).map_err(|_| MathError::Overflow)
}

pub fn calculate_time_decay_factor(
    current_timestamp: u64,
    order_timestamp: u64,
    half_life_seconds: u64,
) -> Result<f64, MathError> {
    if half_life_seconds == 0 {
        return Err(MathError::invalid_param("half_life", "0"));
    }

    if current_timestamp < order_timestamp {
        return Err(MathError::invalid_param(
            "timestamp",
            "current cannot be before order"
        ));
    }

    let age_seconds = current_timestamp - order_timestamp;
    let decay_factor = 0.5f64.powf(age_seconds as f64 / half_life_seconds as f64);

    Ok(decay_factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_whale_amount_validation() {
        assert!(validate_whale_amount(0).is_err());
        assert!(validate_whale_amount(1_000_000).is_ok());
        assert!(validate_whale_amount(Price::MAX_WHALE_AMOUNT).is_ok());
        assert!(validate_whale_amount(Price::MAX_WHALE_AMOUNT + 1).is_err());
    }

    #[test]
    fn test_basis_points_calculation() {
        let bp = calculate_basis_points(1_000_000, 100_000_000).unwrap();
        assert_eq!(bp, 100); // 1% = 100 basis points

        let bp = calculate_basis_points(5_000_000, 100_000_000).unwrap();
        assert_eq!(bp, 500); // 5% = 500 basis points

        assert!(calculate_basis_points(1000, 0).is_err());
    }

    #[test]
    fn test_basis_points_exact_for_large_amounts() {
        // As f64 both operands round to the same value, which gave 10_000.
        assert_eq!(calculate_basis_points(u64::MAX - 1, u64::MAX).unwrap(), 9_999);
        assert_eq!(calculate_basis_points(u64::MAX, u64::MAX).unwrap(), 10_000);
        assert_eq!(
            calculate_basis_points(Price::MAX_WHALE_AMOUNT - 1, Price::MAX_WHALE_AMOUNT).unwrap(),
            9_999
        );
        // Rounds down.
        assert_eq!(calculate_basis_points(1, 3).unwrap(), 3_333);
        assert_eq!(calculate_basis_points(2, 3).unwrap(), 6_666);
        // More than 100% is allowed; a result that does not fit in u64 is an error.
        assert_eq!(calculate_basis_points(3, 2).unwrap(), 15_000);
        assert_eq!(calculate_basis_points(u64::MAX, 1), Err(MathError::Overflow));
    }

    #[test]
    fn test_decimal_normalization() {
        // Convert from 18 decimals to 6 decimals
        let amount = 1_000_000_000_000_000_000u64; // 1 token with 18 decimals
        let normalized = normalize_decimals(amount, 18, 6).unwrap();
        assert_eq!(normalized, 1_000_000); // 1 token with 6 decimals

        // Convert from 6 decimals to 18 decimals
        let amount = 1_000_000u64; // 1 token with 6 decimals
        let normalized = normalize_decimals(amount, 6, 18).unwrap();
        assert_eq!(normalized, 1_000_000_000_000_000_000); // 1 token with 18 decimals

        // Same decimals
        let normalized = normalize_decimals(1000, 6, 6).unwrap();
        assert_eq!(normalized, 1000);
    }

    #[test]
    fn test_volume_weighted_price() {
        let prices = vec![
            Price::from_float(100.0, 6).unwrap(),
            Price::from_float(101.0, 6).unwrap(),
            Price::from_float(99.0, 6).unwrap(),
        ];
        let volumes = vec![1000, 2000, 1000];

        let vwap = calculate_volume_weighted_price(&prices, &volumes).unwrap();

        // Expected: (100*1000 + 101*2000 + 99*1000) / 4000 = 100.25 exactly
        assert_eq!(vwap.raw_value(), Decimal::new(10_025, 2));
    }

    #[test]
    fn test_volume_weighted_price_equal_volumes_is_exact_midpoint() {
        let prices = vec![
            Price::new(43_250_123_457, 6).unwrap(), // 43250.123457
            Price::new(43_250_123_458, 6).unwrap(), // 43250.123458
        ];
        let volumes = vec![Price::MAX_WHALE_AMOUNT, Price::MAX_WHALE_AMOUNT];

        let vwap = calculate_volume_weighted_price(&prices, &volumes).unwrap();

        assert_eq!(vwap.raw_value(), Decimal::new(432_501_234_575, 7)); // 43250.1234575
    }

    #[test]
    fn test_volume_weighted_price_errors() {
        let price = Price::new(1, 0).unwrap();
        assert!(calculate_volume_weighted_price(&[], &[]).is_err());
        assert!(calculate_volume_weighted_price(&[price], &[]).is_err());
        assert!(calculate_volume_weighted_price(&[price], &[0]).is_err());
    }

    #[test]
    fn test_price_impact_savings() {
        let trade_amount = 10_000_000 * Price::PRECISION; // $10M
        let direct_slippage = Decimal::new(5, 2); // 5%
        let smart_slippage = Decimal::new(2, 2);  // 2%

        let savings = calculate_price_impact_savings(
            direct_slippage,
            smart_slippage,
            trade_amount
        ).unwrap();

        assert_eq!(savings, 300_000 * Price::PRECISION); // exactly 3% of $10M
    }

    #[test]
    fn test_price_impact_savings_exact_for_whale_amounts() {
        // 1e18 - 1 is not representable as f64; 1 bp of it rounds down exactly.
        let savings = calculate_price_impact_savings(
            Decimal::new(3, 4),
            Decimal::new(2, 4),
            Price::MAX_WHALE_AMOUNT - 1,
        ).unwrap();
        assert_eq!(savings, 99_999_999_999_999);

        // Smart execution worse than direct, and a negative slippage.
        let (two, five) = (Decimal::new(2, 2), Decimal::new(5, 2));
        assert!(calculate_price_impact_savings(two, five, 1_000).is_err());
        assert!(calculate_price_impact_savings(five, Decimal::new(-1, 2), 1_000).is_err());
    }

    #[test]
    fn test_solana_fee_base_only() {
        // One signature, no priority fee: just the base fee.
        assert_eq!(estimate_solana_fee_lamports(1, 0, 0).unwrap(), 5_000);
        assert_eq!(estimate_solana_fee_lamports(1, 200_000, 0).unwrap(), 5_000);
        assert_eq!(estimate_solana_fee_lamports(3, 0, 0).unwrap(), 15_000);
    }

    #[test]
    fn test_solana_fee_with_priority_fee() {
        // 200,000 CU at 1,000 micro-lamports/CU = 200 lamports of priority fee.
        assert_eq!(estimate_solana_fee_lamports(1, 200_000, 1_000).unwrap(), 5_200);

        // 1 CU at 1 micro-lamport is rounded up to a whole lamport.
        assert_eq!(estimate_solana_fee_lamports(1, 1, 1).unwrap(), 5_001);
        // 1,400,000 CU at 1 micro-lamport is 1.4 lamports, rounded up to 2.
        assert_eq!(estimate_solana_fee_lamports(1, 1_400_000, 1).unwrap(), 5_002);
    }

    #[test]
    fn test_solana_fee_overflow() {
        assert_eq!(estimate_solana_fee_lamports(u64::MAX, 0, 0), Err(MathError::Overflow));
        assert_eq!(
            estimate_solana_fee_lamports(1, u32::MAX, u64::MAX),
            Err(MathError::Overflow)
        );

        // The largest values that still fit are returned exactly.
        let max_signatures = u64::MAX / SOLANA_BASE_FEE_LAMPORTS_PER_SIGNATURE;
        assert_eq!(
            estimate_solana_fee_lamports(max_signatures, 0, 0).unwrap(),
            max_signatures * SOLANA_BASE_FEE_LAMPORTS_PER_SIGNATURE
        );
    }

    #[test]
    fn test_time_decay_factor() {
        let current = 1000;
        let order = 500;
        let half_life = 250; // 250 seconds half-life

        let decay = calculate_time_decay_factor(current, order, half_life).unwrap();

        // Age = 500 seconds = 2 half-lives, so decay = 0.5^2 = 0.25
        assert!((decay - 0.25).abs() < 0.01);
    }

    #[test]
    fn test_error_conditions() {
        // Invalid timestamp order
        assert!(calculate_time_decay_factor(100, 200, 50).is_err());

        // Zero half-life
        assert!(calculate_time_decay_factor(200, 100, 0).is_err());
    }
}