use super::*;

/// Process-wide calibrated monotonic clock anchor for fast `current_unix_ms` lookups.
pub(crate) static CLOCK_ANCHOR: OnceLock<ClockAnchor> = OnceLock::new();

/// Process-wide unique non-zero instance identifier assigned to each generator for TLS lease tagging.
pub(crate) static NEXT_GENERATOR_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// Unified per-thread clock and generator lease cache eliminating repeated TLS descriptor lookups.
    pub(crate) static THREAD_ID_CACHE: UnsafeCell<ThreadIdCache> = const {
        UnsafeCell::new(ThreadIdCache {
            #[cfg(target_arch = "aarch64")]
            clock_deadline_ticks: 0,
            #[cfg(target_arch = "aarch64")]
            clock_unix_ms: 0,
            sf_slot0: (0, 0, 0, 0),
            uv_slot0: (0, 0, 0, 0),
            ul_slot0: (0, 0, 0, 0),
            sf_slot1: (0, 0, 0, 0),
            uv_slot1: (0, 0, 0, 0),
            ul_slot1: (0, 0, 0, 0),
        })
    };
}
