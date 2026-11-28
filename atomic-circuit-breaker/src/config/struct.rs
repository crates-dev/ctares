/// Immutable configuration for an `atomic-circuit-breaker` `CircuitBreaker`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CircuitBreakerConfig {
    /// Optional sliding-window absolute failure count threshold (evaluated once `total >= minimum_calls`).
    pub(crate) failure_threshold: Option<u64>,
    /// Optional consecutive failure count threshold (trips immediately regardless of `minimum_calls`).
    pub(crate) consecutive_failure_threshold: Option<u16>,
    /// Optional sliding-window failure rate threshold in basis points (`1..=10_000`).
    pub(crate) failure_rate_bps: Option<u32>,
    /// Minimum total calls in the sliding window before window failure rate or failure count trips.
    pub(crate) minimum_calls: u64,
    /// Sliding-window duration in nanoseconds (`>= 1`).
    pub(crate) window_ns: u64,
    /// Cooldown duration in nanoseconds spent in `Open` before probing in `HalfOpen`.
    pub(crate) cooldown_ns: u64,
    /// Maximum total probe calls admitted during a single `HalfOpen` cycle (`>= 1`).
    pub(crate) half_open_max_probes: u16,
    /// Required successful probes in `HalfOpen` to transition back to `Closed` (`1..=half_open_max_probes`).
    pub(crate) half_open_success_threshold: u16,
}
