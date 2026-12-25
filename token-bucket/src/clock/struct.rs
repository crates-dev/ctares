use super::*;

/// Monotonic nanosecond clock anchored at limiter creation time.
#[derive(Clone, Copy, Debug)]
pub struct MonotonicClock {
    /// Monotonic origin timestamp captured at clock creation.
    pub(crate) origin: Instant,
    /// Origin hardware counter tick captured at creation on Apple Silicon macOS.
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    pub(crate) origin_ticks: u64,
    /// Q32 fixed-point nanosecond multiplier derived from `cntfrq_el0` (`0` disables `cntvct_el0`).
    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    pub(crate) scale_q32: u64,
}
