use super::*;

/// Zero-dependency, lock-free atomic sliding-window circuit breaker.
#[derive(Debug)]
pub struct CircuitBreaker {
    /// Validated immutable circuit-breaker configuration.
    pub(crate) config: CircuitBreakerConfig,
    /// Precomputed lower bound below which a zero-success single-slot failure cannot trip.
    pub(crate) fast_no_trip_limit: u64,
    /// Per-lane owner failure bound (`fast_no_trip_limit / OWNER_ILP_LANES`) guaranteeing total `< fast_no_trip_limit`.
    pub(crate) fast_no_trip_lane_limit: u64,
    /// Monotonic nanosecond clock anchored at creation.
    pub(crate) clock: CircuitClock,
    /// Absolute ARM64 hardware tick deadline guaranteed to fall inside bucket epoch `0` (`0` when unavailable).
    #[cfg(target_arch = "aarch64")]
    pub(crate) first_bucket_deadline_ticks: u64,
    /// Generation-tagged ARM64 coarse tick deadline `((gen << 34) | coarse_ticks)` for multiply-free `Open` rejection.
    #[cfg(target_arch = "aarch64")]
    pub(crate) open_tick_guard: AtomicU64,
    /// Cache-line-isolated packed `(state_2 | generation_30 | hi_aux_16 | lo_aux_16)` state word.
    pub(crate) state_word: CachePadded<AtomicU64>,
    /// Cache-line-isolated generation-indexed open timestamp slots (`generation & 7`).
    pub(crate) opened_at_slots: CachePadded<[AtomicU64; OPENED_AT_SLOTS]>,
    /// Inline 16-bucket lock-free sliding window for failure-count and failure-rate evaluation.
    pub(crate) window: SlidingWindow,
}
