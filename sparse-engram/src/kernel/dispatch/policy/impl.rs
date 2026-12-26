use super::*;

/// Canonical naming helpers for [`ComputeBackend`].
impl ComputeBackend {
    /// Returns the canonical lowercase snake_case identifier for this backend.
    ///
    /// # Returns
    ///
    /// - `&'static str` - One of `"cpu_single"`, `"cpu_multi"`, or `"gpu"`.
    #[inline(always)]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CpuSingle => BACKEND_CPU_SINGLE,
            Self::CpuMulti => BACKEND_CPU_MULTI,
            Self::Gpu => BACKEND_GPU,
        }
    }
}

/// Formats a [`ComputeBackend`] using its canonical lowercase identifier.
impl Display for ComputeBackend {
    /// Writes `"cpu_single"`, `"cpu_multi"`, or `"gpu"` to the supplied formatter.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Target output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Canonical naming helpers for [`ComputeMode`].
impl ComputeMode {
    /// Returns the canonical lowercase snake_case identifier for this execution mode.
    ///
    /// # Returns
    ///
    /// - `&'static str` - One of `"auto"`, `"cpu_single"`, `"cpu"`, or `"gpu"`.
    #[inline(always)]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => MODE_AUTO,
            Self::CpuSingle => MODE_CPU_SINGLE,
            Self::Cpu => MODE_CPU,
            Self::Gpu => MODE_GPU,
        }
    }
}

/// Formats a [`ComputeMode`] using its canonical lowercase identifier.
impl Display for ComputeMode {
    /// Writes `"auto"`, `"cpu_single"`, `"cpu"`, or `"gpu"` to the supplied formatter.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Target output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Default empirical crossover thresholds calibrated on unified-memory CPU vs Metal GPU benchmarks.
impl Default for DispatchPolicy {
    /// Returns the default empirical [`DispatchPolicy`].
    ///
    /// # Returns
    ///
    /// - `Self` - Policy initialized with [`ComputeMode::Auto`] and default single-thread, multi-thread, and GPU crossover thresholds.
    #[inline(always)]
    fn default() -> Self {
        Self {
            compute_mode: ComputeMode::Auto,
            batch_cpu_mt_work: DEFAULT_BATCH_CPU_MT_WORK,
            batch_cpu_mt_min_queries: DEFAULT_BATCH_CPU_MT_MIN_QUERIES,
            batch_gpu_resident_work: DEFAULT_BATCH_GPU_RESIDENT_WORK,
            batch_gpu_cold_min_queries: DEFAULT_BATCH_GPU_COLD_MIN_QUERIES,
            batch_gpu_min_overlap: DEFAULT_BATCH_GPU_MIN_OVERLAP,
            pairwise_cpu_mt_min_items: DEFAULT_PAIRWISE_CPU_MT_MIN_ITEMS,
            pairwise_gpu_min_items: DEFAULT_PAIRWISE_GPU_MIN_ITEMS,
            cortex_gpu_single_min_segments: DEFAULT_CORTEX_GPU_SINGLE_MIN_SEGMENTS,
            cortex_cpu_mt_batch_work: DEFAULT_CORTEX_CPU_MT_BATCH_WORK,
            cortex_gpu_batch_work: DEFAULT_CORTEX_GPU_BATCH_WORK,
            cortex_gpu_batch_min_queries: DEFAULT_CORTEX_GPU_BATCH_MIN_QUERIES,
            max_cpu_threads: 0,
        }
    }
}

/// Constructors, backend selection, and worker-count resolution for [`DispatchPolicy`].
impl DispatchPolicy {
    /// Creates a [`DispatchPolicy`] with the default empirical crossover thresholds.
    ///
    /// # Returns
    ///
    /// - `Self` - Default dispatch policy using [`ComputeMode::Auto`].
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`DispatchPolicy`] configured with the requested [`ComputeMode`] and default crossover thresholds.
    ///
    /// # Arguments
    ///
    /// - `ComputeMode` - Execution mode controlling CPU 1T, CPU MT, and GPU dispatch eligibility.
    ///
    /// # Returns
    ///
    /// - `Self` - Dispatch policy using `mode`.
    #[inline(always)]
    #[must_use]
    pub fn with_mode(mode: ComputeMode) -> Self {
        let mut policy: Self = Self::default();
        let _: &mut Self = policy.set_compute_mode(mode);
        policy
    }

