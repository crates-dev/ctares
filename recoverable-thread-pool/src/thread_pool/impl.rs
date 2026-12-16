use super::*;

unsafe impl Send for InlineTask {}

unsafe impl Send for WorkerSlot {}

unsafe impl Sync for WorkerSlot {}

/// Small-buffer-optimized task construction and execution helpers for [`InlineTask`].
impl InlineTask {
    /// Packs `job` inline when it fits in `INLINE_TASK_BYTES` and `INLINE_TASK_ALIGN`, or boxes it otherwise.
    ///
    /// # Arguments
    ///
    /// - `F` - Closure value to store.
    /// - `unsafe fn(*mut u8)` - Monomorphized invoker for inline storage.
    /// - `unsafe fn(*mut u8)` - Monomorphized invoker for boxed heap fallback.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed executable task.
    #[inline(always)]
    fn pack<F>(job: F, inline_invoke: unsafe fn(*mut u8), boxed_invoke: unsafe fn(*mut u8)) -> Self
    where
        F: RecoverableFunction,
    {
        let mut storage: [MaybeUninit<usize>; INLINE_TASK_WORDS] =
            [MaybeUninit::uninit(); INLINE_TASK_WORDS];
        if size_of::<F>() <= INLINE_TASK_BYTES && align_of::<F>() <= INLINE_TASK_ALIGN {
            unsafe {
                ptr::write(storage.as_mut_ptr().cast::<F>(), job);
            }
            return Self {
                storage,
                invoke: inline_invoke,
            };
        }
        let raw: *mut F = Box::into_raw(Box::new(job));
        unsafe {
            ptr::write(storage.as_mut_ptr().cast::<*mut F>(), raw);
        }
        Self {
            storage,
            invoke: boxed_invoke,
        }
    }

    /// Creates an unguarded task whose worker execution catches unwinding panics.
    ///
    /// # Arguments
    ///
    /// - `F` - User closure implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `Self` - Inline or boxed unguarded task.
    #[inline(always)]
    pub(crate) fn new_raw<F>(job: F) -> Self
    where
        F: RecoverableFunction,
    {
        Self::pack(job, invoke_inline_raw::<F>, invoke_boxed_raw::<F>)
    }

    /// Creates an already panic-guarded task executed directly by the worker.
    ///
    /// # Arguments
    ///
    /// - `F` - Guarded closure implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `Self` - Inline or boxed guarded task.
    #[inline(always)]
    pub(crate) fn new_guarded<F>(job: F) -> Self
    where
        F: RecoverableFunction,
    {
        Self::pack(job, invoke_inline_guarded::<F>, invoke_boxed_guarded::<F>)
    }

    /// Consumes and executes the stored task closure.
    #[inline(always)]
    pub(crate) fn run(self) {
        let Self {
            mut storage,
            invoke,
        } = self;
        unsafe {
            invoke(storage.as_mut_ptr().cast::<u8>());
        }
    }
}

/// Inline spinlock queue and selective condvar parking operations for [`WorkerSlot`].
impl WorkerSlot {
    /// Creates an empty worker slot with a pre-allocated contiguous task buffer.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized worker slot.
    fn new() -> Self {
        Self {
            locked: AtomicBool::new(false),
            pending: AtomicUsize::new(0),
            queue: UnsafeCell::new(WorkerQueue {
                jobs: Vec::with_capacity(INITIAL_QUEUE_CAP),
                parker: None,
                closed: false,
            }),
        }
    }

    /// Acquires the inline spinlock with `Acquire` ordering.
    #[inline(always)]
    fn lock_spin(&self) {
        let Self { locked, .. } = self;
        if locked.swap(true, Ordering::Acquire) {
            self.lock_spin_slow();
        }
    }

    /// Cold contention backoff loop when `lock_spin` encounters an active holder.
    #[cold]
    #[inline(never)]
    fn lock_spin_slow(&self) {
        let Self { locked, .. } = self;
        loop {
            while locked.load(Ordering::Relaxed) {
                thread::yield_now();
            }
            if !locked.swap(true, Ordering::Acquire) {
                return;
            }
        }
    }

