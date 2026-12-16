use super::*;

/// Panic-safe synchronous execution helpers for [`RecoverableSpawn`].
impl RecoverableSpawn {
    /// Executes a recoverable function within a panic-safe context.
    ///
    /// # Arguments
    ///
    /// - `F` - Function implementing RecoverableFunction.
    ///
    /// # Returns
    ///
    /// - `Result<(), Box<dyn Any + Send>>` - The spawn operation result.
    #[inline(always)]
    pub fn run_function<F>(func: F) -> Result<(), Box<dyn Any + Send>>
    where
        F: RecoverableFunction,
    {
        ensure_silent_panic_hook();
        catch_unwind(AssertUnwindSafe(func))
    }

    /// Executes an error-handling function within a panic-safe context.
    ///
    /// # Arguments
    ///
    /// - `E` - Function implementing ErrorHandlerFunction.
    /// - `&str` - The error message.
    ///
    /// # Returns
    ///
    /// - `Result<(), Box<dyn Any + Send>>` - The spawn operation result.
    #[inline(always)]
    pub fn run_error_handle_function<E>(func: E, error: &str) -> Result<(), Box<dyn Any + Send>>
    where
        E: ErrorHandlerFunction,
    {
        ensure_silent_panic_hook();
        catch_unwind(AssertUnwindSafe(|| {
            func(error);
        }))
    }

    /// Converts a panic-captured error value into a string.
    ///
    /// # Arguments
    ///
    /// - `&(dyn Any + Send)` - The captured error value.
    ///
    /// # Returns
    ///
    /// - `String` - The error string representation.
    #[inline(always)]
    pub fn spawn_error_to_string(err: &(dyn Any + Send)) -> String {
        spawn_error_as_str(err).into_owned()
    }

    /// Spawns a recoverable function.
    ///
    /// # Arguments
    ///
    /// - `F` - Function implementing RecoverableFunction.
    ///
    /// # Returns
    ///
    /// - `Result<(), Box<dyn Any + Send>>` - The spawn operation result.
    #[inline(always)]
    pub fn recoverable_spawn<F>(function: F) -> Result<(), Box<dyn Any + Send>>
    where
        F: RecoverableFunction,
    {
        Self::run_function(function)
    }

    /// Spawns a recoverable function with error handling.
    ///
    /// # Arguments
    ///
    /// - `F` - Function implementing RecoverableFunction.
    /// - `E` - Function implementing ErrorHandlerFunction.
    ///
    /// # Returns
    ///
    /// - `Result<(), Box<dyn Any + Send>>` - The spawn operation result.
    #[inline(always)]
    pub fn recoverable_spawn_catch<F, E>(
        function: F,
        error_handle_function: E,
    ) -> Result<(), Box<dyn Any + Send>>
    where
        F: RecoverableFunction,
        E: ErrorHandlerFunction,
    {
        let run_result: Result<(), Box<dyn Any + Send>> = Self::run_function(function);
        if let Err(err) = run_result.as_ref() {
            let err_msg: Cow<'_, str> = spawn_error_as_str(err.as_ref());
            let _: Result<(), Box<dyn Any + Send>> =
                Self::run_error_handle_function(error_handle_function, &err_msg);
        }
        run_result
    }

    /// Spawns a recoverable function with error handling and finalization.
    ///
    /// # Arguments
    ///
    /// - `F` - Function implementing RecoverableFunction.
    /// - `E` - Function implementing ErrorHandlerFunction.
    /// - `L` - Function implementing RecoverableFunction.
    ///
    /// # Returns
    ///
    /// - `Result<(), Box<dyn Any + Send>>` - The spawn operation result.
    #[inline(always)]
    pub fn recoverable_spawn_catch_finally<F, E, L>(
        function: F,
        error_handle_function: E,
        finally: L,
    ) -> Result<(), Box<dyn Any + Send>>
    where
        F: RecoverableFunction,
        E: ErrorHandlerFunction,
        L: RecoverableFunction,
    {
        let run_result: Result<(), Box<dyn Any + Send>> = Self::run_function(function);
        if let Err(err) = run_result.as_ref() {
            let err_msg: Cow<'_, str> = spawn_error_as_str(err.as_ref());
            let _: Result<(), Box<dyn Any + Send>> =
                Self::run_error_handle_function(error_handle_function, &err_msg);
        }
        let _: Result<(), Box<dyn Any + Send>> = Self::run_function(finally);
        run_result
    }
}
