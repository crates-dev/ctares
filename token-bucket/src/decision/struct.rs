/// Outcome of a rate-limit evaluation with exact nanosecond reset and retry timings.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct RateLimitDecision {
    /// Whether the request was admitted.
    pub(crate) allowed: bool,
    /// Remaining tokens or quota units available after evaluation.
    pub(crate) remaining: u64,
    /// Nanoseconds until the quota fully resets or refills to capacity.
    pub(crate) reset_after_ns: u64,
    /// Nanoseconds to wait before retrying (`0` when allowed, `u64::MAX` when cost exceeds burst).
    pub(crate) retry_after_ns: u64,
    /// Configured burst or per-window limit associated with this evaluation.
    pub(crate) limit: u64,
}
