use super::*;

/// Monotonic nanosecond clock anchored at circuit-breaker creation time.
#[derive(Clone, Copy, Debug)]
pub struct CircuitClock {
    /// Monotonic origin timestamp captured at clock creation.
    pub(crate) origin: Instant,
}
