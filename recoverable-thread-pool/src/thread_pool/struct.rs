use super::*;

/// Per-worker ring-buffer task queue and sleep flag.
pub(crate) struct WorkerQueue {
    /// Queued tasks awaiting batch drain by the owning worker or a stealer.
    pub(crate) jobs: VecDeque<PoolTask>,
    /// Whether the owning worker is currently parked on its condition variable.
    pub(crate) sleeping: bool,
    /// Shutdown marker set when the owning pool is dropped.
    pub(crate) closed: bool,
}

/// Cache-line-isolated per-worker queue slot minimizing producer/worker lock contention.
#[repr(align(128))]
pub(crate) struct WorkerSlot {
    /// Approximate queued task count avoiding peer `try_lock` storms and kernel waits.
    pub(crate) pending: AtomicUsize,
    /// Protected per-worker ring buffer and sleep state.
    pub(crate) state: Mutex<WorkerQueue>,
    /// Condition variable waking the owning worker only when sleeping.
    pub(crate) condvar: Condvar,
}

/// Sharded pool queue distributing tasks across per-worker cache-line-aligned slots.
pub(crate) struct SharedQueue {
    /// Per-worker sharded queue slots.
    pub(crate) slots: Box<[WorkerSlot]>,
    /// Batched round-robin dispatch cursor across worker slots.
    pub(crate) next_slot: AtomicUsize,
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
