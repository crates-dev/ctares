/// Nanoseconds per second used for 64-bit monotonic duration conversion.
pub(crate) const CLOCK_NANOS_PER_SEC: u64 = 1_000_000_000;

/// Fixed-point shift (Q32) used to convert ARM64 `cntvct_el0` ticks to nanoseconds without division.
#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
pub(crate) const CLOCK_Q32_SHIFT: u32 = 32;