    /// Releases the inline spinlock with `Release` ordering.
    #[inline(always)]
    fn unlock_spin(&self) {
        let Self { locked, .. } = self;
        locked.store(false, Ordering::Release);
    }

    /// Pushes `task` under the inline spinlock and unparks the worker only when parked.
    ///
    /// # Arguments
    ///
    /// - `InlineTask` - Task to enqueue.
    #[inline(always)]
    fn push(&self, task: InlineTask) {
        let Self { pending, queue, .. } = self;
        self.lock_spin();
        let inner: &mut WorkerQueue = unsafe { &mut *queue.get() };
        let prev_len: usize = inner.jobs.len();
        inner.jobs.push(task);
        if prev_len == 0 {
            pending.store(1, Ordering::Release);
        }
        let wake_thread: Option<Thread> = inner.parker.take();
        self.unlock_spin();
        if let Some(worker) = wake_thread {
            worker.unpark();
        }
    }

    /// Steals half of this slot's queued tasks into `batch` if non-empty.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<InlineTask>` - Empty local batch buffer to populate.
    #[inline(always)]
    fn try_steal_into(&self, batch: &mut Vec<InlineTask>) {
        let Self { pending, queue, .. } = self;
        if pending.load(Ordering::Relaxed) == 0 {
            return;
        }
        self.lock_spin();
        let inner: &mut WorkerQueue = unsafe { &mut *queue.get() };
        let split_at: usize = inner.jobs.len() >> 1;
        batch.extend(inner.jobs.drain(split_at..));
        pending.store(inner.jobs.len(), Ordering::Release);
        self.unlock_spin();
    }

    /// Swaps all queued tasks into `batch` and returns whether any tasks were drained.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<InlineTask>` - Empty local batch buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `batch` received at least one task.
    #[inline(always)]
    fn try_drain(&self, batch: &mut Vec<InlineTask>) -> bool {
        let Self { pending, queue, .. } = self;
        self.lock_spin();
        let inner: &mut WorkerQueue = unsafe { &mut *queue.get() };
        let got_work: bool = !inner.jobs.is_empty();
        if got_work {
            mem::swap(batch, &mut inner.jobs);
            pending.store(0, Ordering::Release);
        }
        self.unlock_spin();
        got_work
    }

    /// Parks the owning worker until new tasks arrive or the pool closes, then drains `batch`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<InlineTask>` - Empty local batch buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `batch` received tasks, `false` when closed and empty.
    #[cold]
    #[inline(never)]
    fn park_and_drain(&self, batch: &mut Vec<InlineTask>) -> bool {
        let Self { pending, queue, .. } = self;
        let me: Thread = thread::current();
        loop {
            self.lock_spin();
            let inner: &mut WorkerQueue = unsafe { &mut *queue.get() };
            if !inner.jobs.is_empty() {
                inner.parker = None;
                mem::swap(batch, &mut inner.jobs);
                pending.store(0, Ordering::Release);
                self.unlock_spin();
                return true;
            }
            if inner.closed {
                inner.parker = None;
                self.unlock_spin();
                return false;
            }
            inner.parker = Some(me.clone());
            self.unlock_spin();
            thread::park();
        }
    }

    /// Marks this slot closed and unparks its worker if parked.
    fn close(&self) {
        let Self { pending, queue, .. } = self;
        self.lock_spin();
        let inner: &mut WorkerQueue = unsafe { &mut *queue.get() };
        inner.closed = true;
        pending.store(inner.jobs.len().max(1), Ordering::Release);
        let wake_thread: Option<Thread> = inner.parker.take();
        self.unlock_spin();
        if let Some(worker) = wake_thread {
            worker.unpark();
        }
    }
}

/// Debug formatting for [`SharedQueue`].
impl Debug for SharedQueue {
    /// Formats the shared queue state without inspecting opaque task closures.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting result.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(SHARED_QUEUE_DEBUG_NAME)
    }
}

