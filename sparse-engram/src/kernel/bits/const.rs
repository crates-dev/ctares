/// Maximum total postings counted via a fixed-size stack sort buffer.
pub(crate) const STACK_SORT_CAP: usize = 128;

/// Maximum small dense accumulator length allocated on the stack (`u8` counters).
pub(crate) const STACK_COUNT_U8_SMALL_CAP: usize = 4_096;

/// Maximum dense accumulator length allocated on the stack (`u8` counters).
pub(crate) const STACK_COUNT_U8_CAP: usize = 16_384;

/// Maximum record identifier allowed for dense stack `u8` and `u16` direct-indexed counting.
pub(crate) const DENSE_COUNT_MAX_ID: u32 = (STACK_COUNT_U8_CAP - 1) as u32;

/// Maximum record identifier allowed for dense heap `Vec<u8>` direct-indexed counting (`1 MiB`).
pub(crate) const DENSE_COUNT_HEAP_MAX_ID: u32 = 1_048_575;

/// Maximum matched-hit count sorted directly via `sort_unstable_by_key` before bucket sorting.
pub(crate) const U8_SMALL_SORT_CAP: usize = 64;

/// Maximum `top_k` limit handled by the single-pass dynamic-threshold stack top-`k` scanner.
pub(crate) const DENSE_TOP_K_STACK_CAP: usize = 64;

/// Maximum ratio of `max_id + 1` to total postings before falling back to sort-and-run-length.
pub(crate) const DENSE_SPARSE_RATIO: usize = 32;

/// Number of histogram buckets for `u8` overlap counting sort (`0..=255`).
pub(crate) const U8_BUCKET_LEN: usize = 256;

/// Upper saturation cap for `usize` overlap thresholds exceeding any `u16`-indexed SDR length.
pub(crate) const MAX_QUERY_THRESHOLD: usize = (u16::MAX as usize) + 2;
