use super::*;

/// Empirical crossover thresholds governing three-tier dispatch across CPU 1T, CPU MT, and GPU backends.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct DispatchPolicy {
    /// Execution mode governing whether single-thread CPU, multi-thread CPU, or GPU dispatch is permitted.
    #[get(type(copy))]
    pub(crate) compute_mode: ComputeMode,
    /// Minimum `corpus_len * query_count` work before dispatching batch overlap queries across CPU threads.
    #[get(type(copy))]
    pub(crate) batch_cpu_mt_work: usize,
    /// Minimum query count required before spawning CPU worker threads for batch overlap queries.
    #[get(type(copy))]
    pub(crate) batch_cpu_mt_min_queries: usize,
    /// Minimum `corpus_len * query_count` work before dispatching a resident corpus to the GPU.
    #[get(type(copy))]
    pub(crate) batch_gpu_resident_work: usize,
    /// Minimum query count required before dispatching a non-resident (cold) corpus to the GPU.
    #[get(type(copy))]
    pub(crate) batch_gpu_cold_min_queries: usize,
    /// Minimum inclusive overlap threshold required for GPU batch overlap dispatch.
    #[get(type(copy))]
    pub(crate) batch_gpu_min_overlap: usize,
    /// Minimum item count before dispatching pairwise similarity across CPU threads.
    #[get(type(copy))]
    pub(crate) pairwise_cpu_mt_min_items: usize,
    /// Minimum item count before dispatching resident pairwise similarity to the GPU.
    #[get(type(copy))]
    pub(crate) pairwise_gpu_min_items: usize,
    /// Minimum segment count before dispatching single-step cortex synapse counting to the GPU.
    #[get(type(copy))]
    pub(crate) cortex_gpu_single_min_segments: usize,
    /// Minimum `segment_count * batch_size` work before dispatching batched cortex counting across CPU threads.
    #[get(type(copy))]
    pub(crate) cortex_cpu_mt_batch_work: usize,
    /// Minimum `segment_count * batch_size` work before dispatching batched cortex counting to the GPU.
    #[get(type(copy))]
    pub(crate) cortex_gpu_batch_work: usize,
    /// Minimum batch size required before dispatching batched cortex counting to the GPU.
    #[get(type(copy))]
    pub(crate) cortex_gpu_batch_min_queries: usize,
    /// Maximum CPU worker threads (`0` = automatic `available_parallelism`, `1` = force single-threaded).
    #[get(type(copy))]
    pub(crate) max_cpu_threads: usize,
}

/// Transposed `[width][words_per_plane]` packed `u32` bit-plane snapshot of an [`InvertedBitIndex`].
#[derive(Clone, Debug, Default, Eq, Getter, Hash, PartialEq)]
pub struct BitPlaneMatrix {
    /// Fixed SDR width (number of bit-plane rows).
    #[get(type(copy))]
    pub(crate) width: u16,
    /// Number of record-ID bit slots covered per plane (`0` when empty, otherwise `max_id + 1`).
    #[get(type(copy))]
    pub(crate) item_capacity: usize,
    /// Number of `u32` words stored per bit-plane row (`ceil(item_capacity / 32)`).
    #[get(type(copy))]
    pub(crate) words_per_plane: usize,
    /// Snapshot of [`InvertedBitIndex::get_revision`] captured when this matrix was built.
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Flat row-major packed words (`width * words_per_plane`).
    pub(crate) words: Vec<u32>,
}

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
