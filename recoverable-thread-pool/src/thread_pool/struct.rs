use super::*;

/// Small-buffer-optimized executable task eliminating per-job heap allocations for closures up to 24 bytes.
pub(crate) struct InlineTask {
    /// Inline storage holding either the closure value directly or a raw `*mut F` heap box pointer.
    pub(crate) storage: [MaybeUninit<usize>; INLINE_TASK_WORDS],
    /// Monomorphized thunk moving and either executing (`true`) or dropping (`false`) the stored task.
    pub(crate) thunk: unsafe fn(*mut u8, bool),
}

/// Cache-line-aligned wrapper preventing false sharing between hot atomic indices.
#[repr(align(128))]
pub(crate) struct CachePadded<T> {
    /// Inner aligned value.
    pub(crate) value: T,
}

/// Power-of-two circular backing buffer for [`ChaseLevDeque`].
pub(crate) struct DequeBuffer {
    /// Power-of-two slot capacity.
    pub(crate) cap: usize,
    /// Bitmask `cap - 1` for branchless modular indexing.
    pub(crate) mask: usize,
    /// Circular task storage slots accessed via lock-free Chase-Lev indices.
    pub(crate) slots: Box<[UnsafeCell<MaybeUninit<InlineTask>>]>,
}

/// Lock-free growable Chase-Lev work-stealing deque (wait-free owner push/pop, lock-free multi-stealer top).
pub(crate) struct ChaseLevDeque {
    /// Stealer-side FIFO index isolated on its own cache line.
    pub(crate) top: CachePadded<AtomicIsize>,
    /// Owner-side LIFO index isolated on its own cache line.
    pub(crate) bottom: CachePadded<AtomicIsize>,
    /// Owner-private cached snapshot of `top` avoiding cross-core reads on `push_bottom`.
    pub(crate) cached_top: Cell<isize>,
    /// Active circular buffer pointer swapped atomically on growth.
    pub(crate) buffer: AtomicPtr<DequeBuffer>,
    /// Superseded buffers retained until pool teardown so concurrent stealers never hit UAF.
    pub(crate) retired: UnsafeCell<Vec<*mut DequeBuffer>>,
}

/// RAII guard binding `ACTIVE_WORKER` for a pooled worker thread and restoring it on exit.
pub(crate) struct ActiveWorkerGuard {
    /// Previous thread-local `(queue_ptr, worker_idx)` tuple restored on drop.
    pub(crate) prev: (usize, usize),
}

/// Cache-line-isolated external inbox state separating producer pushes from deque and park lines.
#[repr(align(128))]
pub(crate) struct PaddedInbox {
    /// Inline spin-flag protecting the O(1)-swapped external inbox buffer.
    pub(crate) lock: AtomicBool,
    /// Approximate count of tasks buffered in `buf`.
    pub(crate) len: AtomicUsize,
    /// Contiguous external submission buffer swapped in O(1) into the worker's local batch.
    pub(crate) buf: UnsafeCell<Vec<InlineTask>>,
}

/// Cache-line-isolated per-worker slot combining a lock-free Chase-Lev deque, O(1)-swapped inbox, and cold park state.
#[repr(align(128))]
pub(crate) struct WorkerSlot {
    /// Owner-local lock-free Chase-Lev work-stealing deque.
    pub(crate) deque: ChaseLevDeque,
    /// Cache-line-isolated O(1)-swapped external inbox buffer.
    pub(crate) inbox: PaddedInbox,
    /// Cold spin-flag synchronizing `parker` registration, wakeup, and close transitions.
    pub(crate) park_lock: AtomicBool,
    /// Fast-path flag indicating whether this worker currently has a registered park handle.
    pub(crate) parked: AtomicBool,
    /// Shutdown flag set when the owning pool is dropped.
    pub(crate) closed: AtomicBool,
    /// Registered worker [`Thread`] handle while parked, taken on wakeup.
    pub(crate) parker: UnsafeCell<Option<Thread>>,
}

/// Sharded pool queue distributing tasks across per-worker cache-line-aligned Chase-Lev slots.
pub(crate) struct SharedQueue {
    /// Per-worker sharded work-stealing slots.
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
