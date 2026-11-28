use super::*;

/// Zero-dependency, lock-free atomic sliding-window circuit breaker.
#[derive(Debug)]
pub struct CircuitBreaker {
    /// Validated immutable circuit-breaker configuration.
    pub(crate) config: CircuitBreakerConfig,
    /// Monotonic nanosecond clock anchored at creation.
    pub(crate) clock: CircuitClock,
    /// Packed `(state_2 | generation_30 | hi_aux_16 | lo_aux_16)` atomic state machine word.
    pub(crate) state_word: AtomicU64,
    /// Generation-indexed open timestamp slots (`generation & 7`) for wait-free cooldown reads.
    pub(crate) opened_at_slots: [AtomicU64; OPENED_AT_SLOTS],
    /// Inline 16-bucket lock-free sliding window for failure-count and failure-rate evaluation.
    pub(crate) window: SlidingWindow,
}
