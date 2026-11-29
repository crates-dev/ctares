use super::*;

thread_local! {
    /// Cached per-worker current-thread Tokio runtime reused across async jobs.
    pub(crate) static WORKER_RUNTIME: OnceCell<Runtime> = const { OnceCell::new() };
}
