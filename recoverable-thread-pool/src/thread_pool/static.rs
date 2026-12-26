use super::*;

thread_local! {
    /// Cached per-worker current-thread Tokio runtime reused across async jobs.
    pub(crate) static WORKER_RUNTIME: OnceCell<Runtime> = const { OnceCell::new() };
    /// Fused `(active_queue_ptr, worker_idx, producer_tid, producer_cursor)` cell reducing `enqueue` to one TLS load.
    pub(crate) static THREAD_DISPATCH: Cell<(usize, usize, usize, usize)> =
        const { Cell::new((0, 0, 0, 0)) };
}

/// Global seed giving each new producer thread a distinct starting worker slot.
pub(crate) static PRODUCER_SEED: AtomicUsize = AtomicUsize::new(0);

/// One-time registration guard for Linux expedited private membarrier.
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) static LINUX_MEMBARRIER_REGISTERED: AtomicBool = AtomicBool::new(false);
