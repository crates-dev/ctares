use super::*;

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
        if let Some(runtime) = cell.get() {
            let _: R = runtime.block_on(future);
            return;
        }
        let _: Option<R> = Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .map(|runtime: Runtime| cell.get_or_init(|| runtime).block_on(future));
    });
}
