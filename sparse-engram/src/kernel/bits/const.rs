/// Maximum total postings counted via a fixed-size stack sort buffer.
pub(crate) const STACK_SORT_CAP: usize = 128;

/// Maximum dense accumulator length allocated on the stack (`u16` counters).
pub(crate) const STACK_COUNT_CAP: usize = 2_048;

/// Maximum record identifier allowed for dense direct-indexed counting.
pub(crate) const DENSE_COUNT_MAX_ID: u32 = 16_384;

/// Maximum ratio of `max_id + 1` to total postings before falling back to sort-and-run-length.
pub(crate) const DENSE_SPARSE_RATIO: usize = 32;
