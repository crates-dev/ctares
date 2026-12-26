/// Number of nanoseconds in one second for monotonic clock conversion.
pub(crate) const NANOS_PER_SEC: u64 = 1_000_000_000;

/// Fixed-point Q32 fractional bit shift for hardware-counter-to-nanosecond scaling.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
pub(crate) const CLOCK_Q32_SHIFT: u32 = 32;

/// Resynchronization interval in nanoseconds (`1ms`) bounding x86_64 TSC drift.
#[cfg(target_arch = "x86_64")]
pub(crate) const CLOCK_RESYNC_NS: u64 = 1_000_000;

/// Minimum elapsed monotonic nanoseconds (`0.2ms`) required before accepting an x86_64 TSC calibration sample.
#[cfg(target_arch = "x86_64")]
pub(crate) const X86_TSC_CALIB_MIN_NS: u64 = 200_000;
