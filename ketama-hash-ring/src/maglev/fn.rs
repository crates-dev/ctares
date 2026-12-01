/// Tests whether `n` is a prime integer.
///
/// # Arguments
///
/// - `usize` - Candidate integer.
///
/// # Returns
///
/// - `bool` - `true` if `n` is prime.
pub(crate) fn is_prime(n: usize) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n.is_multiple_of(2) || n.is_multiple_of(3) {
        return false;
    }
    let mut factor: usize = 5;
    while factor.saturating_mul(factor) <= n {
        if n.is_multiple_of(factor) || n.is_multiple_of(factor + 2) {
            return false;
        }
        factor += 6;
    }
    true
}

/// Returns the smallest prime integer greater than or equal to `min_size` (at least 3).
///
/// # Arguments
///
/// - `usize` - Lower bound on prime size.
///
/// # Returns
///
/// - `usize` - Prime lookup table size `>= min_size.max(3)`.
pub(crate) fn next_prime(min_size: usize) -> usize {
    let mut candidate: usize = min_size.max(3);
    if candidate.is_multiple_of(2) {
        candidate += 1;
    }
    while !is_prime(candidate) {
        candidate += 2;
    }
    candidate
}
