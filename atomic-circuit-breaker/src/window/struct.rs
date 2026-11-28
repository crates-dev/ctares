use super::*;

/// Single lock-free sliding-window bucket packing `(gen_10 | cycle_28 | count_26)` per counter.
#[derive(Debug)]
pub(crate) struct WindowBucket {
    /// Packed atomic success counter and `(generation, cycle)` tag.
    pub(crate) successes: AtomicU64,
    /// Packed atomic failure counter and `(generation, cycle)` tag.
    pub(crate) failures: AtomicU64,
}

/// Inline 16-bucket lock-free atomic sliding window requiring zero heap allocations.
#[derive(Debug)]
pub(crate) struct SlidingWindow {
    /// Duration of one ring bucket in nanoseconds (`>= 1`).
    pub(crate) bucket_ns: u64,
    /// Fixed 16-slot ring buffer of atomic counters.
    pub(crate) buckets: [WindowBucket; SLIDING_WINDOW_BUCKETS],
}
