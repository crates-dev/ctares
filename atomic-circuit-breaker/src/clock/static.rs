use super::*;

/// Process-wide monotonic origin anchoring relative nanosecond readings for the x86_64 TSC clock.
pub(crate) static PROCESS_CLOCK_ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Calibrated x86_64 TSC frequency in Hertz (`0` until first 0.2ms calibration completes).
pub(crate) static X86_TSC_FREQ_HZ: AtomicU64 = AtomicU64::new(0);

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
