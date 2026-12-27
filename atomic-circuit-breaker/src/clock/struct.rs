use super::*;

/// Monotonic nanosecond clock anchored at circuit-breaker creation time.
#[derive(Clone, Copy, Debug)]
pub struct CircuitClock {
    /// Monotonic origin timestamp captured at clock creation.
    pub(crate) origin: Instant,
    /// Captured ARM64 `cntvct_el0` tick count at creation time.
    #[cfg(target_arch = "aarch64")]
    pub(crate) origin_ticks: u64,
    /// Fixed-point Q32 nanosecond multiplier derived from `cntfrq_el0`, or `0` when using `Instant` fallback.
    #[cfg(target_arch = "aarch64")]
    pub(crate) scale_q32: u64,
    /// Process-relative monotonic nanosecond origin captured from the 1ms-calibrated x86_64 TSC clock.
    #[cfg(target_arch = "x86_64")]
    pub(crate) origin_ns: u64,
    /// Captured x86_64 TSC tick count at creation time (`0` for `from_instant`).
    #[cfg(target_arch = "x86_64")]
    pub(crate) origin_ticks: u64,
    /// Whether `now_ns` uses the 1ms-calibrated x86_64 TSC clock (`false` for `from_instant`).
    #[cfg(target_arch = "x86_64")]
    pub(crate) use_hw_clock: bool,
}

/// Thread-local 1ms-calibrated x86_64 TSC monotonic clock state.
#[cfg(target_arch = "x86_64")]
pub(crate) struct X86ClockCache {
    /// TSC tick value captured at the most recent anchor point.
    pub(crate) anchor_ticks: u64,
    /// Maximum TSC tick delta before re-anchoring against `Instant::now()`.
    pub(crate) resync_ticks: u64,
    /// Monotonic nanoseconds since process clock origin at the anchor point.
    pub(crate) anchor_ns: u64,
    /// Fixed-point Q32 nanosecond-per-tick multiplier.
    pub(crate) ticks_to_ns_mul: u64,
    /// First observed `Instant` used to calibrate `X86_TSC_FREQ_HZ`.
    pub(crate) calib_origin: Option<Instant>,
}
