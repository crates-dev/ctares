use super::*;

/// Monotonic fallback thread-group counter for non-macOS targets.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) static NEXT_THREAD_GROUP: AtomicUsize = AtomicUsize::new(0);

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
thread_local! {
    /// Cached per-thread stripe group index in `0..SUCCESS_THREAD_GROUPS` (`usize::MAX` = uninitialized).
    pub(crate) static THREAD_STRIPE_GROUP: Cell<usize> = const { Cell::new(usize::MAX) };
}
