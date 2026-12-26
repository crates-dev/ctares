use super::*;

/// Process-wide calibrated monotonic clock anchor for fast `current_unix_ms` lookups.
pub(crate) static CLOCK_ANCHOR: OnceLock<ClockAnchor> = OnceLock::new();

/// Process-wide unique non-zero instance identifier assigned to each generator for TLS lease tagging.
pub(crate) static NEXT_GENERATOR_ID: AtomicU64 = AtomicU64::new(1);

/// Monotonic non-zero fallback thread identifier generator for non-macOS targets.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) static NEXT_SNOWFLAKE_THREAD_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// 2-slot thread-local Snowflake batch lease cache `[(gen_id, cur, end); 2]` eliminating cross-thread CAS contention.
    pub(crate) static THREAD_SNOWFLAKE_LEASE: Cell<[(u64, u64, u64); 2]> =
        const { Cell::new([(0, 0, 0), (0, 0, 0)]) };
    /// 2-slot thread-local UUIDv7 batch lease cache `[(gen_id, cur, end); 2]` eliminating cross-thread CAS contention.
    pub(crate) static THREAD_UUIDV7_LEASE: Cell<[(u64, u64, u64); 2]> =
        const { Cell::new([(0, 0, 0), (0, 0, 0)]) };
}

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
thread_local! {
    /// Cached per-thread non-zero token used to claim single-owner ID generator fast paths.
    pub(crate) static FALLBACK_THREAD_TOKEN: Cell<u64> = const { Cell::new(0) };
}
