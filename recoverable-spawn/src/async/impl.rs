use super::*;

/// Panic-safe asynchronous task execution helpers for [`AsyncRecoverableSpawn`].
impl AsyncRecoverableSpawn {
    /// Executes a recoverable function within a panic-safe context.
    ///
    /// # Arguments
    ///
    /// - `F` - Function implementing AsyncRecoverableFunction.
    ///
    /// # Returns
    ///
    /// - `Result<(), JoinError>` - The spawn operation result.
    #[inline(always)]
    pub async fn async_run_function<F>(func: F) -> Result<(), JoinError>
    where
        F: AsyncRecoverableFunction,
    {
        ensure_silent_panic_hook();
        let panic_payload: Box<dyn Any + Send> =
            match catch_unwind(AssertUnwindSafe(|| func.call())) {
                Ok(future) => match CatchUnwindFuture::new(future).await {
                    Ok(_) => return Ok(()),
                    Err(payload) => payload,
                },
                Err(payload) => payload,
            };
        spawn_panic_join_error(panic_payload).await
    }

    /// Executes an error-handling function within a panic-safe context.
    ///
    /// # Arguments
    ///
    /// - `E` - Function implementing AsyncErrorHandlerFunction.
    /// - `Arc<String>` - The error message.
    ///
    /// # Returns
    ///
    /// - `Result<(), JoinError>` - The spawn operation result.
    #[inline]
    pub async fn async_run_error_handle_function<E>(
        func: E,
        error: Arc<String>,
    ) -> Result<(), JoinError>
    where
        E: AsyncErrorHandlerFunction,
    {
        ensure_silent_panic_hook();
        let panic_payload: Box<dyn Any + Send> =
            match catch_unwind(AssertUnwindSafe(|| func.call(error))) {
                Ok(future) => match CatchUnwindFuture::new(future).await {
                    Ok(()) => return Ok(()),
                    Err(payload) => payload,
                },
                Err(payload) => payload,
            };
        spawn_panic_join_error(panic_payload).await
    }

    /// Converts a panic-captured error value into a string.
    ///
    /// # Arguments
    ///
    /// - `&JoinError` - The captured error value.
    ///
    /// # Returns
    ///
    /// - `String` - The error string representation.
    #[inline(always)]
    pub fn tokio_error_to_string(err: &JoinError) -> String {
        err.to_string()
    }

    /// Spawns a recoverable function.
    ///
    /// # Arguments
    ///
    /// - `F` - Function implementing AsyncRecoverableFunction.
    ///
    /// # Returns
    ///
    /// - `Result<(), JoinError>` - The spawn operation result.
    #[inline(always)]
    pub async fn async_recoverable_spawn<F>(function: F) -> Result<(), JoinError>
    where
        F: AsyncRecoverableFunction,
    {
        Self::async_run_function(function).await
    }

    /// Spawns a recoverable function with error handling.
    ///
    /// # Arguments
    ///
    /// - `F` - Function implementing AsyncRecoverableFunction.
    /// - `E` - Function implementing AsyncErrorHandlerFunction.
    ///
    /// # Returns
    ///
    /// - `Result<(), JoinError>` - The spawn operation result.
    #[inline]
    pub async fn async_recoverable_spawn_catch<F, E>(
        function: F,
        error_handle_function: E,
    ) -> Result<(), JoinError>
    where
        F: AsyncRecoverableFunction,
        E: AsyncErrorHandlerFunction,
    {
        let run_result: Result<(), JoinError> = Self::async_run_function(function).await;
        if let Err(err) = run_result.as_ref() {
            let err_string: String = Self::tokio_error_to_string(err);
            let _: Result<(), JoinError> =
                Self::async_run_error_handle_function(error_handle_function, Arc::new(err_string))
                    .await;
        }
        run_result
    }

    /// Spawns a recoverable function with error handling and finalization.
    ///
    /// # Arguments
    ///
    /// - `F` - Function implementing AsyncRecoverableFunction.
    /// - `E` - Function implementing AsyncErrorHandlerFunction.
    /// - `L` - Function implementing AsyncRecoverableFunction.
    ///
    /// # Returns
    ///
    /// - `Result<(), JoinError>` - The spawn operation result.
    #[inline]
    pub async fn async_recoverable_spawn_catch_finally<F, E, L>(
        function: F,
        error_handle_function: E,
        finally: L,
    ) -> Result<(), JoinError>
    where
        F: AsyncRecoverableFunction,
        E: AsyncErrorHandlerFunction,
        L: AsyncRecoverableFunction,
    {
        let run_result: Result<(), JoinError> = Self::async_run_function(function).await;
        if let Err(err) = run_result.as_ref() {
            let err_string: String = Self::tokio_error_to_string(err);
            let _: Result<(), JoinError> =
                Self::async_run_error_handle_function(error_handle_function, Arc::new(err_string))
                    .await;
        }
        let _: Result<(), JoinError> = Self::async_run_function(finally).await;
        run_result
    }
}

/// Construction helper for `CatchUnwindFuture`.
impl<F> CatchUnwindFuture<F> {
    /// Wraps a future so polls and drops are guarded by `catch_unwind`.
    ///
    /// # Arguments
    ///
    /// - `F` - The future to wrap.
    ///
    /// # Returns
    ///
    /// - `Self` - The wrapped panic-catching future.
    #[inline(always)]
    pub(crate) fn new(future: F) -> Self {
        Self(ManuallyDrop::new(future), false)
    }
}

/// Future implementation polling the inner future inside a panic boundary.
impl<F> Future for CatchUnwindFuture<F>
where
    F: Future,
{
    type Output = Result<F::Output, Box<dyn Any + Send>>;

    /// Polls the inner future while catching any unwinding panic.
    ///
    /// # Arguments
    ///
    /// - `Pin<&mut Self>` - Pinned mutable reference to this wrapper.
    /// - `&mut Context<'_>` - Asynchronous task context.
    ///
    /// # Returns
    ///
    /// - `Poll<Self::Output>` - Pending, Ready(Ok(output)), or Ready(Err(panic_payload)).
    #[inline(always)]
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this: &mut Self = unsafe { self.get_unchecked_mut() };
        match catch_unwind(AssertUnwindSafe(|| {
            let inner: Pin<&mut F> = unsafe { Pin::new_unchecked(&mut *this.0) };
            match inner.poll(cx) {
                Poll::Pending => Poll::Pending,
                Poll::Ready(output) => {
                    this.1 = true;
                    unsafe {
                        ManuallyDrop::drop(&mut this.0);
                    }
                    Poll::Ready(output)
                }
            }
        })) {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(output)) => Poll::Ready(Ok(output)),
            Err(payload) => {
                if !this.1 {
                    this.1 = true;
                    let _: Result<(), Box<dyn Any + Send>> =
                        catch_unwind(AssertUnwindSafe(|| unsafe {
                            ManuallyDrop::drop(&mut this.0);
                        }));
                }
                Poll::Ready(Err(payload))
            }
        }
    }
}

/// Ensures cancelled futures are dropped in place without propagating drop panics.
impl<F> Drop for CatchUnwindFuture<F> {
    /// Drops the inner future if it was not already dropped upon completion.
    #[inline(always)]
    fn drop(&mut self) {
        if !self.1 {
            self.1 = true;
            let _: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(|| unsafe {
                ManuallyDrop::drop(&mut self.0);
            }));
        }
    }
}
