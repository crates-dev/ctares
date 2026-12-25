use super::*;

/// Lazily initialized persistent CPU worker pool amortizing thread-creation overhead across batch queries.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) static CPU_BATCH_POOL: OnceLock<CpuBatchWorkerPool> = OnceLock::new();

thread_local! {
    /// Per-thread cached shared [`BitPlaneMatrix`] keyed by `(instance_id, revision)` to amortize single- and multi-threaded SWAR batch queries.
    pub(crate) static THREAD_SWAR_MATRIX: RefCell<Option<(u64, u64, Arc<BitPlaneMatrix>)>> = const { RefCell::new(None) };
}
