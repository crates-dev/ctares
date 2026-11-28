use super::*;

/// Monotonic nanosecond clock anchored at limiter creation time.
#[derive(Clone, Copy, Debug)]
pub struct MonotonicClock {
    /// Monotonic origin timestamp captured at clock creation.
    pub(crate) origin: Instant,
}
