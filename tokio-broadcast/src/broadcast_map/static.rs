use super::*;

/// Global monotonic counter assigning thread-local reader slot indices on non-macOS targets.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) static NEXT_READER_SLOT: AtomicUsize = AtomicUsize::new(0);

/// Global monotonic identifier counter tagging each `BroadcastShardedMap` instance for bound-key hints.
pub(crate) static NEXT_MAP_ID: AtomicU64 = AtomicU64::new(1);

/// One-time process registration guard for Linux `MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED`.
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) static MEMBARRIER_REGISTERED: Once = Once::new();

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
thread_local! {
    /// Per-thread cache-line-isolated reader slot index in `0..READER_SLOT_COUNT`.
    pub(crate) static THREAD_READER_SLOT: Cell<usize> = const { Cell::new(READER_SLOT_UNINIT) };
}
