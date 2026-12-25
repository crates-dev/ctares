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

    /// Spawns a worker backed by the internal contiguous spinlock batch queue.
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
            let me: Thread = thread::current();
            let mut local_batch: Vec<InlineTask> = Vec::with_capacity(INITIAL_QUEUE_CAP);
            while queue.drain_batch_with_thread(id, &mut local_batch, &me) {
                for task in local_batch.drain(..) {
                    task.run();
                }
            }
        });
        Worker { id }
    }
}
