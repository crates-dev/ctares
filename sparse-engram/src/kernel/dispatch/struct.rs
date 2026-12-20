use super::*;

/// Empirical crossover thresholds governing three-tier dispatch across CPU 1T, CPU MT, and GPU backends.
#[derive(Clone, Copy, Data, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct DispatchPolicy {
    /// Execution mode governing whether single-thread CPU, multi-thread CPU, or GPU dispatch is permitted.
    #[get(type(copy))]
    pub(crate) compute_mode: ComputeMode,
    /// Minimum `corpus_len * query_count` work before dispatching batch overlap queries across CPU threads.
    #[get(type(copy))]
    pub(crate) batch_cpu_mt_work: usize,
    /// Minimum query count required before spawning CPU worker threads for batch overlap queries.
    #[get(type(copy))]
    pub(crate) batch_cpu_mt_min_queries: usize,
    /// Minimum `corpus_len * query_count` work before dispatching a resident corpus to the GPU.
    #[get(type(copy))]
    pub(crate) batch_gpu_resident_work: usize,
    /// Minimum query count required before dispatching a non-resident (cold) corpus to the GPU.
    #[get(type(copy))]
    pub(crate) batch_gpu_cold_min_queries: usize,
    /// Minimum inclusive overlap threshold required for GPU batch overlap dispatch.
    #[get(type(copy))]
    pub(crate) batch_gpu_min_overlap: usize,
    /// Minimum item count before dispatching pairwise similarity across CPU threads.
    #[get(type(copy))]
    pub(crate) pairwise_cpu_mt_min_items: usize,
    /// Minimum item count before dispatching resident pairwise similarity to the GPU.
    #[get(type(copy))]
    pub(crate) pairwise_gpu_min_items: usize,
    /// Minimum segment count before dispatching single-step cortex synapse counting to the GPU.
    #[get(type(copy))]
    pub(crate) cortex_gpu_single_min_segments: usize,
    /// Minimum `segment_count * batch_size` work before dispatching batched cortex counting across CPU threads.
    #[get(type(copy))]
    pub(crate) cortex_cpu_mt_batch_work: usize,
    /// Minimum `segment_count * batch_size` work before dispatching batched cortex counting to the GPU.
    #[get(type(copy))]
    pub(crate) cortex_gpu_batch_work: usize,
    /// Minimum batch size required before dispatching batched cortex counting to the GPU.
    #[get(type(copy))]
    pub(crate) cortex_gpu_batch_min_queries: usize,
    /// Maximum CPU worker threads (`0` = automatic `available_parallelism`, `1` = force single-threaded).
    #[get(type(copy))]
    pub(crate) max_cpu_threads: usize,
}

/// Transposed `[width][words_per_plane]` packed `u32` bit-plane snapshot of an [`InvertedBitIndex`].
#[derive(Clone, Debug, Default, Eq, Getter, Hash, PartialEq)]
pub struct BitPlaneMatrix {
    /// Fixed SDR width (number of bit-plane rows).
    #[get(type(copy))]
    pub(crate) width: u16,
    /// Number of record-ID bit slots covered per plane (`0` when empty, otherwise `max_id + 1`).
    #[get(type(copy))]
    pub(crate) item_capacity: usize,
    /// Number of `u32` words stored per bit-plane row (`ceil(item_capacity / 32)`).
    #[get(type(copy))]
    pub(crate) words_per_plane: usize,
    /// Snapshot of [`InvertedBitIndex::get_revision`] captured when this matrix was built.
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Flat row-major packed words (`width * words_per_plane`).
    pub(crate) words: Vec<u32>,
}