    /// Creates a [`DispatchPolicy`] restricted to CPU execution ([`ComputeMode::Cpu`]).
    ///
    /// # Returns
    ///
    /// - `Self` - CPU-only dispatch policy preserving default single- vs multi-threaded CPU boundaries.
    #[inline(always)]
    #[must_use]
    pub fn cpu_only() -> Self {
        Self::with_mode(ComputeMode::Cpu)
    }

    /// Selects between [`ComputeBackend::CpuSingle`] and [`ComputeBackend::CpuMulti`] for batch overlap queries.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of indexed corpus records.
    /// - `usize` - Number of queries in the batch.
    ///
    /// # Returns
    ///
    /// - `ComputeBackend` - Selected CPU execution backend.
    #[inline(always)]
    #[must_use]
    pub fn select_cpu_batch_backend(
        &self,
        corpus_len: usize,
        query_count: usize,
    ) -> ComputeBackend {
        if self.get_compute_mode() == ComputeMode::CpuSingle {
            return ComputeBackend::CpuSingle;
        }
        let work: usize = corpus_len.saturating_mul(query_count);
        if self.get_max_cpu_threads() != 1
            && work >= self.get_batch_cpu_mt_work()
            && query_count >= self.get_batch_cpu_mt_min_queries()
        {
            ComputeBackend::CpuMulti
        } else {
            ComputeBackend::CpuSingle
        }
    }

    /// Selects the preferred backend for a batch SDR overlap query, falling back to CPU when GPU is unsuitable.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of indexed corpus records.
    /// - `usize` - Number of queries in the batch.
    /// - `usize` - Inclusive minimum overlap threshold.
    /// - `bool` - Whether a GPU accelerator reports itself available.
    /// - `bool` - Whether the index corpus is already resident on the GPU at the current revision.
    ///
    /// # Returns
    ///
    /// - `ComputeBackend` - Selected backend across `Gpu`, `CpuMulti`, and `CpuSingle`.
    #[inline(always)]
    #[must_use]
    pub fn select_batch_backend(
        &self,
        corpus_len: usize,
        query_count: usize,
        min_overlap: usize,
        gpu_available: bool,
        resident: bool,
    ) -> ComputeBackend {
        match self.get_compute_mode() {
            ComputeMode::CpuSingle => ComputeBackend::CpuSingle,
            ComputeMode::Cpu => self.select_cpu_batch_backend(corpus_len, query_count),
            ComputeMode::Gpu => {
                if gpu_available && corpus_len > 0 && query_count > 0 {
                    ComputeBackend::Gpu
                } else {
                    self.select_cpu_batch_backend(corpus_len, query_count)
                }
            }
            ComputeMode::Auto => {
                let work: usize = corpus_len.saturating_mul(query_count);
                if gpu_available
                    && Self::meets_gpu_threshold(min_overlap, self.get_batch_gpu_min_overlap())
                    && Self::meets_gpu_threshold(work, self.get_batch_gpu_resident_work())
                    && (resident
                        || Self::meets_gpu_threshold(
                            query_count,
                            self.get_batch_gpu_cold_min_queries(),
                        ))
                {
                    ComputeBackend::Gpu
                } else {
                    self.select_cpu_batch_backend(corpus_len, query_count)
                }
            }
        }
    }

