use super::*;

/// Zero-dependency, lock-free atomic sliding-window circuit breaker.
#[derive(Debug)]
pub struct CircuitBreaker {
    /// Validated immutable circuit-breaker configuration.
    pub(crate) config: CircuitBreakerConfig,
    /// Precomputed lower bound below which a zero-success single-slot failure cannot trip.
    pub(crate) fast_no_trip_limit: u64,
    /// Monotonic nanosecond clock anchored at creation.
    pub(crate) clock: CircuitClock,
    /// Cache-line-isolated packed `(state_2 | generation_30 | hi_aux_16 | lo_aux_16)` state word.
    pub(crate) state_word: CachePadded<AtomicU64>,
    /// Cache-line-isolated generation-indexed open timestamp slots (`generation & 7`).
    pub(crate) opened_at_slots: CachePadded<[AtomicU64; OPENED_AT_SLOTS]>,
    /// Inline 16-bucket lock-free sliding window for failure-count and failure-rate evaluation.
    pub(crate) window: SlidingWindow,
}
