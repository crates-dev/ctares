use super::*;

/// Cache-line-aligned wrapper isolating atomic state from cross-core false sharing.
#[derive(Debug)]
#[repr(align(128))]
pub(crate) struct CachePadded<T> {
    /// Wrapped value aligned to a 128-byte cache-line boundary.
    pub(crate) value: T,
}

/// Precomputed Granlund-Montgomery multiplier and shifts for branchless `u64` division.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FastDivU64 {
    /// Magic 64-bit reciprocal multiplier.
    pub(crate) mul: u64,
    /// First post-subtraction right shift (`0` for divisor `1`, else `1`).
    pub(crate) sh1: u32,
    /// Final right shift (`ceil(log2(d)) - 1`, or `0` for divisor `1`).
    pub(crate) sh2: u32,
}

/// Single cache-line-isolated sliding-window bucket packing `(gen_10 | cycle_28 | count_26)` per counter.
#[derive(Debug)]
#[repr(align(128))]
pub(crate) struct WindowBucket {
    /// Packed atomic success counter and `(generation, cycle)` tag.
    pub(crate) successes: AtomicU64,
    /// Packed atomic failure counter and `(generation, cycle)` tag.
    pub(crate) failures: AtomicU64,
}

/// Inline 16-bucket lock-free atomic sliding window requiring zero heap allocations.
#[derive(Debug)]
pub(crate) struct SlidingWindow {
    /// Precomputed reciprocal divider for `now_ns / bucket_ns`.
    pub(crate) fast_div: FastDivU64,
    /// Duration of one ring bucket in nanoseconds (`>= 1`).
    pub(crate) bucket_ns: u64,
    /// Fixed 16-slot cache-line-isolated ring buffer of atomic counters.
    pub(crate) buckets: [WindowBucket; SLIDING_WINDOW_BUCKETS],
}