    /// Selects the preferred backend for pairwise `item_count x item_count` similarity comparisons.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of items compared pairwise.
    /// - `bool` - Whether a GPU accelerator reports itself available.
    /// - `bool` - Whether the items are already resident on the GPU.
    ///
    /// # Returns
    ///
    /// - `ComputeBackend` - Selected backend across `Gpu`, `CpuMulti`, and `CpuSingle`.
    #[inline(always)]
    #[must_use]
    pub fn select_pairwise_backend(
        &self,
        item_count: usize,
        gpu_available: bool,
        resident: bool,
    ) -> ComputeBackend {
        match self.get_compute_mode() {
            ComputeMode::CpuSingle => ComputeBackend::CpuSingle,
            ComputeMode::Cpu => self.select_cpu_pairwise_backend(item_count),
            ComputeMode::Gpu => {
                if gpu_available && item_count > 0 {
                    ComputeBackend::Gpu
                } else {
                    self.select_cpu_pairwise_backend(item_count)
                }
            }
            ComputeMode::Auto => {
                if gpu_available
                    && resident
                    && Self::meets_gpu_threshold(item_count, self.get_pairwise_gpu_min_items())
                {
                    ComputeBackend::Gpu
                } else {
                    self.select_cpu_pairwise_backend(item_count)
                }
            }
        }
    }

    /// Selects the preferred backend for single-step or batched cortical forward synapse counting.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of live dendritic segments.
    /// - `usize` - Number of input steps evaluated in the batch.
    /// - `bool` - Whether a GPU accelerator reports itself available.
    /// - `bool` - Whether the segment arrays are already resident on the GPU.
    ///
    /// # Returns
    ///
    /// - `ComputeBackend` - Selected backend across `Gpu`, `CpuMulti`, and `CpuSingle`.
    #[inline(always)]
    #[must_use]
    pub fn select_cortex_backend(
        &self,
        segment_count: usize,
        batch_size: usize,
        gpu_available: bool,
        resident: bool,
    ) -> ComputeBackend {
        match self.get_compute_mode() {
            ComputeMode::CpuSingle => ComputeBackend::CpuSingle,
            ComputeMode::Cpu => self.select_cpu_cortex_backend(segment_count, batch_size),
            ComputeMode::Gpu => {
                if gpu_available && segment_count > 0 && batch_size > 0 {
                    ComputeBackend::Gpu
                } else {
                    self.select_cpu_cortex_backend(segment_count, batch_size)
                }
            }
            ComputeMode::Auto => {
                let use_gpu: bool = if batch_size <= 1 {
                    gpu_available
                        && resident
                        && Self::meets_gpu_threshold(
                            segment_count,
                            self.get_cortex_gpu_single_min_segments(),
                        )
                } else {
                    let work: usize = segment_count.saturating_mul(batch_size);
                    gpu_available
                        && resident
                        && Self::meets_gpu_threshold(
                            batch_size,
                            self.get_cortex_gpu_batch_min_queries(),
                        )
                        && Self::meets_gpu_threshold(work, self.get_cortex_gpu_batch_work())
                };
                if use_gpu {
                    ComputeBackend::Gpu
                } else {
                    self.select_cpu_cortex_backend(segment_count, batch_size)
                }
            }
        }
    }

    /// Selects between [`ComputeBackend::CpuSingle`] and [`ComputeBackend::CpuMulti`] for pairwise comparisons.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of items compared pairwise.
    ///
    /// # Returns
    ///
    /// - `ComputeBackend` - Selected CPU execution backend.
    #[inline(always)]
    #[must_use]
    fn select_cpu_pairwise_backend(&self, item_count: usize) -> ComputeBackend {
        if self.get_max_cpu_threads() != 1 && item_count >= self.get_pairwise_cpu_mt_min_items() {
            ComputeBackend::CpuMulti
        } else {
            ComputeBackend::CpuSingle
        }
    }

    /// Selects between [`ComputeBackend::CpuSingle`] and [`ComputeBackend::CpuMulti`] for cortical counting.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of live dendritic segments.
    /// - `usize` - Number of input steps evaluated in the batch.
    ///
    /// # Returns
    ///
    /// - `ComputeBackend` - Selected CPU execution backend.
    #[inline(always)]
    #[must_use]
    fn select_cpu_cortex_backend(&self, segment_count: usize, batch_size: usize) -> ComputeBackend {
        if batch_size > 1
            && self.get_max_cpu_threads() != 1
            && segment_count.saturating_mul(batch_size) >= self.get_cortex_cpu_mt_batch_work()
        {
            ComputeBackend::CpuMulti
        } else {
            ComputeBackend::CpuSingle
        }
    }

