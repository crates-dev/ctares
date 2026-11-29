use super::*;

/// Worker implementation for handling thread pool jobs.
impl Worker {
    /// Creates a new worker thread.
    ///
    /// # Arguments
    ///
    /// - `usize` - The worker identifier.
    /// - `Arc<Mutex<Receiver<ThreadPoolJob>>>` - The shared job receiver.
    ///
    /// # Returns
    ///
    /// - `Option<Worker>` - The new worker instance.
    pub fn new(id: usize, receiver: Arc<Mutex<Receiver<ThreadPoolJob>>>) -> Option<Worker> {
        spawn(move || {
            let _: SyncSpawnResult = recoverable_spawn(move || {
                loop {
                    let job_res: Result<ThreadPoolJob, RecvError> = match receiver.lock() {
                        Ok(receiver_lock) => receiver_lock.recv(),
                        Err(poisoned) => poisoned.into_inner().recv(),
                    };
                    match job_res {
                        Ok(job) => {
                            let _: SyncSpawnResult = run_function(job);
                        }
                        Err(_) => break,
                    }
                }
            });
        });
        Some(Worker { id })
    }
}
