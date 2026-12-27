use super::*;

/// Process-wide calibrated monotonic clock anchor for fast `current_unix_ms` lookups.
pub(crate) static CLOCK_ANCHOR: OnceLock<ClockAnchor> = OnceLock::new();

/// Process-wide unique non-zero instance identifier assigned to each generator for TLS lease tagging.
pub(crate) static NEXT_GENERATOR_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// 2-slot thread-local Snowflake batch lease cache `[(gen_id, cur, end); 2]` eliminating cross-thread CAS contention.
    pub(crate) static THREAD_SNOWFLAKE_LEASE: UnsafeCell<[(u64, u64, u64); 2]> =
        const { UnsafeCell::new([(0, 0, 0), (0, 0, 0)]) };
    /// 2-slot thread-local UUIDv7 batch lease cache `[(gen_id, cur, end); 2]` eliminating cross-thread CAS contention.
    pub(crate) static THREAD_UUIDV7_LEASE: UnsafeCell<[(u64, u64, u64); 2]> =
        const { UnsafeCell::new([(0, 0, 0), (0, 0, 0)]) };
    /// 2-slot thread-local ULID batch lease cache `[(gen_id, packed_hi, cur_lo, remaining); 2]` eliminating spinlock contention.
    pub(crate) static THREAD_ULID_LEASE: UnsafeCell<[(u64, u64, u64, u32); 2]> =
        const { UnsafeCell::new([(0, 0, 0, 0), (0, 0, 0, 0)]) };
    /// Thread-local millisecond tick-deadline cache `(deadline_ticks, cached_unix_ms)` eliminating per-call division.
    #[cfg(target_arch = "aarch64")]
    pub(crate) static THREAD_UNIX_MS_CACHE: UnsafeCell<(u64, u64)> =
        const { UnsafeCell::new((0, 0)) };
}