    /// Checks whether `value` reaches `threshold` while treating `usize::MAX` as disabled.
    ///
    /// # Arguments
    ///
    /// - `usize` - Observed workload metric.
    /// - `usize` - Configured inclusive threshold (`usize::MAX` disables GPU dispatch).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff `threshold != usize::MAX && value >= threshold`.
    #[inline(always)]
    #[must_use]
    const fn meets_gpu_threshold(value: usize, threshold: usize) -> bool {
        threshold != usize::MAX && value >= threshold
    }

    /// Resolves the active CPU worker thread count for `task_count` items, clamped to `1..=task_count.max(1)`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of independent batch tasks available.
    ///
    /// # Returns
    ///
    /// - `usize` - Effective worker count (`>= 1`).
    #[cfg(not(target_arch = "wasm32"))]
    #[inline(always)]
    #[must_use]
    pub(crate) fn resolve_cpu_workers(&self, task_count: usize) -> usize {
        let cap: usize = self.get_max_cpu_threads();
        let avail: usize = thread::available_parallelism().map_or(1, usize::from);
        let limit: usize = if cap == 0 { avail } else { cap.min(avail) };
        limit.min(task_count).max(1)
    }

    /// Checks whether a CPU batch qualifies for 64-bit SWAR bit-plane evaluation.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index.
    /// - `usize` - Number of queries in the batch.
    /// - `usize` - Inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when corpus size, query count, and overlap threshold justify SWAR bit-planes.
    fn swar_eligible(index: &InvertedBitIndex, query_count: usize, min_overlap: usize) -> bool {
        (query_count >= SWAR_BATCH_MIN_QUERIES)
            & (index.get_item_count() >= SWAR_BATCH_MIN_CORPUS)
            & (min_overlap >= 2)
    }

    /// Resolves or builds the cached `Arc<BitPlaneMatrix>` keyed by `(instance_id, revision)`.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index.
    ///
    /// # Returns
    ///
    /// - `Option<Arc<BitPlaneMatrix>>` - Shared cached matrix when within auto byte limits, otherwise `None`.
    pub(crate) fn cached_swar_matrix(index: &InvertedBitIndex) -> Option<Arc<BitPlaneMatrix>> {
        let instance_id: u64 = index.get_instance_id();
        let revision: u64 = index.get_revision();
        THREAD_SWAR_MATRIX.with(|cell: &RefCell<Option<(u64, u64, Arc<BitPlaneMatrix>)>>| {
            let mut slot: RefMut<'_, Option<(u64, u64, Arc<BitPlaneMatrix>)>> = cell.borrow_mut();
            if let Some((cached_id, cached_rev, matrix)) = slot.as_ref()
                && (*cached_id == instance_id)
                && (*cached_rev == revision)
            {
                return Some(Arc::clone(matrix));
            }
            let built: Arc<BitPlaneMatrix> = Arc::new(BitPlaneMatrix::from_index_bounded(
                index,
                SWAR_AUTO_MAX_BYTES,
            )?);
            *slot = Some((instance_id, revision, Arc::clone(&built)));
            Some(built)
        })
    }

    /// Prewarms the thread-local [`BitPlaneMatrix`] SWAR cache for `index` when within auto byte limits.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index to transpose and cache.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when a non-empty SWAR matrix is cached for `index`'s current revision.
    pub(crate) fn prewarm_swar_matrix(index: &InvertedBitIndex) -> bool {
        Self::cached_swar_matrix(index).is_some()
    }