/// Internal sharded batch-draining queue operations for [`SharedQueue`].
impl SharedQueue {
    /// Creates a sharded queue with one cache-line-isolated slot per worker.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of worker slots to allocate (`0` yields an immediately closed queue).
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized sharded queue.
    #[inline(always)]
    pub(crate) fn new(worker_count: usize) -> Self {
        let mut slots: Vec<WorkerSlot> = Vec::with_capacity(worker_count);
        let mut idx: usize = 0;
        while idx < worker_count {
            slots.push(WorkerSlot::new());
            idx += 1;
        }
        Self {
            slots: slots.into_boxed_slice(),
        }
    }

    /// Returns `true` when the pool was created with zero workers.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the pool has zero worker slots.
    #[inline(always)]
    pub(crate) fn is_zero_workers(&self) -> bool {
        let Self { slots, .. } = self;
        slots.is_empty()
    }

    /// Pushes `task` into a batched worker slot using a lock-free per-thread cursor and inline spinlock.
    ///
    /// # Arguments
    ///
    /// - `InlineTask` - Task to enqueue.
    #[inline(always)]
    pub(crate) fn enqueue(&self, task: InlineTask) {
        let Self { slots, .. } = self;
        let len: usize = slots.len();
        let slot_idx: usize = if len == 1 {
            0
        } else {
            let tick: usize = PRODUCER_CURSOR.with(|cell: &Cell<usize>| {
                let mut cur: usize = cell.get();
                if cur == 0 {
                    cur =
                        (PRODUCER_SEED.fetch_add(1, Ordering::Relaxed) << DISPATCH_BATCH_SHIFT) | 1;
                }
                cell.set(cur.wrapping_add(1));
                cur
            });
            let cursor: usize = tick >> DISPATCH_BATCH_SHIFT;
            if len.is_power_of_two() {
                cursor & (len - 1)
            } else {
                cursor % len
            }
        };
        let slot: &WorkerSlot = unsafe { slots.get_unchecked(slot_idx) };
        slot.push(task);
    }

    /// Drains a full batch of tasks for worker `worker_idx`, spinning briefly and stealing before parking.
    ///
    /// # Arguments
    ///
    /// - `usize` - Calling worker index in `0..slots.len()`.
    /// - `&mut Vec<InlineTask>` - Empty local batch buffer swapped with queued tasks.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `batch` received at least one task, `false` when closed and empty.
    #[inline(always)]
    pub(crate) fn drain_batch(&self, worker_idx: usize, batch: &mut Vec<InlineTask>) -> bool {
        let Self { slots, .. } = self;
        let len: usize = slots.len();
        let own: &WorkerSlot = unsafe { slots.get_unchecked(worker_idx) };
        let mut spins: u32 = 0;
        loop {
            if own.pending.load(Ordering::Acquire) > 0 && own.try_drain(batch) {
                return true;
            }
            if spins >= WORKER_SPIN_LIMIT {
                break;
            }
            spin_loop();
            spins += 1;
        }
        for offset in 1..len {
            let peer_idx: usize = (worker_idx + offset) % len;
            let peer: &WorkerSlot = unsafe { slots.get_unchecked(peer_idx) };
            peer.try_steal_into(batch);
            if !batch.is_empty() {
                return true;
            }
        }
        own.park_and_drain(batch)
    }

    /// Marks every worker slot closed and wakes all sleeping worker threads to drain and exit.
    #[inline(always)]
    pub(crate) fn close(&self) {
        let Self { slots, .. } = self;
        for slot in slots.iter() {
            slot.close();
        }
    }
}

/// Closes the shared queue when [`ThreadPool`] is dropped so workers terminate cleanly.
impl Drop for ThreadPool {
    /// Signals all worker threads to drain pending work and exit.
    fn drop(&mut self) {
        self.get_queue().close();
    }
}

