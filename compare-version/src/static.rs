use super::*;

thread_local! {
    /// Reusable thread-local `(packed, scratch)` buffers eliminating per-sort heap allocations and zero-fill.
    pub(crate) static SORT_RADIX_SCRATCH: UnsafeCell<(Vec<u64>, Vec<u64>)> =
        const { UnsafeCell::new((Vec::new(), Vec::new())) };
}
