use super::*;

/// Isolates inner state onto its own 128-byte cache-line pair to prevent false sharing.
#[repr(align(128))]
#[derive(Debug)]
pub(crate) struct CachePadded<T> {
    /// Aligned inner value.
    pub(crate) value: T,
}

/// Precomputed Granlund-Montgomery multiplier and shifts for fast unsigned `u64` division.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FastDivU64 {
    /// Magic 64-bit reciprocal multiplier (`0` for power-of-two divisors).
    pub(crate) mul: u64,
    /// First post-subtraction right shift (`0` when single `umulh >> sh2` suffices, else `1`).
    pub(crate) sh1: u32,
    /// Final right shift count.
    pub(crate) sh2: u32,
    /// Whether single-instruction `(mul * n >> 64) >> sh2` exact division applies.
    pub(crate) simple: bool,
}

/// Inline 16-bucket SoA lock-free atomic sliding window with single-owner fast path and thread-grouped ILP success stripes.
#[derive(Debug)]
pub(crate) struct SlidingWindow {
    /// Precomputed reciprocal divider for `bucket_ns`.
    pub(crate) fast_div: FastDivU64,
    /// Duration of one ring bucket in nanoseconds (`>= 1`).
    pub(crate) bucket_ns: u64,
    /// Sticky non-zero thread token of the single-owner fast-path writer (`0` = unclaimed).
    pub(crate) owner_tid: AtomicU64,
    /// Bitmask tracking which of the 32 shared success stripes have been written since last clear.
    pub(crate) active_stripes: AtomicU32,
    /// Flag set once the single owner has recorded at least one success since last clear.
    pub(crate) has_owner_successes: AtomicBool,
    /// Flag set once the single owner has recorded at least one failure since last clear.
    pub(crate) has_owner_failures: AtomicBool,
    /// Flag set once any concurrent or batch failure has been recorded into `failures`.
    pub(crate) has_shared_failures: AtomicBool,
    /// Monotonic reset counter invalidating tagged consecutive-failure streaks on cross-thread success.
    pub(crate) consec_reset_seq: AtomicU32,
    /// Shared `(tag_32 << 32) | count_32` consecutive failure streak for concurrent and batch writers.
    pub(crate) shared_consec: AtomicU64,
    /// Cache-line-isolated 8-lane ILP success ring counters exclusively written by `owner_tid`.
    pub(crate) owner_successes: CachePadded<[[AtomicU64; OWNER_ILP_LANES]; SLIDING_WINDOW_BUCKETS]>,
    /// Cache-line-isolated 32-way (`8` thread groups x `4` ILP lanes) success ring counters for concurrent writers.
    pub(crate) successes: [CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]>; SUCCESS_TOTAL_STRIPES],
    /// Cache-line-isolated owner-exclusive consecutive failure counter isolated from read-mostly header flags.
    pub(crate) owner_consec: CachePadded<AtomicU64>,
    /// Cache-line-isolated failure ring counters exclusively written by `owner_tid`.
    pub(crate) owner_failures: CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]>,
    /// Cache-line-isolated shared failure ring counters (`16` slots) for concurrent and batch writers.
    pub(crate) failures: CachePadded<[AtomicU64; SLIDING_WINDOW_BUCKETS]>,
}
