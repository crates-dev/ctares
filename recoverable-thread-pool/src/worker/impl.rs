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
            let _: Result<(), Box<dyn Any + Send>> = recoverable_spawn(move || {
                loop {
                    let job_res: Result<Box<dyn RecoverableFunction>, RecvError> =
                        match receiver.lock() {
                            Ok(receiver_lock) => receiver_lock.recv(),
                            Err(poisoned) => poisoned.into_inner().recv(),
                        };
                    match job_res {
                        Ok(job) => {
                            let _: Result<(), Box<dyn Any + Send>> = run_function(job);
                        }
                        Err(_) => break,
                    }
                }
            });
        });
        Some(Worker { id })
    }
}
