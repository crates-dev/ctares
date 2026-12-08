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
    if max_inclusive == u64::MAX {
        return entropy;
    }
    (((entropy as u128).wrapping_mul((max_inclusive + 1) as u128)) >> 64) as u64
}

/// Advances a backoff delay by one step for general `multiplier_tenths` without 128-bit division on the common path.
///
/// # Arguments
///
/// - `u64` - Current delay in milliseconds.
/// - `u64` - Multiplier expressed in tenths (`>= 10`).
/// - `u64` - Upper delay cap in milliseconds.
///
/// # Returns
///
/// - `u64` - Next delay in milliseconds clamped to `cap`.
#[inline(always)]
pub(crate) fn advance_delay_general_ms(cur: u64, mult: u64, cap: u64) -> u64 {
    let next: u64 = match cur.checked_mul(mult) {
        Some(prod) => prod / 10,
        None => ((u128::from(cur) * u128::from(mult)) / 10).min(u128::from(cap)) as u64,
    };
    next.min(cap)
}

/// Advances a backoff delay by one exponential step for any `multiplier_tenths` clamped to `cap`.
///
/// # Arguments
///
/// - `u64` - Current delay in milliseconds.
/// - `u32` - Multiplier expressed in tenths (`>= 10`).
/// - `u64` - Upper delay cap in milliseconds.
///
/// # Returns
///
/// - `u64` - Next delay in milliseconds clamped to `cap`.
#[inline(always)]
pub(crate) fn advance_delay_ms(cur: u64, multiplier_tenths: u32, cap: u64) -> u64 {
    if multiplier_tenths == 20 {
        return cur.saturating_add(cur).min(cap);
    }
    if multiplier_tenths == 15 {
        return cur.saturating_add(cur >> 1).min(cap);
    }
    if multiplier_tenths == 10 {
        return cur;
    }
    advance_delay_general_ms(cur, u64::from(multiplier_tenths), cap)
}

/// Checks whether adding `chosen_ms` to elapsed time since `start` reaches or exceeds `total_timeout_ms`.
///
/// # Arguments
///
/// - `Instant` - Operation start instant.
/// - `u64` - Proposed sleep delay in milliseconds.
/// - `u64` - Total deadline budget in milliseconds.
///
/// # Returns
///
/// - `bool` - `true` when the deadline would be exceeded.
#[cold]
#[inline(never)]
pub(crate) fn exceeds_timeout(start: Instant, chosen_ms: u64, total_timeout_ms: u64) -> bool {
    let elapsed_ms: u64 = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    elapsed_ms.saturating_add(chosen_ms) >= total_timeout_ms
}
