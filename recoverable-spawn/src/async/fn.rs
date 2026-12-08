use super::*;

/// Re-throws a captured panic payload on a spawned Tokio task to produce an authentic `JoinError`.
///
/// # Arguments
///
/// - `Box<dyn Any + Send>` - Captured panic payload.
///
/// # Returns
///
/// - `Result<(), JoinError>` - `Err(JoinError)` wrapping the original panic payload.
#[cold]
#[inline(never)]
async fn spawn_panic_join_error(payload: Box<dyn Any + Send>) -> Result<(), JoinError> {
    spawn(async move {
        resume_unwind(payload);
    })
    .await
}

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
    let panic_payload: Box<dyn Any + Send> = match catch_unwind(AssertUnwindSafe(|| func.call())) {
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
    async_run_function(function).await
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
    let run_result: Result<(), JoinError> = async_run_function(function).await;
    if let Err(err) = run_result.as_ref() {
        let err_string: String = tokio_error_to_string(err);
        let _: Result<(), JoinError> =
            async_run_error_handle_function(error_handle_function, Arc::new(err_string)).await;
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
    let run_result: Result<(), JoinError> = async_run_function(function).await;
    if let Err(err) = run_result.as_ref() {
        let err_string: String = tokio_error_to_string(err);
        let _: Result<(), JoinError> =
            async_run_error_handle_function(error_handle_function, Arc::new(err_string)).await;
    }
    let _: Result<(), JoinError> = async_run_function(finally).await;
    run_result
}
