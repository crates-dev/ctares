use super::*;

/// Global monotonic counter assigning thread-local reader slot indices on non-macOS targets.
pub(crate) static NEXT_READER_SLOT: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// Per-thread cache-line-isolated reader slot index in `0..READER_SLOT_COUNT`.
    pub(crate) static THREAD_READER_SLOT: Cell<usize> = const { Cell::new(READER_SLOT_UNINIT) };
}
