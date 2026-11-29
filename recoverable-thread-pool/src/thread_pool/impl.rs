use super::*;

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
        let (sender, receiver) = mpsc::channel();
        let receiver: Arc<Mutex<Receiver<Box<dyn RecoverableFunction>>>> =
            Arc::new(Mutex::new(receiver));
        let mut workers: Vec<Worker> = Vec::with_capacity(size);
        let mut id: usize = 0;
        loop {
            if id >= size {
                break;
            }
            if let Some(worker) = Worker::new(id, Arc::clone(&receiver)) {
                workers.push(worker);
                id += 1;
            }
        }
        ThreadPool { workers, sender }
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
        self.get_sender().send(Box::new(job))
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
        self.get_sender().send(job_with_handler)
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
        self.get_sender().send(job_with_handler)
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
            block_on_worker_runtime(async move {
                let _: Result<(), JoinError> = async_run_function(job).await;
            });
        });
        self.get_sender().send(job_with_handler)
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
            block_on_worker_runtime(async move {
                let _: Result<(), JoinError> =
                    async_recoverable_spawn_catch(job, handle_error).await;
            });
        });
        self.get_sender().send(job_with_handler)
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
            block_on_worker_runtime(async move {
                let _: Result<(), JoinError> =
                    async_recoverable_spawn_catch_finally(job, handle_error, finally).await;
            });
        });
        self.get_sender().send(job_with_handler)
    }
}