    /// Resolves a cached `Arc<BitPlaneMatrix>` for amortized SWAR batch execution when batch heuristics qualify.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index.
    /// - `usize` - Number of queries in the batch.
    /// - `usize` - Inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Option<Arc<BitPlaneMatrix>>` - Cached shared matrix for SWAR evaluation, or `None` to use posting traversal.
    #[cfg(not(target_arch = "wasm32"))]
    fn try_swar_matrix(
        index: &InvertedBitIndex,
        query_count: usize,
        min_overlap: usize,
    ) -> Option<Arc<BitPlaneMatrix>> {
        if !Self::swar_eligible(index, query_count, min_overlap) {
            return None;
        }
        Self::cached_swar_matrix(index)
    }

    /// Executes `queries` on `index` using a single thread, choosing cached SWAR bit-planes or sparse-reset dense scratch.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index.
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap threshold.
    /// - `Option<usize>` - Optional top-k cap applied per query.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<BitOverlap>>` - Deterministically sorted overlap hits per query.
    #[must_use]
    pub(crate) fn run_cpu_single(
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
        top_k: Option<usize>,
    ) -> Vec<Vec<BitOverlap>> {
        if Self::swar_eligible(index, queries.len(), min_overlap)
            && let Some(matrix) = Self::cached_swar_matrix(index)
        {
            return matrix.query_overlaps_batch_swar(queries, min_overlap, top_k);
        }
        let mut scratch: DenseScratch = DenseScratch::default();
        let mut out: Vec<Vec<BitOverlap>> = Vec::with_capacity(queries.len());
        for query in queries {
            out.push(index.query_top_k_min_with_scratch(query, min_overlap, top_k, &mut scratch));
        }
        out
    }

    /// Executes `queries` across persistent CPU worker threads, falling back to single-threaded execution when `workers <= 1`.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index.
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap threshold.
    /// - `Option<usize>` - Optional top-k cap applied per query.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<BitOverlap>>, ComputeBackend)` - Sorted hits per query paired with the actual CPU backend executed.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub(crate) fn run_cpu_multi(
        &self,
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
        top_k: Option<usize>,
    ) -> (Vec<Vec<BitOverlap>>, ComputeBackend) {
        let workers: usize = self.resolve_cpu_workers(queries.len());
        if workers <= 1 {
            return (
                Self::run_cpu_single(index, queries, min_overlap, top_k),
                ComputeBackend::CpuSingle,
            );
        }
        let swar_matrix: Option<Arc<BitPlaneMatrix>> =
            Self::try_swar_matrix(index, queries.len(), min_overlap);
        let mut out: Vec<Vec<BitOverlap>> = vec![Vec::new(); queries.len()];
        let clamped_min: u32 = min_overlap.clamp(1, MAX_QUERY_THRESHOLD) as u32;
        let matrix_ptr: usize = swar_matrix.as_deref().map_or(0, |m: &BitPlaneMatrix| {
            (m as *const BitPlaneMatrix) as usize
        });
        let job: BatchDispatchJob = BatchDispatchJob {
            index_ptr: (index as *const InvertedBitIndex) as usize,
            matrix_ptr,
            queries_ptr: queries.as_ptr() as usize,
            queries_len: queries.len(),
            out_ptr: out.as_mut_ptr() as usize,
            min_overlap,
            clamped_min,
            top_k,
            active_workers: workers,
            chunk_len: queries.len().div_ceil(workers),
        };
        CpuBatchWorkerPool::global().execute(job);
        (out, ComputeBackend::CpuMulti)
    }

    /// Executes `queries` single-threaded on `wasm32` where scoped OS threads are unavailable.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index.
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap threshold.
    /// - `Option<usize>` - Optional top-k cap applied per query.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<BitOverlap>>, ComputeBackend)` - Sorted hits per query paired with [`ComputeBackend::CpuSingle`].
    #[cfg(target_arch = "wasm32")]
    #[must_use]
    pub(crate) fn run_cpu_multi(
        &self,
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
        top_k: Option<usize>,
    ) -> (Vec<Vec<BitOverlap>>, ComputeBackend) {
        (
            Self::run_cpu_single(index, queries, min_overlap, top_k),
            ComputeBackend::CpuSingle,
        )
    }
}
