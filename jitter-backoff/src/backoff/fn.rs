use super::*;

/// Computes a fast pseudo-random `u64` in `[0, u64::MAX]` via SplitMix64.
///
/// # Arguments
///
/// - `u64` - Input seed word.
///
/// # Returns
///
/// - `u64` - Mixed pseudo-random word.
#[inline(always)]
pub(crate) fn splitmix_rand(mut x: u64) -> u64 {
    x = x.wrapping_add(JITTER_MIX_INC);
    x = (x ^ (x >> 30)).wrapping_mul(JITTER_MIX_M1);
    x = (x ^ (x >> 27)).wrapping_mul(JITTER_MIX_M2);
    x ^ (x >> 31)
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
    if max_inclusive == 0 {
        return 0;
    }
    if max_inclusive == u64::MAX {
        return entropy;
    }
    ((u128::from(entropy) * u128::from(max_inclusive + 1)) >> 64) as u64
}
