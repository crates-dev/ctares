use super::*;

/// Invokes or drops an inline unguarded task stored directly in `storage`, catching unwinding panics.
///
/// # Arguments
///
/// - `*mut u8` - Pointer to the inline closure storage.
/// - `bool` - `true` to invoke the closure, `false` to drop it without running.
pub(crate) unsafe fn invoke_inline_raw<F>(storage: *mut u8, execute: bool)
where
    F: RecoverableFunction,
{
    let job: F = unsafe { ptr::read(storage.cast::<F>()) };
    if execute {
        let _: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(job));
    }
}

/// Invokes or drops a boxed unguarded task stored as a raw pointer in `storage`, catching unwinding panics.
///
/// # Arguments
///
/// - `*mut u8` - Pointer to the inline storage holding `*mut F`.
/// - `bool` - `true` to invoke the boxed closure, `false` to drop it without running.
pub(crate) unsafe fn invoke_boxed_raw<F>(storage: *mut u8, execute: bool)
where
    F: RecoverableFunction,
{
    let raw: *mut F = unsafe { ptr::read(storage.cast::<*mut F>()) };
    let job: Box<F> = unsafe { Box::from_raw(raw) };
    if execute {
        let _: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(*job));
    }
}

/// Invokes or drops an inline already-guarded task stored directly in `storage`.
///
/// # Arguments
///
/// - `*mut u8` - Pointer to the inline closure storage.
/// - `bool` - `true` to invoke the closure, `false` to drop it without running.
pub(crate) unsafe fn invoke_inline_guarded<F>(storage: *mut u8, execute: bool)
where
    F: RecoverableFunction,
{
    let job: F = unsafe { ptr::read(storage.cast::<F>()) };
    if execute {
        job();
    }
}

/// Invokes or drops a boxed already-guarded task stored as a raw pointer in `storage`.
///
/// # Arguments
///
/// - `*mut u8` - Pointer to the inline storage holding `*mut F`.
/// - `bool` - `true` to invoke the boxed closure, `false` to drop it without running.
pub(crate) unsafe fn invoke_boxed_guarded<F>(storage: *mut u8, execute: bool)
where
    F: RecoverableFunction,
{
    let raw: *mut F = unsafe { ptr::read(storage.cast::<*mut F>()) };
    let job: Box<F> = unsafe { Box::from_raw(raw) };
    if execute {
        (*job)();
    }
}

/// Returns the cached current-thread Tokio runtime, initializing it once on first async job.
///
/// # Arguments
///
/// - `&OnceCell<Runtime>` - Thread-local cell storing the worker's cached runtime.
///
/// # Returns
///
/// - `Option<&Runtime>` - Borrowed runtime reference if available.
fn get_or_create_worker_runtime(cell: &OnceCell<Runtime>) -> Option<&Runtime> {
    if let Some(runtime) = cell.get() {
        return Some(runtime);
    }
    Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()
        .map(|runtime: Runtime| cell.get_or_init(|| runtime))
}

/// Drives an async future to completion on the calling worker thread's cached Tokio runtime.
///
/// # Arguments
///
/// - `F` - The future to execute on the worker's cached runtime.
#[inline(always)]
pub(crate) fn block_on_worker_runtime<F, R>(future: F)
where
    F: Future<Output = R>,
{
    WORKER_RUNTIME.with(|cell: &OnceCell<Runtime>| {
        let _: Option<R> =
            get_or_create_worker_runtime(cell).map(|runtime: &Runtime| runtime.block_on(future));
    });
}
