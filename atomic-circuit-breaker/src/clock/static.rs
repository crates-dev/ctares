use super::*;

/// Cached ARM64 Q32 nanosecond-per-tick multiplier derived once from `cntfrq_el0` (`0` until initialized).
#[cfg(target_arch = "aarch64")]
pub(crate) static ARM64_SCALE_Q32: AtomicU64 = AtomicU64::new(0);

/// Cached ARM64 Q32 ticks-per-nanosecond reciprocal derived once from `cntfrq_el0` (`0` until initialized).
#[cfg(target_arch = "aarch64")]
pub(crate) static ARM64_NS_TO_TICKS_Q32: AtomicU64 = AtomicU64::new(0);

/// Process-wide monotonic origin anchoring relative nanosecond readings for the x86_64 TSC clock.
#[cfg(target_arch = "x86_64")]
pub(crate) static PROCESS_CLOCK_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Calibrated x86_64 TSC frequency in Hertz (`0` until first 0.2ms calibration completes).
#[cfg(target_arch = "x86_64")]
pub(crate) static X86_TSC_FREQ_HZ: AtomicU64 = AtomicU64::new(0);

#[cfg(target_arch = "x86_64")]
thread_local! {
    /// Per-thread 1ms-calibrated x86_64 TSC anchor eliminating syscalls on hot clock reads.
    pub(crate) static X86_CLOCK_CACHE: UnsafeCell<X86ClockCache> = const {
        UnsafeCell::new(X86ClockCache {
            anchor_ticks: 0,
            resync_ticks: 0,
            anchor_ns: 0,
            ticks_to_ns_mul: 0,
            calib_origin: None,
        })
    };
}
