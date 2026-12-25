use super::*;

/// Lazily initialized persistent CPU worker pool amortizing thread-creation overhead across batch queries.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) static CPU_BATCH_POOL: OnceLock<CpuBatchWorkerPool> = OnceLock::new();

thread_local! {
    /// Per-thread cached shared [`BitPlaneMatrix`] keyed by `(instance_id, revision)` to amortize single- and multi-threaded SWAR batch queries.
    pub(crate) static THREAD_SWAR_MATRIX: RefCell<Option<(u64, u64, Arc<BitPlaneMatrix>)>> = const { RefCell::new(None) };
    /// Per-thread reusable scratch buffer for GotoBLAS 2D SWAR tile packing, eliminating per-batch allocations and zero-page faults.
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
    pub(crate) static THREAD_SWAR_PACK_BUF: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}
