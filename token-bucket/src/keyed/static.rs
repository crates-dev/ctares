use super::*;

/// Global monotonic counter assigning zero-collision thread-local reader slot indices.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) static NEXT_READER_SLOT: AtomicUsize = AtomicUsize::new(0);

/// Tracks one-time process registration for Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED`.
#[cfg(target_os = "linux")]
pub(crate) static LINUX_MEMBARRIER_REGISTERED: AtomicBool = AtomicBool::new(false);

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
thread_local! {
    /// Per-thread cache-line-isolated reader slot index in `0..READER_SLOT_COUNT`.
    pub(crate) static THREAD_READER_SLOT: Cell<usize> = const { Cell::new(READER_SLOT_UNINIT) };
}
