use super::*;

/// Mixes a 64-bit Weyl counter state into uniform pseudo-random entropy using a single 64-bit multiply.
///
/// # Arguments
///
/// - `u64` - Weyl counter word.
///
/// # Returns
///
/// - `u64` - Mixed pseudo-random 64-bit word.
#[inline(always)]
pub(crate) fn splitmix_rand(s: u64) -> u64 {
    let mixed: u64 = (s ^ (s >> 30)).wrapping_mul(JITTER_MIX_M1);
    mixed ^ (mixed >> 29)
}

/// Computes a pseudo-random integer uniformly in `0..=max_inclusive`.
///
/// # Arguments
///
/// - `u64` - Random entropy word.
/// - `u64` - Inclusive upper bound.
///
/// # Returns
///
/// - `u64` - Random value in `0..=max_inclusive`.
#[inline(always)]
pub(crate) fn rand_inclusive(entropy: u64, max_inclusive: u64) -> u64 {
    if max_inclusive <= u32::MAX as u64 {
        return ((entropy >> 32).wrapping_mul(max_inclusive + 1)) >> 32;
    }
    if max_inclusive == u64::MAX {
        return entropy;
    }
    (((entropy as u128).wrapping_mul((max_inclusive + 1) as u128)) >> 64) as u64
}

/// Converts milliseconds into a `Duration` without a 128-bit multiply on the common `< 49 days` range.
///
/// # Arguments
///
/// - `u64` - Delay in milliseconds.
///
/// # Returns
///
/// - `Duration` - Exact equivalent duration.
#[inline(always)]
pub(crate) fn duration_from_millis_fast(ms: u64) -> Duration {
    if ms <= u32::MAX as u64 {
        let secs: u64 = ms.wrapping_mul(274_877_907) >> 38;
        let rem_ms: u32 = (ms - secs * 1_000) as u32;
        return Duration::new(secs, rem_ms * 1_000_000);
    }
    Duration::from_millis(ms)
}
