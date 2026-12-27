use super::*;

/// Zero-dependency, lock-free atomic sliding-window circuit breaker.
#[derive(Debug)]
pub struct CircuitBreaker {
    /// Validated immutable circuit-breaker configuration.
    pub(crate) config: CircuitBreakerConfig,
    /// Precomputed lower bound below which a zero-success single-slot failure cannot trip.
    pub(crate) fast_no_trip_limit: u64,
    /// Precomputed single-comparison per-lane failure threshold `((fast_no_trip_limit / OWNER_ILP_LANES).saturating_sub(1)).min(BUCKET_COUNT_SAFE_MAX)`.
    pub(crate) fast_no_trip_lane_threshold: u64,
    /// Monotonic nanosecond clock anchored at creation.
    pub(crate) clock: CircuitClock,
    /// Absolute ARM64 hardware tick deadline guaranteed to fall inside bucket epoch `0` (`0` when unavailable).
    #[cfg(target_arch = "aarch64")]
    pub(crate) first_bucket_deadline_ticks: u64,
    /// State+generation-tagged hardware coarse tick deadline `((STATE_OPEN << 62) | (gen << 32) | coarse_ticks_32)`.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) open_tick_guard: AtomicU64,
    /// Cache-line-isolated packed `(state_2 | generation_30 | hi_aux_16 | lo_aux_16)` state word.
    pub(crate) state_word: CachePadded<AtomicU64>,
    /// Cache-line-isolated generation-indexed open timestamp slots (`generation & 7`).
    pub(crate) opened_at_slots: CachePadded<[AtomicU64; OPENED_AT_SLOTS]>,
    /// Inline 16-bucket lock-free sliding window for failure-count and failure-rate evaluation.
    pub(crate) window: SlidingWindow,
}

/// Minimal panic guard for closed-state `CircuitBreaker::call` fast paths without `CircuitDecision` overhead.
pub(crate) struct ClosedCallGuard<'a> {
    /// Owning circuit breaker receiving failure notification if the closure unwinds.
    pub(crate) breaker: &'a CircuitBreaker,
    /// Packed `STATE_CLOSED` word observed on call entry.
    pub(crate) closed_word: u64,
}

/// Compact 16-byte cancellation guard for `CircuitBreaker::call_async` across closed and half-open paths.
pub(crate) struct AsyncCallGuard<'a> {
    /// Owning circuit breaker receiving failure notification if the future is dropped before completion.
    pub(crate) breaker: &'a CircuitBreaker,
    /// Packed `STATE_CLOSED` word on the closed fast path, or `(STATE_HALF_OPEN << STATE_SHIFT) | (gen << GEN_SHIFT)` for probe permits.
    pub(crate) permit_word: u64,
}
