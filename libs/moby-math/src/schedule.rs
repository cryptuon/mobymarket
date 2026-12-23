//! Randomised TWAP schedules.
//!
//! An equal-slice TWAP (the same amount at a fixed interval) is easy to spot
//! on-chain. `randomized_twap_schedule` keeps the same total and the same
//! overall duration but moves each slice's size and each interval by a bounded,
//! seeded random amount, so a schedule can be reproduced from its seed in tests
//! and audits. Production callers should pass a fresh random seed per order.

use crate::MathError;
use rand::seq::SliceRandom;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha20Rng;
use serde::{Deserialize, Serialize};

/// One basis point is 1/10,000; jitter bounds are given in basis points.
const BPS_DENOMINATOR: u64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleParams {
    /// Total amount to execute. The slice amounts always add up to exactly this.
    pub total_amount: u64,
    /// Number of slices.
    pub num_slices: u32,
    /// Length of the schedule. The last slice starts at or before this offset.
    pub duration_ms: u64,
    /// Largest change to a slice's amount, in basis points of the mean slice size.
    pub size_jitter_bps: u32,
    /// Largest change to an interval, in basis points of the mean interval.
    pub time_jitter_bps: u32,
    /// Smallest allowed slice. A value of 0 is treated as 1, so no slice is empty.
    pub min_slice: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledSlice {
    /// Amount to execute in this slice.
    pub amount: u64,
    /// Start of this slice, in milliseconds from the start of the schedule.
    pub offset_ms: u64,
}

/// Builds a TWAP schedule with bounded random jitter on slice sizes and intervals.
///
/// The unjittered schedule is the equal-slice schedule: each slice is
/// `total_amount / num_slices`, the last slice also takes the remainder, and
/// slice `i` starts at `i * (duration_ms / num_slices)`.
///
/// With jitter, each slice amount differs from its unjittered amount by at most
/// `size_jitter_bps` of the mean slice size (`total_amount / num_slices`), and
/// each interval differs from the mean interval (`duration_ms / num_slices`) by
/// at most `time_jitter_bps` of it. The changes add up to zero, so:
///
/// - the amounts add up to exactly `total_amount`, and every slice is at least
///   `max(min_slice, 1)`;
/// - the first slice starts at 0, offsets are strictly increasing, and the last
///   offset is the same as in the equal-slice schedule, so it is at most
///   `duration_ms`.
///
/// Jitter hides the regular size and spacing of the slices. It does not hide
/// the number of slices, the total size, the overall window, or the market the
/// order trades in.
///
/// Returns `MathError::InvalidParameter` when `num_slices` is 0, a jitter is
/// above 10,000 bps, the mean slice is smaller than the minimum slice, or the
/// mean interval is 0 with more than one slice.
pub fn randomized_twap_schedule(
    p: &ScheduleParams,
    seed: u64,
) -> Result<Vec<ScheduledSlice>, MathError> {
    if p.num_slices == 0 {
        return Err(MathError::invalid_param("num_slices", "0"));
    }
    if u64::from(p.size_jitter_bps) > BPS_DENOMINATOR {
        return Err(MathError::invalid_param("size_jitter_bps", p.size_jitter_bps));
    }
    if u64::from(p.time_jitter_bps) > BPS_DENOMINATOR {
        return Err(MathError::invalid_param("time_jitter_bps", p.time_jitter_bps));
    }

    let n = u64::from(p.num_slices);
    let slices = p.num_slices as usize;
    let min_slice = p.min_slice.max(1);

    let mean_size = p.total_amount / n;
    if mean_size < min_slice {
        return Err(MathError::invalid_param(
            "total_amount",
            format!(
                "{} is too small for {} slices of at least {}",
                p.total_amount, p.num_slices, min_slice
            ),
        ));
    }
    let mean_interval = p.duration_ms / n;
    if slices > 1 && mean_interval == 0 {
        return Err(MathError::invalid_param(
            "duration_ms",
            format!("{} is too short for {} slices", p.duration_ms, p.num_slices),
        ));
    }

    let mut rng = ChaCha20Rng::seed_from_u64(seed);

    // Sizes: start from the equal split, then move each slice by a bounded amount.
    let mut amounts = vec![i128::from(mean_size); slices];
    amounts[slices - 1] += i128::from(p.total_amount - mean_size * n);
    let size_jitter = jitter_bound(mean_size, p.size_jitter_bps);
    let size_bounds: Vec<(i128, i128)> = amounts
        .iter()
        .map(|&a| ((-size_jitter).max(i128::from(min_slice) - a), size_jitter))
        .collect();
    let size_shifts = zero_sum_shifts(&size_bounds, &mut rng);

    // Intervals: the n - 1 gaps between slice starts, each at least 1 ms.
    let time_jitter = jitter_bound(mean_interval, p.time_jitter_bps);
    let gap_bounds = vec![((-time_jitter).max(1 - i128::from(mean_interval)), time_jitter); slices - 1];
    let gap_shifts = zero_sum_shifts(&gap_bounds, &mut rng);

    let mut schedule = Vec::with_capacity(slices);
    let mut offset: i128 = 0;
    for i in 0..slices {
        if i > 0 {
            offset += i128::from(mean_interval) + gap_shifts[i - 1];
        }
        let amount = amounts[i] + size_shifts[i];
        schedule.push(ScheduledSlice {
            amount: u64::try_from(amount).map_err(|_| MathError::Overflow)?,
            offset_ms: u64::try_from(offset).map_err(|_| MathError::Overflow)?,
        });
    }

    Ok(schedule)
}

/// `mean * bps / 10_000`, rounded down, computed without overflow.
fn jitter_bound(mean: u64, bps: u32) -> i128 {
    i128::from(mean) * i128::from(bps) / i128::from(BPS_DENOMINATOR)
}

/// Draws one shift per bound, uniformly within `[low, high]`, then moves shifts
/// back towards their bounds in a random order until they add up to zero.
/// Every bound must contain 0, which makes a zero total always reachable.
fn zero_sum_shifts(bounds: &[(i128, i128)], rng: &mut ChaCha20Rng) -> Vec<i128> {
    let mut shifts: Vec<i128> = bounds
        .iter()
        .map(|&(low, high)| {
            if low == high {
                low
            } else {
                rng.random_range(low..=high)
            }
        })
        .collect();

    let mut excess: i128 = shifts.iter().sum();
    let mut order: Vec<usize> = (0..shifts.len()).collect();
    order.shuffle(rng);

    for &i in &order {
        if excess == 0 {
            break;
        }
        let (low, high) = bounds[i];
        let room = if excess > 0 { shifts[i] - low } else { shifts[i] - high };
        let step = if excess > 0 { excess.min(room) } else { excess.max(room) };
        shifts[i] -= step;
        excess -= step;
    }

    debug_assert_eq!(excess, 0);
    shifts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(size_jitter_bps: u32, time_jitter_bps: u32) -> ScheduleParams {
        ScheduleParams {
            total_amount: 1_000_003,
            num_slices: 10,
            duration_ms: 3_600_000,
            size_jitter_bps,
            time_jitter_bps,
            min_slice: 1,
        }
    }

    #[test]
    fn test_no_jitter_is_equal_slice_schedule() {
        let schedule = randomized_twap_schedule(&params(0, 0), 42).unwrap();

        let amounts: Vec<u64> = schedule.iter().map(|s| s.amount).collect();
        let mut expected = vec![100_000u64; 10];
        expected[9] = 100_003; // the last slice takes the remainder
        assert_eq!(amounts, expected);

        let offsets: Vec<u64> = schedule.iter().map(|s| s.offset_ms).collect();
        let expected_offsets: Vec<u64> = (0..10).map(|i| i * 360_000).collect();
        assert_eq!(offsets, expected_offsets);
    }

    #[test]
    fn test_same_seed_same_schedule() {
        let p = params(2_000, 3_000);
        assert_eq!(
            randomized_twap_schedule(&p, 7).unwrap(),
            randomized_twap_schedule(&p, 7).unwrap()
        );
        assert_ne!(
            randomized_twap_schedule(&p, 7).unwrap(),
            randomized_twap_schedule(&p, 8).unwrap()
        );
    }

    #[test]
    fn test_jittered_schedule_keeps_totals() {
        let p = params(5_000, 5_000);
        let schedule = randomized_twap_schedule(&p, 1).unwrap();

        assert_eq!(schedule.iter().map(|s| s.amount).sum::<u64>(), p.total_amount);
        assert_eq!(schedule[0].offset_ms, 0);
        assert_eq!(schedule[9].offset_ms, 9 * 360_000);
        assert!(schedule.windows(2).all(|w| w[0].offset_ms < w[1].offset_ms));
        // With 50% jitter on 10 slices the sizes should not all be equal.
        assert!(schedule.iter().any(|s| s.amount != 100_000));
    }

    #[test]
    fn test_single_slice() {
        let p = ScheduleParams { num_slices: 1, ..params(5_000, 5_000) };
        let schedule = randomized_twap_schedule(&p, 3).unwrap();
        assert_eq!(schedule, vec![ScheduledSlice { amount: 1_000_003, offset_ms: 0 }]);
    }

    #[test]
    fn test_invalid_parameters() {
        let p = params(0, 0);
        let bad = |q: ScheduleParams| randomized_twap_schedule(&q, 0).is_err();

        assert!(bad(ScheduleParams { num_slices: 0, ..p.clone() }));
        assert!(bad(ScheduleParams { size_jitter_bps: 10_001, ..p.clone() }));
        assert!(bad(ScheduleParams { time_jitter_bps: 10_001, ..p.clone() }));
        // Mean slice of 100,000 is below a 200,000 minimum.
        assert!(bad(ScheduleParams { min_slice: 200_000, ..p.clone() }));
        // Fewer units than slices.
        assert!(bad(ScheduleParams { total_amount: 9, ..p.clone() }));
        // 10 slices cannot have strictly increasing offsets in 9 ms.
        assert!(bad(ScheduleParams { duration_ms: 9, ..p.clone() }));
    }

    #[test]
    fn test_min_slice_is_respected_under_full_jitter() {
        let p = ScheduleParams { min_slice: 90_000, ..params(10_000, 10_000) };
        for seed in 0..50 {
            let schedule = randomized_twap_schedule(&p, seed).unwrap();
            assert!(schedule.iter().all(|s| s.amount >= 90_000));
            assert_eq!(schedule.iter().map(|s| s.amount).sum::<u64>(), p.total_amount);
        }
    }
}
