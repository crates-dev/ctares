use super::*;

/// Small-buffer-optimized executable task eliminating per-job heap allocations for closures up to 24 bytes.
pub(crate) struct InlineTask {
    /// Inline storage holding either the closure value directly or a raw `*mut F` heap box pointer.
    pub(crate) storage: [MaybeUninit<usize>; INLINE_TASK_WORDS],
    /// Monomorphized thunk moving and either executing (`true`) or dropping (`false`) the stored task.
    pub(crate) thunk: unsafe fn(*mut u8, bool),
}

/// Per-worker task buffer and park/close state protected by an inline spinlock.
pub(crate) struct WorkerQueue {
    /// Contiguous task queue swapped in O(1) into the worker's local batch.
    pub(crate) jobs: Vec<InlineTask>,
    /// Handle of the owning worker thread while parked, taken on wakeup.
    pub(crate) parker: Option<Thread>,
    /// Shutdown marker set when the owning pool is dropped.
    pub(crate) closed: bool,
}

/// Cache-line-isolated per-worker queue slot with inline spinlock hot path and thread parking.
#[repr(align(128))]
pub(crate) struct WorkerSlot {
    /// Inline spinlock protecting `queue` without OS mutex syscall overhead on hot pushes.
    pub(crate) locked: AtomicBool,
    /// Fast-path flag indicating whether this worker currently has a registered park handle.
    pub(crate) parked: AtomicBool,
    /// Approximate queued task count avoiding unnecessary lock touches by idle stealers.
    pub(crate) pending: AtomicUsize,
    /// Protected per-worker contiguous task queue and park state.
    pub(crate) queue: UnsafeCell<WorkerQueue>,
}

/// Sharded pool queue distributing tasks across per-worker cache-line-aligned slots.
pub(crate) struct SharedQueue {
    /// Per-worker sharded queue slots.
    pub(crate) slots: Box<[WorkerSlot]>,
    /// Number of workers currently parked across all slots, avoiding peer scans when all are active.
    pub(crate) parked_count: AtomicUsize,
}

/// A thread pool that can execute tasks concurrently.
///
/// Manages a collection of worker threads and provides methods
/// to submit tasks for execution.
///
/// # Returns
///
/// - `ThreadPool` - A new thread pool instance.
#[derive(Data, Debug)]
pub struct ThreadPool {
    /// The collection of worker threads.
    ///
    /// # Returns
    ///
    /// - `Vec<Worker>` - The collection of worker threads.
    pub(crate) workers: Vec<Worker>,
    /// Shared task queue state for submitting jobs to workers.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) queue: Arc<SharedQueue>,
}