/// Sync implementation of thread pool operations.
impl ThreadPool {
    /// Creates a new thread pool with the specified number of workers.
    ///
    /// # Arguments
    ///
    /// - `usize` - The number of worker threads to create.
    ///
    /// # Returns
    ///
    /// - `ThreadPool` - The new thread pool instance.
    pub fn new(size: usize) -> ThreadPool {
        let queue: Arc<SharedQueue> = Arc::new(SharedQueue::new(size));
        let mut workers: Vec<Worker> = Vec::with_capacity(size);
        let mut id: usize = 0;
        while id < size {
            workers.push(Worker::spawn_pooled(id, Arc::clone(&queue)));
            id += 1;
        }
        ThreadPool { workers, queue }
    }

    /// Enqueues an already panic-guarded closure, returning `SendError` on zero-worker pools.
    ///
    /// # Arguments
    ///
    /// - `F` - Guarded closure implementing `RecoverableFunction`.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    fn submit_guarded<F>(&self, job: F) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: RecoverableFunction,
    {
        let queue: &Arc<SharedQueue> = self.get_queue();
        if queue.is_zero_workers() {
            return Err(SendError(Box::new(job)));
        }
        queue.enqueue(InlineTask::new_guarded(job));
        Ok(())
    }

    /// Executes a synchronous job in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The synchronous function to execute.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn execute<F>(&self, job: F) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: RecoverableFunction,
    {
        let queue: &Arc<SharedQueue> = self.get_queue();
        if queue.is_zero_workers() {
            return Err(SendError(Box::new(job)));
        }
        queue.enqueue(InlineTask::new_raw(job));
        Ok(())
    }

    /// Executes a synchronous job with error handling in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The synchronous function to execute.
    /// - `E` - The error handler function.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn execute_with_catch<F, E>(
        &self,
        job: F,
        handle_error: E,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: RecoverableFunction,
        E: ErrorHandlerFunction,
    {
        self.submit_guarded(move || {
            let _: Result<(), Box<dyn Any + Send>> =
                RecoverableSpawn::recoverable_spawn_catch(job, handle_error);
        })
    }

    /// Executes a synchronous job with error handling and finalization in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The synchronous function to execute.
    /// - `E` - The error handler function.
    /// - `L` - The finally handler function.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn execute_with_catch_finally<F, E, L>(
        &self,
        job: F,
        handle_error: E,
        finally: L,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: RecoverableFunction,
        E: ErrorHandlerFunction,
        L: RecoverableFunction,
    {
        self.submit_guarded(move || {
            let _: Result<(), Box<dyn Any + Send>> =
                RecoverableSpawn::recoverable_spawn_catch_finally(job, handle_error, finally);
        })
    }

    /// Executes an async job in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The async function to execute.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn async_execute<F>(&self, job: F) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: AsyncRecoverableFunction,
    {
        self.submit_guarded(move || {
            block_on_worker_runtime(AsyncRecoverableSpawn::async_run_function(job));
        })
    }

    /// Executes an async job with error handling in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The async function to execute.
    /// - `E` - The async error handler function.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn async_execute_with_catch<F, E>(
        &self,
        job: F,
        handle_error: E,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: AsyncRecoverableFunction,
        E: AsyncErrorHandlerFunction,
    {
        self.submit_guarded(move || {
            block_on_worker_runtime(AsyncRecoverableSpawn::async_recoverable_spawn_catch(
                job,
                handle_error,
            ));
        })
    }

    /// Executes an async job with error handling and finalization in the thread pool.
    ///
    /// # Arguments
    ///
    /// - `F` - The async function to execute.
    /// - `E` - The async error handler function.
    /// - `L` - The async finally handler function.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Result of the job submission.
    #[inline(always)]
    pub fn async_execute_with_catch_finally<F, E, L>(
        &self,
        job: F,
        handle_error: E,
        finally: L,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>>
    where
        F: AsyncRecoverableFunction,
        E: AsyncErrorHandlerFunction,
        L: AsyncRecoverableFunction,
    {
        self.submit_guarded(move || {
            block_on_worker_runtime(
                AsyncRecoverableSpawn::async_recoverable_spawn_catch_finally(
                    job,
                    handle_error,
                    finally,
                ),
            );
        })
    }
}

#[cfg(test)]
#[path = "../../tests/worker_slot_close/mod.rs"]
mod tests;
