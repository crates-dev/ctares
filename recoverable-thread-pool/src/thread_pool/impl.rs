use super::*;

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
            slots.push(WorkerSlot {
                state: Mutex::new(WorkerQueue {
                    jobs: VecDeque::with_capacity(128),
                    sleeping: false,
                    closed: false,
                }),
                condvar: Condvar::new(),
            });
            idx += 1;
        }
        Self {
            slots: slots.into_boxed_slice(),
            next_slot: AtomicUsize::new(0),
        }
    }

    /// Pushes a task into the next round-robin worker slot and wakes it only if sleeping.
    ///
    /// # Arguments
    ///
    /// - `PoolTask` - Task to enqueue.
    ///
    /// # Returns
    ///
    /// - `Result<(), SendError<Box<dyn RecoverableFunction>>>` - Ok on enqueue or `SendError` if closed.
    #[inline(always)]
    pub(crate) fn enqueue(
        &self,
        task: PoolTask,
    ) -> Result<(), SendError<Box<dyn RecoverableFunction>>> {
        let Self { slots, next_slot } = self;
        let len: usize = slots.len();
        if len == 0 {
            let job: Box<dyn RecoverableFunction> = match task {
                PoolTask::Raw(job) | PoolTask::Guarded(job) => job,
            };
            return Err(SendError(job));
        }
        let cursor: usize = next_slot.fetch_add(1, Ordering::Relaxed);
        let slot_idx: usize = if len.is_power_of_two() {
            cursor & (len - 1)
        } else {
            cursor % len
        };
        let slot: &WorkerSlot = &slots[slot_idx];
        let mut guard: MutexGuard<'_, WorkerQueue> = slot
            .state
            .lock()
            .unwrap_or_else(|err: PoisonError<MutexGuard<'_, WorkerQueue>>| err.into_inner());
        if guard.closed {
            let job: Box<dyn RecoverableFunction> = match task {
                PoolTask::Raw(job) | PoolTask::Guarded(job) => job,
            };
            return Err(SendError(job));
        }
        guard.jobs.push_back(task);
        let should_notify: bool = guard.sleeping;
        drop(guard);
        if should_notify {
            slot.condvar.notify_one();
        }
        Ok(())
    }

    /// Drains a full batch of tasks for worker `worker_idx`, stealing from siblings before parking.
    ///
    /// # Arguments
    ///
    /// - `usize` - Calling worker index in `0..slots.len()`.
    /// - `&mut VecDeque<PoolTask>` - Empty local batch buffer swapped with queued tasks.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `batch` received at least one task, `false` when closed and empty.
    #[inline(always)]
    pub(crate) fn drain_batch(&self, worker_idx: usize, batch: &mut VecDeque<PoolTask>) -> bool {
        let Self { slots, .. } = self;
        let len: usize = slots.len();
        let own: &WorkerSlot = &slots[worker_idx];
        loop {
            {
                let mut guard: MutexGuard<'_, WorkerQueue> = own.state.lock().unwrap_or_else(
                    |err: PoisonError<MutexGuard<'_, WorkerQueue>>| err.into_inner(),
                );
                if !guard.jobs.is_empty() {
                    mem::swap(batch, &mut guard.jobs);
                    return true;
                }
                if guard.closed {
                    return false;
                }
            }
            if len > 1 {
                let mut offset: usize = 1;
                while offset < len {
                    let peer_idx: usize = (worker_idx + offset) % len;
                    if let Ok(mut peer_guard) = slots[peer_idx].state.try_lock() {
                        let peer_len: usize = peer_guard.jobs.len();
                        if peer_len > 1 {
                            let split_at: usize = peer_len / 2;
                            batch.extend(peer_guard.jobs.drain(split_at..));
                            return true;
                        }
                        if peer_len == 1
                            && let Some(stolen) = peer_guard.jobs.pop_back()
                        {
                            batch.push_back(stolen);
                            return true;
                        }
                    }
                    offset += 1;
                }
            }
            let mut guard: MutexGuard<'_, WorkerQueue> = own
                .state
                .lock()
                .unwrap_or_else(|err: PoisonError<MutexGuard<'_, WorkerQueue>>| err.into_inner());
            if !guard.jobs.is_empty() {
                mem::swap(batch, &mut guard.jobs);
                return true;
            }
            if guard.closed {
                return false;
            }
            guard.sleeping = true;
            guard = own
                .condvar
                .wait(guard)
                .unwrap_or_else(|err: PoisonError<MutexGuard<'_, WorkerQueue>>| err.into_inner());
            guard.sleeping = false;
            if !guard.jobs.is_empty() {
                mem::swap(batch, &mut guard.jobs);
                return true;
            }
            if guard.closed {
                return false;
            }
        }
    }

    /// Marks every worker slot closed and wakes all sleeping worker threads to drain and exit.
    #[inline(always)]
    pub(crate) fn close(&self) {
        let Self { slots, .. } = self;
        for slot in slots.iter() {
            let mut guard: MutexGuard<'_, WorkerQueue> = slot
                .state
                .lock()
                .unwrap_or_else(|err: PoisonError<MutexGuard<'_, WorkerQueue>>| err.into_inner());
            guard.closed = true;
            drop(guard);
            slot.condvar.notify_one();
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
        self.get_queue().enqueue(PoolTask::Raw(Box::new(job)))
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
        let job_with_handler: Box<dyn RecoverableFunction> = Box::new(move || {
            let _: Result<(), Box<dyn Any + Send>> = recoverable_spawn_catch(job, handle_error);
        });
        self.get_queue()
            .enqueue(PoolTask::Guarded(job_with_handler))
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
        let job_with_handler: Box<dyn RecoverableFunction> = Box::new(move || {
            let _: Result<(), Box<dyn Any + Send>> =
                recoverable_spawn_catch_finally(job, handle_error, finally);
        });
        self.get_queue()
            .enqueue(PoolTask::Guarded(job_with_handler))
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
        let job_with_handler: Box<dyn RecoverableFunction> = Box::new(move || {
            block_on_worker_runtime(async_run_function(job));
        });
        self.get_queue()
            .enqueue(PoolTask::Guarded(job_with_handler))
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
        let job_with_handler: Box<dyn RecoverableFunction> = Box::new(move || {
            block_on_worker_runtime(async_recoverable_spawn_catch(job, handle_error));
        });
        self.get_queue()
            .enqueue(PoolTask::Guarded(job_with_handler))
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
        let job_with_handler: Box<dyn RecoverableFunction> = Box::new(move || {
            block_on_worker_runtime(async_recoverable_spawn_catch_finally(
                job,
                handle_error,
                finally,
            ));
        });
        self.get_queue()
            .enqueue(PoolTask::Guarded(job_with_handler))
    }
}
