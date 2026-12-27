use super::*;

/// Worker implementation for handling thread pool jobs.
impl Worker {
    /// Creates a new worker thread.
    ///
    /// # Arguments
    ///
    /// - `usize` - The worker identifier.
    /// - `Arc<Mutex<Receiver<Box<dyn RecoverableFunction>>>>` - The shared job receiver.
    ///
    /// # Returns
    ///
    /// - `Option<Worker>` - The new worker instance.
    pub fn new(
        id: usize,
        receiver: Arc<Mutex<Receiver<Box<dyn RecoverableFunction>>>>,
    ) -> Option<Worker> {
        spawn(move || {
            let _: Result<(), Box<dyn Any + Send>> =
                RecoverableSpawn::recoverable_spawn(move || {
                    loop {
                        let job_res: Result<Box<dyn RecoverableFunction>, RecvError> =
                            match receiver.lock() {
                                Ok(receiver_lock) => receiver_lock.recv(),
                                Err(poisoned) => poisoned.into_inner().recv(),
                            };
                        match job_res {
                            Ok(job) => {
                                let _: Result<(), Box<dyn Any + Send>> =
                                    RecoverableSpawn::run_function(job);
                            }
                            Err(_) => break,
                        }
                    }
                });
        });
        Some(Worker { id })
    }

    /// Spawns a worker backed by per-worker lock-free Chase-Lev deques and Vyukov inbox rings.
    ///
    /// # Arguments
    ///
    /// - `usize` - The worker identifier.
    /// - `Arc<SharedQueue>` - Shared pool task queue.
    ///
    /// # Returns
    ///
    /// - `Worker` - The spawned worker handle.
    pub(crate) fn spawn_pooled(id: usize, queue: Arc<SharedQueue>) -> Worker {
        spawn(move || {
            let _: Result<(), Box<dyn Any + Send>> = RecoverableSpawn::recoverable_spawn(|| {});
            let _guard: ActiveWorkerGuard = ActiveWorkerGuard::enter(Arc::as_ptr(&queue), id);
            let me: Thread = thread::current();
            let mut rng: u64 = (id as u64).wrapping_add(1).wrapping_mul(STEAL_RNG_SEED);
            let mut local_batch: Vec<InlineTask> = Vec::with_capacity(FAST_RING_DRAIN_MAX);
            let mut child_batch: Vec<InlineTask> = Vec::with_capacity(DEQUE_POP_BATCH);
            let worker_count: usize = queue.worker_count();
            let own: &WorkerSlot = unsafe { queue.slots.get_unchecked(id) };
            while queue.drain_next_for_worker(id, &mut local_batch, &mut rng, &me) {
                let batch_len: usize = local_batch.len();
                let batch_ptr: *mut InlineTask = local_batch.as_mut_ptr();
                unsafe {
                    local_batch.set_len(0);
                }
                let mut idx: usize = 0;
                loop {
                    let res: Result<(), Box<dyn Any + Send>> =
                        catch_unwind(AssertUnwindSafe(|| {
                            let start_cur: usize = idx;
                            let mut guard: ResumeIndexGuard<'_> = ResumeIndexGuard {
                                out: &mut idx,
                                cur: start_cur,
                            };
                            let mut cur: usize = start_cur;
                            while cur + 3 < batch_len {
                                guard.cur = cur + 1;
                                unsafe {
                                    InlineTask::run_in_place(batch_ptr.add(cur));
                                }
                                SharedQueue::run_local_deque_slot(
                                    own,
                                    worker_count,
                                    &mut child_batch,
                                );
                                guard.cur = cur + 2;
                                unsafe {
                                    InlineTask::run_in_place(batch_ptr.add(cur + 1));
                                }
                                SharedQueue::run_local_deque_slot(
                                    own,
                                    worker_count,
                                    &mut child_batch,
                                );
                                guard.cur = cur + 3;
                                unsafe {
                                    InlineTask::run_in_place(batch_ptr.add(cur + 2));
                                }
                                SharedQueue::run_local_deque_slot(
                                    own,
                                    worker_count,
                                    &mut child_batch,
                                );
                                guard.cur = cur + 4;
                                unsafe {
                                    InlineTask::run_in_place(batch_ptr.add(cur + 3));
                                }
                                SharedQueue::run_local_deque_slot(
                                    own,
                                    worker_count,
                                    &mut child_batch,
                                );
                                cur += 4;
                            }
                            while cur < batch_len {
                                guard.cur = cur + 1;
                                unsafe {
                                    InlineTask::run_in_place(batch_ptr.add(cur));
                                }
                                SharedQueue::run_local_deque_slot(
                                    own,
                                    worker_count,
                                    &mut child_batch,
                                );
                                cur += 1;
                            }
                        }));
                    if res.is_ok() {
                        break;
                    }
                }
            }
        });
        Worker { id }
    }
}
