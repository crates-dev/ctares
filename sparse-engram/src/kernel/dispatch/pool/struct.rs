use super::*;

/// Type-erased borrowed batch query job executed synchronously across persistent CPU workers.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
pub(crate) struct BatchDispatchJob {
    /// Borrowed `*const InvertedBitIndex` address valid until all active workers complete.
    pub(crate) index_ptr: usize,
    /// Borrowed `*const BitPlaneMatrix` address (`0` when using posting traversal).
    pub(crate) matrix_ptr: usize,
    /// Borrowed `*const &Sdr` base pointer of the query slice.
    pub(crate) queries_ptr: usize,
    /// Total number of queries in the batch.
    pub(crate) queries_len: usize,
    /// Borrowed `*mut Vec<BitOverlap>` base pointer of the output slice.
    pub(crate) out_ptr: usize,
    /// Minimum overlap threshold for posting traversal.
    pub(crate) min_overlap: usize,
    /// Clamped minimum overlap threshold for SWAR evaluation.
    pub(crate) clamped_min: u32,
    /// Optional per-query top-k cap.
    pub(crate) top_k: Option<usize>,
    /// Total active chunks including caller chunk `0` (`>= 2`).
    pub(crate) active_workers: usize,
    /// Number of queries assigned per worker chunk.
    pub(crate) chunk_len: usize,
}

/// Cache-line-isolated per-worker mailbox eliminating cross-worker data races and false sharing.
#[cfg(not(target_arch = "wasm32"))]
#[repr(align(128))]
pub(crate) struct WorkerSlot {
    /// Monotonic job epoch incremented with `SeqCst` only when this worker is assigned work.
    pub(crate) epoch: AtomicU64,
    /// Whether this background worker is currently parked or entering `thread::park`.
    pub(crate) parked: AtomicBool,
    /// Borrowed job descriptor exclusively readable by this worker once `epoch` advances.
    pub(crate) job: UnsafeCell<BatchDispatchJob>,
}

/// Shared lock-free wakeup and completion state owned by [`CpuBatchWorkerPool`].
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct WorkerPoolShared {
    /// Number of background workers still executing the active job.
    pub(crate) remaining: AtomicUsize,
    /// Exclusive caller lock serializing concurrent batch submissions.
    pub(crate) dispatch_busy: AtomicBool,
    /// Per-worker cache-line-isolated mailboxes paired with background worker threads.
    pub(crate) slots: Box<[WorkerSlot]>,
}

/// Persistent spin-then-park CPU worker pool eliminating per-batch OS thread creation overhead.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct CpuBatchWorkerPool {
    /// Shared synchronization state cloned into each background worker.
    pub(crate) shared: Arc<WorkerPoolShared>,
    /// Thread handles used to selectively unpark only parked background workers.
    pub(crate) threads: Box<[Thread]>,
}

/// Panic-safe RAII lock guard releasing `WorkerPoolShared::dispatch_busy` on drop.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct PoolDispatchGuard<'a> {
    /// Shared pool dispatch busy flag released with `Release` ordering on drop.
    pub(crate) busy: &'a AtomicBool,
}
