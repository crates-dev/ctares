use super::*;

thread_local! {
    /// Cached per-worker current-thread Tokio runtime reused across async jobs.
    pub(crate) static WORKER_RUNTIME: OnceCell<Runtime> = const { OnceCell::new() };
    /// Per-producer thread-local dispatch cursor eliminating shared atomic RMWs in `enqueue`.
    pub(crate) static PRODUCER_CURSOR: Cell<usize> = const { Cell::new(0) };
    /// Active `(queue_ptr, worker_idx)` binding enabling wait-free Chase-Lev local pushes from worker threads.
    pub(crate) static ACTIVE_WORKER: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

/// Global seed giving each new producer thread a distinct starting worker slot.
pub(crate) static PRODUCER_SEED: AtomicUsize = AtomicUsize::new(0);
