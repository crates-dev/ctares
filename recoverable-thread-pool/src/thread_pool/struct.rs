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

/// Producer-side cache line for the wait-free single-owner SPSC fast ring.
#[repr(align(128))]
pub(crate) struct FastRingProducer {
    /// Monotonic producer write cursor (`Release` + OS membarrier on Linux/Windows; `fetch_add(Release)` with `TAIL_PARKED_BIT` elsewhere).
    pub(crate) tail: AtomicUsize,
    /// Owner-private mirror of the monotonic tail index eliminating extra atomic loads on push.
    pub(crate) local_tail: Cell<usize>,
    /// Owner-private cached snapshot of consumer `head` avoiding cross-core reads until wrap.
    pub(crate) cached_head: Cell<usize>,
}

/// Consumer-side cache line for the batch-draining, stealable fast ring.
#[repr(align(128))]
pub(crate) struct FastRingConsumer {
    /// Consumer/stealer spin-flag serializing batch drains without ever blocking the producer.
    pub(crate) consume_lock: AtomicBool,
    /// Monotonic consumer read cursor published with `Release` after tasks are moved out.
    pub(crate) head: AtomicUsize,
    /// Cached snapshot of producer `tail` avoiding cross-core reads while buffered work remains.
    pub(crate) cached_tail: AtomicUsize,
}

/// Wait-free-producer bounded ring buffer with O(1) batch drain and peer stealing.
pub(crate) struct FastRing {
    /// Read-mostly producer thread token isolated from hot producer/consumer cache lines (`0` = unclaimed).
    pub(crate) owner_tid: AtomicUsize,
    /// Producer-exclusive cache line.
    pub(crate) producer: FastRingProducer,
    /// Consumer/stealer cache line.
    pub(crate) consumer: FastRingConsumer,
    /// Fixed power-of-two circular task storage.
    pub(crate) slots: Box<[UnsafeCell<MaybeUninit<InlineTask>>]>,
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

/// Cache-line-isolated per-worker slot combining a lock-free Chase-Lev deque, wait-free SPSC fast ring, O(1)-swapped inbox, and cold park state.
#[repr(align(128))]
pub(crate) struct WorkerSlot {
    /// Owner-local lock-free Chase-Lev work-stealing deque.
    pub(crate) deque: ChaseLevDeque,
    /// Wait-free-producer bounded fast ring eliminating producer RMWs and lock contention.
    pub(crate) ring: FastRing,
    /// Cache-line-isolated O(1)-swapped external inbox fallback buffer.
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

/// Panic-safe drop guard keeping a loop resume cursor in a register until closure exit or unwind.
pub(crate) struct ResumeIndexGuard<'a> {
    /// Destination cursor updated once when the guarded closure returns or unwinds.
    pub(crate) out: &'a mut usize,
    /// Next element index to resume from if the current invocation unwinds.
    pub(crate) cur: usize,
}

/// Cache-line-isolated external single-producer dispatch lane.
#[repr(align(128))]
pub(crate) struct SingleProducerLane {
    /// Read-mostly odd thread token of the unique external producer (`0` unclaimed, `2` disabled).
    pub(crate) owner_tid: CachePadded<AtomicUsize>,
    /// Producer-exclusive monotonic task dispatch cursor isolated from `owner_tid` to avoid false sharing.
    pub(crate) cursor: UnsafeCell<usize>,
    /// Producer-exclusive home worker slot index matching `THREAD_DISPATCH` on claim.
    pub(crate) home: AtomicUsize,
}

/// Sharded pool queue distributing tasks across per-worker cache-line-aligned Chase-Lev slots.
pub(crate) struct SharedQueue {
    /// Per-worker sharded work-stealing slots.
    pub(crate) slots: Box<[WorkerSlot]>,
    /// Precomputed power-of-two slot bitmask (`slots.len() - 1`), or `usize::MAX` for non-power-of-two pools.
    pub(crate) slot_mask: usize,
    /// External single-producer fast lane avoiding TLS reads on hardware-register platforms.
    pub(crate) sp_lane: SingleProducerLane,
    /// Sticky flag switching external producers to home-ring affinity once multiple producers contend.
    pub(crate) multi_producer: AtomicBool,
    /// Cache-line-isolated count of parked workers avoiding false sharing with `slots`.
    pub(crate) parked_count: CachePadded<AtomicUsize>,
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

/// Reusable batched task submitter amortizing one worker ring publish across many closures
/// using stack-resident raw write pointers on 4-worker pools.
pub struct ProducerBatch<'a, F: RecoverableFunction> {
    /// Target shared pool queue receiving flushed worker chunks.
    pub(crate) queue: &'a SharedQueue,
    /// Non-zero producer thread token captured once on batch creation.
    pub(crate) tid: usize,
    /// Configured number of worker slots (`0` for zero-worker pools).
    pub(crate) worker_count: usize,
    /// Maximum jobs buffered per worker chunk before automatic ring flush (`>= 1`).
    pub(crate) chunk_size: usize,
    /// Inline raw write pointers for the 4-worker zero-indirection fast path (`null` when unused).
    pub(crate) fast_ptrs: [*mut F; 4],
    /// Inline owned vectors backing `fast_ptrs` on the 4-worker fast path.
    pub(crate) fast_vecs: [Vec<F>; 4],
    /// Current round-robin worker lane (`0..worker_count`) on the general path.
    pub(crate) next_slot: usize,
    /// Packed 4-worker cursor (`row * 4 + slot`, `0..fast_limit4`) on the 4-worker fast path.
    pub(crate) fast_cursor: usize,
    /// Packed flush threshold (`chunk_size * 4`, or `0` when the 4-worker fast path is disabled).
    pub(crate) fast_limit4: usize,
    /// Total jobs already flushed (plus general-path buffered jobs when `fast_limit4 == 0`).
    pub(crate) submitted: usize,
    /// General per-worker staging vectors used when `worker_count != 4`.
    pub(crate) buckets: Vec<Vec<F>>,
}
