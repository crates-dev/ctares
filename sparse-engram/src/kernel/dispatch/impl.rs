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

#[cfg(not(target_arch = "wasm32"))]
unsafe impl Send for WorkerPoolShared {}

#[cfg(not(target_arch = "wasm32"))]
unsafe impl Sync for WorkerPoolShared {}

/// Release guard for `PoolDispatchGuard`.
#[cfg(not(target_arch = "wasm32"))]
/// Implements [`Drop`] for [`PoolDispatchGuard`].
impl Drop for PoolDispatchGuard<'_> {
    /// Releases the exclusive pool dispatch flag with `Release` ordering.
    #[inline(always)]
    fn drop(&mut self) {
        let Self { busy }: &mut Self = self;
        busy.store(false, Ordering::Release);
    }
}

/// Persistent spin-then-park batch execution helpers for [`WorkerPoolShared`].
#[cfg(not(target_arch = "wasm32"))]
/// Inherent implementation of [`WorkerPoolShared`].
impl WorkerPoolShared {
    /// Executes chunk `chunk_idx` of `job` directly into its disjoint output slice.
    ///
    /// # Arguments
    ///
    /// - `&BatchDispatchJob` - Active borrowed job descriptor.
    /// - `usize` - Zero-based chunk index (`0` = caller thread, `1..active_workers` = pool workers).
    #[inline]
    unsafe fn run_chunk(job: &BatchDispatchJob, chunk_idx: usize) {
        let start: usize = chunk_idx * job.chunk_len;
        let end: usize = (start + job.chunk_len).min(job.queries_len);
        let slice_len: usize = end - start;
        // SAFETY: Caller keeps `index`, `matrix`, `queries`, and `out` alive until `remaining == 0`, and each `chunk_idx` owns a disjoint `[start..end)` subslice.
        let q_chunk: &[&Sdr] =
            unsafe { from_raw_parts((job.queries_ptr as *const &Sdr).add(start), slice_len) };
        let out_chunk: &mut [Vec<BitOverlap>] = unsafe {
            from_raw_parts_mut((job.out_ptr as *mut Vec<BitOverlap>).add(start), slice_len)
        };
        if job.matrix_ptr != 0 {
            let matrix: &BitPlaneMatrix = unsafe { &*(job.matrix_ptr as *const BitPlaneMatrix) };
            matrix.query_overlaps_batch_swar_into(q_chunk, job.clamped_min, job.top_k, out_chunk);
        } else {
            let index: &InvertedBitIndex = unsafe { &*(job.index_ptr as *const InvertedBitIndex) };
            let mut scratch: DenseScratch = DenseScratch::default();
            for (slot, query) in out_chunk.iter_mut().zip(q_chunk.iter()) {
                *slot = index.query_top_k_min_with_scratch(
                    query,
                    job.min_overlap,
                    job.top_k,
                    &mut scratch,
                );
            }
        }
    }

    /// Runs the persistent spin-then-park event loop for background worker `slot_idx`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Zero-based background worker slot index (executes chunk `slot_idx + 1`).
    fn worker_loop(&self, slot_idx: usize) {
        let Self {
            remaining, slots, ..
        }: &Self = self;
        let chunk_idx: usize = slot_idx + 1;
        let slot: &WorkerSlot = &slots[slot_idx];
        let epoch: &AtomicU64 = &slot.epoch;
        let park_flag: &AtomicBool = &slot.parked;
        let mut seen_epoch: u64 = 0;
        loop {
            let mut spins: u32 = 0;
            let mut parked_armed: bool = false;
            let mut next_epoch: u64 = epoch.load(Ordering::Acquire);
            while next_epoch == seen_epoch {
                if spins < WORKER_SPIN_LIMIT {
                    spin_loop();
                    spins += 1;
                    next_epoch = epoch.load(Ordering::Acquire);
                } else if !parked_armed {
                    park_flag.store(true, Ordering::SeqCst);
                    parked_armed = true;
                    next_epoch = epoch.load(Ordering::SeqCst);
                } else {
                    park();
                    park_flag.store(false, Ordering::Relaxed);
                    parked_armed = false;
                    spins = 0;
                    next_epoch = epoch.load(Ordering::Acquire);
                }
            }
            park_flag.store(false, Ordering::Relaxed);
            seen_epoch = next_epoch;
            // SAFETY: Observing `slot.epoch` with `Acquire` establishes happens-before with the caller's write to `slot.job`, and the caller never overwrites `slot.job` until after `remaining.fetch_sub(1, Release)` is observed.
            let current_job: BatchDispatchJob = unsafe { *slot.job.get() };
            unsafe {
                Self::run_chunk(&current_job, chunk_idx);
            }
            let _: usize = remaining.fetch_sub(1, Ordering::Release);
        }
    }
}

/// Lazily initialized persistent CPU worker pool implementation for [`CpuBatchWorkerPool`].
#[cfg(not(target_arch = "wasm32"))]
/// Inherent implementation of [`CpuBatchWorkerPool`].
impl CpuBatchWorkerPool {
    /// Returns the process-wide persistent CPU worker pool, spawning background workers once.
    ///
    /// # Returns
    ///
    /// - `&'static Self` - Shared persistent worker pool instance.
    #[inline]
    pub(crate) fn global() -> &'static Self {
        CPU_BATCH_POOL.get_or_init(Self::spawn_default)
    }

    /// Spawns `available_parallelism().saturating_sub(1).max(1)` persistent background workers.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized worker pool.
    fn spawn_default() -> Self {
        let bg_count: usize = thread::available_parallelism()
            .map_or(1, usize::from)
            .saturating_sub(1)
            .max(1);
        let empty_job: BatchDispatchJob = BatchDispatchJob {
            index_ptr: 0,
            matrix_ptr: 0,
            queries_ptr: 0,
            queries_len: 0,
            out_ptr: 0,
            min_overlap: 1,
            clamped_min: 1,
            top_k: None,
            active_workers: 0,
            chunk_len: 1,
        };
        let mut slots_vec: Vec<WorkerSlot> = Vec::with_capacity(bg_count);
        for _ in 0..bg_count {
            slots_vec.push(WorkerSlot {
                epoch: AtomicU64::new(0),
                parked: AtomicBool::new(false),
                job: UnsafeCell::new(empty_job),
            });
        }
        let shared: Arc<WorkerPoolShared> = Arc::new(WorkerPoolShared {
            remaining: AtomicUsize::new(0),
            dispatch_busy: AtomicBool::new(false),
            slots: slots_vec.into_boxed_slice(),
        });
        let mut threads_vec: Vec<Thread> = Vec::with_capacity(bg_count);
        for slot_idx in 0..bg_count {
            let shared_clone: Arc<WorkerPoolShared> = Arc::clone(&shared);
            let builder: Builder = Builder::new().stack_size(WORKER_STACK_BYTES);
            threads_vec.extend(
                builder
                    .spawn(move || {
                        shared_clone.worker_loop(slot_idx);
                    })
                    .ok()
                    .map(|handle: JoinHandle<()>| handle.thread().clone()),
            );
        }
        Self {
            shared,
            threads: threads_vec.into_boxed_slice(),
        }
    }

    /// Dispatches `job` across the caller thread (`chunk 0`) and `active_workers - 1` persistent workers.
    ///
    /// # Arguments
    ///
    /// - `BatchDispatchJob` - Borrowed batch job whose pointers remain valid for the duration of this call.
    pub(crate) fn execute(&self, mut job: BatchDispatchJob) {
        let Self { shared, threads }: &Self = self;
        let max_chunks: usize = threads.len() + 1;
        let total_chunks: usize = job.active_workers.min(max_chunks);
        job.active_workers = total_chunks;
        job.chunk_len = job.queries_len.div_ceil(total_chunks);
        let actual_chunks: usize = job.queries_len.div_ceil(job.chunk_len);
        job.active_workers = actual_chunks;
        let bg_needed: usize = actual_chunks - 1;
        while shared.dispatch_busy.swap(true, Ordering::Acquire) {
            yield_now();
        }
        let _guard: PoolDispatchGuard<'_> = PoolDispatchGuard {
            busy: &shared.dispatch_busy,
        };
        shared.remaining.store(bg_needed, Ordering::Release);
        for idx in 0..bg_needed {
            let slot: &WorkerSlot = &shared.slots[idx];
            // SAFETY: Exclusive `dispatch_busy` guard ensures the prior job completed (`remaining == 0`), so no worker is reading `slot.job`.
            unsafe {
                *slot.job.get() = job;
            }
            let _: u64 = slot.epoch.fetch_add(1, Ordering::SeqCst);
            if slot.parked.load(Ordering::SeqCst) {
                threads[idx].unpark();
            }
        }
        unsafe {
            WorkerPoolShared::run_chunk(&job, 0);
        }
        while shared.remaining.load(Ordering::Acquire) != 0 {
            spin_loop();
        }
    }
}

/// Construction, plane-slice inspection, and portable 64-bit SWAR overlap evaluation for [`BitPlaneMatrix`].
impl BitPlaneMatrix {
    /// Builds a transposed `[width][words_per_plane]` bit-plane snapshot from `index`, bounded by `512 MiB`.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Source inverted posting-list index.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Packed bit-plane matrix or [`EngramError::PayloadTooLarge`] on excessive sparse IDs.
    pub fn from_index(index: &InvertedBitIndex) -> Result<Self, EngramError> {
        Self::from_index_with_limit(index, MAX_BIT_PLANE_BYTES)
    }

    /// Builds a transposed bit-plane snapshot only when its packed footprint stays within `max_bytes`.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Source inverted posting-list index.
    /// - `usize` - Maximum allowed packed byte size.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - Packed matrix when non-empty and within budget, otherwise `None`.
    pub(crate) fn from_index_bounded(index: &InvertedBitIndex, max_bytes: usize) -> Option<Self> {
        Self::from_index_with_limit(index, max_bytes)
            .ok()
            .filter(|m: &Self| !m.is_empty())
    }

    /// Builds a transposed `[width][words_per_plane]` bit-plane snapshot bounded by `max_bytes`.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Source inverted posting-list index.
    /// - `usize` - Maximum allowed serialized byte budget.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Packed bit-plane matrix or [`EngramError::PayloadTooLarge`].
    fn from_index_with_limit(
        index: &InvertedBitIndex,
        max_bytes: usize,
    ) -> Result<Self, EngramError> {
        let width: u16 = index.get_width();
        let revision: u64 = index.get_revision();
        let mut max_id: Option<u32> = None;
        for list in index.get_postings() {
            if let Some(&last) = list.last() {
                max_id = Some(max_id.map_or(last, |prev: u32| prev.max(last)));
            }
        }
        let Some(highest_id) = max_id else {
            return Ok(Self {
                width,
                item_capacity: 0,
                words_per_plane: 0,
                revision,
                words: Vec::new(),
            });
        };
        let item_capacity_u64: u64 = u64::from(highest_id) + 1;
        let words_per_plane_u64: u64 = item_capacity_u64.div_ceil(BIT_PLANE_WORD_BITS as u64);
        let total_words_u64: u64 = u64::from(width) * words_per_plane_u64;
        let total_bytes_u64: u64 = total_words_u64 * (size_of::<u32>() as u64);
        if total_bytes_u64 > max_bytes as u64 {
            return Err(EngramError::PayloadTooLarge(
                total_bytes_u64.min(usize::MAX as u64) as usize,
            ));
        }
        let item_capacity: usize = item_capacity_u64.min(usize::MAX as u64) as usize;
        let words_per_plane: usize = words_per_plane_u64 as usize;
        let mut words: Vec<u32> = vec![0; total_words_u64 as usize];
        for (bit_idx, list) in index.get_postings().iter().enumerate() {
            let row_offset: usize = bit_idx * words_per_plane;
            for &id in list {
                let slot: usize = id as usize;
                words[row_offset + (slot >> BIT_PLANE_WORD_SHIFT)] |=
                    1_u32 << (slot & BIT_PLANE_WORD_MASK);
            }
        }
        Ok(Self {
            width,
            item_capacity,
            words_per_plane,
            revision,
            words,
        })
    }

    /// Evaluates exact overlaps against `query` using a portable zero-`unsafe` 64-bit SWAR vertical adder.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `u32` - Inclusive minimum overlap threshold (`0` is normalized to `1`).
    /// - `Option<usize>` - Optional top-k hit cap applied after exact canonical ranking.
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Matching identifiers and overlaps sorted by `(overlap desc, id asc)`.
    #[must_use]
    pub fn query_overlaps_swar(
        &self,
        query: &Sdr,
        min_overlap: u32,
        top_k: Option<usize>,
    ) -> Vec<BitOverlap> {
        let thr: u32 = min_overlap.max(1);
        let q_bits: &[u16] = query.get_bits().as_slice();
        let zero_limit: bool = top_k == Some(0);
        if self.is_empty()
            || zero_limit
            || query.get_width() != self.get_width()
            || q_bits.len() < (thr as usize)
        {
            return Vec::new();
        }
        let wpp: usize = self.get_words_per_plane();
        let full_chunks: usize = wpp / 2;
        let has_tail: bool = (wpp & 1) != 0;
        let mut hits: Vec<BitOverlap> = Vec::new();
        let mut max_ov: u32 = 0;
        if q_bits.len() <= SWAR_FAST_MAX_BITS {
            let masks: [u64; 6] = [
                0_u64.wrapping_sub(u64::from(thr & 1)),
                0_u64.wrapping_sub(u64::from((thr >> 1) & 1)),
                0_u64.wrapping_sub(u64::from((thr >> 2) & 1)),
                0_u64.wrapping_sub(u64::from((thr >> 3) & 1)),
                0_u64.wrapping_sub(u64::from((thr >> 4) & 1)),
                0_u64.wrapping_sub(u64::from((thr >> 5) & 1)),
            ];
            let start_chunk: usize = {
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                {
                    let neon_chunks: usize = wpp / 4;
                    if neon_chunks > 0 {
                        // SAFETY: NEON is baseline on little-endian aarch64 and `neon_chunks * 4 <= wpp`.
                        unsafe {
                            Self::eval_swar_fast_neon(
                                self,
                                (0, neon_chunks),
                                q_bits,
                                &masks,
                                Self::compute_prune_plan(q_bits.len(), thr),
                                &mut hits,
                                &mut max_ov,
                            );
                        }
                    }
                    neon_chunks * 2
                }
                #[cfg(all(target_arch = "x86_64", target_feature = "avx512f"))]
                {
                    let avx512_chunks: usize = wpp / 16;
                    if avx512_chunks > 0 {
                        // SAFETY: Compile-time `avx512f` feature verified and `avx512_chunks * 16 <= wpp`.
                        unsafe {
                            Self::eval_swar_fast_avx512(
                                self,
                                (0, avx512_chunks),
                                q_bits,
                                &masks,
                                Self::compute_prune_plan(q_bits.len(), thr),
                                &mut hits,
                                &mut max_ov,
                            );
                        }
                    }
                    let mut done_chunks: usize = avx512_chunks * 8;
                    #[cfg(target_feature = "avx2")]
                    {
                        let avx2_start: usize = avx512_chunks * 2;
                        let avx2_end: usize = wpp / 8;
                        if avx2_start < avx2_end {
                            // SAFETY: Compile-time `avx2` feature verified and `avx2_end * 8 <= wpp`.
                            unsafe {
                                Self::eval_swar_fast_avx2(
                                    self,
                                    (avx2_start, avx2_end),
                                    q_bits,
                                    &masks,
                                    Self::compute_prune_plan(q_bits.len(), thr),
                                    &mut hits,
                                    &mut max_ov,
                                );
                            }
                            done_chunks = avx2_end * 4;
                        }
                    }
                    done_chunks
                }
                #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
                #[cfg(not(target_feature = "avx512f"))]
                {
                    let avx2_chunks: usize = wpp / 8;
                    if avx2_chunks > 0 {
                        // SAFETY: Compile-time `avx2` feature verified and `avx2_chunks * 8 <= wpp`.
                        unsafe {
                            Self::eval_swar_fast_avx2(
                                self,
                                (0, avx2_chunks),
                                q_bits,
                                &masks,
                                Self::compute_prune_plan(q_bits.len(), thr),
                                &mut hits,
                                &mut max_ov,
                            );
                        }
                    }
                    avx2_chunks * 4
                }
                #[cfg(target_arch = "x86_64")]
                #[cfg(not(target_feature = "avx2"))]
                #[cfg(not(target_feature = "avx512f"))]
                #[cfg(not(debug_assertions))]
                {
                    let mut done_chunks: usize = 0;
                    if has_x86_avx512f() {
                        let avx512_chunks: usize = wpp / 16;
                        if avx512_chunks > 0 {
                            // SAFETY: Runtime CPU detection confirmed AVX-512F and `avx512_chunks * 16 <= wpp`.
                            unsafe {
                                Self::eval_swar_fast_avx512(
                                    self,
                                    (0, avx512_chunks),
                                    q_bits,
                                    &masks,
                                    Self::compute_prune_plan(q_bits.len(), thr),
                                    &mut hits,
                                    &mut max_ov,
                                );
                            }
                            done_chunks = avx512_chunks * 8;
                        }
                    }
                    if has_x86_avx2() {
                        let avx2_start: usize = done_chunks / 4;
                        let avx2_end: usize = wpp / 8;
                        if avx2_start < avx2_end {
                            // SAFETY: Runtime CPU detection confirmed AVX2 and `avx2_end * 8 <= wpp`.
                            unsafe {
                                Self::eval_swar_fast_avx2(
                                    self,
                                    (avx2_start, avx2_end),
                                    q_bits,
                                    &masks,
                                    Self::compute_prune_plan(q_bits.len(), thr),
                                    &mut hits,
                                    &mut max_ov,
                                );
                            }
                            done_chunks = avx2_end * 4;
                        }
                    }
                    done_chunks
                }
                #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
                #[cfg(not(all(target_arch = "x86_64", target_feature = "avx512f")))]
                #[cfg(not(all(target_arch = "x86_64", not(debug_assertions))))]
                {
                    0
                }
            };
            let prune_plan: (usize, u32) = Self::compute_prune_plan(q_bits.len(), thr);
            for chunk_idx in start_chunk..full_chunks {
                Self::eval_swar_fast_chunk::<true>(
                    self,
                    chunk_idx,
                    q_bits,
                    &masks,
                    prune_plan,
                    &mut hits,
                    &mut max_ov,
                );
            }
            if has_tail {
                Self::eval_swar_fast_chunk::<false>(
                    self,
                    full_chunks,
                    q_bits,
                    &masks,
                    prune_plan,
                    &mut hits,
                    &mut max_ov,
                );
            }
        } else {
            let mut thr_masks: [u64; SWAR_WIDE_PLANES] = [0; SWAR_WIDE_PLANES];
            for (p, slot) in thr_masks.iter_mut().enumerate() {
                *slot = 0_u64.wrapping_sub(u64::from((thr >> p) & 1));
            }
            for chunk_idx in 0..full_chunks {
                Self::eval_swar_wide_chunk::<true>(
                    self,
                    chunk_idx,
                    q_bits,
                    &thr_masks,
                    &mut hits,
                    &mut max_ov,
                );
            }
            if has_tail {
                Self::eval_swar_wide_chunk::<false>(
                    self,
                    full_chunks,
                    q_bits,
                    &thr_masks,
                    &mut hits,
                    &mut max_ov,
                );
            }
        }
        InvertedBitIndex::finalize_id_sorted_overlaps(hits, thr, max_ov, top_k)
    }

    /// Extracts matching document hits from a single 64-lane vertical counter slice.
    ///
    /// # Arguments
    ///
    /// - `usize` - Base document identifier for lane 0.
    /// - `u64` - Bitmask of lanes meeting or exceeding the overlap threshold.
    /// - `[u64; 6]` - Six vertical bit-planes encoding each lane's exact overlap count.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg_attr(not(debug_assertions), inline(always))]
    fn emit_fast_lane_hits(
        base_doc: usize,
        mut hit_mask: u64,
        planes: [u64; 6],
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let [c0, c1, c2, c3, c4, c5]: [u64; 6] = planes;
        while hit_mask != 0 {
            let lane: u32 = hit_mask.trailing_zeros();
            hit_mask &= hit_mask - 1;
            let ov: u32 = (((c0 >> lane) & 1)
                | (((c1 >> lane) & 1) << 1)
                | (((c2 >> lane) & 1) << 2)
                | (((c3 >> lane) & 1) << 3)
                | (((c4 >> lane) & 1) << 4)
                | (((c5 >> lane) & 1) << 5)) as u32;
            *max_ov = (*max_ov).max(ov);
            hits.push(BitOverlap::new((base_doc + lane as usize) as u32, ov));
        }
    }

    /// Initializes a 6-plane NEON vertical accumulator from 8 loaded 128-lane bit-plane vectors using an 18-op Harley-Seal CSA tree.
    ///
    /// # Arguments
    ///
    /// - `[uint64x2_t; 8]` - Eight loaded 128-lane bit-plane vectors.
    /// - `uint64x2_t` - Zero vector used to initialize upper planes `acc[4..6]`.
    ///
    /// # Returns
    ///
    /// - `[uint64x2_t; 6]` - Initialized 6-plane vertical accumulator holding sums in `0..=8`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa_init_8(w: [uint64x2_t; 8], zero: uint64x2_t) -> [uint64x2_t; 6] {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let ab0: uint64x2_t = veorq_u64(w[0], w[1]);
            let s0: uint64x2_t = veorq_u64(ab0, w[2]);
            let c0: uint64x2_t = vbslq_u64(ab0, w[2], w[0]);
            let ab1: uint64x2_t = veorq_u64(w[3], w[4]);
            let s1: uint64x2_t = veorq_u64(ab1, w[5]);
            let c1: uint64x2_t = vbslq_u64(ab1, w[5], w[3]);
            let ab2: uint64x2_t = veorq_u64(s0, s1);
            let s2: uint64x2_t = veorq_u64(ab2, w[6]);
            let c2: uint64x2_t = vbslq_u64(ab2, w[6], s0);
            let a0: uint64x2_t = veorq_u64(s2, w[7]);
            let c3: uint64x2_t = vandq_u64(s2, w[7]);
            let cd0: uint64x2_t = veorq_u64(c0, c1);
            let t0: uint64x2_t = veorq_u64(cd0, c2);
            let d0: uint64x2_t = vbslq_u64(cd0, c2, c0);
            let a1: uint64x2_t = veorq_u64(t0, c3);
            let d1: uint64x2_t = vandq_u64(t0, c3);
            let a2: uint64x2_t = veorq_u64(d0, d1);
            let a3: uint64x2_t = vandq_u64(d0, d1);
            [a0, a1, a2, a3, zero, zero]
        }
    }

    /// Advances a 6-plane NEON vertical accumulator by eight loaded 128-lane bit-plane vectors using an 8-input Harley-Seal CSA tree.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 6]` - 6-plane NEON vertical accumulator.
    /// - `[uint64x2_t; 8]` - Eight loaded 128-lane bit-plane vectors.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa_add_8(acc: &mut [uint64x2_t; 6], w: [uint64x2_t; 8]) {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let ab0: uint64x2_t = veorq_u64(acc[0], w[0]);
            let s0: uint64x2_t = veorq_u64(ab0, w[1]);
            let c0: uint64x2_t = vbslq_u64(ab0, w[1], acc[0]);
            let ab1: uint64x2_t = veorq_u64(w[2], w[3]);
            let s1: uint64x2_t = veorq_u64(ab1, w[4]);
            let c1: uint64x2_t = vbslq_u64(ab1, w[4], w[2]);
            let ab2: uint64x2_t = veorq_u64(w[5], w[6]);
            let s2: uint64x2_t = veorq_u64(ab2, w[7]);
            let c2: uint64x2_t = vbslq_u64(ab2, w[7], w[5]);
            let ab3: uint64x2_t = veorq_u64(s0, s1);
            acc[0] = veorq_u64(ab3, s2);
            let c3: uint64x2_t = vbslq_u64(ab3, s2, s0);
            let cd0: uint64x2_t = veorq_u64(acc[1], c0);
            let t0: uint64x2_t = veorq_u64(cd0, c1);
            let d0: uint64x2_t = vbslq_u64(cd0, c1, acc[1]);
            let cd1: uint64x2_t = veorq_u64(t0, c2);
            acc[1] = veorq_u64(cd1, c3);
            let d1: uint64x2_t = vbslq_u64(cd1, c3, t0);
            let ef0: uint64x2_t = veorq_u64(acc[2], d0);
            let e0: uint64x2_t = vbslq_u64(ef0, d1, acc[2]);
            acc[2] = veorq_u64(ef0, d1);
            let k4: uint64x2_t = vandq_u64(acc[3], e0);
            acc[3] = veorq_u64(acc[3], e0);
            let k5: uint64x2_t = vandq_u64(acc[4], k4);
            acc[4] = veorq_u64(acc[4], k4);
            acc[5] = veorq_u64(acc[5], k5);
        }
    }

    /// Accumulates a slice of query bits into two 128-doc NEON vertical accumulators using 8-input Harley-Seal CSA trees.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 256-doc block pair.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `&mut [uint64x2_t; 6]` - First 128-doc vertical accumulator.
    /// - `&mut [uint64x2_t; 6]` - Second 128-doc vertical accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_pair_bits(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        acc0: &mut [uint64x2_t; 6],
        acc1: &mut [uint64x2_t; 6],
    ) {
        let (octets, after_oct): (&[[u16; 8]], &[u16]) = bits.as_chunks::<8>();
        let (quads, rem): (&[[u16; 4]], &[u16]) = after_oct.as_chunks::<4>();
        // SAFETY: Caller guarantees all bit indices and `word_off + 8 <= wpp` are in bounds.
        unsafe {
            for oct in octets {
                let p0: *const u32 = words_ptr.add(usize::from(oct[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(oct[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(oct[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(oct[3]) * wpp + word_off);
                let p4: *const u32 = words_ptr.add(usize::from(oct[4]) * wpp + word_off);
                let p5: *const u32 = words_ptr.add(usize::from(oct[5]) * wpp + word_off);
                let p6: *const u32 = words_ptr.add(usize::from(oct[6]) * wpp + word_off);
                let p7: *const u32 = words_ptr.add(usize::from(oct[7]) * wpp + word_off);
                Self::neon_csa_add_8(
                    acc0,
                    [
                        vreinterpretq_u64_u32(vld1q_u32(p0)),
                        vreinterpretq_u64_u32(vld1q_u32(p1)),
                        vreinterpretq_u64_u32(vld1q_u32(p2)),
                        vreinterpretq_u64_u32(vld1q_u32(p3)),
                        vreinterpretq_u64_u32(vld1q_u32(p4)),
                        vreinterpretq_u64_u32(vld1q_u32(p5)),
                        vreinterpretq_u64_u32(vld1q_u32(p6)),
                        vreinterpretq_u64_u32(vld1q_u32(p7)),
                    ],
                );
                Self::neon_csa_add_8(
                    acc1,
                    [
                        vreinterpretq_u64_u32(vld1q_u32(p0.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p1.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p2.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p3.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p4.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p5.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p6.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p7.add(4))),
                    ],
                );
            }
            for quad in quads {
                let p0: *const u32 = words_ptr.add(usize::from(quad[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(quad[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(quad[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(quad[3]) * wpp + word_off);
                Self::neon_csa_add_4(
                    acc0,
                    vreinterpretq_u64_u32(vld1q_u32(p0)),
                    vreinterpretq_u64_u32(vld1q_u32(p1)),
                    vreinterpretq_u64_u32(vld1q_u32(p2)),
                    vreinterpretq_u64_u32(vld1q_u32(p3)),
                );
                Self::neon_csa_add_4(
                    acc1,
                    vreinterpretq_u64_u32(vld1q_u32(p0.add(4))),
                    vreinterpretq_u64_u32(vld1q_u32(p1.add(4))),
                    vreinterpretq_u64_u32(vld1q_u32(p2.add(4))),
                    vreinterpretq_u64_u32(vld1q_u32(p3.add(4))),
                );
            }
            for &bit in rem {
                let p: *const u32 = words_ptr.add(usize::from(bit) * wpp + word_off);
                Self::neon_csa_add_1(acc0, vreinterpretq_u64_u32(vld1q_u32(p)));
                Self::neon_csa_add_1(acc1, vreinterpretq_u64_u32(vld1q_u32(p.add(4))));
            }
        }
    }

    /// Initializes and accumulates `bits` into two fresh 128-doc NEON vertical accumulators with zero-cost first-octet CSA init.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 256-doc block pair.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `uint64x2_t` - Zero vector.
    ///
    /// # Returns
    ///
    /// - `([uint64x2_t; 6], [uint64x2_t; 6])` - Populated pair of 128-doc vertical accumulators.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_pair_bits_fresh(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        zero: uint64x2_t,
    ) -> ([uint64x2_t; 6], [uint64x2_t; 6]) {
        // SAFETY: Caller guarantees all bit indices and `word_off + 8 <= wpp` are in bounds.
        unsafe {
            if bits.len() >= 8 {
                let p0: *const u32 = words_ptr.add(usize::from(bits[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(bits[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(bits[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(bits[3]) * wpp + word_off);
                let p4: *const u32 = words_ptr.add(usize::from(bits[4]) * wpp + word_off);
                let p5: *const u32 = words_ptr.add(usize::from(bits[5]) * wpp + word_off);
                let p6: *const u32 = words_ptr.add(usize::from(bits[6]) * wpp + word_off);
                let p7: *const u32 = words_ptr.add(usize::from(bits[7]) * wpp + word_off);
                let mut acc0: [uint64x2_t; 6] = Self::neon_csa_init_8(
                    [
                        vreinterpretq_u64_u32(vld1q_u32(p0)),
                        vreinterpretq_u64_u32(vld1q_u32(p1)),
                        vreinterpretq_u64_u32(vld1q_u32(p2)),
                        vreinterpretq_u64_u32(vld1q_u32(p3)),
                        vreinterpretq_u64_u32(vld1q_u32(p4)),
                        vreinterpretq_u64_u32(vld1q_u32(p5)),
                        vreinterpretq_u64_u32(vld1q_u32(p6)),
                        vreinterpretq_u64_u32(vld1q_u32(p7)),
                    ],
                    zero,
                );
                let mut acc1: [uint64x2_t; 6] = Self::neon_csa_init_8(
                    [
                        vreinterpretq_u64_u32(vld1q_u32(p0.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p1.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p2.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p3.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p4.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p5.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p6.add(4))),
                        vreinterpretq_u64_u32(vld1q_u32(p7.add(4))),
                    ],
                    zero,
                );
                Self::neon_accum_pair_bits(
                    words_ptr,
                    wpp,
                    word_off,
                    &bits[8..],
                    &mut acc0,
                    &mut acc1,
                );
                return (acc0, acc1);
            }
            let mut acc0: [uint64x2_t; 6] = [zero; 6];
            let mut acc1: [uint64x2_t; 6] = [zero; 6];
            Self::neon_accum_pair_bits(words_ptr, wpp, word_off, bits, &mut acc0, &mut acc1);
            (acc0, acc1)
        }
    }

    /// Accumulates a slice of query bits into one 128-doc NEON vertical accumulator using 8-input Harley-Seal CSA trees.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 128-doc block.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `&mut [uint64x2_t; 6]` - 128-doc vertical accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_single_bits(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        acc: &mut [uint64x2_t; 6],
    ) {
        let (octets, after_oct): (&[[u16; 8]], &[u16]) = bits.as_chunks::<8>();
        let (quads, rem): (&[[u16; 4]], &[u16]) = after_oct.as_chunks::<4>();
        // SAFETY: Caller guarantees all bit indices and `word_off + 4 <= wpp` are in bounds.
        unsafe {
            for oct in octets {
                Self::neon_csa_add_8(
                    acc,
                    [
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[0]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[1]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[2]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[3]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[4]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[5]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[6]) * wpp + word_off),
                        )),
                        vreinterpretq_u64_u32(vld1q_u32(
                            words_ptr.add(usize::from(oct[7]) * wpp + word_off),
                        )),
                    ],
                );
            }
            for quad in quads {
                let a0: uint64x2_t = vreinterpretq_u64_u32(vld1q_u32(
                    words_ptr.add(usize::from(quad[0]) * wpp + word_off),
                ));
                let a1: uint64x2_t = vreinterpretq_u64_u32(vld1q_u32(
                    words_ptr.add(usize::from(quad[1]) * wpp + word_off),
                ));
                let a2: uint64x2_t = vreinterpretq_u64_u32(vld1q_u32(
                    words_ptr.add(usize::from(quad[2]) * wpp + word_off),
                ));
                let a3: uint64x2_t = vreinterpretq_u64_u32(vld1q_u32(
                    words_ptr.add(usize::from(quad[3]) * wpp + word_off),
                ));
                Self::neon_csa_add_4(acc, a0, a1, a2, a3);
            }
            for &bit in rem {
                Self::neon_csa_add_1(
                    acc,
                    vreinterpretq_u64_u32(vld1q_u32(
                        words_ptr.add(usize::from(bit) * wpp + word_off),
                    )),
                );
            }
        }
    }

    /// Builds the 6 bit-replicated threshold masks for the 6-plane vertical SWAR adder.
    ///
    /// # Arguments
    ///
    /// - `u32` - Inclusive minimum overlap threshold (`1..=63`).
    ///
    /// # Returns
    ///
    /// - `[u64; 6]` - Bit-replicated masks for planes `0..6`.
    #[inline(always)]
    fn make_fast_masks(thr: u32) -> [u64; 6] {
        [
            0_u64.wrapping_sub(u64::from(thr & 1)),
            0_u64.wrapping_sub(u64::from((thr >> 1) & 1)),
            0_u64.wrapping_sub(u64::from((thr >> 2) & 1)),
            0_u64.wrapping_sub(u64::from((thr >> 3) & 1)),
            0_u64.wrapping_sub(u64::from((thr >> 4) & 1)),
            0_u64.wrapping_sub(u64::from((thr >> 5) & 1)),
        ]
    }

    /// Computes a mathematically sound upper-bound early-exit split `(split_idx, pow2_shift)`.
    ///
    /// After accumulating `split_idx` planes, any lane whose partial score is `< (1 << pow2_shift)`
    /// satisfies `partial_score + remaining_planes < eff_thr` and can never meet `eff_thr`.
    /// Returns `(q_len, 0)` when early-exit pruning is inactive.
    ///
    /// # Arguments
    ///
    /// - `usize` - Total active bit count of the query (`<= 63`).
    /// - `u32` - Current effective minimum overlap threshold.
    ///
    /// # Returns
    ///
    /// - `(usize, u32)` - `(checkpoint_plane_count, min_needed_pow2_shift)` (`0` = disabled).
    #[inline(always)]
    fn compute_prune_plan(q_len: usize, eff_thr: u32) -> (usize, u32) {
        if eff_thr < SWAR_PRUNE_MIN_THR {
            return (q_len, 0);
        }
        let shift: u32 = if eff_thr >= SWAR_PRUNE_HIGH_THR { 3 } else { 2 };
        let rem_max: usize = (eff_thr as usize) - (1usize << shift);
        let split_raw: usize = q_len.saturating_sub(rem_max);
        let split: usize = (split_raw + 3) & !3;
        if q_len.saturating_sub(split) >= SWAR_PRUNE_MIN_REM {
            (split, shift)
        } else {
            (q_len, 0)
        }
    }

    /// Raises a query's effective minimum overlap threshold once at least `k` earlier-ID hits exist.
    ///
    /// Because doc-tiles are evaluated in strictly ascending `id` order and ties break by ascending `id`,
    /// once `k` hits with overlap `>= s` exist in earlier tiles, no future document with overlap `<= s`
    /// can enter the top-`k`, raising the threshold strictly to `s + 1`.
    ///
    /// # Arguments
    ///
    /// - `&[BitOverlap]` - Hits collected so far in ascending `id` order.
    /// - `usize` - Requested top-k cap (`>= 1`).
    /// - `u32` - Current effective minimum overlap threshold.
    /// - `u32` - Maximum overlap observed so far for this query.
    ///
    /// # Returns
    ///
    /// - `u32` - Updated effective minimum overlap threshold (`>= cur_thr`).
    #[inline]
    fn raise_top_k_threshold(hits: &[BitOverlap], k: usize, cur_thr: u32, max_ov: u32) -> u32 {
        if hits.len() < k {
            return cur_thr;
        }
        let mut hist: [usize; 64] = [0; 64];
        for hit in hits {
            hist[(hit.get_overlap() as usize).min(63)] += 1;
        }
        let mut seen: usize = 0;
        let mut ov: usize = (max_ov as usize).min(63);
        let floor: usize = cur_thr as usize;
        while ov >= floor {
            seen += hist[ov];
            if seen >= k {
                return (ov as u32) + 1;
            }
            ov -= 1;
        }
        cur_thr
    }

    /// Builds a compact ascending-order active-plane remapping for GotoBLAS 2D tile packing.
    ///
    /// Sorting `active_planes` in ascending order guarantees strictly monotonic memory streaming
    /// during per-tile packing, maximizing hardware prefetcher accuracy and minimizing DTLB misses.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Full batch of query sparse representations.
    /// - `&[usize]` - Eligible fast query indices.
    ///
    /// # Returns
    ///
    /// - `(Vec<u16>, Vec<u16>, Vec<(usize, usize)>)` - `(active_planes, remapped_query_bits, per_query_ranges)`.
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
    fn build_packed_query_remap(
        &self,
        queries: &[&Sdr],
        q_indices: &[usize],
    ) -> (Vec<u16>, Vec<u16>, Vec<(usize, usize)>) {
        let planes: usize = usize::from(self.get_width());
        let mut used: Vec<bool> = vec![false; planes];
        for &q_idx in q_indices {
            for &bit in queries[q_idx].get_bits().as_slice() {
                used[usize::from(bit)] = true;
            }
        }
        let mut remap: Vec<u16> = vec![u16::MAX; planes];
        let mut active_planes: Vec<u16> = Vec::with_capacity(planes);
        for (bit_idx, &is_used) in used.iter().enumerate() {
            if is_used {
                remap[bit_idx] = active_planes.len() as u16;
                active_planes.push(bit_idx as u16);
            }
        }
        let mut q_remapped: Vec<u16> = Vec::with_capacity(q_indices.len() * 32);
        let mut q_ranges: Vec<(usize, usize)> = Vec::with_capacity(q_indices.len());
        for &q_idx in q_indices {
            let start: usize = q_remapped.len();
            for &bit in queries[q_idx].get_bits().as_slice() {
                q_remapped.push(remap[usize::from(bit)]);
            }
            q_ranges.push((start, q_remapped.len()));
        }
        (active_planes, q_remapped, q_ranges)
    }

    /// Greedily pairs remapped queries by maximum shared bit-plane overlap and chains consecutive pairs into 4-query locality clusters using an O(Q * k) flat CSR inverted index.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of active compact bit-planes.
    /// - `&[u16]` - Flat remapped query bit indices (each query slice strictly ascending).
    /// - `&[(usize, usize)]` - Per-query `(start, end)` ranges within `q_remapped`.
    ///
    /// # Returns
    ///
    /// - `JaccardPairPlan` - Flat shared/unique bit buffer and pair descriptors `(slot_a, slot_b_or_max, s_start, s_len, ua_start, ua_len, ub_start, ub_len)`.
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
    fn build_packed_jaccard_pairs(
        active_count: usize,
        q_remapped: &[u16],
        q_ranges: &[(usize, usize)],
    ) -> JaccardPairPlan {
        let num_q: usize = q_ranges.len();
        let mut offsets: Vec<u32> = vec![0; active_count + 1];
        for &bit in q_remapped {
            offsets[usize::from(bit) + 1] += 1;
        }
        let mut acc: u32 = 0;
        for slot in &mut offsets {
            acc += *slot;
            *slot = acc;
        }
        let mut cursors: Vec<u32> = offsets[..active_count].to_vec();
        let mut postings: Vec<u32> = vec![0; q_remapped.len()];
        for (slot_idx, &(start, end)) in q_ranges.iter().enumerate() {
            let slot_u32: u32 = slot_idx as u32;
            for &bit in &q_remapped[start..end] {
                let p: usize = usize::from(bit);
                let dst: usize = cursors[p] as usize;
                postings[dst] = slot_u32;
                cursors[p] = (dst + 1) as u32;
            }
        }
        let mut paired: Vec<bool> = vec![false; num_q];
        let mut ov_counts: Vec<u8> = vec![0; num_q];
        let mut touched: Vec<usize> = Vec::with_capacity(num_q);
        let mut pair_bits: Vec<u16> = Vec::with_capacity(q_remapped.len());
        let mut pairs: Vec<JaccardPairDesc> = Vec::with_capacity(num_q.div_ceil(2));
        let mut next_scan: usize = 0;
        let mut next_seed: usize = usize::MAX;
        loop {
            let slot_a: usize = if next_seed != usize::MAX {
                next_seed
            } else {
                while next_scan < num_q && paired[next_scan] {
                    next_scan += 1;
                }
                if next_scan >= num_q {
                    break;
                }
                let chosen: usize = next_scan;
                next_scan += 1;
                chosen
            };
            paired[slot_a] = true;
            let (a_start, a_end): (usize, usize) = q_ranges[slot_a];
            let a_bits: &[u16] = &q_remapped[a_start..a_end];
            for &bit in a_bits {
                let p: usize = usize::from(bit);
                let p_start: usize = offsets[p] as usize;
                let p_end: usize = offsets[p + 1] as usize;
                for &cand_u32 in &postings[p_start..p_end] {
                    let cand: usize = cand_u32 as usize;
                    if !paired[cand] {
                        let prev: u8 = ov_counts[cand];
                        if prev == 0 {
                            touched.push(cand);
                        }
                        ov_counts[cand] = prev.saturating_add(1);
                    }
                }
            }
            let mut best_b: usize = usize::MAX;
            let mut best_ov: usize = 0;
            let mut second_b: usize = usize::MAX;
            let mut second_ov: usize = 0;
            for &cand in &touched {
                let c: usize = usize::from(ov_counts[cand]);
                ov_counts[cand] = 0;
                if c > best_ov || (c == best_ov && cand < best_b) {
                    second_ov = best_ov;
                    second_b = best_b;
                    best_ov = c;
                    best_b = cand;
                } else if c > second_ov || (c == second_ov && cand < second_b) {
                    second_ov = c;
                    second_b = cand;
                }
            }
            touched.clear();
            if best_ov >= SWAR_JACCARD_PAIR_MIN_SHARED {
                paired[best_b] = true;
                next_seed = second_b;
                let (b_start, b_end): (usize, usize) = q_ranges[best_b];
                let b_bits: &[u16] = &q_remapped[b_start..b_end];
                let mut s_tmp: [u16; 64] = [0; 64];
                let mut ua_tmp: [u16; 64] = [0; 64];
                let mut ub_tmp: [u16; 64] = [0; 64];
                let mut s_len: usize = 0;
                let mut ua_len: usize = 0;
                let mut ub_len: usize = 0;
                let mut ia: usize = 0;
                let mut ib: usize = 0;
                while ia < a_bits.len() && ib < b_bits.len() {
                    let va: u16 = a_bits[ia];
                    let vb: u16 = b_bits[ib];
                    if va == vb {
                        s_tmp[s_len] = va;
                        s_len += 1;
                        ia += 1;
                        ib += 1;
                    } else if va < vb {
                        ua_tmp[ua_len] = va;
                        ua_len += 1;
                        ia += 1;
                    } else {
                        ub_tmp[ub_len] = vb;
                        ub_len += 1;
                        ib += 1;
                    }
                }
                while ia < a_bits.len() {
                    ua_tmp[ua_len] = a_bits[ia];
                    ua_len += 1;
                    ia += 1;
                }
                while ib < b_bits.len() {
                    ub_tmp[ub_len] = b_bits[ib];
                    ub_len += 1;
                    ib += 1;
                }
                let s_off: usize = pair_bits.len();
                pair_bits.extend_from_slice(&s_tmp[..s_len]);
                let ua_off: usize = pair_bits.len();
                pair_bits.extend_from_slice(&ua_tmp[..ua_len]);
                let ub_off: usize = pair_bits.len();
                pair_bits.extend_from_slice(&ub_tmp[..ub_len]);
                pairs.push((slot_a, best_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len));
            } else {
                next_seed = best_b;
                pairs.push((slot_a, usize::MAX, 0, 0, a_start, a_end - a_start, 0, 0));
            }
        }
        (pair_bits, pairs)
    }

    /// Returns whether any lane in `acc` has a vertical count `>= (1 << shift)` (`shift` in `{2, 3}`).
    ///
    /// # Arguments
    ///
    /// - `&[uint64x2_t; 6]` - 6-plane NEON vertical accumulator.
    /// - `u32` - Power-of-two plane shift (`2` for `>= 4`, `3` for `>= 8`).
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Non-zero bitmask iff at least one lane reaches `1 << shift`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_ge_pow2_mask(acc: &[uint64x2_t; 6], shift: u32) -> uint64x2_t {
        // SAFETY: Pure NEON register operations on little-endian aarch64.
        unsafe {
            let hi: uint64x2_t = vorrq_u64(vorrq_u64(acc[3], acc[4]), acc[5]);
            if shift == 2 {
                vorrq_u64(acc[2], hi)
            } else {
                hi
            }
        }
    }

    /// Computes a 3:2 carry-save adder `(sum, carry)` across three 128-lane NEON vectors using `veor3q_u64` when ARMv8.2 `sha3` is available.
    ///
    /// # Arguments
    ///
    /// - `uint64x2_t` - First 128-lane vector.
    /// - `uint64x2_t` - Second 128-lane vector.
    /// - `uint64x2_t` - Third 128-lane vector.
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - `(a ^ b ^ c, majority(a, b, c))`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa3(a: uint64x2_t, b: uint64x2_t, c: uint64x2_t) -> (uint64x2_t, uint64x2_t) {
        // SAFETY: Pure NEON (and ARMv8.2 `sha3` when enabled) register arithmetic on little-endian aarch64.
        unsafe {
            let ab: uint64x2_t = veorq_u64(a, b);
            #[cfg(target_feature = "sha3")]
            let sum: uint64x2_t = veor3q_u64(a, b, c);
            #[cfg(not(target_feature = "sha3"))]
            let sum: uint64x2_t = veorq_u64(ab, c);
            (sum, vbslq_u64(ab, c, a))
        }
    }

    /// Advances a 5-plane NEON vertical accumulator (sums `<= 31`) by four loaded 128-lane bit-plane vectors.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 5]` - 5-plane NEON vertical accumulator.
    /// - `uint64x2_t` - First 128-lane bit-plane vector.
    /// - `uint64x2_t` - Second 128-lane bit-plane vector.
    /// - `uint64x2_t` - Third 128-lane bit-plane vector.
    /// - `uint64x2_t` - Fourth 128-lane bit-plane vector.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_add_4(
        acc: &mut [uint64x2_t; 5],
        w0: uint64x2_t,
        w1: uint64x2_t,
        w2: uint64x2_t,
        w3: uint64x2_t,
    ) {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let ab0: uint64x2_t = veorq_u64(acc[0], w0);
            let s0: uint64x2_t = veorq_u64(ab0, w1);
            let k1_a: uint64x2_t = vbslq_u64(ab0, w1, acc[0]);
            let ab1: uint64x2_t = veorq_u64(s0, w2);
            acc[0] = veorq_u64(ab1, w3);
            let k1_b: uint64x2_t = vbslq_u64(ab1, w3, s0);
            let ab2: uint64x2_t = veorq_u64(acc[1], k1_a);
            let k2: uint64x2_t = vbslq_u64(ab2, k1_b, acc[1]);
            acc[1] = veorq_u64(ab2, k1_b);
            let k3: uint64x2_t = vandq_u64(acc[2], k2);
            acc[2] = veorq_u64(acc[2], k2);
            let k4: uint64x2_t = vandq_u64(acc[3], k3);
            acc[3] = veorq_u64(acc[3], k3);
            acc[4] = veorq_u64(acc[4], k4);
        }
    }

    /// Advances a 5-plane NEON vertical accumulator (sums `<= 31`) by one loaded 128-lane bit-plane vector.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 5]` - 5-plane NEON vertical accumulator.
    /// - `uint64x2_t` - Loaded 128-lane bit-plane vector.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_add_1(acc: &mut [uint64x2_t; 5], w: uint64x2_t) {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let k0: uint64x2_t = vandq_u64(acc[0], w);
            acc[0] = veorq_u64(acc[0], w);
            let k1: uint64x2_t = vandq_u64(acc[1], k0);
            acc[1] = veorq_u64(acc[1], k0);
            let k2: uint64x2_t = vandq_u64(acc[2], k1);
            acc[2] = veorq_u64(acc[2], k1);
            let k3: uint64x2_t = vandq_u64(acc[3], k2);
            acc[3] = veorq_u64(acc[3], k2);
            acc[4] = veorq_u64(acc[4], k3);
        }
    }

    /// Computes a specialized branchless NEON `>= thr` mask in 2-5 ops for common small thresholds `1..=8`.
    ///
    /// # Arguments
    ///
    /// - `&[uint64x2_t; 6]` - 6-plane vertical accumulator.
    /// - `u32` - Effective inclusive overlap threshold (`1..=63`).
    /// - `&[u64; 6]` - Precomputed bit-replicated threshold masks used when `thr > 8`.
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - 128-lane bitmask of lanes meeting or exceeding `thr`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_threshold_ge_fast(
        acc: &[uint64x2_t; 6],
        thr: u32,
        masks: &[u64; 6],
    ) -> uint64x2_t {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let hi3: uint64x2_t = vorrq_u64(vorrq_u64(acc[3], acc[4]), acc[5]);
            match thr {
                1 => vorrq_u64(vorrq_u64(vorrq_u64(acc[0], acc[1]), acc[2]), hi3),
                2 => vorrq_u64(vorrq_u64(acc[1], acc[2]), hi3),
                3 => vorrq_u64(vorrq_u64(vandq_u64(acc[0], acc[1]), acc[2]), hi3),
                4 => vorrq_u64(acc[2], hi3),
                5 => vorrq_u64(vandq_u64(vorrq_u64(acc[0], acc[1]), acc[2]), hi3),
                6 => vorrq_u64(vandq_u64(acc[1], acc[2]), hi3),
                7 => vorrq_u64(vandq_u64(vandq_u64(acc[0], acc[1]), acc[2]), hi3),
                8 => hi3,
                _ => {
                    let ones: uint64x2_t = vdupq_n_u64(u64::MAX);
                    let vmasks: [uint64x2_t; 6] = [
                        vdupq_n_u64(masks[0]),
                        vdupq_n_u64(masks[1]),
                        vdupq_n_u64(masks[2]),
                        vdupq_n_u64(masks[3]),
                        vdupq_n_u64(masks[4]),
                        vdupq_n_u64(masks[5]),
                    ];
                    Self::neon_threshold_ge(acc, &vmasks, ones)
                }
            }
        }
    }

    /// Loads two contiguous 128-lane bit-plane vectors (`32B` = `256` docs) from a `32B`-per-plane L1D sub-tile using a pre-scaled byte offset (`ldp qN, qM, [x0]`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base pointer.
    /// - `usize` - Pre-scaled byte offset (`compact_idx << 5`).
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - Pair of 128-lane bit-plane vectors for consecutive blocks `(b0, b1)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_load_packed32(base: *const u8, byte_off: usize) -> (uint64x2_t, uint64x2_t) {
        // SAFETY: Caller guarantees `byte_off + 32` stays within the packed `32B`-per-plane sub-tile.
        unsafe {
            let p: *const u32 = base.add(byte_off).cast::<u32>();
            (
                vreinterpretq_u64_u32(vld1q_u32(p)),
                vreinterpretq_u64_u32(vld1q_u32(p.add(4))),
            )
        }
    }

    /// Initializes two 3-plane NEON vertical accumulators (`sums <= 7`) from `2..=7` shared planes in a `32B`-per-plane sub-tile.
    ///
    /// Keeps the shared prefix in just 6 NEON registers (`base0[3], base1[3]`), leaving 26 NEON registers free for zero-spill 2-block evaluation.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base pointer.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets (`2 <= len <= 7`).
    /// - `uint64x2_t` - Zero vector.
    ///
    /// # Returns
    ///
    /// - `([uint64x2_t; 3], [uint64x2_t; 3])` - Populated 3-plane vertical accumulators for blocks `(b0, b1)`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_init_pair3_packed32_u16(
        base: *const u8,
        offs: &[u16],
        zero: uint64x2_t,
    ) -> ([uint64x2_t; 3], [uint64x2_t; 3]) {
        let len: usize = offs.len();
        // SAFETY: Caller guarantees `2 <= len <= 7` and every `off + 32` stays in bounds.
        unsafe {
            let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(offs[0]));
            let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(offs[1]));
            if len == 2 {
                return (
                    [veorq_u64(w0a, w1a), vandq_u64(w0a, w1a), zero],
                    [veorq_u64(w0b, w1b), vandq_u64(w0b, w1b), zero],
                );
            }
            let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(offs[2]));
            let ab0: uint64x2_t = veorq_u64(w0a, w1a);
            let mut a0: uint64x2_t = veorq_u64(ab0, w2a);
            let mut a1: uint64x2_t = vbslq_u64(ab0, w2a, w0a);
            let mut a2: uint64x2_t = zero;
            let bb0: uint64x2_t = veorq_u64(w0b, w1b);
            let mut b0: uint64x2_t = veorq_u64(bb0, w2b);
            let mut b1: uint64x2_t = vbslq_u64(bb0, w2b, w0b);
            let mut b2: uint64x2_t = zero;
            if len == 3 {
                return ([a0, a1, zero], [b0, b1, zero]);
            }
            let mut idx: usize = 3;
            while idx + 2 <= len {
                let (xa, xb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(offs[idx]));
                let (ya, yb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(offs[idx + 1]));
                let ta: uint64x2_t = veorq_u64(a0, xa);
                let ca: uint64x2_t = vbslq_u64(ta, ya, a0);
                a0 = veorq_u64(ta, ya);
                let ka: uint64x2_t = vandq_u64(a1, ca);
                a1 = veorq_u64(a1, ca);
                a2 = veorq_u64(a2, ka);
                let tb: uint64x2_t = veorq_u64(b0, xb);
                let cb: uint64x2_t = vbslq_u64(tb, yb, b0);
                b0 = veorq_u64(tb, yb);
                let kb: uint64x2_t = vandq_u64(b1, cb);
                b1 = veorq_u64(b1, cb);
                b2 = veorq_u64(b2, kb);
                idx += 2;
            }
            if idx < len {
                let (xa, xb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(offs[idx]));
                let ca: uint64x2_t = vandq_u64(a0, xa);
                a0 = veorq_u64(a0, xa);
                let ka: uint64x2_t = vandq_u64(a1, ca);
                a1 = veorq_u64(a1, ca);
                a2 = veorq_u64(a2, ka);
                let cb: uint64x2_t = vandq_u64(b0, xb);
                b0 = veorq_u64(b0, xb);
                let kb: uint64x2_t = vandq_u64(b1, cb);
                b1 = veorq_u64(b1, cb);
                b2 = veorq_u64(b2, kb);
            }
            ([a0, a1, a2], [b0, b1, b2])
        }
    }

    /// Accumulates eight pre-scaled `u16` byte offsets into a pair of 5-plane NEON accumulators using streaming `ldp` + Harley-Seal 8-input CSA.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base pointer.
    /// - `&[u16; 8]` - Eight pre-scaled `u16` byte offsets (`compact_idx << 5`).
    /// - `&mut [uint64x2_t; 5]` - First 128-doc 5-plane accumulator.
    /// - `&mut [uint64x2_t; 5]` - Second 128-doc 5-plane accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa5_pair_add_8_packed32_u16(
        base: *const u8,
        oct: &[u16; 8],
        acc0: &mut [uint64x2_t; 5],
        acc1: &mut [uint64x2_t; 5],
    ) {
        // SAFETY: Caller guarantees every `off + 32` stays in bounds of `base`.
        unsafe {
            let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(oct[0]));
            let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(oct[1]));
            let (s0a, c0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc0[0], w0a, w1a);
            let (s0b, c0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc1[0], w0b, w1b);
            let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(oct[2]));
            let (w3a, w3b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(oct[3]));
            let (w4a, w4b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(oct[4]));
            let (s1a, c1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w2a, w3a, w4a);
            let (s1b, c1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w2b, w3b, w4b);
            let (w5a, w5b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(oct[5]));
            let (w6a, w6b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(oct[6]));
            let (w7a, w7b): (uint64x2_t, uint64x2_t) =
                Self::neon_load_packed32(base, usize::from(oct[7]));
            let (s2a, c2a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w5a, w6a, w7a);
            let (s2b, c2b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(w5b, w6b, w7b);
            let (a0, c3a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(s0a, s1a, s2a);
            acc0[0] = a0;
            let (t0a, d0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc0[1], c0a, c1a);
            let (a1, d1a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(t0a, c2a, c3a);
            acc0[1] = a1;
            let (a2, e0a): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc0[2], d0a, d1a);
            acc0[2] = a2;
            let k4a: uint64x2_t = vandq_u64(acc0[3], e0a);
            acc0[3] = veorq_u64(acc0[3], e0a);
            acc0[4] = veorq_u64(acc0[4], k4a);
            let (b0, c3b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(s0b, s1b, s2b);
            acc1[0] = b0;
            let (t0b, d0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc1[1], c0b, c1b);
            let (b1, d1b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(t0b, c2b, c3b);
            acc1[1] = b1;
            let (b2, e0b): (uint64x2_t, uint64x2_t) = Self::neon_csa3(acc1[2], d0b, d1b);
            acc1[2] = b2;
            let k4b: uint64x2_t = vandq_u64(acc1[3], e0b);
            acc1[3] = veorq_u64(acc1[3], e0b);
            acc1[4] = veorq_u64(acc1[4], k4b);
        }
    }

    /// Accumulates pre-scaled `u16` byte offsets into a pair of 5-plane NEON accumulators (`sums <= 31`) from a `32B`-per-plane sub-tile.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base pointer.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets.
    /// - `&mut [uint64x2_t; 5]` - First 128-doc 5-plane accumulator.
    /// - `&mut [uint64x2_t; 5]` - Second 128-doc 5-plane accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_pair5_packed32_u16(
        base: *const u8,
        offs: &[u16],
        acc0: &mut [uint64x2_t; 5],
        acc1: &mut [uint64x2_t; 5],
    ) {
        let (octets, after_oct): (&[[u16; 8]], &[u16]) = offs.as_chunks::<8>();
        let (quads, rem): (&[[u16; 4]], &[u16]) = after_oct.as_chunks::<4>();
        // SAFETY: Caller guarantees every `off + 32` stays in bounds of `base`.
        unsafe {
            for oct in octets {
                Self::neon_csa5_pair_add_8_packed32_u16(base, oct, acc0, acc1);
            }
            for quad in quads {
                let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(quad[0]));
                let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(quad[1]));
                let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(quad[2]));
                let (w3a, w3b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(quad[3]));
                Self::neon_csa5_add_4(acc0, w0a, w1a, w2a, w3a);
                Self::neon_csa5_add_4(acc1, w0b, w1b, w2b, w3b);
            }
            for &off in rem {
                let (wa, wb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(off));
                Self::neon_csa5_add_1(acc0, wa);
                Self::neon_csa5_add_1(acc1, wb);
            }
        }
    }

    /// Accumulates pre-scaled `u16` byte offsets into a pair of 6-plane NEON accumulators from a `32B`-per-plane sub-tile.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base pointer.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets.
    /// - `&mut [uint64x2_t; 6]` - First 128-doc 6-plane accumulator.
    /// - `&mut [uint64x2_t; 6]` - Second 128-doc 6-plane accumulator.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_accum_pair6_packed32_u16(
        base: *const u8,
        offs: &[u16],
        acc0: &mut [uint64x2_t; 6],
        acc1: &mut [uint64x2_t; 6],
    ) {
        let (quads, rem): (&[[u16; 4]], &[u16]) = offs.as_chunks::<4>();
        // SAFETY: Caller guarantees every `off + 32` stays in bounds of `base`.
        unsafe {
            for quad in quads {
                let (w0a, w0b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(quad[0]));
                let (w1a, w1b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(quad[1]));
                let (w2a, w2b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(quad[2]));
                let (w3a, w3b): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(quad[3]));
                Self::neon_csa_add_4(acc0, w0a, w1a, w2a, w3a);
                Self::neon_csa_add_4(acc1, w0b, w1b, w2b, w3b);
            }
            for &off in rem {
                let (wa, wb): (uint64x2_t, uint64x2_t) =
                    Self::neon_load_packed32(base, usize::from(off));
                Self::neon_csa_add_1(acc0, wa);
                Self::neon_csa_add_1(acc1, wb);
            }
        }
    }

    /// Evaluates one Jaccard-paired query `(q_a, q_b)` over TWO consecutive 128-doc blocks (`256` docs) using pre-scaled `u16` byte offsets (`active_count <= 2048`), `ldp` loads, and a 6-register 3-plane shared prefix.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base pointer (`active_count <= 2048`).
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for the 256-doc pair.
    /// - `(&[u16], &[u16], &[u16])` - Pre-scaled `u16` byte offsets `(shared, unique_a, unique_b)` with `shared.len() <= 31`.
    /// - `(QueryThrMask<'_>, QueryThrMask<'_>)` - Threshold and mask pairs for `(q_a, q_b)`.
    /// - `(&mut Vec<BitOverlap>, &mut u32)` - Hit collector and running max overlap for `q_a`.
    /// - `(&mut Vec<BitOverlap>, &mut u32)` - Hit collector and running max overlap for `q_b`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn eval_swar_2q_pair5_packed32_u16_neon(
        base: *const u8,
        doc_cap: (usize, usize),
        bit_offs: (&[u16], &[u16], &[u16]),
        thrs: (QueryThrMask<'_>, QueryThrMask<'_>),
        out_a: (&mut Vec<BitOverlap>, &mut u32),
        out_b: (&mut Vec<BitOverlap>, &mut u32),
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        let (shared, ua, ub): (&[u16], &[u16], &[u16]) = bit_offs;
        let ((thr_a, masks_a), (thr_b, masks_b)): (QueryThrMask<'_>, QueryThrMask<'_>) = thrs;
        let (hits_a, max_a): (&mut Vec<BitOverlap>, &mut u32) = out_a;
        let (hits_b, max_b): (&mut Vec<BitOverlap>, &mut u32) = out_b;
        let s_len: usize = shared.len();
        let safe_a: usize = (31usize - s_len).min(ua.len());
        let safe_b: usize = (31usize - s_len).min(ub.len());
        let oct_a: usize = (safe_a / 8) * 8;
        let oct_b: usize = (safe_b / 8) * 8;
        // SAFETY: NEON is baseline on little-endian aarch64 and every pre-scaled `u16` offset stays within `base`.
        unsafe {
            let zero: uint64x2_t = vdupq_n_u64(0);
            let (mut a0, mut a1, b0_init, b1_init): (
                [uint64x2_t; 5],
                [uint64x2_t; 5],
                [uint64x2_t; 5],
                [uint64x2_t; 5],
            ) = if s_len <= 7 {
                let (s0, s1): ([uint64x2_t; 3], [uint64x2_t; 3]) =
                    Self::neon_init_pair3_packed32_u16(base, shared, zero);
                let init0: [uint64x2_t; 5] = [s0[0], s0[1], s0[2], zero, zero];
                let init1: [uint64x2_t; 5] = [s1[0], s1[1], s1[2], zero, zero];
                (init0, init1, init0, init1)
            } else {
                let mut s0: [uint64x2_t; 5] = [zero; 5];
                let mut s1: [uint64x2_t; 5] = [zero; 5];
                Self::neon_accum_pair5_packed32_u16(base, shared, &mut s0, &mut s1);
                (s0, s1, s0, s1)
            };
            let (acc_a0, acc_a1): ([uint64x2_t; 6], [uint64x2_t; 6]) = if s_len + ua.len() <= 31 {
                Self::neon_accum_pair5_packed32_u16(base, ua, &mut a0, &mut a1);
                (
                    [a0[0], a0[1], a0[2], a0[3], a0[4], zero],
                    [a1[0], a1[1], a1[2], a1[3], a1[4], zero],
                )
            } else {
                Self::neon_accum_pair5_packed32_u16(base, &ua[..oct_a], &mut a0, &mut a1);
                let mut f0: [uint64x2_t; 6] = [a0[0], a0[1], a0[2], a0[3], a0[4], zero];
                let mut f1: [uint64x2_t; 6] = [a1[0], a1[1], a1[2], a1[3], a1[4], zero];
                Self::neon_accum_pair6_packed32_u16(base, &ua[oct_a..], &mut f0, &mut f1);
                (f0, f1)
            };
            let ge_a0: uint64x2_t = Self::neon_threshold_ge_fast(&acc_a0, thr_a, masks_a);
            let ge_a1: uint64x2_t = Self::neon_threshold_ge_fast(&acc_a1, thr_a, masks_a);
            let any_a: uint64x2_t = vorrq_u64(ge_a0, ge_a1);
            if (vgetq_lane_u64(any_a, 0) | vgetq_lane_u64(any_a, 1)) != 0 {
                Self::neon_emit_block_hits(base_doc, cap, ge_a0, &acc_a0, hits_a, max_a);
                Self::neon_emit_block_hits(base_doc + 128, cap, ge_a1, &acc_a1, hits_a, max_a);
            }
            let mut b0: [uint64x2_t; 5] = b0_init;
            let mut b1: [uint64x2_t; 5] = b1_init;
            let (acc_b0, acc_b1): ([uint64x2_t; 6], [uint64x2_t; 6]) = if s_len + ub.len() <= 31 {
                Self::neon_accum_pair5_packed32_u16(base, ub, &mut b0, &mut b1);
                (
                    [b0[0], b0[1], b0[2], b0[3], b0[4], zero],
                    [b1[0], b1[1], b1[2], b1[3], b1[4], zero],
                )
            } else {
                Self::neon_accum_pair5_packed32_u16(base, &ub[..oct_b], &mut b0, &mut b1);
                let mut f0: [uint64x2_t; 6] = [b0[0], b0[1], b0[2], b0[3], b0[4], zero];
                let mut f1: [uint64x2_t; 6] = [b1[0], b1[1], b1[2], b1[3], b1[4], zero];
                Self::neon_accum_pair6_packed32_u16(base, &ub[oct_b..], &mut f0, &mut f1);
                (f0, f1)
            };
            let ge_b0: uint64x2_t = Self::neon_threshold_ge_fast(&acc_b0, thr_b, masks_b);
            let ge_b1: uint64x2_t = Self::neon_threshold_ge_fast(&acc_b1, thr_b, masks_b);
            let any_b: uint64x2_t = vorrq_u64(ge_b0, ge_b1);
            if (vgetq_lane_u64(any_b, 0) | vgetq_lane_u64(any_b, 1)) != 0 {
                Self::neon_emit_block_hits(base_doc, cap, ge_b0, &acc_b0, hits_b, max_b);
                Self::neon_emit_block_hits(base_doc + 128, cap, ge_b1, &acc_b1, hits_b, max_b);
            }
        }
    }

    /// Evaluates one single query over TWO consecutive 128-doc blocks (`256` docs) using pre-scaled `u16` byte offsets (`active_count <= 2048`) and optional upper-bound early-exit pruning.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base pointer (`active_count <= 2048`).
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for the 256-doc pair.
    /// - `&[u16]` - Pre-scaled `u16` byte offsets (`compact_idx << 5`).
    /// - `(u32, &[u64; 6])` - `(eff_thr, masks)` for fast threshold evaluation.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn eval_swar_single_packed32_u16_neon(
        base: *const u8,
        doc_cap: (usize, usize),
        q_offs: &[u16],
        thr_masks: (u32, &[u64; 6]),
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        let (thr, masks): (u32, &[u64; 6]) = thr_masks;
        let (split, prune_shift): (usize, u32) = prune_plan;
        // SAFETY: NEON is baseline on little-endian aarch64 and every pre-scaled `u16` offset stays within `base`.
        unsafe {
            let zero: uint64x2_t = vdupq_n_u64(0);
            let (acc0, acc1): ([uint64x2_t; 6], [uint64x2_t; 6]) = if prune_shift != 0 {
                let mut f0: [uint64x2_t; 6] = [zero; 6];
                let mut f1: [uint64x2_t; 6] = [zero; 6];
                Self::neon_accum_pair6_packed32_u16(base, &q_offs[..split], &mut f0, &mut f1);
                let alive: uint64x2_t = vorrq_u64(
                    Self::neon_ge_pow2_mask(&f0, prune_shift),
                    Self::neon_ge_pow2_mask(&f1, prune_shift),
                );
                if (vgetq_lane_u64(alive, 0) | vgetq_lane_u64(alive, 1)) == 0 {
                    return;
                }
                Self::neon_accum_pair6_packed32_u16(base, &q_offs[split..], &mut f0, &mut f1);
                (f0, f1)
            } else if q_offs.len() <= 31 {
                let mut a0: [uint64x2_t; 5] = [zero; 5];
                let mut a1: [uint64x2_t; 5] = [zero; 5];
                Self::neon_accum_pair5_packed32_u16(base, q_offs, &mut a0, &mut a1);
                (
                    [a0[0], a0[1], a0[2], a0[3], a0[4], zero],
                    [a1[0], a1[1], a1[2], a1[3], a1[4], zero],
                )
            } else {
                let mut a0: [uint64x2_t; 5] = [zero; 5];
                let mut a1: [uint64x2_t; 5] = [zero; 5];
                Self::neon_accum_pair5_packed32_u16(base, &q_offs[..24], &mut a0, &mut a1);
                let mut f0: [uint64x2_t; 6] = [a0[0], a0[1], a0[2], a0[3], a0[4], zero];
                let mut f1: [uint64x2_t; 6] = [a1[0], a1[1], a1[2], a1[3], a1[4], zero];
                Self::neon_accum_pair6_packed32_u16(base, &q_offs[24..], &mut f0, &mut f1);
                (f0, f1)
            };
            let ge0: uint64x2_t = Self::neon_threshold_ge_fast(&acc0, thr, masks);
            let ge1: uint64x2_t = Self::neon_threshold_ge_fast(&acc1, thr, masks);
            let any_hit: uint64x2_t = vorrq_u64(ge0, ge1);
            if (vgetq_lane_u64(any_hit, 0) | vgetq_lane_u64(any_hit, 1)) != 0 {
                Self::neon_emit_block_hits(base_doc, cap, ge0, &acc0, hits, max_ov);
                Self::neon_emit_block_hits(base_doc + 128, cap, ge1, &acc1, hits, max_ov);
            }
        }
    }

    /// Evaluates `[block_start..block_end)` 128-doc blocks from any plane buffer with zero-spill 2-block 8-input Harley-Seal CSA on little-endian ARM64.
    ///
    /// # Arguments
    ///
    /// - `(*const u32, usize, usize)` - `(words_ptr, row_stride_words, word_block_base)` addressing descriptor.
    /// - `(usize, usize, usize)` - `(block_start, block_end, item_capacity)` for 128-doc blocks.
    /// - `&[u16]` - Active query bit indices (`<= 63`).
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe fn eval_swar_fast_neon_raw(
        plane_buf: (*const u32, usize, usize),
        block_cap: (usize, usize, usize),
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (words_ptr, row_stride, word_block_base): (*const u32, usize, usize) = plane_buf;
        let (block_start, block_end, cap): (usize, usize, usize) = block_cap;
        let (split, prune_shift): (usize, u32) = prune_plan;
        // SAFETY: NEON is baseline on little-endian aarch64 and all row offsets stay within `words_ptr`.
        unsafe {
            let zero: uint64x2_t = vdupq_n_u64(0);
            let mut block_idx: usize = block_start;
            while block_idx + 2 <= block_end {
                let word_off: usize = (block_idx - word_block_base) * 4;
                let base_doc: usize = block_idx * 128;
                let (mut acc0, mut acc1): ([uint64x2_t; 6], [uint64x2_t; 6]) = if prune_shift != 0 {
                    let (mut a0, mut a1): ([uint64x2_t; 6], [uint64x2_t; 6]) =
                        Self::neon_accum_pair_bits_fresh(
                            words_ptr,
                            row_stride,
                            word_off,
                            &q_bits[..split],
                            zero,
                        );
                    let alive: uint64x2_t = vorrq_u64(
                        Self::neon_ge_pow2_mask(&a0, prune_shift),
                        Self::neon_ge_pow2_mask(&a1, prune_shift),
                    );
                    if (vgetq_lane_u64(alive, 0) | vgetq_lane_u64(alive, 1)) == 0 {
                        block_idx += 2;
                        continue;
                    }
                    Self::neon_accum_pair_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[split..],
                        &mut a0,
                        &mut a1,
                    );
                    (a0, a1)
                } else {
                    Self::neon_accum_pair_bits_fresh(words_ptr, row_stride, word_off, q_bits, zero)
                };
                let ones: uint64x2_t = vdupq_n_u64(u64::MAX);
                let vmasks: [uint64x2_t; 6] = [
                    vdupq_n_u64(masks[0]),
                    vdupq_n_u64(masks[1]),
                    vdupq_n_u64(masks[2]),
                    vdupq_n_u64(masks[3]),
                    vdupq_n_u64(masks[4]),
                    vdupq_n_u64(masks[5]),
                ];
                let ge0: uint64x2_t = Self::neon_threshold_ge(&acc0, &vmasks, ones);
                let ge1: uint64x2_t = Self::neon_threshold_ge(&acc1, &vmasks, ones);
                let any_hit: uint64x2_t = vorrq_u64(ge0, ge1);
                if (vgetq_lane_u64(any_hit, 0) | vgetq_lane_u64(any_hit, 1)) != 0 {
                    Self::neon_emit_block_hits(base_doc, cap, ge0, &acc0, hits, max_ov);
                    Self::neon_emit_block_hits(base_doc + 128, cap, ge1, &acc1, hits, max_ov);
                }
                let _: &mut [uint64x2_t; 6] = &mut acc0;
                let _: &mut [uint64x2_t; 6] = &mut acc1;
                block_idx += 2;
            }
            if block_idx < block_end {
                let word_off: usize = (block_idx - word_block_base) * 4;
                let base_doc: usize = block_idx * 128;
                let mut acc: [uint64x2_t; 6] = [zero; 6];
                Self::neon_accum_single_bits(words_ptr, row_stride, word_off, q_bits, &mut acc);
                let ones: uint64x2_t = vdupq_n_u64(u64::MAX);
                let vmasks: [uint64x2_t; 6] = [
                    vdupq_n_u64(masks[0]),
                    vdupq_n_u64(masks[1]),
                    vdupq_n_u64(masks[2]),
                    vdupq_n_u64(masks[3]),
                    vdupq_n_u64(masks[4]),
                    vdupq_n_u64(masks[5]),
                ];
                let ge: uint64x2_t = Self::neon_threshold_ge(&acc, &vmasks, ones);
                if (vgetq_lane_u64(ge, 0) | vgetq_lane_u64(ge, 1)) != 0 {
                    Self::neon_emit_block_hits(base_doc, cap, ge, &acc, hits, max_ov);
                }
            }
        }
    }

    /// Evaluates `[block_start..block_end)` 128-doc blocks on little-endian ARM64 using NEON Harley-Seal 3:2 CSA vertical adders.
    ///
    /// # Arguments
    ///
    /// - `(usize, usize)` - Inclusive start and exclusive end 128-doc block indices (`block_end * 4 <= wpp`).
    /// - `&[u16]` - Active query bit indices (`<= 63`).
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe fn eval_swar_fast_neon(
        &self,
        block_range: (usize, usize),
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (block_start, block_end): (usize, usize) = block_range;
        unsafe {
            Self::eval_swar_fast_neon_raw(
                (self.get_words().as_ptr(), self.get_words_per_plane(), 0),
                (block_start, block_end, self.get_item_capacity()),
                q_bits,
                masks,
                prune_plan,
                hits,
                max_ov,
            );
        }
    }

    /// Evaluates a group of `2..=16` correlated queries over `block_range` amortizing shared bit-plane loads and CSA sums in NEON registers.
    ///
    /// # Arguments
    ///
    /// - `(usize, usize)` - Inclusive start and exclusive end 128-doc block indices (`block_end * 4 <= wpp`).
    /// - `(&[u16], *const [u16; 64], &[u8])` - Shared bit-plane slice paired with per-query residual buffer pointer and lengths.
    /// - `&[usize]` - Query indices into `out` matching the residual buffers.
    /// - `&[u64; 6]` - Bit-replicated threshold masks.
    /// - `&mut [Vec<BitOverlap>]` - Destination batch hit lists.
    /// - `&mut [u32]` - Per-query running maximum overlap slice matching `q_indices`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe fn eval_swar_fast_neon_shared(
        &self,
        block_range: (usize, usize),
        bits_plan: (&[u16], *const [u16; 64], &[u8]),
        q_indices: &[usize],
        masks: &[u64; 6],
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) {
        let (block_start, block_end): (usize, usize) = block_range;
        let (shared_bits, unique_ptr, unique_lens): (&[u16], *const [u16; 64], &[u8]) = bits_plan;
        let wpp: usize = self.get_words_per_plane();
        let cap: usize = self.get_item_capacity();
        let words_ptr: *const u32 = self.get_words().as_ptr();
        // SAFETY: NEON is baseline on little-endian aarch64 and all row offsets stay within `words`.
        unsafe {
            let vmasks: [uint64x2_t; 6] = [
                vdupq_n_u64(masks[0]),
                vdupq_n_u64(masks[1]),
                vdupq_n_u64(masks[2]),
                vdupq_n_u64(masks[3]),
                vdupq_n_u64(masks[4]),
                vdupq_n_u64(masks[5]),
            ];
            let zero: uint64x2_t = vdupq_n_u64(0);
            let ones: uint64x2_t = vdupq_n_u64(u64::MAX);
            let mut block_idx: usize = block_start;
            while block_idx + 2 <= block_end {
                let word_off: usize = block_idx * 4;
                let base_doc: usize = block_idx * 128;
                let (base0, base1): ([uint64x2_t; 6], [uint64x2_t; 6]) =
                    Self::neon_accum_pair_bits_fresh(words_ptr, wpp, word_off, shared_bits, zero);
                for (m, &q_idx) in q_indices.iter().enumerate() {
                    let mut acc0: [uint64x2_t; 6] = base0;
                    let mut acc1: [uint64x2_t; 6] = base1;
                    let unique_bits: &[u16] = from_raw_parts(
                        unique_ptr.add(m).cast::<u16>(),
                        usize::from(unique_lens[m]),
                    );
                    Self::neon_accum_pair_bits(
                        words_ptr,
                        wpp,
                        word_off,
                        unique_bits,
                        &mut acc0,
                        &mut acc1,
                    );
                    let ge0: uint64x2_t = Self::neon_threshold_ge(&acc0, &vmasks, ones);
                    let ge1: uint64x2_t = Self::neon_threshold_ge(&acc1, &vmasks, ones);
                    let any_hit: uint64x2_t = vorrq_u64(ge0, ge1);
                    if (vgetq_lane_u64(any_hit, 0) | vgetq_lane_u64(any_hit, 1)) != 0 {
                        Self::neon_emit_block_hits(
                            base_doc,
                            cap,
                            ge0,
                            &acc0,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                        Self::neon_emit_block_hits(
                            base_doc + 128,
                            cap,
                            ge1,
                            &acc1,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                    }
                }
                block_idx += 2;
            }
            if block_idx < block_end {
                let word_off: usize = block_idx * 4;
                let base_doc: usize = block_idx * 128;
                let mut base_acc: [uint64x2_t; 6] = [zero; 6];
                Self::neon_accum_single_bits(words_ptr, wpp, word_off, shared_bits, &mut base_acc);
                for (m, &q_idx) in q_indices.iter().enumerate() {
                    let mut acc: [uint64x2_t; 6] = base_acc;
                    let unique_bits: &[u16] = from_raw_parts(
                        unique_ptr.add(m).cast::<u16>(),
                        usize::from(unique_lens[m]),
                    );
                    Self::neon_accum_single_bits(words_ptr, wpp, word_off, unique_bits, &mut acc);
                    let ge: uint64x2_t = Self::neon_threshold_ge(&acc, &vmasks, ones);
                    if (vgetq_lane_u64(ge, 0) | vgetq_lane_u64(ge, 1)) != 0 {
                        Self::neon_emit_block_hits(
                            base_doc,
                            cap,
                            ge,
                            &acc,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                    }
                }
            }
        }
    }

    /// Advances a 6-plane AVX-512F vertical accumulator by four 512-lane vectors using `vpternlogq` 3:2 CSA.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m512i; 6]` - 6-plane AVX-512F vertical accumulator.
    /// - `__m512i` - First 512-lane bit-plane vector.
    /// - `__m512i` - Second 512-lane bit-plane vector.
    /// - `__m512i` - Third 512-lane bit-plane vector.
    /// - `__m512i` - Fourth 512-lane bit-plane vector.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_csa_add_4(
        acc: &mut [__m512i; 6],
        w0: __m512i,
        w1: __m512i,
        w2: __m512i,
        w3: __m512i,
    ) {
        let s0: __m512i = _mm512_ternarylogic_epi64::<0x96>(acc[0], w0, w1);
        let k1_a: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[0], w0, w1);
        acc[0] = _mm512_ternarylogic_epi64::<0x96>(s0, w2, w3);
        let k1_b: __m512i = _mm512_ternarylogic_epi64::<0xE8>(s0, w2, w3);
        let k2: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[1], k1_a, k1_b);
        acc[1] = _mm512_ternarylogic_epi64::<0x96>(acc[1], k1_a, k1_b);
        let k3: __m512i = _mm512_and_si512(acc[2], k2);
        acc[2] = _mm512_xor_si512(acc[2], k2);
        let k4: __m512i = _mm512_and_si512(acc[3], k3);
        acc[3] = _mm512_xor_si512(acc[3], k3);
        let k5: __m512i = _mm512_and_si512(acc[4], k4);
        acc[4] = _mm512_xor_si512(acc[4], k4);
        acc[5] = _mm512_xor_si512(acc[5], k5);
    }

    /// Advances a 6-plane AVX-512F vertical accumulator by one 512-lane vector.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m512i; 6]` - 6-plane AVX-512F vertical accumulator.
    /// - `__m512i` - Loaded 512-lane bit-plane vector.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_csa_add_1(acc: &mut [__m512i; 6], w: __m512i) {
        let k0: __m512i = _mm512_and_si512(acc[0], w);
        acc[0] = _mm512_xor_si512(acc[0], w);
        let k1: __m512i = _mm512_and_si512(acc[1], k0);
        acc[1] = _mm512_xor_si512(acc[1], k0);
        let k2: __m512i = _mm512_and_si512(acc[2], k1);
        acc[2] = _mm512_xor_si512(acc[2], k1);
        let k3: __m512i = _mm512_and_si512(acc[3], k2);
        acc[3] = _mm512_xor_si512(acc[3], k2);
        let k4: __m512i = _mm512_and_si512(acc[4], k3);
        acc[4] = _mm512_xor_si512(acc[4], k3);
        acc[5] = _mm512_xor_si512(acc[5], k4);
    }

    /// Computes the 512-lane `>= threshold` bitmask using 6 single-instruction `vpternlogq` (`0xD4`) steps.
    ///
    /// # Arguments
    ///
    /// - `&[__m512i; 6]` - 6-plane AVX-512F vertical accumulator.
    /// - `&[__m512i; 6]` - Broadcast threshold masks.
    /// - `__m512i` - All-ones vector.
    ///
    /// # Returns
    ///
    /// - `__m512i` - Bitmask of lanes meeting or exceeding the overlap threshold.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_threshold_ge(
        acc: &[__m512i; 6],
        vmasks: &[__m512i; 6],
        ones: __m512i,
    ) -> __m512i {
        let mut ge: __m512i = ones;
        ge = _mm512_ternarylogic_epi64::<0xD4>(acc[0], ge, vmasks[0]);
        ge = _mm512_ternarylogic_epi64::<0xD4>(acc[1], ge, vmasks[1]);
        ge = _mm512_ternarylogic_epi64::<0xD4>(acc[2], ge, vmasks[2]);
        ge = _mm512_ternarylogic_epi64::<0xD4>(acc[3], ge, vmasks[3]);
        ge = _mm512_ternarylogic_epi64::<0xD4>(acc[4], ge, vmasks[4]);
        _mm512_ternarylogic_epi64::<0xD4>(acc[5], ge, vmasks[5])
    }

    /// Emits matching document hits from a 512-lane AVX-512F vertical accumulator block.
    ///
    /// # Arguments
    ///
    /// - `usize` - Base document identifier for lane 0.
    /// - `usize` - Matrix item capacity for masking trailing lanes.
    /// - `__m512i` - 512-lane threshold match bitmask.
    /// - `&[__m512i; 6]` - 6-plane AVX-512F vertical accumulator.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_emit_block_hits(
        base_doc: usize,
        cap: usize,
        ge: __m512i,
        acc: &[__m512i; 6],
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let mut active_lanes: u8 = _mm512_test_epi64_mask(ge, ge);
        if active_lanes == 0 {
            return;
        }
        let mut ge_arr: [u64; 8] = [0; 8];
        let mut p0: [u64; 8] = [0; 8];
        let mut p1: [u64; 8] = [0; 8];
        let mut p2: [u64; 8] = [0; 8];
        let mut p3: [u64; 8] = [0; 8];
        let mut p4: [u64; 8] = [0; 8];
        let mut p5: [u64; 8] = [0; 8];
        unsafe {
            _mm512_storeu_si512(ge_arr.as_mut_ptr().cast::<__m512i>(), ge);
            _mm512_storeu_si512(p0.as_mut_ptr().cast::<__m512i>(), acc[0]);
            _mm512_storeu_si512(p1.as_mut_ptr().cast::<__m512i>(), acc[1]);
            _mm512_storeu_si512(p2.as_mut_ptr().cast::<__m512i>(), acc[2]);
            _mm512_storeu_si512(p3.as_mut_ptr().cast::<__m512i>(), acc[3]);
            _mm512_storeu_si512(p4.as_mut_ptr().cast::<__m512i>(), acc[4]);
            _mm512_storeu_si512(p5.as_mut_ptr().cast::<__m512i>(), acc[5]);
        }
        while active_lanes != 0 {
            let lane_group: usize = active_lanes.trailing_zeros() as usize;
            active_lanes &= active_lanes - 1;
            let lane_base: usize = base_doc + lane_group * SWAR_CHUNK_BITS;
            let rem: usize = cap.saturating_sub(lane_base);
            let valid_mask: u64 = if rem >= SWAR_CHUNK_BITS {
                u64::MAX
            } else {
                (1_u64 << rem) - 1
            };
            let hit_mask: u64 = ge_arr[lane_group] & valid_mask;
            if hit_mask != 0 {
                Self::emit_fast_lane_hits(
                    lane_base,
                    hit_mask,
                    [
                        p0[lane_group],
                        p1[lane_group],
                        p2[lane_group],
                        p3[lane_group],
                        p4[lane_group],
                        p5[lane_group],
                    ],
                    hits,
                    max_ov,
                );
            }
        }
    }

    /// Accumulates query bits into two 512-doc AVX-512F vertical accumulators using `vpternlogq` 4-way CSA.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 1024-doc block pair.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `&mut [__m512i; 6]` - First 512-doc vertical accumulator.
    /// - `&mut [__m512i; 6]` - Second 512-doc vertical accumulator.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_accum_pair_bits(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        acc0: &mut [__m512i; 6],
        acc1: &mut [__m512i; 6],
    ) {
        let (quads, rem): (&[[u16; 4]], &[u16]) = bits.as_chunks::<4>();
        unsafe {
            for quad in quads {
                let p0: *const u32 = words_ptr.add(usize::from(quad[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(quad[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(quad[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(quad[3]) * wpp + word_off);
                Self::avx512_csa_add_4(
                    acc0,
                    _mm512_loadu_si512(p0.cast::<__m512i>()),
                    _mm512_loadu_si512(p1.cast::<__m512i>()),
                    _mm512_loadu_si512(p2.cast::<__m512i>()),
                    _mm512_loadu_si512(p3.cast::<__m512i>()),
                );
                Self::avx512_csa_add_4(
                    acc1,
                    _mm512_loadu_si512(p0.add(16).cast::<__m512i>()),
                    _mm512_loadu_si512(p1.add(16).cast::<__m512i>()),
                    _mm512_loadu_si512(p2.add(16).cast::<__m512i>()),
                    _mm512_loadu_si512(p3.add(16).cast::<__m512i>()),
                );
            }
            for &bit in rem {
                let p: *const u32 = words_ptr.add(usize::from(bit) * wpp + word_off);
                Self::avx512_csa_add_1(acc0, _mm512_loadu_si512(p.cast::<__m512i>()));
                Self::avx512_csa_add_1(acc1, _mm512_loadu_si512(p.add(16).cast::<__m512i>()));
            }
        }
    }

    /// Accumulates query bits into one 512-doc AVX-512F vertical accumulator using `vpternlogq` 4-way CSA.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 512-doc block.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `&mut [__m512i; 6]` - 512-doc vertical accumulator.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_accum_single_bits(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        acc: &mut [__m512i; 6],
    ) {
        let (quads, rem): (&[[u16; 4]], &[u16]) = bits.as_chunks::<4>();
        unsafe {
            for quad in quads {
                Self::avx512_csa_add_4(
                    acc,
                    _mm512_loadu_si512(
                        words_ptr
                            .add(usize::from(quad[0]) * wpp + word_off)
                            .cast::<__m512i>(),
                    ),
                    _mm512_loadu_si512(
                        words_ptr
                            .add(usize::from(quad[1]) * wpp + word_off)
                            .cast::<__m512i>(),
                    ),
                    _mm512_loadu_si512(
                        words_ptr
                            .add(usize::from(quad[2]) * wpp + word_off)
                            .cast::<__m512i>(),
                    ),
                    _mm512_loadu_si512(
                        words_ptr
                            .add(usize::from(quad[3]) * wpp + word_off)
                            .cast::<__m512i>(),
                    ),
                );
            }
            for &bit in rem {
                Self::avx512_csa_add_1(
                    acc,
                    _mm512_loadu_si512(
                        words_ptr
                            .add(usize::from(bit) * wpp + word_off)
                            .cast::<__m512i>(),
                    ),
                );
            }
        }
    }

    /// Returns the AVX-512F 512-lane mask of lanes with vertical count `>= (1 << shift)` (`shift` in `{2, 3}`).
    ///
    /// # Arguments
    ///
    /// - `&[__m512i; 6]` - 6-plane AVX-512F vertical accumulator.
    /// - `u32` - Power-of-two plane shift (`2` for `>= 4`, `3` for `>= 8`).
    ///
    /// # Returns
    ///
    /// - `__m512i` - Non-zero bitmask iff at least one lane reaches `1 << shift`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_ge_pow2_mask(acc: &[__m512i; 6], shift: u32) -> __m512i {
        let hi: __m512i = _mm512_ternarylogic_epi64::<0xFE>(acc[3], acc[4], acc[5]);
        if shift == 2 {
            _mm512_or_si512(acc[2], hi)
        } else {
            hi
        }
    }

    /// Evaluates `[block_start..block_end)` 512-doc blocks from any plane buffer with row stride `row_stride` on AVX-512F.
    ///
    /// # Arguments
    ///
    /// - `(*const u32, usize, usize)` - `(words_ptr, row_stride_words, word_block_base)` addressing descriptor.
    /// - `(usize, usize, usize)` - `(block_start, block_end, item_capacity)` for 512-doc blocks.
    /// - `&[u16]` - Active query bit indices (`<= 63`).
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn eval_swar_fast_avx512_raw(
        plane_buf: (*const u32, usize, usize),
        block_cap: (usize, usize, usize),
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (words_ptr, row_stride, word_block_base): (*const u32, usize, usize) = plane_buf;
        let (block_start, block_end, cap): (usize, usize, usize) = block_cap;
        let (split, prune_shift): (usize, u32) = prune_plan;
        let vmasks: [__m512i; 6] = [
            _mm512_set1_epi64(masks[0] as i64),
            _mm512_set1_epi64(masks[1] as i64),
            _mm512_set1_epi64(masks[2] as i64),
            _mm512_set1_epi64(masks[3] as i64),
            _mm512_set1_epi64(masks[4] as i64),
            _mm512_set1_epi64(masks[5] as i64),
        ];
        let zero: __m512i = _mm512_set1_epi64(0);
        let ones: __m512i = _mm512_set1_epi64(-1);
        let mut block_idx: usize = block_start;
        while block_idx + 2 <= block_end {
            let word_off: usize = (block_idx - word_block_base) * 16;
            let base_doc: usize = block_idx * 512;
            let mut acc0: [__m512i; 6] = [zero; 6];
            let mut acc1: [__m512i; 6] = [zero; 6];
            unsafe {
                if prune_shift != 0 {
                    Self::avx512_accum_pair_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[..split],
                        &mut acc0,
                        &mut acc1,
                    );
                    let alive: __m512i = _mm512_or_si512(
                        Self::avx512_ge_pow2_mask(&acc0, prune_shift),
                        Self::avx512_ge_pow2_mask(&acc1, prune_shift),
                    );
                    if _mm512_test_epi64_mask(alive, alive) == 0 {
                        block_idx += 2;
                        continue;
                    }
                    Self::avx512_accum_pair_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[split..],
                        &mut acc0,
                        &mut acc1,
                    );
                } else {
                    Self::avx512_accum_pair_bits(
                        words_ptr, row_stride, word_off, q_bits, &mut acc0, &mut acc1,
                    );
                }
            }
            let ge0: __m512i = unsafe { Self::avx512_threshold_ge(&acc0, &vmasks, ones) };
            let ge1: __m512i = unsafe { Self::avx512_threshold_ge(&acc1, &vmasks, ones) };
            let any_hit: __m512i = _mm512_or_si512(ge0, ge1);
            if _mm512_test_epi64_mask(any_hit, any_hit) != 0 {
                unsafe {
                    Self::avx512_emit_block_hits(base_doc, cap, ge0, &acc0, hits, max_ov);
                    Self::avx512_emit_block_hits(base_doc + 512, cap, ge1, &acc1, hits, max_ov);
                }
            }
            block_idx += 2;
        }
        if block_idx < block_end {
            let word_off: usize = (block_idx - word_block_base) * 16;
            let base_doc: usize = block_idx * 512;
            let mut acc: [__m512i; 6] = [zero; 6];
            unsafe {
                if prune_shift != 0 {
                    Self::avx512_accum_single_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[..split],
                        &mut acc,
                    );
                    let alive: __m512i = Self::avx512_ge_pow2_mask(&acc, prune_shift);
                    if _mm512_test_epi64_mask(alive, alive) == 0 {
                        return;
                    }
                    Self::avx512_accum_single_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[split..],
                        &mut acc,
                    );
                } else {
                    Self::avx512_accum_single_bits(
                        words_ptr, row_stride, word_off, q_bits, &mut acc,
                    );
                }
                let ge: __m512i = Self::avx512_threshold_ge(&acc, &vmasks, ones);
                Self::avx512_emit_block_hits(base_doc, cap, ge, &acc, hits, max_ov);
            }
        }
    }

    /// Evaluates `[block_start..block_end)` 512-doc blocks on x86_64 using a 2x-unrolled 1024-doc AVX-512F `vpternlogq` CSA vertical adder.
    ///
    /// # Arguments
    ///
    /// - `(usize, usize)` - Inclusive start and exclusive end 512-doc block indices (`block_end * 16 <= wpp`).
    /// - `&[u16]` - Active query bit indices (`<= 63`).
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn eval_swar_fast_avx512(
        &self,
        block_range: (usize, usize),
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (block_start, block_end): (usize, usize) = block_range;
        unsafe {
            Self::eval_swar_fast_avx512_raw(
                (self.get_words().as_ptr(), self.get_words_per_plane(), 0),
                (block_start, block_end, self.get_item_capacity()),
                q_bits,
                masks,
                prune_plan,
                hits,
                max_ov,
            );
        }
    }

    /// Evaluates a group of `2..=16` correlated queries over `block_range` amortizing shared bit-plane loads on AVX-512F.
    ///
    /// # Arguments
    ///
    /// - `(usize, usize)` - Inclusive start and exclusive end 512-doc block indices (`block_end * 16 <= wpp`).
    /// - `(&[u16], *const [u16; 64], &[u8])` - Shared bit-plane slice paired with per-query residual buffer pointer and lengths.
    /// - `&[usize]` - Query indices into `out` matching the residual buffers.
    /// - `&[u64; 6]` - Bit-replicated threshold masks.
    /// - `&mut [Vec<BitOverlap>]` - Destination batch hit lists.
    /// - `&mut [u32]` - Per-query running maximum overlap slice matching `q_indices`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn eval_swar_fast_avx512_shared(
        &self,
        block_range: (usize, usize),
        bits_plan: (&[u16], *const [u16; 64], &[u8]),
        q_indices: &[usize],
        masks: &[u64; 6],
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) {
        let (block_start, block_end): (usize, usize) = block_range;
        let (shared_bits, unique_ptr, unique_lens): (&[u16], *const [u16; 64], &[u8]) = bits_plan;
        let wpp: usize = self.get_words_per_plane();
        let cap: usize = self.get_item_capacity();
        let words_ptr: *const u32 = self.get_words().as_ptr();
        let vmasks: [__m512i; 6] = [
            _mm512_set1_epi64(masks[0] as i64),
            _mm512_set1_epi64(masks[1] as i64),
            _mm512_set1_epi64(masks[2] as i64),
            _mm512_set1_epi64(masks[3] as i64),
            _mm512_set1_epi64(masks[4] as i64),
            _mm512_set1_epi64(masks[5] as i64),
        ];
        let zero: __m512i = _mm512_set1_epi64(0);
        let ones: __m512i = _mm512_set1_epi64(-1);
        let mut block_idx: usize = block_start;
        while block_idx + 2 <= block_end {
            let word_off: usize = block_idx * 16;
            let base_doc: usize = block_idx * 512;
            let mut base0: [__m512i; 6] = [zero; 6];
            let mut base1: [__m512i; 6] = [zero; 6];
            unsafe {
                Self::avx512_accum_pair_bits(
                    words_ptr,
                    wpp,
                    word_off,
                    shared_bits,
                    &mut base0,
                    &mut base1,
                );
            }
            for (m, &q_idx) in q_indices.iter().enumerate() {
                let mut acc0: [__m512i; 6] = base0;
                let mut acc1: [__m512i; 6] = base1;
                unsafe {
                    let unique_bits: &[u16] = from_raw_parts(
                        unique_ptr.add(m).cast::<u16>(),
                        usize::from(unique_lens[m]),
                    );
                    Self::avx512_accum_pair_bits(
                        words_ptr,
                        wpp,
                        word_off,
                        unique_bits,
                        &mut acc0,
                        &mut acc1,
                    );
                    let ge0: __m512i = Self::avx512_threshold_ge(&acc0, &vmasks, ones);
                    let ge1: __m512i = Self::avx512_threshold_ge(&acc1, &vmasks, ones);
                    let any_hit: __m512i = _mm512_or_si512(ge0, ge1);
                    if _mm512_test_epi64_mask(any_hit, any_hit) != 0 {
                        Self::avx512_emit_block_hits(
                            base_doc,
                            cap,
                            ge0,
                            &acc0,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                        Self::avx512_emit_block_hits(
                            base_doc + 512,
                            cap,
                            ge1,
                            &acc1,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                    }
                }
            }
            block_idx += 2;
        }
        if block_idx < block_end {
            let word_off: usize = block_idx * 16;
            let base_doc: usize = block_idx * 512;
            let mut base_acc: [__m512i; 6] = [zero; 6];
            unsafe {
                Self::avx512_accum_single_bits(
                    words_ptr,
                    wpp,
                    word_off,
                    shared_bits,
                    &mut base_acc,
                );
            }
            for (m, &q_idx) in q_indices.iter().enumerate() {
                let mut acc: [__m512i; 6] = base_acc;
                unsafe {
                    let unique_bits: &[u16] = from_raw_parts(
                        unique_ptr.add(m).cast::<u16>(),
                        usize::from(unique_lens[m]),
                    );
                    Self::avx512_accum_single_bits(words_ptr, wpp, word_off, unique_bits, &mut acc);
                    let ge: __m512i = Self::avx512_threshold_ge(&acc, &vmasks, ones);
                    Self::avx512_emit_block_hits(
                        base_doc,
                        cap,
                        ge,
                        &acc,
                        &mut out[q_idx],
                        &mut max_ovs[m],
                    );
                }
            }
        }
    }

    /// Advances a 6-plane AVX2 vertical accumulator by four 256-lane vectors using a Harley-Seal 3:2 CSA.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m256i; 6]` - 6-plane AVX2 vertical accumulator.
    /// - `__m256i` - First 256-lane bit-plane vector.
    /// - `__m256i` - Second 256-lane bit-plane vector.
    /// - `__m256i` - Third 256-lane bit-plane vector.
    /// - `__m256i` - Fourth 256-lane bit-plane vector.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_csa_add_4(
        acc: &mut [__m256i; 6],
        w0: __m256i,
        w1: __m256i,
        w2: __m256i,
        w3: __m256i,
    ) {
        let ab0: __m256i = _mm256_xor_si256(acc[0], w0);
        let s0: __m256i = _mm256_xor_si256(ab0, w1);
        let k1_a: __m256i =
            _mm256_or_si256(_mm256_and_si256(acc[0], w0), _mm256_and_si256(ab0, w1));
        let ab1: __m256i = _mm256_xor_si256(s0, w2);
        acc[0] = _mm256_xor_si256(ab1, w3);
        let k1_b: __m256i = _mm256_or_si256(_mm256_and_si256(s0, w2), _mm256_and_si256(ab1, w3));
        let ab2: __m256i = _mm256_xor_si256(acc[1], k1_a);
        let k2: __m256i =
            _mm256_or_si256(_mm256_and_si256(acc[1], k1_a), _mm256_and_si256(ab2, k1_b));
        acc[1] = _mm256_xor_si256(ab2, k1_b);
        let k3: __m256i = _mm256_and_si256(acc[2], k2);
        acc[2] = _mm256_xor_si256(acc[2], k2);
        let k4: __m256i = _mm256_and_si256(acc[3], k3);
        acc[3] = _mm256_xor_si256(acc[3], k3);
        let k5: __m256i = _mm256_and_si256(acc[4], k4);
        acc[4] = _mm256_xor_si256(acc[4], k4);
        acc[5] = _mm256_xor_si256(acc[5], k5);
    }

    /// Advances a 6-plane AVX2 vertical accumulator by one 256-lane vector.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m256i; 6]` - 6-plane AVX2 vertical accumulator.
    /// - `__m256i` - Loaded 256-lane bit-plane vector.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_csa_add_1(acc: &mut [__m256i; 6], w: __m256i) {
        let k0: __m256i = _mm256_and_si256(acc[0], w);
        acc[0] = _mm256_xor_si256(acc[0], w);
        let k1: __m256i = _mm256_and_si256(acc[1], k0);
        acc[1] = _mm256_xor_si256(acc[1], k0);
        let k2: __m256i = _mm256_and_si256(acc[2], k1);
        acc[2] = _mm256_xor_si256(acc[2], k1);
        let k3: __m256i = _mm256_and_si256(acc[3], k2);
        acc[3] = _mm256_xor_si256(acc[3], k2);
        let k4: __m256i = _mm256_and_si256(acc[4], k3);
        acc[4] = _mm256_xor_si256(acc[4], k3);
        acc[5] = _mm256_xor_si256(acc[5], k4);
    }

    /// Computes the 256-lane `>= threshold` bitmask for a 6-plane AVX2 vertical accumulator.
    ///
    /// # Arguments
    ///
    /// - `&[__m256i; 6]` - 6-plane AVX2 vertical accumulator.
    /// - `&[__m256i; 6]` - Broadcast threshold masks.
    /// - `__m256i` - All-ones vector.
    ///
    /// # Returns
    ///
    /// - `__m256i` - Bitmask of lanes meeting or exceeding the overlap threshold.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_threshold_ge(
        acc: &[__m256i; 6],
        vmasks: &[__m256i; 6],
        ones: __m256i,
    ) -> __m256i {
        let mut ge: __m256i = ones;
        ge = _mm256_or_si256(
            _mm256_and_si256(acc[0], ge),
            _mm256_andnot_si256(vmasks[0], _mm256_or_si256(acc[0], ge)),
        );
        ge = _mm256_or_si256(
            _mm256_and_si256(acc[1], ge),
            _mm256_andnot_si256(vmasks[1], _mm256_or_si256(acc[1], ge)),
        );
        ge = _mm256_or_si256(
            _mm256_and_si256(acc[2], ge),
            _mm256_andnot_si256(vmasks[2], _mm256_or_si256(acc[2], ge)),
        );
        ge = _mm256_or_si256(
            _mm256_and_si256(acc[3], ge),
            _mm256_andnot_si256(vmasks[3], _mm256_or_si256(acc[3], ge)),
        );
        ge = _mm256_or_si256(
            _mm256_and_si256(acc[4], ge),
            _mm256_andnot_si256(vmasks[4], _mm256_or_si256(acc[4], ge)),
        );
        _mm256_or_si256(
            _mm256_and_si256(acc[5], ge),
            _mm256_andnot_si256(vmasks[5], _mm256_or_si256(acc[5], ge)),
        )
    }

    /// Emits matching document hits from a 256-lane AVX2 vertical accumulator block.
    ///
    /// # Arguments
    ///
    /// - `usize` - Base document identifier for lane 0.
    /// - `usize` - Matrix item capacity for masking trailing lanes.
    /// - `__m256i` - 256-lane threshold match bitmask.
    /// - `&[__m256i; 6]` - 6-plane AVX2 vertical accumulator.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_emit_block_hits(
        base_doc: usize,
        cap: usize,
        ge: __m256i,
        acc: &[__m256i; 6],
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        unsafe {
            if _mm256_testz_si256(ge, ge) != 0 {
                return;
            }
            let mut ge_arr: [u64; 4] = [0; 4];
            let mut p0: [u64; 4] = [0; 4];
            let mut p1: [u64; 4] = [0; 4];
            let mut p2: [u64; 4] = [0; 4];
            let mut p3: [u64; 4] = [0; 4];
            let mut p4: [u64; 4] = [0; 4];
            let mut p5: [u64; 4] = [0; 4];
            _mm256_storeu_si256(ge_arr.as_mut_ptr().cast::<__m256i>(), ge);
            _mm256_storeu_si256(p0.as_mut_ptr().cast::<__m256i>(), acc[0]);
            _mm256_storeu_si256(p1.as_mut_ptr().cast::<__m256i>(), acc[1]);
            _mm256_storeu_si256(p2.as_mut_ptr().cast::<__m256i>(), acc[2]);
            _mm256_storeu_si256(p3.as_mut_ptr().cast::<__m256i>(), acc[3]);
            _mm256_storeu_si256(p4.as_mut_ptr().cast::<__m256i>(), acc[4]);
            _mm256_storeu_si256(p5.as_mut_ptr().cast::<__m256i>(), acc[5]);
            for lane_group in 0..4usize {
                let lane_base: usize = base_doc + lane_group * SWAR_CHUNK_BITS;
                let rem: usize = cap.saturating_sub(lane_base);
                let valid_mask: u64 = if rem >= SWAR_CHUNK_BITS {
                    u64::MAX
                } else {
                    (1_u64 << rem) - 1
                };
                let hit_mask: u64 = ge_arr[lane_group] & valid_mask;
                if hit_mask != 0 {
                    Self::emit_fast_lane_hits(
                        lane_base,
                        hit_mask,
                        [
                            p0[lane_group],
                            p1[lane_group],
                            p2[lane_group],
                            p3[lane_group],
                            p4[lane_group],
                            p5[lane_group],
                        ],
                        hits,
                        max_ov,
                    );
                }
            }
        }
    }

    /// Advances a 6-plane AVX2 vertical accumulator by eight 256-lane vectors using an 8-input Harley-Seal CSA tree.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m256i; 6]` - 6-plane AVX2 vertical accumulator.
    /// - `[__m256i; 8]` - Eight loaded 256-lane bit-plane vectors.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_csa_add_8(acc: &mut [__m256i; 6], w: [__m256i; 8]) {
        let ab0: __m256i = _mm256_xor_si256(acc[0], w[0]);
        let s0: __m256i = _mm256_xor_si256(ab0, w[1]);
        let c0: __m256i =
            _mm256_or_si256(_mm256_and_si256(acc[0], w[0]), _mm256_and_si256(ab0, w[1]));
        let ab1: __m256i = _mm256_xor_si256(w[2], w[3]);
        let s1: __m256i = _mm256_xor_si256(ab1, w[4]);
        let c1: __m256i =
            _mm256_or_si256(_mm256_and_si256(w[2], w[3]), _mm256_and_si256(ab1, w[4]));
        let ab2: __m256i = _mm256_xor_si256(w[5], w[6]);
        let s2: __m256i = _mm256_xor_si256(ab2, w[7]);
        let c2: __m256i =
            _mm256_or_si256(_mm256_and_si256(w[5], w[6]), _mm256_and_si256(ab2, w[7]));
        let ab3: __m256i = _mm256_xor_si256(s0, s1);
        acc[0] = _mm256_xor_si256(ab3, s2);
        let c3: __m256i = _mm256_or_si256(_mm256_and_si256(s0, s1), _mm256_and_si256(ab3, s2));
        let cd0: __m256i = _mm256_xor_si256(acc[1], c0);
        let t0: __m256i = _mm256_xor_si256(cd0, c1);
        let d0: __m256i = _mm256_or_si256(_mm256_and_si256(acc[1], c0), _mm256_and_si256(cd0, c1));
        let cd1: __m256i = _mm256_xor_si256(t0, c2);
        acc[1] = _mm256_xor_si256(cd1, c3);
        let d1: __m256i = _mm256_or_si256(_mm256_and_si256(t0, c2), _mm256_and_si256(cd1, c3));
        let ef0: __m256i = _mm256_xor_si256(acc[2], d0);
        let e0: __m256i = _mm256_or_si256(_mm256_and_si256(acc[2], d0), _mm256_and_si256(ef0, d1));
        acc[2] = _mm256_xor_si256(ef0, d1);
        let k4: __m256i = _mm256_and_si256(acc[3], e0);
        acc[3] = _mm256_xor_si256(acc[3], e0);
        let k5: __m256i = _mm256_and_si256(acc[4], k4);
        acc[4] = _mm256_xor_si256(acc[4], k4);
        acc[5] = _mm256_xor_si256(acc[5], k5);
    }

    /// Accumulates query bits into two 256-doc AVX2 vertical accumulators using 8-input Harley-Seal CSA.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 512-doc block pair.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `&mut [__m256i; 6]` - First 256-doc vertical accumulator.
    /// - `&mut [__m256i; 6]` - Second 256-doc vertical accumulator.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_accum_pair_bits(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        acc0: &mut [__m256i; 6],
        acc1: &mut [__m256i; 6],
    ) {
        let (octets, after_oct): (&[[u16; 8]], &[u16]) = bits.as_chunks::<8>();
        let (quads, rem): (&[[u16; 4]], &[u16]) = after_oct.as_chunks::<4>();
        unsafe {
            for oct in octets {
                let p0: *const u32 = words_ptr.add(usize::from(oct[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(oct[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(oct[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(oct[3]) * wpp + word_off);
                let p4: *const u32 = words_ptr.add(usize::from(oct[4]) * wpp + word_off);
                let p5: *const u32 = words_ptr.add(usize::from(oct[5]) * wpp + word_off);
                let p6: *const u32 = words_ptr.add(usize::from(oct[6]) * wpp + word_off);
                let p7: *const u32 = words_ptr.add(usize::from(oct[7]) * wpp + word_off);
                Self::avx2_csa_add_8(
                    acc0,
                    [
                        _mm256_loadu_si256(p0.cast::<__m256i>()),
                        _mm256_loadu_si256(p1.cast::<__m256i>()),
                        _mm256_loadu_si256(p2.cast::<__m256i>()),
                        _mm256_loadu_si256(p3.cast::<__m256i>()),
                        _mm256_loadu_si256(p4.cast::<__m256i>()),
                        _mm256_loadu_si256(p5.cast::<__m256i>()),
                        _mm256_loadu_si256(p6.cast::<__m256i>()),
                        _mm256_loadu_si256(p7.cast::<__m256i>()),
                    ],
                );
                Self::avx2_csa_add_8(
                    acc1,
                    [
                        _mm256_loadu_si256(p0.add(8).cast::<__m256i>()),
                        _mm256_loadu_si256(p1.add(8).cast::<__m256i>()),
                        _mm256_loadu_si256(p2.add(8).cast::<__m256i>()),
                        _mm256_loadu_si256(p3.add(8).cast::<__m256i>()),
                        _mm256_loadu_si256(p4.add(8).cast::<__m256i>()),
                        _mm256_loadu_si256(p5.add(8).cast::<__m256i>()),
                        _mm256_loadu_si256(p6.add(8).cast::<__m256i>()),
                        _mm256_loadu_si256(p7.add(8).cast::<__m256i>()),
                    ],
                );
            }
            for quad in quads {
                let p0: *const u32 = words_ptr.add(usize::from(quad[0]) * wpp + word_off);
                let p1: *const u32 = words_ptr.add(usize::from(quad[1]) * wpp + word_off);
                let p2: *const u32 = words_ptr.add(usize::from(quad[2]) * wpp + word_off);
                let p3: *const u32 = words_ptr.add(usize::from(quad[3]) * wpp + word_off);
                Self::avx2_csa_add_4(
                    acc0,
                    _mm256_loadu_si256(p0.cast::<__m256i>()),
                    _mm256_loadu_si256(p1.cast::<__m256i>()),
                    _mm256_loadu_si256(p2.cast::<__m256i>()),
                    _mm256_loadu_si256(p3.cast::<__m256i>()),
                );
                Self::avx2_csa_add_4(
                    acc1,
                    _mm256_loadu_si256(p0.add(8).cast::<__m256i>()),
                    _mm256_loadu_si256(p1.add(8).cast::<__m256i>()),
                    _mm256_loadu_si256(p2.add(8).cast::<__m256i>()),
                    _mm256_loadu_si256(p3.add(8).cast::<__m256i>()),
                );
            }
            for &bit in rem {
                let p: *const u32 = words_ptr.add(usize::from(bit) * wpp + word_off);
                Self::avx2_csa_add_1(acc0, _mm256_loadu_si256(p.cast::<__m256i>()));
                Self::avx2_csa_add_1(acc1, _mm256_loadu_si256(p.add(8).cast::<__m256i>()));
            }
        }
    }

    /// Accumulates query bits into one 256-doc AVX2 vertical accumulator using 4-way Harley-Seal CSA.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for the 256-doc block.
    /// - `&[u16]` - Bit-plane indices to accumulate.
    /// - `&mut [__m256i; 6]` - 256-doc vertical accumulator.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_accum_single_bits(
        words_ptr: *const u32,
        wpp: usize,
        word_off: usize,
        bits: &[u16],
        acc: &mut [__m256i; 6],
    ) {
        let (quads, rem): (&[[u16; 4]], &[u16]) = bits.as_chunks::<4>();
        unsafe {
            for quad in quads {
                Self::avx2_csa_add_4(
                    acc,
                    _mm256_loadu_si256(
                        words_ptr
                            .add(usize::from(quad[0]) * wpp + word_off)
                            .cast::<__m256i>(),
                    ),
                    _mm256_loadu_si256(
                        words_ptr
                            .add(usize::from(quad[1]) * wpp + word_off)
                            .cast::<__m256i>(),
                    ),
                    _mm256_loadu_si256(
                        words_ptr
                            .add(usize::from(quad[2]) * wpp + word_off)
                            .cast::<__m256i>(),
                    ),
                    _mm256_loadu_si256(
                        words_ptr
                            .add(usize::from(quad[3]) * wpp + word_off)
                            .cast::<__m256i>(),
                    ),
                );
            }
            for &bit in rem {
                Self::avx2_csa_add_1(
                    acc,
                    _mm256_loadu_si256(
                        words_ptr
                            .add(usize::from(bit) * wpp + word_off)
                            .cast::<__m256i>(),
                    ),
                );
            }
        }
    }

    /// Returns the AVX2 256-lane mask of lanes with vertical count `>= (1 << shift)` (`shift` in `{2, 3}`).
    ///
    /// # Arguments
    ///
    /// - `&[__m256i; 6]` - 6-plane AVX2 vertical accumulator.
    /// - `u32` - Power-of-two plane shift (`2` for `>= 4`, `3` for `>= 8`).
    ///
    /// # Returns
    ///
    /// - `__m256i` - Non-zero bitmask iff at least one lane reaches `1 << shift`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_ge_pow2_mask(acc: &[__m256i; 6], shift: u32) -> __m256i {
        let hi: __m256i = _mm256_or_si256(_mm256_or_si256(acc[3], acc[4]), acc[5]);
        if shift == 2 {
            _mm256_or_si256(acc[2], hi)
        } else {
            hi
        }
    }

    /// Evaluates `[block_start..block_end)` 256-doc blocks from any plane buffer with row stride `row_stride` on AVX2.
    ///
    /// # Arguments
    ///
    /// - `(*const u32, usize, usize)` - `(words_ptr, row_stride_words, word_block_base)` addressing descriptor.
    /// - `(usize, usize, usize)` - `(block_start, block_end, item_capacity)` for 256-doc blocks.
    /// - `&[u16]` - Active query bit indices (`<= 63`).
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn eval_swar_fast_avx2_raw(
        plane_buf: (*const u32, usize, usize),
        block_cap: (usize, usize, usize),
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (words_ptr, row_stride, word_block_base): (*const u32, usize, usize) = plane_buf;
        let (block_start, block_end, cap): (usize, usize, usize) = block_cap;
        let (split, prune_shift): (usize, u32) = prune_plan;
        // SAFETY: Caller verified AVX2 support and all row offsets stay within `words_ptr`.
        unsafe {
            let vmasks: [__m256i; 6] = [
                _mm256_set1_epi64x(masks[0] as i64),
                _mm256_set1_epi64x(masks[1] as i64),
                _mm256_set1_epi64x(masks[2] as i64),
                _mm256_set1_epi64x(masks[3] as i64),
                _mm256_set1_epi64x(masks[4] as i64),
                _mm256_set1_epi64x(masks[5] as i64),
            ];
            let zero: __m256i = _mm256_set1_epi64x(0);
            let ones: __m256i = _mm256_set1_epi64x(-1);
            let mut block_idx: usize = block_start;
            while block_idx + 2 <= block_end {
                let word_off: usize = (block_idx - word_block_base) * 8;
                let base_doc: usize = block_idx * 256;
                let mut acc0: [__m256i; 6] = [zero; 6];
                let mut acc1: [__m256i; 6] = [zero; 6];
                if prune_shift != 0 {
                    Self::avx2_accum_pair_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[..split],
                        &mut acc0,
                        &mut acc1,
                    );
                    let alive: __m256i = _mm256_or_si256(
                        Self::avx2_ge_pow2_mask(&acc0, prune_shift),
                        Self::avx2_ge_pow2_mask(&acc1, prune_shift),
                    );
                    if _mm256_testz_si256(alive, alive) != 0 {
                        block_idx += 2;
                        continue;
                    }
                    Self::avx2_accum_pair_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[split..],
                        &mut acc0,
                        &mut acc1,
                    );
                } else {
                    Self::avx2_accum_pair_bits(
                        words_ptr, row_stride, word_off, q_bits, &mut acc0, &mut acc1,
                    );
                }
                let ge0: __m256i = Self::avx2_threshold_ge(&acc0, &vmasks, ones);
                let ge1: __m256i = Self::avx2_threshold_ge(&acc1, &vmasks, ones);
                let any_hit: __m256i = _mm256_or_si256(ge0, ge1);
                if _mm256_testz_si256(any_hit, any_hit) == 0 {
                    Self::avx2_emit_block_hits(base_doc, cap, ge0, &acc0, hits, max_ov);
                    Self::avx2_emit_block_hits(base_doc + 256, cap, ge1, &acc1, hits, max_ov);
                }
                block_idx += 2;
            }
            if block_idx < block_end {
                let word_off: usize = (block_idx - word_block_base) * 8;
                let base_doc: usize = block_idx * 256;
                let mut acc: [__m256i; 6] = [zero; 6];
                if prune_shift != 0 {
                    Self::avx2_accum_single_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[..split],
                        &mut acc,
                    );
                    let alive: __m256i = Self::avx2_ge_pow2_mask(&acc, prune_shift);
                    if _mm256_testz_si256(alive, alive) != 0 {
                        return;
                    }
                    Self::avx2_accum_single_bits(
                        words_ptr,
                        row_stride,
                        word_off,
                        &q_bits[split..],
                        &mut acc,
                    );
                } else {
                    Self::avx2_accum_single_bits(words_ptr, row_stride, word_off, q_bits, &mut acc);
                }
                let ge: __m256i = Self::avx2_threshold_ge(&acc, &vmasks, ones);
                Self::avx2_emit_block_hits(base_doc, cap, ge, &acc, hits, max_ov);
            }
        }
    }

    /// Evaluates `[block_start..block_end)` 256-doc blocks on x86_64 using a 2x-unrolled 512-doc AVX2 8-way Harley-Seal CSA vertical adder.
    ///
    /// # Arguments
    ///
    /// - `(usize, usize)` - Inclusive start and exclusive end 256-doc block indices (`block_end * 8 <= wpp`).
    /// - `&[u16]` - Active query bit indices (`<= 63`).
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn eval_swar_fast_avx2(
        &self,
        block_range: (usize, usize),
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (block_start, block_end): (usize, usize) = block_range;
        unsafe {
            Self::eval_swar_fast_avx2_raw(
                (self.get_words().as_ptr(), self.get_words_per_plane(), 0),
                (block_start, block_end, self.get_item_capacity()),
                q_bits,
                masks,
                prune_plan,
                hits,
                max_ov,
            );
        }
    }

    /// Evaluates a group of `2..=16` correlated queries over `block_range` amortizing shared bit-plane loads and CSA sums on AVX2.
    ///
    /// # Arguments
    ///
    /// - `(usize, usize)` - Inclusive start and exclusive end 256-doc block indices (`block_end * 8 <= wpp`).
    /// - `(&[u16], *const [u16; 64], &[u8])` - Shared bit-plane slice paired with per-query residual buffer pointer and lengths.
    /// - `&[usize]` - Query indices into `out` matching the residual buffers.
    /// - `&[u64; 6]` - Bit-replicated threshold masks.
    /// - `&mut [Vec<BitOverlap>]` - Destination batch hit lists.
    /// - `&mut [u32]` - Per-query running maximum overlap slice matching `q_indices`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn eval_swar_fast_avx2_shared(
        &self,
        block_range: (usize, usize),
        bits_plan: (&[u16], *const [u16; 64], &[u8]),
        q_indices: &[usize],
        masks: &[u64; 6],
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) {
        let (block_start, block_end): (usize, usize) = block_range;
        let (shared_bits, unique_ptr, unique_lens): (&[u16], *const [u16; 64], &[u8]) = bits_plan;
        let wpp: usize = self.get_words_per_plane();
        let cap: usize = self.get_item_capacity();
        let words_ptr: *const u32 = self.get_words().as_ptr();
        unsafe {
            let vmasks: [__m256i; 6] = [
                _mm256_set1_epi64x(masks[0] as i64),
                _mm256_set1_epi64x(masks[1] as i64),
                _mm256_set1_epi64x(masks[2] as i64),
                _mm256_set1_epi64x(masks[3] as i64),
                _mm256_set1_epi64x(masks[4] as i64),
                _mm256_set1_epi64x(masks[5] as i64),
            ];
            let zero: __m256i = _mm256_set1_epi64x(0);
            let ones: __m256i = _mm256_set1_epi64x(-1);
            let mut block_idx: usize = block_start;
            while block_idx + 2 <= block_end {
                let word_off: usize = block_idx * 8;
                let base_doc: usize = block_idx * 256;
                let mut base0: [__m256i; 6] = [zero; 6];
                let mut base1: [__m256i; 6] = [zero; 6];
                Self::avx2_accum_pair_bits(
                    words_ptr,
                    wpp,
                    word_off,
                    shared_bits,
                    &mut base0,
                    &mut base1,
                );
                for (m, &q_idx) in q_indices.iter().enumerate() {
                    let mut acc0: [__m256i; 6] = base0;
                    let mut acc1: [__m256i; 6] = base1;
                    let unique_bits: &[u16] = from_raw_parts(
                        unique_ptr.add(m).cast::<u16>(),
                        usize::from(unique_lens[m]),
                    );
                    Self::avx2_accum_pair_bits(
                        words_ptr,
                        wpp,
                        word_off,
                        unique_bits,
                        &mut acc0,
                        &mut acc1,
                    );
                    let ge0: __m256i = Self::avx2_threshold_ge(&acc0, &vmasks, ones);
                    let ge1: __m256i = Self::avx2_threshold_ge(&acc1, &vmasks, ones);
                    let any_hit: __m256i = _mm256_or_si256(ge0, ge1);
                    if _mm256_testz_si256(any_hit, any_hit) == 0 {
                        Self::avx2_emit_block_hits(
                            base_doc,
                            cap,
                            ge0,
                            &acc0,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                        Self::avx2_emit_block_hits(
                            base_doc + 256,
                            cap,
                            ge1,
                            &acc1,
                            &mut out[q_idx],
                            &mut max_ovs[m],
                        );
                    }
                }
                block_idx += 2;
            }
            if block_idx < block_end {
                let word_off: usize = block_idx * 8;
                let base_doc: usize = block_idx * 256;
                let mut base_acc: [__m256i; 6] = [zero; 6];
                Self::avx2_accum_single_bits(words_ptr, wpp, word_off, shared_bits, &mut base_acc);
                for (m, &q_idx) in q_indices.iter().enumerate() {
                    let mut acc: [__m256i; 6] = base_acc;
                    let unique_bits: &[u16] = from_raw_parts(
                        unique_ptr.add(m).cast::<u16>(),
                        usize::from(unique_lens[m]),
                    );
                    Self::avx2_accum_single_bits(words_ptr, wpp, word_off, unique_bits, &mut acc);
                    let ge: __m256i = Self::avx2_threshold_ge(&acc, &vmasks, ones);
                    Self::avx2_emit_block_hits(
                        base_doc,
                        cap,
                        ge,
                        &acc,
                        &mut out[q_idx],
                        &mut max_ovs[m],
                    );
                }
            }
        }
    }

    /// Accumulates `bits` into the 6-plane scalar SWAR vertical adder `(c0..c5)`.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Flat packed bit-plane words.
    /// - `usize` - Words per bit-plane row.
    /// - `usize` - Starting `u32` word offset for this 64-doc chunk.
    /// - `&[u16]` - Active query bit indices to accumulate.
    /// - `&mut [u64; 6]` - 6-plane scalar vertical accumulator.
    #[inline(always)]
    fn scalar_accum_fast_bits<const HAS_HI: bool>(
        words: &[u32],
        wpp: usize,
        w0: usize,
        bits: &[u16],
        acc: &mut [u64; 6],
    ) {
        let [mut c0, mut c1, mut c2, mut c3, mut c4, mut c5]: [u64; 6] = *acc;
        let (q_quads, q_rem): (&[[u16; 4]], &[u16]) = bits.as_chunks::<4>();
        for quad in q_quads {
            let r0: usize = usize::from(quad[0]) * wpp;
            let r1: usize = usize::from(quad[1]) * wpp;
            let r2: usize = usize::from(quad[2]) * wpp;
            let r3: usize = usize::from(quad[3]) * wpp;
            let x0: u64 = u64::from(words[r0 + w0])
                | if HAS_HI {
                    u64::from(words[r0 + w0 + 1]) << BIT_PLANE_WORD_BITS
                } else {
                    0
                };
            let x1: u64 = u64::from(words[r1 + w0])
                | if HAS_HI {
                    u64::from(words[r1 + w0 + 1]) << BIT_PLANE_WORD_BITS
                } else {
                    0
                };
            let x2: u64 = u64::from(words[r2 + w0])
                | if HAS_HI {
                    u64::from(words[r2 + w0 + 1]) << BIT_PLANE_WORD_BITS
                } else {
                    0
                };
            let x3: u64 = u64::from(words[r3 + w0])
                | if HAS_HI {
                    u64::from(words[r3 + w0 + 1]) << BIT_PLANE_WORD_BITS
                } else {
                    0
                };
            let ab0: u64 = c0 ^ x0;
            let s0: u64 = ab0 ^ x1;
            let k1_a: u64 = (c0 & x0) | (ab0 & x1);
            let ab1: u64 = s0 ^ x2;
            c0 = ab1 ^ x3;
            let k1_b: u64 = (s0 & x2) | (ab1 & x3);
            let ab2: u64 = c1 ^ k1_a;
            let k2: u64 = (c1 & k1_a) | (ab2 & k1_b);
            c1 = ab2 ^ k1_b;
            let k3: u64 = c2 & k2;
            c2 ^= k2;
            let k4: u64 = c3 & k3;
            c3 ^= k3;
            let k5: u64 = c4 & k4;
            c4 ^= k4;
            c5 ^= k5;
        }
        for &bit in q_rem {
            let row_off: usize = usize::from(bit) * wpp;
            let lo: u64 = u64::from(words[row_off + w0]);
            let hi: u64 = if HAS_HI {
                u64::from(words[row_off + w0 + 1]) << BIT_PLANE_WORD_BITS
            } else {
                0
            };
            let w: u64 = lo | hi;
            let k0: u64 = c0 & w;
            c0 ^= w;
            let k1: u64 = c1 & k0;
            c1 ^= k0;
            let k2: u64 = c2 & k1;
            c2 ^= k1;
            let k3: u64 = c3 & k2;
            c3 ^= k2;
            let k4: u64 = c4 & k3;
            c4 ^= k3;
            c5 ^= k4;
        }
        *acc = [c0, c1, c2, c3, c4, c5];
    }

    /// Evaluates one 64-lane SWAR chunk for queries with `<= 63` active bits using compile-time branchless high-word selection and optional upper-bound early exit.
    ///
    /// # Arguments
    ///
    /// - `usize` - Zero-based 64-doc chunk index.
    /// - `&[u16]` - Active query bit indices.
    /// - `&[u64; 6]` - Bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `(usize, u32)` - Upper-bound early-exit plan `(split_idx, pow2_shift)`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    fn eval_swar_fast_chunk<const HAS_HI: bool>(
        &self,
        chunk_idx: usize,
        q_bits: &[u16],
        masks: &[u64; 6],
        prune_plan: (usize, u32),
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let wpp: usize = self.get_words_per_plane();
        let cap: usize = self.get_item_capacity();
        let words: &[u32] = self.get_words().as_slice();
        let w0: usize = chunk_idx * 2;
        let base_doc: usize = chunk_idx * SWAR_CHUNK_BITS;
        let remaining: usize = cap - base_doc;
        let valid_mask: u64 = if remaining >= SWAR_CHUNK_BITS {
            u64::MAX
        } else {
            (1_u64 << remaining) - 1
        };
        let (split, prune_shift): (usize, u32) = prune_plan;
        let mut acc: [u64; 6] = [0; 6];
        if prune_shift != 0 {
            Self::scalar_accum_fast_bits::<HAS_HI>(words, wpp, w0, &q_bits[..split], &mut acc);
            let hi: u64 = (acc[3] | acc[4]) | acc[5];
            let alive: u64 = if prune_shift == 2 { acc[2] | hi } else { hi } & valid_mask;
            if alive == 0 {
                return;
            }
            Self::scalar_accum_fast_bits::<HAS_HI>(words, wpp, w0, &q_bits[split..], &mut acc);
        } else {
            Self::scalar_accum_fast_bits::<HAS_HI>(words, wpp, w0, q_bits, &mut acc);
        }
        let [c0, c1, c2, c3, c4, c5]: [u64; 6] = acc;
        let mut ge: u64 = u64::MAX;
        ge = (c0 & ge) | (!masks[0] & (c0 | ge));
        ge = (c1 & ge) | (!masks[1] & (c1 | ge));
        ge = (c2 & ge) | (!masks[2] & (c2 | ge));
        ge = (c3 & ge) | (!masks[3] & (c3 | ge));
        ge = (c4 & ge) | (!masks[4] & (c4 | ge));
        ge = (c5 & ge) | (!masks[5] & (c5 | ge));
        let hit_mask: u64 = ge & valid_mask;
        Self::emit_fast_lane_hits(base_doc, hit_mask, acc, hits, max_ov);
    }

    /// Evaluates one 64-lane SWAR chunk for wide queries (`> 63` active bits) using compile-time branchless high-word selection.
    ///
    /// # Arguments
    ///
    /// - `usize` - Zero-based 64-doc chunk index.
    /// - `&[u16]` - Active query bit indices.
    /// - `&[u64; SWAR_WIDE_PLANES]` - Bit-replicated threshold masks for the 16-bit vertical adder.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    fn eval_swar_wide_chunk<const HAS_HI: bool>(
        &self,
        chunk_idx: usize,
        q_bits: &[u16],
        thr_masks: &[u64; SWAR_WIDE_PLANES],
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let wpp: usize = self.get_words_per_plane();
        let cap: usize = self.get_item_capacity();
        let words: &[u32] = self.get_words().as_slice();
        let w0: usize = chunk_idx * 2;
        let base_doc: usize = chunk_idx * SWAR_CHUNK_BITS;
        let remaining: usize = cap - base_doc;
        let valid_mask: u64 = if remaining >= SWAR_CHUNK_BITS {
            u64::MAX
        } else {
            (1_u64 << remaining) - 1
        };
        let mut acc: [u64; SWAR_WIDE_PLANES] = [0; SWAR_WIDE_PLANES];
        for &bit in q_bits {
            let row_off: usize = usize::from(bit) * wpp;
            let lo: u64 = u64::from(words[row_off + w0]);
            let hi: u64 = if HAS_HI {
                u64::from(words[row_off + w0 + 1]) << BIT_PLANE_WORD_BITS
            } else {
                0
            };
            let mut carry: u64 = (lo | hi) & valid_mask;
            for plane in &mut acc {
                if carry == 0 {
                    break;
                }
                let prev: u64 = *plane;
                *plane = prev ^ carry;
                carry &= prev;
            }
        }
        let mut ge: u64 = u64::MAX;
        for (plane, &mask) in acc.iter().zip(thr_masks.iter()) {
            ge = (*plane & ge) | (!mask & (*plane | ge));
        }
        let mut hit_mask: u64 = ge & valid_mask;
        while hit_mask != 0 {
            let lane: u32 = hit_mask.trailing_zeros();
            hit_mask &= hit_mask - 1;
            let mut ov: u32 = 0;
            for (p, &plane) in acc.iter().enumerate() {
                ov |= (((plane >> lane) & 1) as u32) << p;
            }
            *max_ov = (*max_ov).max(ov);
            hits.push(BitOverlap::new((base_doc + lane as usize) as u32, ov));
        }
    }

    /// Advances a 6-plane NEON vertical accumulator by four loaded 128-lane bit-plane vectors using a Harley-Seal 3:2 CSA.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 6]` - 6-plane NEON vertical accumulator.
    /// - `uint64x2_t` - First 128-lane bit-plane word.
    /// - `uint64x2_t` - Second 128-lane bit-plane word.
    /// - `uint64x2_t` - Third 128-lane bit-plane word.
    /// - `uint64x2_t` - Fourth 128-lane bit-plane word.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa_add_4(
        acc: &mut [uint64x2_t; 6],
        w0: uint64x2_t,
        w1: uint64x2_t,
        w2: uint64x2_t,
        w3: uint64x2_t,
    ) {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let ab0: uint64x2_t = veorq_u64(acc[0], w0);
            let s0: uint64x2_t = veorq_u64(ab0, w1);
            let k1_a: uint64x2_t = vbslq_u64(ab0, w1, acc[0]);
            let ab1: uint64x2_t = veorq_u64(s0, w2);
            acc[0] = veorq_u64(ab1, w3);
            let k1_b: uint64x2_t = vbslq_u64(ab1, w3, s0);
            let ab2: uint64x2_t = veorq_u64(acc[1], k1_a);
            let k2: uint64x2_t = vbslq_u64(ab2, k1_b, acc[1]);
            acc[1] = veorq_u64(ab2, k1_b);
            let k3: uint64x2_t = vandq_u64(acc[2], k2);
            acc[2] = veorq_u64(acc[2], k2);
            let k4: uint64x2_t = vandq_u64(acc[3], k3);
            acc[3] = veorq_u64(acc[3], k3);
            let k5: uint64x2_t = vandq_u64(acc[4], k4);
            acc[4] = veorq_u64(acc[4], k4);
            acc[5] = veorq_u64(acc[5], k5);
        }
    }

    /// Advances a 6-plane NEON vertical accumulator by one loaded 128-lane bit-plane vector.
    ///
    /// # Arguments
    ///
    /// - `&mut [uint64x2_t; 6]` - 6-plane NEON vertical accumulator.
    /// - `uint64x2_t` - Loaded 128-lane bit-plane word.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_csa_add_1(acc: &mut [uint64x2_t; 6], w: uint64x2_t) {
        // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
        unsafe {
            let k0: uint64x2_t = vandq_u64(acc[0], w);
            acc[0] = veorq_u64(acc[0], w);
            let k1: uint64x2_t = vandq_u64(acc[1], k0);
            acc[1] = veorq_u64(acc[1], k0);
            let k2: uint64x2_t = vandq_u64(acc[2], k1);
            acc[2] = veorq_u64(acc[2], k1);
            let k3: uint64x2_t = vandq_u64(acc[3], k2);
            acc[3] = veorq_u64(acc[3], k2);
            let k4: uint64x2_t = vandq_u64(acc[4], k3);
            acc[4] = veorq_u64(acc[4], k3);
            acc[5] = veorq_u64(acc[5], k4);
        }
    }

    /// Computes the NEON 128-lane `>= threshold` bitmask for a 6-plane vertical accumulator using pre-broadcast masks.
    ///
    /// # Arguments
    ///
    /// - `&[uint64x2_t; 6]` - 6-plane vertical accumulator.
    /// - `&[uint64x2_t; 6]` - Pre-broadcast NEON threshold masks.
    /// - `uint64x2_t` - All-ones vector.
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Bitmask of lanes meeting or exceeding the overlap threshold.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_threshold_ge(
        acc: &[uint64x2_t; 6],
        vmasks: &[uint64x2_t; 6],
        ones: uint64x2_t,
    ) -> uint64x2_t {
        // SAFETY: Pure NEON register operations on little-endian aarch64.
        unsafe {
            let mut ge: uint64x2_t = ones;
            ge = vbslq_u64(vmasks[0], vandq_u64(acc[0], ge), vorrq_u64(acc[0], ge));
            ge = vbslq_u64(vmasks[1], vandq_u64(acc[1], ge), vorrq_u64(acc[1], ge));
            ge = vbslq_u64(vmasks[2], vandq_u64(acc[2], ge), vorrq_u64(acc[2], ge));
            ge = vbslq_u64(vmasks[3], vandq_u64(acc[3], ge), vorrq_u64(acc[3], ge));
            ge = vbslq_u64(vmasks[4], vandq_u64(acc[4], ge), vorrq_u64(acc[4], ge));
            vbslq_u64(vmasks[5], vandq_u64(acc[5], ge), vorrq_u64(acc[5], ge))
        }
    }

    /// Emits hits from a 128-lane NEON vertical accumulator pair when `ge` has any matching lane.
    ///
    /// # Arguments
    ///
    /// - `usize` - Base document identifier for lane 0.
    /// - `usize` - Total matrix item capacity for masking trailing lanes.
    /// - `uint64x2_t` - 128-lane `>= threshold` bitmask.
    /// - `&[uint64x2_t; 6]` - 6-plane vertical accumulator.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn neon_emit_block_hits(
        base_doc: usize,
        cap: usize,
        ge: uint64x2_t,
        acc: &[uint64x2_t; 6],
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        // SAFETY: Pure NEON lane extractions on little-endian aarch64.
        unsafe {
            let hit_lo: u64 = vgetq_lane_u64(ge, 0);
            if hit_lo != 0 {
                Self::emit_fast_lane_hits(
                    base_doc,
                    hit_lo,
                    [
                        vgetq_lane_u64(acc[0], 0),
                        vgetq_lane_u64(acc[1], 0),
                        vgetq_lane_u64(acc[2], 0),
                        vgetq_lane_u64(acc[3], 0),
                        vgetq_lane_u64(acc[4], 0),
                        vgetq_lane_u64(acc[5], 0),
                    ],
                    hits,
                    max_ov,
                );
            }
            let rem_hi: usize = cap.saturating_sub(base_doc + SWAR_CHUNK_BITS);
            let valid_hi: u64 = if rem_hi >= SWAR_CHUNK_BITS {
                u64::MAX
            } else {
                (1_u64 << rem_hi) - 1
            };
            let hit_hi: u64 = vgetq_lane_u64(ge, 1) & valid_hi;
            if hit_hi != 0 {
                Self::emit_fast_lane_hits(
                    base_doc + SWAR_CHUNK_BITS,
                    hit_hi,
                    [
                        vgetq_lane_u64(acc[0], 1),
                        vgetq_lane_u64(acc[1], 1),
                        vgetq_lane_u64(acc[2], 1),
                        vgetq_lane_u64(acc[3], 1),
                        vgetq_lane_u64(acc[4], 1),
                        vgetq_lane_u64(acc[5], 1),
                    ],
                    hits,
                    max_ov,
                );
            }
        }
    }

    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
    /// Builds an O(k) bitset shared-plane CSA factoring plan across locality-ordered `q_indices` with zero large stack buffers.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Full batch of query sparse representations.
    /// - `&[usize]` - Locality-ordered eligible query indices.
    /// - `&mut Vec<[u16; 64]>` - Heap storage for shared plane lists.
    /// - `&mut Vec<[u16; 64]>` - Heap storage for per-query residual planes.
    /// - `&mut Vec<u8>` - Per-query residual plane counts.
    /// - `&mut Vec<(usize, usize, usize, usize)>` - Output plan descriptors `(start_slot, group_len, shared_slot, shared_len)`.
    fn build_swar_shared_plan(
        &self,
        queries: &[&Sdr],
        q_indices: &[usize],
        shared_buf: &mut Vec<[u16; 64]>,
        unique_buf: &mut Vec<[u16; 64]>,
        unique_lens: &mut Vec<u8>,
        plan: &mut Vec<(usize, usize, usize, usize)>,
    ) {
        let total_q: usize = q_indices.len();
        unique_buf.resize(total_q, [0; 64]);
        unique_lens.resize(total_q, 0);
        plan.reserve(total_q);
        let mut slot_idx: usize = 0;
        let width_fits: bool = usize::from(self.get_width()) <= SWAR_SHARED_BITSET_WORDS * 64;
        let mut mask: [u64; SWAR_SHARED_BITSET_WORDS] = [0; SWAR_SHARED_BITSET_WORDS];
        while slot_idx < total_q {
            if width_fits && slot_idx + 2 <= total_q {
                let b0: &[u16] = queries[q_indices[slot_idx]].get_bits().as_slice();
                let b1: &[u16] = queries[q_indices[slot_idx + 1]].get_bits().as_slice();
                for &bit in b0 {
                    let idx: usize = usize::from(bit);
                    mask[idx >> 6] |= 1_u64 << (idx & 63);
                }
                let mut shared_arr: [u16; 64] = [0; 64];
                let mut n01: usize = 0;
                for &bit in b1 {
                    let idx: usize = usize::from(bit);
                    let hit: bool = (mask[idx >> 6] & (1_u64 << (idx & 63))) != 0;
                    shared_arr[n01] = bit;
                    n01 += usize::from(hit);
                }
                for &bit in b0 {
                    mask[usize::from(bit) >> 6] = 0;
                }
                if n01 >= SWAR_SHARED_MIN_BITS {
                    let s_slot: usize = shared_buf.len();
                    shared_buf.push(shared_arr);
                    let shared: &[u16] = &shared_buf[s_slot][..n01];
                    for &bit in shared {
                        let idx: usize = usize::from(bit);
                        mask[idx >> 6] |= 1_u64 << (idx & 63);
                    }
                    let u0_arr: &mut [u16; 64] = &mut unique_buf[slot_idx];
                    let mut u0: usize = 0;
                    for &bit in b0 {
                        let idx: usize = usize::from(bit);
                        let in_s: bool = (mask[idx >> 6] & (1_u64 << (idx & 63))) != 0;
                        u0_arr[u0] = bit;
                        u0 += usize::from(!in_s);
                    }
                    unique_lens[slot_idx] = u0 as u8;
                    let u1_arr: &mut [u16; 64] = &mut unique_buf[slot_idx + 1];
                    let mut u1: usize = 0;
                    for &bit in b1 {
                        let idx: usize = usize::from(bit);
                        let in_s: bool = (mask[idx >> 6] & (1_u64 << (idx & 63))) != 0;
                        u1_arr[u1] = bit;
                        u1 += usize::from(!in_s);
                    }
                    unique_lens[slot_idx + 1] = u1 as u8;
                    let mut grp_cnt: usize = 2;
                    while grp_cnt < SWAR_SHARED_MAX_GROUP && slot_idx + grp_cnt < total_q {
                        let bm: &[u16] =
                            queries[q_indices[slot_idx + grp_cnt]].get_bits().as_slice();
                        let um_arr: &mut [u16; 64] = &mut unique_buf[slot_idx + grp_cnt];
                        let mut um: usize = 0;
                        let mut hit_cnt: usize = 0;
                        for &bit in bm {
                            let idx: usize = usize::from(bit);
                            let in_s: bool = (mask[idx >> 6] & (1_u64 << (idx & 63))) != 0;
                            um_arr[um] = bit;
                            um += usize::from(!in_s);
                            hit_cnt += usize::from(in_s);
                        }
                        if hit_cnt == n01 {
                            unique_lens[slot_idx + grp_cnt] = um as u8;
                            grp_cnt += 1;
                        } else {
                            break;
                        }
                    }
                    for &bit in shared {
                        mask[usize::from(bit) >> 6] = 0;
                    }
                    plan.push((slot_idx, grp_cnt, s_slot, n01));
                    slot_idx += grp_cnt;
                    continue;
                }
                plan.push((slot_idx, 1, 0, 0));
                plan.push((slot_idx + 1, 1, 0, 0));
                slot_idx += 2;
                continue;
            }
            plan.push((slot_idx, 1, 0, 0));
            slot_idx += 1;
        }
    }

    /// Evaluates L1D/L2-tiled NEON blocks for a batch of eligible fast queries in a single matrix pass.
    ///
    /// On large corpora (`wpp >= SWAR_PACK_MIN_WPP`) with `>= SWAR_PACK_MIN_QUERIES` queries, applies
    /// GotoBLAS-style contiguous 2D tile packing per doc-tile with dynamic top-k threshold raising and
    /// mathematically sound upper-bound early-exit pruning.
    ///
    /// # Arguments
    ///
    /// - `(&[&Sdr], &[usize])` - Full batch of query SDRs paired with locality-ordered eligible query indices.
    /// - `&[u64; 6]` - Initial bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `&mut [u32]` - Per-slot dynamic effective minimum overlap thresholds.
    /// - `Option<usize>` - Optional per-query top-k cap enabling dynamic threshold raising.
    /// - `&mut [Vec<BitOverlap>]` - Destination hit lists aligned with `queries`.
    /// - `&mut [u32]` - Running per-slot maximum overlap slice.
    ///
    /// # Returns
    ///
    /// - `usize` - Starting 64-doc scalar SWAR chunk index after NEON-covered blocks.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    fn eval_swar_batch_neon_tiles(
        &self,
        batch: (&[&Sdr], &[usize]),
        masks: &[u64; 6],
        eff_thrs: &mut [u32],
        top_k: Option<usize>,
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) -> usize {
        let (queries, q_indices): (&[&Sdr], &[usize]) = batch;
        let wpp: usize = self.get_words_per_plane();
        let neon_chunks: usize = wpp / 4;
        if neon_chunks == 0 {
            return 0;
        }
        let planes: usize = usize::from(self.get_width());
        let tile_blocks: usize = if planes <= 1024 {
            SWAR_NEON_TILE_BLOCKS
        } else if planes <= 2048 {
            SWAR_NEON_TILE_BLOCKS_WIDE
        } else {
            SWAR_NEON_TILE_BLOCKS_ULTRA_WIDE
        };
        if wpp >= SWAR_PACK_MIN_WPP && q_indices.len() >= SWAR_PACK_MIN_QUERIES {
            let cap: usize = self.get_item_capacity();
            let src_ptr: *const u32 = self.get_words().as_ptr();
            let (active_planes, q_remapped, q_ranges): (Vec<u16>, Vec<u16>, Vec<(usize, usize)>) =
                self.build_packed_query_remap(queries, q_indices);
            let active_count: usize = active_planes.len();
            let (pair_bits, pairs): JaccardPairPlan =
                Self::build_packed_jaccard_pairs(active_count, &q_remapped, &q_ranges);
            let use_packed32_u16: bool = active_count <= 2048;
            let (pair_offs_u16, q_offs_u16): (Vec<u16>, Vec<u16>) = if use_packed32_u16 {
                (
                    pair_bits.iter().map(|&b: &u16| b << 5).collect(),
                    q_remapped.iter().map(|&b: &u16| b << 5).collect(),
                )
            } else {
                (Vec::new(), Vec::new())
            };
            let max_tile_words: usize = tile_blocks * 4;
            let stride_32: usize = active_count * 8 + 32;
            let needed_words: usize = (active_count * max_tile_words).max(stride_32 * 4);
            let mut q_masks_cache: Vec<[u64; 6]> = Vec::with_capacity(q_indices.len());
            let mut q_prune_cache: Vec<(usize, u32)> = Vec::with_capacity(q_indices.len());
            for (slot_idx, _) in q_indices.iter().enumerate() {
                let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                let cur_thr: u32 = eff_thrs[slot_idx];
                q_masks_cache.push(Self::make_fast_masks(cur_thr));
                q_prune_cache.push(Self::compute_prune_plan(r_end - r_start, cur_thr));
            }
            THREAD_SWAR_PACK_BUF.with(|cell: &RefCell<Vec<u32>>| {
                let mut pack_guard: RefMut<'_, Vec<u32>> = cell.borrow_mut();
                if pack_guard.len() < needed_words {
                    pack_guard.resize(needed_words, 0);
                }
                let base_ptr: *mut u32 = pack_guard.as_mut_ptr();
                let mut tile_start: usize = 0;
                while tile_start < neon_chunks {
                    if tile_start + 8 <= neon_chunks && use_packed32_u16 {
                        let word_start: usize = tile_start * 4;
                        // SAFETY: `pack_guard.len() >= 4 * stride_32`.
                        let p0: *mut u32 = base_ptr;
                        let p1: *mut u32 = unsafe { base_ptr.add(stride_32) };
                        let p2: *mut u32 = unsafe { base_ptr.add(stride_32 * 2) };
                        let p3: *mut u32 = unsafe { base_ptr.add(stride_32 * 3) };
                        for (compact_idx, &bit) in active_planes.iter().enumerate() {
                            // SAFETY: `bit < planes` and `word_start + 32 <= wpp`; each sub-tile holds `active_count * 8` `u32` words (`32B/plane`).
                            unsafe {
                                let row: *const u32 =
                                    src_ptr.add(usize::from(bit) * wpp + word_start);
                                let dst_off: usize = compact_idx * 8;
                                copy_nonoverlapping(row, p0.add(dst_off), 8);
                                copy_nonoverlapping(row.add(8), p1.add(dst_off), 8);
                                copy_nonoverlapping(row.add(16), p2.add(dst_off), 8);
                                copy_nonoverlapping(row.add(24), p3.add(dst_off), 8);
                            }
                        }
                        let sub_tiles: [(*const u8, usize); 4] = [
                            (p0.cast::<u8>(), tile_start * 128),
                            (p1.cast::<u8>(), (tile_start + 2) * 128),
                            (p2.cast::<u8>(), (tile_start + 4) * 128),
                            (p3.cast::<u8>(), (tile_start + 6) * 128),
                        ];
                        for (planes_base, base_doc) in sub_tiles {
                            for &(slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len) in
                                &pairs
                            {
                                let q_idx_a: usize = q_indices[slot_a];
                                let cur_thr_a: u32 = eff_thrs[slot_a];
                                let len_a: usize = s_len + ua_len;
                                let active_a: bool = cur_thr_a <= (len_a as u32);
                                if slot_b != usize::MAX {
                                    let q_idx_b: usize = q_indices[slot_b];
                                    let cur_thr_b: u32 = eff_thrs[slot_b];
                                    let len_b: usize = s_len + ub_len;
                                    let active_b: bool = cur_thr_b <= (len_b as u32);
                                    if active_a
                                        && active_b
                                        && s_len <= 31
                                        && q_prune_cache[slot_a].1 == 0
                                        && q_prune_cache[slot_b].1 == 0
                                    {
                                        let shared_slice: &[u16] =
                                            &pair_offs_u16[s_off..s_off + s_len];
                                        let ua_slice: &[u16] =
                                            &pair_offs_u16[ua_off..ua_off + ua_len];
                                        let ub_slice: &[u16] =
                                            &pair_offs_u16[ub_off..ub_off + ub_len];
                                        // SAFETY: NEON is baseline on little-endian aarch64 and `q_idx_a != q_idx_b` guarantees disjoint hit vectors.
                                        unsafe {
                                            let out_ptr: *mut Vec<BitOverlap> = out.as_mut_ptr();
                                            let max_ptr: *mut u32 = max_ovs.as_mut_ptr();
                                            let hits_a: &mut Vec<BitOverlap> =
                                                &mut *out_ptr.add(q_idx_a);
                                            let hits_b: &mut Vec<BitOverlap> =
                                                &mut *out_ptr.add(q_idx_b);
                                            let max_a: &mut u32 = &mut *max_ptr.add(slot_a);
                                            let max_b: &mut u32 = &mut *max_ptr.add(slot_b);
                                            Self::eval_swar_2q_pair5_packed32_u16_neon(
                                                planes_base,
                                                (base_doc, cap),
                                                (shared_slice, ua_slice, ub_slice),
                                                (
                                                    (cur_thr_a, &q_masks_cache[slot_a]),
                                                    (cur_thr_b, &q_masks_cache[slot_b]),
                                                ),
                                                (hits_a, max_a),
                                                (hits_b, max_b),
                                            );
                                        }
                                        continue;
                                    }
                                    for (slot_idx, q_idx) in [(slot_a, q_idx_a), (slot_b, q_idx_b)]
                                    {
                                        let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                                        let q_offs: &[u16] = &q_offs_u16[r_start..r_end];
                                        let cur_thr: u32 = eff_thrs[slot_idx];
                                        if cur_thr > (q_offs.len() as u32) {
                                            continue;
                                        }
                                        // SAFETY: NEON is baseline on little-endian aarch64 and all pre-scaled offsets stay in bounds.
                                        unsafe {
                                            Self::eval_swar_single_packed32_u16_neon(
                                                planes_base,
                                                (base_doc, cap),
                                                q_offs,
                                                (cur_thr, &q_masks_cache[slot_idx]),
                                                q_prune_cache[slot_idx],
                                                &mut out[q_idx],
                                                &mut max_ovs[slot_idx],
                                            );
                                        }
                                    }
                                    continue;
                                }
                                if !active_a {
                                    continue;
                                }
                                let (r_start, r_end): (usize, usize) = q_ranges[slot_a];
                                let q_offs: &[u16] = &q_offs_u16[r_start..r_end];
                                // SAFETY: NEON is baseline on little-endian aarch64 and all pre-scaled offsets stay in bounds.
                                unsafe {
                                    Self::eval_swar_single_packed32_u16_neon(
                                        planes_base,
                                        (base_doc, cap),
                                        q_offs,
                                        (cur_thr_a, &q_masks_cache[slot_a]),
                                        q_prune_cache[slot_a],
                                        &mut out[q_idx_a],
                                        &mut max_ovs[slot_a],
                                    );
                                }
                            }
                        }
                        if let Some(k) = top_k {
                            for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                                if out[q_idx].len() >= k {
                                    let cur_thr: u32 = eff_thrs[slot_idx];
                                    let new_thr: u32 = Self::raise_top_k_threshold(
                                        &out[q_idx],
                                        k,
                                        cur_thr,
                                        max_ovs[slot_idx],
                                    );
                                    if new_thr != cur_thr {
                                        let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                                        eff_thrs[slot_idx] = new_thr;
                                        q_masks_cache[slot_idx] = Self::make_fast_masks(new_thr);
                                        q_prune_cache[slot_idx] =
                                            Self::compute_prune_plan(r_end - r_start, new_thr);
                                    }
                                }
                            }
                        }
                        tile_start += 8;
                        continue;
                    }
                    let tile_end: usize = (tile_start + tile_blocks).min(neon_chunks);
                    let tile_words: usize = (tile_end - tile_start) * 4;
                    let word_start: usize = tile_start * 4;
                    for (compact_idx, &bit) in active_planes.iter().enumerate() {
                        // SAFETY: `bit < planes` and `word_start + tile_words <= wpp`; `base_ptr` holds `active_count * max_tile_words` words.
                        unsafe {
                            copy_nonoverlapping(
                                src_ptr.add(usize::from(bit) * wpp + word_start),
                                base_ptr.add(compact_idx * tile_words),
                                tile_words,
                            );
                        }
                    }
                    for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                        let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                        let q_bits: &[u16] = &q_remapped[r_start..r_end];
                        let cur_thr: u32 = eff_thrs[slot_idx];
                        if cur_thr > (q_bits.len() as u32) {
                            continue;
                        }
                        let prev_len: usize = out[q_idx].len();
                        // SAFETY: NEON is baseline on little-endian aarch64 and all remapped bits are `< active_count`.
                        unsafe {
                            Self::eval_swar_fast_neon_raw(
                                (base_ptr, tile_words, tile_start),
                                (tile_start, tile_end, cap),
                                q_bits,
                                &q_masks_cache[slot_idx],
                                q_prune_cache[slot_idx],
                                &mut out[q_idx],
                                &mut max_ovs[slot_idx],
                            );
                        }
                        if let Some(k) = top_k
                            && out[q_idx].len() > prev_len
                        {
                            let new_thr: u32 = Self::raise_top_k_threshold(
                                &out[q_idx],
                                k,
                                cur_thr,
                                max_ovs[slot_idx],
                            );
                            if new_thr != cur_thr {
                                eff_thrs[slot_idx] = new_thr;
                                q_masks_cache[slot_idx] = Self::make_fast_masks(new_thr);
                                q_prune_cache[slot_idx] =
                                    Self::compute_prune_plan(q_bits.len(), new_thr);
                            }
                        }
                    }
                    tile_start = tile_end;
                }
            });
            return neon_chunks * 2;
        }
        let mut shared_buf: Vec<[u16; 64]> = Vec::new();
        let mut unique_buf: Vec<[u16; 64]> = Vec::new();
        let mut unique_lens: Vec<u8> = Vec::new();
        let mut plan: Vec<(usize, usize, usize, usize)> = Vec::new();
        self.build_swar_shared_plan(
            queries,
            q_indices,
            &mut shared_buf,
            &mut unique_buf,
            &mut unique_lens,
            &mut plan,
        );
        let mut tile_start: usize = 0;
        while tile_start < neon_chunks {
            let tile_end: usize = (tile_start + tile_blocks).min(neon_chunks);
            for &(slot_idx, cnt, s_slot, s_len) in &plan {
                if cnt == 1 {
                    let q_idx: usize = q_indices[slot_idx];
                    let q_bits: &[u16] = queries[q_idx].get_bits().as_slice();
                    let cur_thr: u32 = eff_thrs[slot_idx];
                    if cur_thr > (q_bits.len() as u32) {
                        continue;
                    }
                    let q_masks: [u64; 6] = Self::make_fast_masks(cur_thr);
                    let prune_plan: (usize, u32) = Self::compute_prune_plan(q_bits.len(), cur_thr);
                    let prev_len: usize = out[q_idx].len();
                    // SAFETY: NEON is baseline on little-endian aarch64 and `tile_end * 4 <= wpp`.
                    unsafe {
                        Self::eval_swar_fast_neon(
                            self,
                            (tile_start, tile_end),
                            q_bits,
                            &q_masks,
                            prune_plan,
                            &mut out[q_idx],
                            &mut max_ovs[slot_idx],
                        );
                    }
                    if let Some(k) = top_k
                        && out[q_idx].len() > prev_len
                    {
                        eff_thrs[slot_idx] =
                            Self::raise_top_k_threshold(&out[q_idx], k, cur_thr, max_ovs[slot_idx]);
                    }
                } else {
                    let shared: &[u16] = &shared_buf[s_slot][..s_len];
                    // SAFETY: NEON is baseline on little-endian aarch64 and `tile_end * 4 <= wpp`.
                    unsafe {
                        Self::eval_swar_fast_neon_shared(
                            self,
                            (tile_start, tile_end),
                            (
                                shared,
                                unique_buf[slot_idx..].as_ptr(),
                                &unique_lens[slot_idx..slot_idx + cnt],
                            ),
                            &q_indices[slot_idx..slot_idx + cnt],
                            masks,
                            out,
                            &mut max_ovs[slot_idx..slot_idx + cnt],
                        );
                    }
                }
            }
            tile_start = tile_end;
        }
        neon_chunks * 2
    }

    /// Advances a 5-plane AVX-512F vertical accumulator (sums `<= 31`) by four 512-lane vectors using `vpternlogq` 3:2 CSA.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m512i; 5]` - 5-plane AVX-512F vertical accumulator.
    /// - `__m512i` - First 512-lane bit-plane vector.
    /// - `__m512i` - Second 512-lane bit-plane vector.
    /// - `__m512i` - Third 512-lane bit-plane vector.
    /// - `__m512i` - Fourth 512-lane bit-plane vector.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_csa5_add_4(
        acc: &mut [__m512i; 5],
        w0: __m512i,
        w1: __m512i,
        w2: __m512i,
        w3: __m512i,
    ) {
        let s0: __m512i = _mm512_ternarylogic_epi64::<0x96>(acc[0], w0, w1);
        let k1_a: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[0], w0, w1);
        acc[0] = _mm512_ternarylogic_epi64::<0x96>(s0, w2, w3);
        let k1_b: __m512i = _mm512_ternarylogic_epi64::<0xE8>(s0, w2, w3);
        let k2: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[1], k1_a, k1_b);
        acc[1] = _mm512_ternarylogic_epi64::<0x96>(acc[1], k1_a, k1_b);
        let k3: __m512i = _mm512_and_si512(acc[2], k2);
        acc[2] = _mm512_xor_si512(acc[2], k2);
        let k4: __m512i = _mm512_and_si512(acc[3], k3);
        acc[3] = _mm512_xor_si512(acc[3], k3);
        acc[4] = _mm512_xor_si512(acc[4], k4);
    }

    /// Advances a 5-plane AVX-512F vertical accumulator (sums `<= 31`) by one 512-lane vector.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m512i; 5]` - 5-plane AVX-512F vertical accumulator.
    /// - `__m512i` - Loaded 512-lane bit-plane vector.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_csa5_add_1(acc: &mut [__m512i; 5], w: __m512i) {
        let k0: __m512i = _mm512_and_si512(acc[0], w);
        acc[0] = _mm512_xor_si512(acc[0], w);
        let k1: __m512i = _mm512_and_si512(acc[1], k0);
        acc[1] = _mm512_xor_si512(acc[1], k0);
        let k2: __m512i = _mm512_and_si512(acc[2], k1);
        acc[2] = _mm512_xor_si512(acc[2], k1);
        let k3: __m512i = _mm512_and_si512(acc[3], k2);
        acc[3] = _mm512_xor_si512(acc[3], k2);
        acc[4] = _mm512_xor_si512(acc[4], k3);
    }

    /// Computes a specialized branchless AVX-512F `>= thr` mask for common small thresholds `1..=8`.
    ///
    /// # Arguments
    ///
    /// - `&[__m512i; 6]` - 6-plane AVX-512F vertical accumulator.
    /// - `u32` - Effective inclusive overlap threshold (`1..=63`).
    /// - `&[u64; 6]` - Precomputed bit-replicated threshold masks used when `thr > 8`.
    ///
    /// # Returns
    ///
    /// - `__m512i` - 512-lane bitmask of lanes meeting or exceeding `thr`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_threshold_ge_fast(acc: &[__m512i; 6], thr: u32, masks: &[u64; 6]) -> __m512i {
        let hi3: __m512i = _mm512_ternarylogic_epi64::<0xFE>(acc[3], acc[4], acc[5]);
        match thr {
            1 => _mm512_or_si512(
                _mm512_ternarylogic_epi64::<0xFE>(acc[0], acc[1], acc[2]),
                hi3,
            ),
            2 => _mm512_ternarylogic_epi64::<0xFE>(acc[1], acc[2], hi3),
            3 => _mm512_or_si512(
                _mm512_ternarylogic_epi64::<0xEA>(acc[0], acc[1], acc[2]),
                hi3,
            ),
            4 => _mm512_or_si512(acc[2], hi3),
            5 => _mm512_or_si512(
                _mm512_and_si512(_mm512_or_si512(acc[0], acc[1]), acc[2]),
                hi3,
            ),
            6 => _mm512_or_si512(_mm512_and_si512(acc[1], acc[2]), hi3),
            7 => _mm512_or_si512(
                _mm512_ternarylogic_epi64::<0x80>(acc[0], acc[1], acc[2]),
                hi3,
            ),
            8 => hi3,
            _ => {
                let ones: __m512i = _mm512_set1_epi64(-1);
                let vmasks: [__m512i; 6] = [
                    _mm512_set1_epi64(masks[0] as i64),
                    _mm512_set1_epi64(masks[1] as i64),
                    _mm512_set1_epi64(masks[2] as i64),
                    _mm512_set1_epi64(masks[3] as i64),
                    _mm512_set1_epi64(masks[4] as i64),
                    _mm512_set1_epi64(masks[5] as i64),
                ];
                unsafe { Self::avx512_threshold_ge(acc, &vmasks, ones) }
            }
        }
    }

    /// Accumulates pre-scaled byte offsets (`compact_idx << 6`) into a 5-plane AVX-512F vertical accumulator (`sums <= 31`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed 64B-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32]` - Pre-scaled byte offsets (`compact_idx << 6`).
    /// - `&mut [__m512i; 5]` - 5-plane AVX-512F vertical accumulator.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_accum_single5_packed64_off(
        bytes_ptr: *const u8,
        offs: &[u32],
        acc: &mut [__m512i; 5],
    ) {
        let (quads, rem): (&[[u32; 4]], &[u32]) = offs.as_chunks::<4>();
        unsafe {
            for quad in quads {
                Self::avx512_csa5_add_4(
                    acc,
                    _mm512_loadu_si512(bytes_ptr.add(quad[0] as usize).cast::<__m512i>()),
                    _mm512_loadu_si512(bytes_ptr.add(quad[1] as usize).cast::<__m512i>()),
                    _mm512_loadu_si512(bytes_ptr.add(quad[2] as usize).cast::<__m512i>()),
                    _mm512_loadu_si512(bytes_ptr.add(quad[3] as usize).cast::<__m512i>()),
                );
            }
            for &off in rem {
                Self::avx512_csa5_add_1(
                    acc,
                    _mm512_loadu_si512(bytes_ptr.add(off as usize).cast::<__m512i>()),
                );
            }
        }
    }

    /// Accumulates pre-scaled byte offsets (`compact_idx << 6`) into a 6-plane AVX-512F vertical accumulator.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed 64B-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32]` - Pre-scaled byte offsets (`compact_idx << 6`).
    /// - `&mut [__m512i; 6]` - 6-plane AVX-512F vertical accumulator.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_accum_single6_packed64_off(
        bytes_ptr: *const u8,
        offs: &[u32],
        acc: &mut [__m512i; 6],
    ) {
        let (quads, rem): (&[[u32; 4]], &[u32]) = offs.as_chunks::<4>();
        unsafe {
            for quad in quads {
                Self::avx512_csa_add_4(
                    acc,
                    _mm512_loadu_si512(bytes_ptr.add(quad[0] as usize).cast::<__m512i>()),
                    _mm512_loadu_si512(bytes_ptr.add(quad[1] as usize).cast::<__m512i>()),
                    _mm512_loadu_si512(bytes_ptr.add(quad[2] as usize).cast::<__m512i>()),
                    _mm512_loadu_si512(bytes_ptr.add(quad[3] as usize).cast::<__m512i>()),
                );
            }
            for &off in rem {
                Self::avx512_csa_add_1(
                    acc,
                    _mm512_loadu_si512(bytes_ptr.add(off as usize).cast::<__m512i>()),
                );
            }
        }
    }

    /// Evaluates a Jaccard-paired `(q_a, q_b)` query pair across a 512-doc block using a `2Q x 5-plane` (`10` ZMM regs) zero-spill AVX-512F microkernel.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed 64B-per-plane L1D sub-tile base byte pointer.
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for the 512-doc block.
    /// - `(&[u32], &[u32], &[u32])` - `(shared_offs, unique_a_offs, unique_b_offs)` pre-scaled byte offsets.
    /// - `(QueryThrMask<'_>, QueryThrMask<'_>)` - Threshold and mask pairs for `(q_a, q_b)`.
    /// - `(&mut Vec<BitOverlap>, &mut u32)` - Hit collector and running max overlap for `q_a`.
    /// - `(&mut Vec<BitOverlap>, &mut u32)` - Hit collector and running max overlap for `q_b`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn eval_swar_2q_block5_packed64_avx512(
        bytes_ptr: *const u8,
        doc_cap: (usize, usize),
        bit_offs: (&[u32], &[u32], &[u32]),
        thrs: (QueryThrMask<'_>, QueryThrMask<'_>),
        out_a: (&mut Vec<BitOverlap>, &mut u32),
        out_b: (&mut Vec<BitOverlap>, &mut u32),
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        let (shared, ua, ub): (&[u32], &[u32], &[u32]) = bit_offs;
        let ((thr_a, masks_a), (thr_b, masks_b)): (QueryThrMask<'_>, QueryThrMask<'_>) = thrs;
        let (hits_a, max_a): (&mut Vec<BitOverlap>, &mut u32) = out_a;
        let (hits_b, max_b): (&mut Vec<BitOverlap>, &mut u32) = out_b;
        let s_len: usize = shared.len();
        let zero: __m512i = _mm512_set1_epi64(0);
        let mut a: [__m512i; 5] = [zero; 5];
        unsafe {
            Self::avx512_accum_single5_packed64_off(bytes_ptr, shared, &mut a);
            let mut b: [__m512i; 5] = a;
            let acc_a: [__m512i; 6] = if s_len + ua.len() <= 31 {
                Self::avx512_accum_single5_packed64_off(bytes_ptr, ua, &mut a);
                [a[0], a[1], a[2], a[3], a[4], zero]
            } else {
                let safe_a: usize = 31usize - s_len;
                Self::avx512_accum_single5_packed64_off(bytes_ptr, &ua[..safe_a], &mut a);
                let mut f: [__m512i; 6] = [a[0], a[1], a[2], a[3], a[4], zero];
                Self::avx512_accum_single6_packed64_off(bytes_ptr, &ua[safe_a..], &mut f);
                f
            };
            let ge_a: __m512i = Self::avx512_threshold_ge_fast(&acc_a, thr_a, masks_a);
            if _mm512_test_epi64_mask(ge_a, ge_a) != 0 {
                Self::avx512_emit_block_hits(base_doc, cap, ge_a, &acc_a, hits_a, max_a);
            }
            let acc_b: [__m512i; 6] = if s_len + ub.len() <= 31 {
                Self::avx512_accum_single5_packed64_off(bytes_ptr, ub, &mut b);
                [b[0], b[1], b[2], b[3], b[4], zero]
            } else {
                let safe_b: usize = 31usize - s_len;
                Self::avx512_accum_single5_packed64_off(bytes_ptr, &ub[..safe_b], &mut b);
                let mut f: [__m512i; 6] = [b[0], b[1], b[2], b[3], b[4], zero];
                Self::avx512_accum_single6_packed64_off(bytes_ptr, &ub[safe_b..], &mut f);
                f
            };
            let ge_b: __m512i = Self::avx512_threshold_ge_fast(&acc_b, thr_b, masks_b);
            if _mm512_test_epi64_mask(ge_b, ge_b) != 0 {
                Self::avx512_emit_block_hits(base_doc, cap, ge_b, &acc_b, hits_b, max_b);
            }
        }
    }

    /// Advances a 5-plane AVX2 vertical accumulator (sums `<= 31`) by eight 256-lane vectors using an 8-input Harley-Seal CSA tree.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m256i; 5]` - 5-plane AVX2 vertical accumulator.
    /// - `[__m256i; 8]` - Eight loaded 256-lane bit-plane vectors.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_csa5_add_8(acc: &mut [__m256i; 5], w: [__m256i; 8]) {
        let ab0: __m256i = _mm256_xor_si256(acc[0], w[0]);
        let s0: __m256i = _mm256_xor_si256(ab0, w[1]);
        let c0: __m256i =
            _mm256_or_si256(_mm256_and_si256(acc[0], w[0]), _mm256_and_si256(ab0, w[1]));
        let ab1: __m256i = _mm256_xor_si256(w[2], w[3]);
        let s1: __m256i = _mm256_xor_si256(ab1, w[4]);
        let c1: __m256i =
            _mm256_or_si256(_mm256_and_si256(w[2], w[3]), _mm256_and_si256(ab1, w[4]));
        let ab2: __m256i = _mm256_xor_si256(w[5], w[6]);
        let s2: __m256i = _mm256_xor_si256(ab2, w[7]);
        let c2: __m256i =
            _mm256_or_si256(_mm256_and_si256(w[5], w[6]), _mm256_and_si256(ab2, w[7]));
        let ab3: __m256i = _mm256_xor_si256(s0, s1);
        acc[0] = _mm256_xor_si256(ab3, s2);
        let c3: __m256i = _mm256_or_si256(_mm256_and_si256(s0, s1), _mm256_and_si256(ab3, s2));
        let cd0: __m256i = _mm256_xor_si256(acc[1], c0);
        let t0: __m256i = _mm256_xor_si256(cd0, c1);
        let d0: __m256i = _mm256_or_si256(_mm256_and_si256(acc[1], c0), _mm256_and_si256(cd0, c1));
        let cd1: __m256i = _mm256_xor_si256(t0, c2);
        acc[1] = _mm256_xor_si256(cd1, c3);
        let d1: __m256i = _mm256_or_si256(_mm256_and_si256(t0, c2), _mm256_and_si256(cd1, c3));
        let ef0: __m256i = _mm256_xor_si256(acc[2], d0);
        let e0: __m256i = _mm256_or_si256(_mm256_and_si256(acc[2], d0), _mm256_and_si256(ef0, d1));
        acc[2] = _mm256_xor_si256(ef0, d1);
        let k4: __m256i = _mm256_and_si256(acc[3], e0);
        acc[3] = _mm256_xor_si256(acc[3], e0);
        acc[4] = _mm256_xor_si256(acc[4], k4);
    }

    /// Advances a 5-plane AVX2 vertical accumulator (sums `<= 31`) by four 256-lane vectors.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m256i; 5]` - 5-plane AVX2 vertical accumulator.
    /// - `__m256i` - First 256-lane bit-plane vector.
    /// - `__m256i` - Second 256-lane bit-plane vector.
    /// - `__m256i` - Third 256-lane bit-plane vector.
    /// - `__m256i` - Fourth 256-lane bit-plane vector.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_csa5_add_4(
        acc: &mut [__m256i; 5],
        w0: __m256i,
        w1: __m256i,
        w2: __m256i,
        w3: __m256i,
    ) {
        let ab0: __m256i = _mm256_xor_si256(acc[0], w0);
        let s0: __m256i = _mm256_xor_si256(ab0, w1);
        let k1_a: __m256i =
            _mm256_or_si256(_mm256_and_si256(acc[0], w0), _mm256_and_si256(ab0, w1));
        let ab1: __m256i = _mm256_xor_si256(s0, w2);
        acc[0] = _mm256_xor_si256(ab1, w3);
        let k1_b: __m256i = _mm256_or_si256(_mm256_and_si256(s0, w2), _mm256_and_si256(ab1, w3));
        let ab2: __m256i = _mm256_xor_si256(acc[1], k1_a);
        let k2: __m256i =
            _mm256_or_si256(_mm256_and_si256(acc[1], k1_a), _mm256_and_si256(ab2, k1_b));
        acc[1] = _mm256_xor_si256(ab2, k1_b);
        let k3: __m256i = _mm256_and_si256(acc[2], k2);
        acc[2] = _mm256_xor_si256(acc[2], k2);
        let k4: __m256i = _mm256_and_si256(acc[3], k3);
        acc[3] = _mm256_xor_si256(acc[3], k3);
        acc[4] = _mm256_xor_si256(acc[4], k4);
    }

    /// Advances a 5-plane AVX2 vertical accumulator (sums `<= 31`) by one 256-lane vector.
    ///
    /// # Arguments
    ///
    /// - `&mut [__m256i; 5]` - 5-plane AVX2 vertical accumulator.
    /// - `__m256i` - Loaded 256-lane bit-plane vector.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_csa5_add_1(acc: &mut [__m256i; 5], w: __m256i) {
        let k0: __m256i = _mm256_and_si256(acc[0], w);
        acc[0] = _mm256_xor_si256(acc[0], w);
        let k1: __m256i = _mm256_and_si256(acc[1], k0);
        acc[1] = _mm256_xor_si256(acc[1], k0);
        let k2: __m256i = _mm256_and_si256(acc[2], k1);
        acc[2] = _mm256_xor_si256(acc[2], k1);
        let k3: __m256i = _mm256_and_si256(acc[3], k2);
        acc[3] = _mm256_xor_si256(acc[3], k2);
        acc[4] = _mm256_xor_si256(acc[4], k3);
    }

    /// Computes a specialized branchless AVX2 `>= thr` mask for common small thresholds `1..=8`.
    ///
    /// # Arguments
    ///
    /// - `&[__m256i; 6]` - 6-plane AVX2 vertical accumulator.
    /// - `u32` - Effective inclusive overlap threshold (`1..=63`).
    /// - `&[u64; 6]` - Precomputed bit-replicated threshold masks used when `thr > 8`.
    ///
    /// # Returns
    ///
    /// - `__m256i` - 256-lane bitmask of lanes meeting or exceeding `thr`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_threshold_ge_fast(acc: &[__m256i; 6], thr: u32, masks: &[u64; 6]) -> __m256i {
        let hi3: __m256i = _mm256_or_si256(_mm256_or_si256(acc[3], acc[4]), acc[5]);
        match thr {
            1 => _mm256_or_si256(
                _mm256_or_si256(_mm256_or_si256(acc[0], acc[1]), acc[2]),
                hi3,
            ),
            2 => _mm256_or_si256(_mm256_or_si256(acc[1], acc[2]), hi3),
            3 => _mm256_or_si256(
                _mm256_or_si256(_mm256_and_si256(acc[0], acc[1]), acc[2]),
                hi3,
            ),
            4 => _mm256_or_si256(acc[2], hi3),
            5 => _mm256_or_si256(
                _mm256_and_si256(_mm256_or_si256(acc[0], acc[1]), acc[2]),
                hi3,
            ),
            6 => _mm256_or_si256(_mm256_and_si256(acc[1], acc[2]), hi3),
            7 => _mm256_or_si256(
                _mm256_and_si256(_mm256_and_si256(acc[0], acc[1]), acc[2]),
                hi3,
            ),
            8 => hi3,
            _ => {
                let ones: __m256i = _mm256_set1_epi64x(-1);
                let vmasks: [__m256i; 6] = [
                    _mm256_set1_epi64x(masks[0] as i64),
                    _mm256_set1_epi64x(masks[1] as i64),
                    _mm256_set1_epi64x(masks[2] as i64),
                    _mm256_set1_epi64x(masks[3] as i64),
                    _mm256_set1_epi64x(masks[4] as i64),
                    _mm256_set1_epi64x(masks[5] as i64),
                ];
                unsafe { Self::avx2_threshold_ge(acc, &vmasks, ones) }
            }
        }
    }

    /// Accumulates pre-scaled byte offsets (`compact_idx << 5`) into a 5-plane AVX2 vertical accumulator (`sums <= 31`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed 32B-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32]` - Pre-scaled byte offsets (`compact_idx << 5`).
    /// - `&mut [__m256i; 5]` - 5-plane AVX2 vertical accumulator.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_accum_single5_packed32_off(
        bytes_ptr: *const u8,
        offs: &[u32],
        acc: &mut [__m256i; 5],
    ) {
        let (octets, after_oct): (&[[u32; 8]], &[u32]) = offs.as_chunks::<8>();
        let (quads, rem): (&[[u32; 4]], &[u32]) = after_oct.as_chunks::<4>();
        unsafe {
            for oct in octets {
                Self::avx2_csa5_add_8(
                    acc,
                    [
                        _mm256_loadu_si256(bytes_ptr.add(oct[0] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[1] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[2] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[3] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[4] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[5] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[6] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[7] as usize).cast::<__m256i>()),
                    ],
                );
            }
            for quad in quads {
                Self::avx2_csa5_add_4(
                    acc,
                    _mm256_loadu_si256(bytes_ptr.add(quad[0] as usize).cast::<__m256i>()),
                    _mm256_loadu_si256(bytes_ptr.add(quad[1] as usize).cast::<__m256i>()),
                    _mm256_loadu_si256(bytes_ptr.add(quad[2] as usize).cast::<__m256i>()),
                    _mm256_loadu_si256(bytes_ptr.add(quad[3] as usize).cast::<__m256i>()),
                );
            }
            for &off in rem {
                Self::avx2_csa5_add_1(
                    acc,
                    _mm256_loadu_si256(bytes_ptr.add(off as usize).cast::<__m256i>()),
                );
            }
        }
    }

    /// Accumulates pre-scaled byte offsets (`compact_idx << 5`) into a 6-plane AVX2 vertical accumulator.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed 32B-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32]` - Pre-scaled byte offsets (`compact_idx << 5`).
    /// - `&mut [__m256i; 6]` - 6-plane AVX2 vertical accumulator.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_accum_single6_packed32_off(
        bytes_ptr: *const u8,
        offs: &[u32],
        acc: &mut [__m256i; 6],
    ) {
        let (octets, after_oct): (&[[u32; 8]], &[u32]) = offs.as_chunks::<8>();
        let (quads, rem): (&[[u32; 4]], &[u32]) = after_oct.as_chunks::<4>();
        unsafe {
            for oct in octets {
                Self::avx2_csa_add_8(
                    acc,
                    [
                        _mm256_loadu_si256(bytes_ptr.add(oct[0] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[1] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[2] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[3] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[4] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[5] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[6] as usize).cast::<__m256i>()),
                        _mm256_loadu_si256(bytes_ptr.add(oct[7] as usize).cast::<__m256i>()),
                    ],
                );
            }
            for quad in quads {
                Self::avx2_csa_add_4(
                    acc,
                    _mm256_loadu_si256(bytes_ptr.add(quad[0] as usize).cast::<__m256i>()),
                    _mm256_loadu_si256(bytes_ptr.add(quad[1] as usize).cast::<__m256i>()),
                    _mm256_loadu_si256(bytes_ptr.add(quad[2] as usize).cast::<__m256i>()),
                    _mm256_loadu_si256(bytes_ptr.add(quad[3] as usize).cast::<__m256i>()),
                );
            }
            for &off in rem {
                Self::avx2_csa_add_1(
                    acc,
                    _mm256_loadu_si256(bytes_ptr.add(off as usize).cast::<__m256i>()),
                );
            }
        }
    }

    /// Evaluates a Jaccard-paired `(q_a, q_b)` query pair across a 256-doc block using a `2Q x 5-plane` (`10` YMM regs) zero-spill AVX2 microkernel.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed 32B-per-plane L1D sub-tile base byte pointer.
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for the 256-doc block.
    /// - `(&[u32], &[u32], &[u32])` - `(shared_offs, unique_a_offs, unique_b_offs)` pre-scaled byte offsets.
    /// - `(QueryThrMask<'_>, QueryThrMask<'_>)` - Threshold and mask pairs for `(q_a, q_b)`.
    /// - `(&mut Vec<BitOverlap>, &mut u32)` - Hit collector and running max overlap for `q_a`.
    /// - `(&mut Vec<BitOverlap>, &mut u32)` - Hit collector and running max overlap for `q_b`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn eval_swar_2q_block5_packed32_avx2(
        bytes_ptr: *const u8,
        doc_cap: (usize, usize),
        bit_offs: (&[u32], &[u32], &[u32]),
        thrs: (QueryThrMask<'_>, QueryThrMask<'_>),
        out_a: (&mut Vec<BitOverlap>, &mut u32),
        out_b: (&mut Vec<BitOverlap>, &mut u32),
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        let (shared, ua, ub): (&[u32], &[u32], &[u32]) = bit_offs;
        let ((thr_a, masks_a), (thr_b, masks_b)): (QueryThrMask<'_>, QueryThrMask<'_>) = thrs;
        let (hits_a, max_a): (&mut Vec<BitOverlap>, &mut u32) = out_a;
        let (hits_b, max_b): (&mut Vec<BitOverlap>, &mut u32) = out_b;
        let s_len: usize = shared.len();
        let zero: __m256i = _mm256_set1_epi64x(0);
        let mut a: [__m256i; 5] = [zero; 5];
        unsafe {
            Self::avx2_accum_single5_packed32_off(bytes_ptr, shared, &mut a);
            let mut b: [__m256i; 5] = a;
            let acc_a: [__m256i; 6] = if s_len + ua.len() <= 31 {
                Self::avx2_accum_single5_packed32_off(bytes_ptr, ua, &mut a);
                [a[0], a[1], a[2], a[3], a[4], zero]
            } else {
                let safe_a: usize = 31usize - s_len;
                Self::avx2_accum_single5_packed32_off(bytes_ptr, &ua[..safe_a], &mut a);
                let mut f: [__m256i; 6] = [a[0], a[1], a[2], a[3], a[4], zero];
                Self::avx2_accum_single6_packed32_off(bytes_ptr, &ua[safe_a..], &mut f);
                f
            };
            let ge_a: __m256i = Self::avx2_threshold_ge_fast(&acc_a, thr_a, masks_a);
            if _mm256_testz_si256(ge_a, ge_a) == 0 {
                Self::avx2_emit_block_hits(base_doc, cap, ge_a, &acc_a, hits_a, max_a);
            }
            let acc_b: [__m256i; 6] = if s_len + ub.len() <= 31 {
                Self::avx2_accum_single5_packed32_off(bytes_ptr, ub, &mut b);
                [b[0], b[1], b[2], b[3], b[4], zero]
            } else {
                let safe_b: usize = 31usize - s_len;
                Self::avx2_accum_single5_packed32_off(bytes_ptr, &ub[..safe_b], &mut b);
                let mut f: [__m256i; 6] = [b[0], b[1], b[2], b[3], b[4], zero];
                Self::avx2_accum_single6_packed32_off(bytes_ptr, &ub[safe_b..], &mut f);
                f
            };
            let ge_b: __m256i = Self::avx2_threshold_ge_fast(&acc_b, thr_b, masks_b);
            if _mm256_testz_si256(ge_b, ge_b) == 0 {
                Self::avx2_emit_block_hits(base_doc, cap, ge_b, &acc_b, hits_b, max_b);
            }
        }
    }

    /// Evaluates L1D-tiled AVX-512F and AVX2 blocks with GotoBLAS 2D tile packing, Jaccard 2Q x 5-plane microkernels, and dynamic top-k pruning on x86_64.
    ///
    /// # Arguments
    ///
    /// - `(&[&Sdr], &[usize])` - Full batch of query SDRs paired with locality-ordered eligible query indices.
    /// - `&[u64; 6]` - Initial bit-replicated threshold masks for the 6-bit vertical adder.
    /// - `&mut [u32]` - Per-slot dynamic effective minimum overlap thresholds.
    /// - `Option<usize>` - Optional per-query top-k cap enabling dynamic threshold raising.
    /// - `&mut [Vec<BitOverlap>]` - Destination hit lists aligned with `queries`.
    /// - `&mut [u32]` - Running per-slot maximum overlap slice.
    ///
    /// # Returns
    ///
    /// - `usize` - Starting 64-doc scalar SWAR chunk index after x86 SIMD-covered blocks.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    fn eval_swar_batch_x86_tiles(
        &self,
        batch: (&[&Sdr], &[usize]),
        masks: &[u64; 6],
        eff_thrs: &mut [u32],
        top_k: Option<usize>,
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) -> usize {
        let (queries, q_indices): (&[&Sdr], &[usize]) = batch;
        let use_avx512f: bool = {
            #[cfg(target_feature = "avx512f")]
            {
                true
            }
            #[cfg(not(target_feature = "avx512f"))]
            #[cfg(not(debug_assertions))]
            {
                has_x86_avx512f()
            }
            #[cfg(not(target_feature = "avx512f"))]
            #[cfg(debug_assertions)]
            {
                false
            }
        };
        let use_avx2: bool = {
            #[cfg(target_feature = "avx2")]
            {
                true
            }
            #[cfg(not(target_feature = "avx2"))]
            #[cfg(not(debug_assertions))]
            {
                has_x86_avx2()
            }
            #[cfg(not(target_feature = "avx2"))]
            #[cfg(debug_assertions)]
            {
                false
            }
        };
        let wpp: usize = self.get_words_per_plane();
        let avx512_chunks: usize = if use_avx512f { wpp / 16 } else { 0 };
        let avx2_chunks: usize = if use_avx2 { wpp / 8 } else { 0 };
        if avx512_chunks == 0 && avx2_chunks == 0 {
            return 0;
        }
        if wpp >= SWAR_PACK_MIN_WPP && q_indices.len() >= SWAR_PACK_MIN_QUERIES {
            let cap: usize = self.get_item_capacity();
            let src_ptr: *const u32 = self.get_words().as_ptr();
            let (active_planes, q_remapped, q_ranges): (Vec<u16>, Vec<u16>, Vec<(usize, usize)>) =
                self.build_packed_query_remap(queries, q_indices);
            let active_count: usize = active_planes.len();
            let (pair_bits, pairs): JaccardPairPlan =
                Self::build_packed_jaccard_pairs(active_count, &q_remapped, &q_ranges);
            let mut q_masks_cache: Vec<[u64; 6]> = Vec::with_capacity(q_indices.len());
            let mut q_prune_cache: Vec<(usize, u32)> = Vec::with_capacity(q_indices.len());
            for (slot_idx, _) in q_indices.iter().enumerate() {
                let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                let cur_thr: u32 = eff_thrs[slot_idx];
                q_masks_cache.push(Self::make_fast_masks(cur_thr));
                q_prune_cache.push(Self::compute_prune_plan(r_end - r_start, cur_thr));
            }
            let mut done_chunks: usize = 0;
            #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
            if avx512_chunks > 0 {
                let pair_offs64: Vec<u32> = pair_bits
                    .iter()
                    .map(|&bit: &u16| u32::from(bit) << 6)
                    .collect();
                let mut packed_a: Vec<u32> = vec![0; active_count * 16];
                let mut packed_b: Vec<u32> = vec![0; active_count * 16];
                let packed_a_ptr: *mut u32 = packed_a.as_mut_ptr();
                let packed_b_ptr: *mut u32 = packed_b.as_mut_ptr();
                let mut tile_start: usize = 0;
                while tile_start < avx512_chunks {
                    let has_pair: bool = tile_start + 2 <= avx512_chunks;
                    let word_start: usize = tile_start * 16;
                    for (compact_idx, &bit) in active_planes.iter().enumerate() {
                        unsafe {
                            let row: *const u32 = src_ptr.add(usize::from(bit) * wpp + word_start);
                            let dst_off: usize = compact_idx * 16;
                            copy_nonoverlapping(row, packed_a_ptr.add(dst_off), 16);
                            if has_pair {
                                copy_nonoverlapping(row.add(16), packed_b_ptr.add(dst_off), 16);
                            }
                        }
                    }
                    let sub_cnt: usize = if has_pair { 2 } else { 1 };
                    let sub_tiles: [(*const u32, usize); 2] =
                        [(packed_a_ptr, tile_start), (packed_b_ptr, tile_start + 1)];
                    for &(buf_ptr, block_idx) in &sub_tiles[..sub_cnt] {
                        let base_doc: usize = block_idx * 512;
                        for &(slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len) in
                            &pairs
                        {
                            let q_idx_a: usize = q_indices[slot_a];
                            let cur_thr_a: u32 = eff_thrs[slot_a];
                            let len_a: usize = s_len + ua_len;
                            let active_a: bool = cur_thr_a <= (len_a as u32);
                            if slot_b != usize::MAX {
                                let q_idx_b: usize = q_indices[slot_b];
                                let cur_thr_b: u32 = eff_thrs[slot_b];
                                let len_b: usize = s_len + ub_len;
                                let active_b: bool = cur_thr_b <= (len_b as u32);
                                if active_a
                                    && active_b
                                    && s_len <= 31
                                    && q_prune_cache[slot_a].1 == 0
                                    && q_prune_cache[slot_b].1 == 0
                                {
                                    let prev_a: usize = out[q_idx_a].len();
                                    let prev_b: usize = out[q_idx_b].len();
                                    unsafe {
                                        let out_ptr: *mut Vec<BitOverlap> = out.as_mut_ptr();
                                        let max_ptr: *mut u32 = max_ovs.as_mut_ptr();
                                        Self::eval_swar_2q_block5_packed64_avx512(
                                            buf_ptr.cast::<u8>(),
                                            (base_doc, cap),
                                            (
                                                &pair_offs64[s_off..s_off + s_len],
                                                &pair_offs64[ua_off..ua_off + ua_len],
                                                &pair_offs64[ub_off..ub_off + ub_len],
                                            ),
                                            (
                                                (cur_thr_a, &q_masks_cache[slot_a]),
                                                (cur_thr_b, &q_masks_cache[slot_b]),
                                            ),
                                            (&mut *out_ptr.add(q_idx_a), &mut *max_ptr.add(slot_a)),
                                            (&mut *out_ptr.add(q_idx_b), &mut *max_ptr.add(slot_b)),
                                        );
                                    }
                                    if let Some(k) = top_k {
                                        if out[q_idx_a].len() > prev_a {
                                            let new_thr: u32 = Self::raise_top_k_threshold(
                                                &out[q_idx_a],
                                                k,
                                                cur_thr_a,
                                                max_ovs[slot_a],
                                            );
                                            if new_thr != cur_thr_a {
                                                eff_thrs[slot_a] = new_thr;
                                                q_masks_cache[slot_a] =
                                                    Self::make_fast_masks(new_thr);
                                                q_prune_cache[slot_a] =
                                                    Self::compute_prune_plan(len_a, new_thr);
                                            }
                                        }
                                        if out[q_idx_b].len() > prev_b {
                                            let new_thr: u32 = Self::raise_top_k_threshold(
                                                &out[q_idx_b],
                                                k,
                                                cur_thr_b,
                                                max_ovs[slot_b],
                                            );
                                            if new_thr != cur_thr_b {
                                                eff_thrs[slot_b] = new_thr;
                                                q_masks_cache[slot_b] =
                                                    Self::make_fast_masks(new_thr);
                                                q_prune_cache[slot_b] =
                                                    Self::compute_prune_plan(len_b, new_thr);
                                            }
                                        }
                                    }
                                    continue;
                                }
                                for (slot_idx, q_idx) in [(slot_a, q_idx_a), (slot_b, q_idx_b)] {
                                    let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                                    let q_bits: &[u16] = &q_remapped[r_start..r_end];
                                    let cur_thr: u32 = eff_thrs[slot_idx];
                                    if cur_thr > (q_bits.len() as u32) {
                                        continue;
                                    }
                                    let prev_len: usize = out[q_idx].len();
                                    unsafe {
                                        Self::eval_swar_fast_avx512_raw(
                                            (buf_ptr, 16, block_idx),
                                            (block_idx, block_idx + 1, cap),
                                            q_bits,
                                            &q_masks_cache[slot_idx],
                                            q_prune_cache[slot_idx],
                                            &mut out[q_idx],
                                            &mut max_ovs[slot_idx],
                                        );
                                    }
                                    if let Some(k) = top_k
                                        && out[q_idx].len() > prev_len
                                    {
                                        let new_thr: u32 = Self::raise_top_k_threshold(
                                            &out[q_idx],
                                            k,
                                            cur_thr,
                                            max_ovs[slot_idx],
                                        );
                                        if new_thr != cur_thr {
                                            eff_thrs[slot_idx] = new_thr;
                                            q_masks_cache[slot_idx] =
                                                Self::make_fast_masks(new_thr);
                                            q_prune_cache[slot_idx] =
                                                Self::compute_prune_plan(q_bits.len(), new_thr);
                                        }
                                    }
                                }
                                continue;
                            }
                            if !active_a {
                                continue;
                            }
                            let (r_start, r_end): (usize, usize) = q_ranges[slot_a];
                            let q_bits: &[u16] = &q_remapped[r_start..r_end];
                            let prev_len: usize = out[q_idx_a].len();
                            unsafe {
                                Self::eval_swar_fast_avx512_raw(
                                    (buf_ptr, 16, block_idx),
                                    (block_idx, block_idx + 1, cap),
                                    q_bits,
                                    &q_masks_cache[slot_a],
                                    q_prune_cache[slot_a],
                                    &mut out[q_idx_a],
                                    &mut max_ovs[slot_a],
                                );
                            }
                            if let Some(k) = top_k
                                && out[q_idx_a].len() > prev_len
                            {
                                let new_thr: u32 = Self::raise_top_k_threshold(
                                    &out[q_idx_a],
                                    k,
                                    cur_thr_a,
                                    max_ovs[slot_a],
                                );
                                if new_thr != cur_thr_a {
                                    eff_thrs[slot_a] = new_thr;
                                    q_masks_cache[slot_a] = Self::make_fast_masks(new_thr);
                                    q_prune_cache[slot_a] =
                                        Self::compute_prune_plan(q_bits.len(), new_thr);
                                }
                            }
                        }
                    }
                    tile_start += sub_cnt;
                }
                done_chunks = avx512_chunks * 8;
            }
            #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
            if avx2_chunks > done_chunks / 4 {
                let pair_offs32: Vec<u32> = pair_bits
                    .iter()
                    .map(|&bit: &u16| u32::from(bit) << 5)
                    .collect();
                let mut packed_a: Vec<u32> = vec![0; active_count * 8];
                let mut packed_b: Vec<u32> = vec![0; active_count * 8];
                let mut packed_c: Vec<u32> = vec![0; active_count * 8];
                let mut packed_d: Vec<u32> = vec![0; active_count * 8];
                let packed_a_ptr: *mut u32 = packed_a.as_mut_ptr();
                let packed_b_ptr: *mut u32 = packed_b.as_mut_ptr();
                let packed_c_ptr: *mut u32 = packed_c.as_mut_ptr();
                let packed_d_ptr: *mut u32 = packed_d.as_mut_ptr();
                let mut tile_start: usize = done_chunks / 4;
                while tile_start < avx2_chunks {
                    let sub_cnt: usize = (avx2_chunks - tile_start).min(4);
                    let word_start: usize = tile_start * 8;
                    for (compact_idx, &bit) in active_planes.iter().enumerate() {
                        unsafe {
                            let row: *const u32 = src_ptr.add(usize::from(bit) * wpp + word_start);
                            let dst_off: usize = compact_idx * 8;
                            copy_nonoverlapping(row, packed_a_ptr.add(dst_off), 8);
                            if sub_cnt >= 2 {
                                copy_nonoverlapping(row.add(8), packed_b_ptr.add(dst_off), 8);
                            }
                            if sub_cnt >= 3 {
                                copy_nonoverlapping(row.add(16), packed_c_ptr.add(dst_off), 8);
                            }
                            if sub_cnt == 4 {
                                copy_nonoverlapping(row.add(24), packed_d_ptr.add(dst_off), 8);
                            }
                        }
                    }
                    let sub_tiles: [(*const u32, usize); 4] = [
                        (packed_a_ptr, tile_start),
                        (packed_b_ptr, tile_start + 1),
                        (packed_c_ptr, tile_start + 2),
                        (packed_d_ptr, tile_start + 3),
                    ];
                    for &(buf_ptr, block_idx) in &sub_tiles[..sub_cnt] {
                        let base_doc: usize = block_idx * 256;
                        for &(slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len) in
                            &pairs
                        {
                            let q_idx_a: usize = q_indices[slot_a];
                            let cur_thr_a: u32 = eff_thrs[slot_a];
                            let len_a: usize = s_len + ua_len;
                            let active_a: bool = cur_thr_a <= (len_a as u32);
                            if slot_b != usize::MAX {
                                let q_idx_b: usize = q_indices[slot_b];
                                let cur_thr_b: u32 = eff_thrs[slot_b];
                                let len_b: usize = s_len + ub_len;
                                let active_b: bool = cur_thr_b <= (len_b as u32);
                                if active_a
                                    && active_b
                                    && s_len <= 31
                                    && q_prune_cache[slot_a].1 == 0
                                    && q_prune_cache[slot_b].1 == 0
                                {
                                    let prev_a: usize = out[q_idx_a].len();
                                    let prev_b: usize = out[q_idx_b].len();
                                    unsafe {
                                        let out_ptr: *mut Vec<BitOverlap> = out.as_mut_ptr();
                                        let max_ptr: *mut u32 = max_ovs.as_mut_ptr();
                                        Self::eval_swar_2q_block5_packed32_avx2(
                                            buf_ptr.cast::<u8>(),
                                            (base_doc, cap),
                                            (
                                                &pair_offs32[s_off..s_off + s_len],
                                                &pair_offs32[ua_off..ua_off + ua_len],
                                                &pair_offs32[ub_off..ub_off + ub_len],
                                            ),
                                            (
                                                (cur_thr_a, &q_masks_cache[slot_a]),
                                                (cur_thr_b, &q_masks_cache[slot_b]),
                                            ),
                                            (&mut *out_ptr.add(q_idx_a), &mut *max_ptr.add(slot_a)),
                                            (&mut *out_ptr.add(q_idx_b), &mut *max_ptr.add(slot_b)),
                                        );
                                    }
                                    if let Some(k) = top_k {
                                        if out[q_idx_a].len() > prev_a {
                                            let new_thr: u32 = Self::raise_top_k_threshold(
                                                &out[q_idx_a],
                                                k,
                                                cur_thr_a,
                                                max_ovs[slot_a],
                                            );
                                            if new_thr != cur_thr_a {
                                                eff_thrs[slot_a] = new_thr;
                                                q_masks_cache[slot_a] =
                                                    Self::make_fast_masks(new_thr);
                                                q_prune_cache[slot_a] =
                                                    Self::compute_prune_plan(len_a, new_thr);
                                            }
                                        }
                                        if out[q_idx_b].len() > prev_b {
                                            let new_thr: u32 = Self::raise_top_k_threshold(
                                                &out[q_idx_b],
                                                k,
                                                cur_thr_b,
                                                max_ovs[slot_b],
                                            );
                                            if new_thr != cur_thr_b {
                                                eff_thrs[slot_b] = new_thr;
                                                q_masks_cache[slot_b] =
                                                    Self::make_fast_masks(new_thr);
                                                q_prune_cache[slot_b] =
                                                    Self::compute_prune_plan(len_b, new_thr);
                                            }
                                        }
                                    }
                                    continue;
                                }
                                for (slot_idx, q_idx) in [(slot_a, q_idx_a), (slot_b, q_idx_b)] {
                                    let (r_start, r_end): (usize, usize) = q_ranges[slot_idx];
                                    let q_bits: &[u16] = &q_remapped[r_start..r_end];
                                    let cur_thr: u32 = eff_thrs[slot_idx];
                                    if cur_thr > (q_bits.len() as u32) {
                                        continue;
                                    }
                                    let prev_len: usize = out[q_idx].len();
                                    unsafe {
                                        Self::eval_swar_fast_avx2_raw(
                                            (buf_ptr, 8, block_idx),
                                            (block_idx, block_idx + 1, cap),
                                            q_bits,
                                            &q_masks_cache[slot_idx],
                                            q_prune_cache[slot_idx],
                                            &mut out[q_idx],
                                            &mut max_ovs[slot_idx],
                                        );
                                    }
                                    if let Some(k) = top_k
                                        && out[q_idx].len() > prev_len
                                    {
                                        let new_thr: u32 = Self::raise_top_k_threshold(
                                            &out[q_idx],
                                            k,
                                            cur_thr,
                                            max_ovs[slot_idx],
                                        );
                                        if new_thr != cur_thr {
                                            eff_thrs[slot_idx] = new_thr;
                                            q_masks_cache[slot_idx] =
                                                Self::make_fast_masks(new_thr);
                                            q_prune_cache[slot_idx] =
                                                Self::compute_prune_plan(q_bits.len(), new_thr);
                                        }
                                    }
                                }
                                continue;
                            }
                            if !active_a {
                                continue;
                            }
                            let (r_start, r_end): (usize, usize) = q_ranges[slot_a];
                            let q_bits: &[u16] = &q_remapped[r_start..r_end];
                            let prev_len: usize = out[q_idx_a].len();
                            unsafe {
                                Self::eval_swar_fast_avx2_raw(
                                    (buf_ptr, 8, block_idx),
                                    (block_idx, block_idx + 1, cap),
                                    q_bits,
                                    &q_masks_cache[slot_a],
                                    q_prune_cache[slot_a],
                                    &mut out[q_idx_a],
                                    &mut max_ovs[slot_a],
                                );
                            }
                            if let Some(k) = top_k
                                && out[q_idx_a].len() > prev_len
                            {
                                let new_thr: u32 = Self::raise_top_k_threshold(
                                    &out[q_idx_a],
                                    k,
                                    cur_thr_a,
                                    max_ovs[slot_a],
                                );
                                if new_thr != cur_thr_a {
                                    eff_thrs[slot_a] = new_thr;
                                    q_masks_cache[slot_a] = Self::make_fast_masks(new_thr);
                                    q_prune_cache[slot_a] =
                                        Self::compute_prune_plan(q_bits.len(), new_thr);
                                }
                            }
                        }
                    }
                    tile_start += sub_cnt;
                }
                done_chunks = avx2_chunks * 4;
            }
            return done_chunks;
        }
        let mut shared_buf: Vec<[u16; 64]> = Vec::new();
        let mut unique_buf: Vec<[u16; 64]> = Vec::new();
        let mut unique_lens: Vec<u8> = Vec::new();
        let mut plan: Vec<(usize, usize, usize, usize)> = Vec::new();
        self.build_swar_shared_plan(
            queries,
            q_indices,
            &mut shared_buf,
            &mut unique_buf,
            &mut unique_lens,
            &mut plan,
        );
        let mut done_chunks: usize = 0;
        #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
        if avx512_chunks > 0 {
            let mut tile_start: usize = 0;
            while tile_start < avx512_chunks {
                let tile_end: usize = (tile_start + SWAR_AVX512_TILE_BLOCKS).min(avx512_chunks);
                for &(slot_idx, cnt, s_slot, s_len) in &plan {
                    if cnt == 1 {
                        let q_idx: usize = q_indices[slot_idx];
                        let q_bits: &[u16] = queries[q_idx].get_bits().as_slice();
                        let cur_thr: u32 = eff_thrs[slot_idx];
                        if cur_thr > (q_bits.len() as u32) {
                            continue;
                        }
                        let q_masks: [u64; 6] = Self::make_fast_masks(cur_thr);
                        let prune_plan: (usize, u32) =
                            Self::compute_prune_plan(q_bits.len(), cur_thr);
                        let prev_len: usize = out[q_idx].len();
                        unsafe {
                            Self::eval_swar_fast_avx512(
                                self,
                                (tile_start, tile_end),
                                q_bits,
                                &q_masks,
                                prune_plan,
                                &mut out[q_idx],
                                &mut max_ovs[slot_idx],
                            );
                        }
                        if let Some(k) = top_k
                            && out[q_idx].len() > prev_len
                        {
                            eff_thrs[slot_idx] = Self::raise_top_k_threshold(
                                &out[q_idx],
                                k,
                                cur_thr,
                                max_ovs[slot_idx],
                            );
                        }
                    } else {
                        let shared: &[u16] = &shared_buf[s_slot][..s_len];
                        unsafe {
                            Self::eval_swar_fast_avx512_shared(
                                self,
                                (tile_start, tile_end),
                                (
                                    shared,
                                    unique_buf[slot_idx..].as_ptr(),
                                    &unique_lens[slot_idx..slot_idx + cnt],
                                ),
                                &q_indices[slot_idx..slot_idx + cnt],
                                masks,
                                out,
                                &mut max_ovs[slot_idx..slot_idx + cnt],
                            );
                        }
                    }
                }
                tile_start = tile_end;
            }
            done_chunks = avx512_chunks * 8;
        }
        #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
        if avx2_chunks > done_chunks / 4 {
            let mut tile_start: usize = done_chunks / 4;
            while tile_start < avx2_chunks {
                let tile_end: usize = (tile_start + SWAR_AVX2_TILE_BLOCKS).min(avx2_chunks);
                for &(slot_idx, cnt, s_slot, s_len) in &plan {
                    if cnt == 1 {
                        let q_idx: usize = q_indices[slot_idx];
                        let q_bits: &[u16] = queries[q_idx].get_bits().as_slice();
                        let cur_thr: u32 = eff_thrs[slot_idx];
                        if cur_thr > (q_bits.len() as u32) {
                            continue;
                        }
                        let q_masks: [u64; 6] = Self::make_fast_masks(cur_thr);
                        let prune_plan: (usize, u32) =
                            Self::compute_prune_plan(q_bits.len(), cur_thr);
                        let prev_len: usize = out[q_idx].len();
                        unsafe {
                            Self::eval_swar_fast_avx2(
                                self,
                                (tile_start, tile_end),
                                q_bits,
                                &q_masks,
                                prune_plan,
                                &mut out[q_idx],
                                &mut max_ovs[slot_idx],
                            );
                        }
                        if let Some(k) = top_k
                            && out[q_idx].len() > prev_len
                        {
                            eff_thrs[slot_idx] = Self::raise_top_k_threshold(
                                &out[q_idx],
                                k,
                                cur_thr,
                                max_ovs[slot_idx],
                            );
                        }
                    } else {
                        let shared: &[u16] = &shared_buf[s_slot][..s_len];
                        unsafe {
                            Self::eval_swar_fast_avx2_shared(
                                self,
                                (tile_start, tile_end),
                                (
                                    shared,
                                    unique_buf[slot_idx..].as_ptr(),
                                    &unique_lens[slot_idx..slot_idx + cnt],
                                ),
                                &q_indices[slot_idx..slot_idx + cnt],
                                masks,
                                out,
                                &mut max_ovs[slot_idx..slot_idx + cnt],
                            );
                        }
                    }
                }
                tile_start = tile_end;
            }
            done_chunks = avx2_chunks * 4;
        }
        done_chunks
    }

    /// Clusters eligible queries by shared plane popularity and multi-anchor signatures for L1/L2 plane reuse.
    ///
    /// For batches of `>= 64` queries, performs an O(Q * k) inverted plane-frequency pass so each query's
    /// primary clustering key is its hottest shared bit-plane across the batch, maximizing cache-line reuse.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Full batch of query sparse representations.
    /// - `&mut [usize]` - Eligible query indices sorted in place.
    fn cluster_swar_queries(&self, queries: &[&Sdr], q_indices: &mut [usize]) {
        if q_indices.len() >= SWAR_INVERTED_CLUSTER_MIN_QUERIES {
            let width: usize = usize::from(self.get_width());
            let mut plane_freq: Vec<u32> = vec![0; width];
            for &q_idx in q_indices.iter() {
                for &bit in queries[q_idx].get_bits().as_slice() {
                    plane_freq[usize::from(bit)] += 1;
                }
            }
            let mut keyed: Vec<(u16, u16, usize)> = Vec::with_capacity(q_indices.len());
            for &q_idx in q_indices.iter() {
                let bits: &[u16] = queries[q_idx].get_bits().as_slice();
                let mut best_bit: u16 = bits[0];
                let mut best_freq: u32 = plane_freq[usize::from(best_bit)];
                for &bit in &bits[1..] {
                    let freq: u32 = plane_freq[usize::from(bit)];
                    if freq > best_freq {
                        best_freq = freq;
                        best_bit = bit;
                    }
                }
                keyed.push((best_bit, bits[bits.len() >> 1], q_idx));
            }
            keyed.sort_unstable_by_key(|&(h, m, _): &(u16, u16, usize)| (h, m));
            for (dst, (_, _, q_idx)) in q_indices.iter_mut().zip(keyed) {
                *dst = q_idx;
            }
            return;
        }
        if q_indices.len() >= SWAR_LOCALITY_SORT_MIN_QUERIES {
            q_indices.sort_unstable_by_key(|&q_idx: &usize| {
                let bits: &[u16] = queries[q_idx].get_bits().as_slice();
                (bits[0], bits[bits.len() >> 1])
            });
        }
    }

    /// Evaluates a single-pass cache-line-tiled group of eligible fast queries (`<= 63` bits) directly into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Full batch of query sparse representations.
    /// - `&mut [usize]` - Indices of eligible fast queries within `queries` and `out` (clustered in place).
    /// - `u32` - Normalized inclusive minimum overlap threshold (`>= 1`).
    /// - `Option<usize>` - Optional top-k hit cap applied per query.
    /// - `&mut [Vec<BitOverlap>]` - Destination hit lists aligned with `queries`.
    fn eval_swar_batch_tiled_fast(
        &self,
        queries: &[&Sdr],
        q_indices: &mut [usize],
        thr: u32,
        top_k: Option<usize>,
        out: &mut [Vec<BitOverlap>],
    ) {
        let wpp: usize = self.get_words_per_plane();
        let skip_cluster: bool = {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                wpp >= SWAR_PACK_MIN_WPP && q_indices.len() >= SWAR_PACK_MIN_QUERIES
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                false
            }
        };
        if !skip_cluster {
            self.cluster_swar_queries(queries, q_indices);
        }
        let masks: [u64; 6] = Self::make_fast_masks(thr);
        let full_chunks: usize = wpp / 2;
        let has_tail: bool = (wpp & 1) != 0;
        let mut max_ovs: Vec<u32> = vec![0; q_indices.len()];
        let mut eff_thrs: Vec<u32> = vec![thr; q_indices.len()];
        let start_chunk: usize = {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                self.eval_swar_batch_neon_tiles(
                    (queries, q_indices),
                    &masks,
                    &mut eff_thrs,
                    top_k,
                    out,
                    &mut max_ovs,
                )
            }
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            {
                self.eval_swar_batch_x86_tiles(
                    (queries, q_indices),
                    &masks,
                    &mut eff_thrs,
                    top_k,
                    out,
                    &mut max_ovs,
                )
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            #[cfg(not(all(target_arch = "x86_64", not(debug_assertions))))]
            {
                let _: &[u64; 6] = &masks;
                0
            }
        };
        let mut chunk_start: usize = start_chunk;
        while chunk_start < full_chunks {
            let chunk_end: usize = (chunk_start + 8).min(full_chunks);
            for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                let q_bits: &[u16] = queries[q_idx].get_bits().as_slice();
                let cur_thr: u32 = eff_thrs[slot_idx];
                if cur_thr > (q_bits.len() as u32) {
                    continue;
                }
                let q_masks: [u64; 6] = Self::make_fast_masks(cur_thr);
                let prune_plan: (usize, u32) = Self::compute_prune_plan(q_bits.len(), cur_thr);
                let prev_len: usize = out[q_idx].len();
                for chunk_idx in chunk_start..chunk_end {
                    Self::eval_swar_fast_chunk::<true>(
                        self,
                        chunk_idx,
                        q_bits,
                        &q_masks,
                        prune_plan,
                        &mut out[q_idx],
                        &mut max_ovs[slot_idx],
                    );
                }
                if let Some(k) = top_k
                    && out[q_idx].len() > prev_len
                {
                    eff_thrs[slot_idx] =
                        Self::raise_top_k_threshold(&out[q_idx], k, cur_thr, max_ovs[slot_idx]);
                }
            }
            chunk_start = chunk_end;
        }
        if has_tail {
            for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                let q_bits: &[u16] = queries[q_idx].get_bits().as_slice();
                let cur_thr: u32 = eff_thrs[slot_idx];
                if cur_thr > (q_bits.len() as u32) {
                    continue;
                }
                let q_masks: [u64; 6] = Self::make_fast_masks(cur_thr);
                let prune_plan: (usize, u32) = Self::compute_prune_plan(q_bits.len(), cur_thr);
                Self::eval_swar_fast_chunk::<false>(
                    self,
                    full_chunks,
                    q_bits,
                    &q_masks,
                    prune_plan,
                    &mut out[q_idx],
                    &mut max_ovs[slot_idx],
                );
            }
        }
        for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
            let hits: Vec<BitOverlap> = take(&mut out[q_idx]);
            out[q_idx] =
                InvertedBitIndex::finalize_id_sorted_overlaps(hits, thr, max_ovs[slot_idx], top_k);
        }
    }

    /// Evaluates a batch of queries into a preallocated `out` slice using single-pass cache-line tiling and SIMD CSA kernels.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `u32` - Normalized inclusive minimum overlap threshold (`>= 1`).
    /// - `Option<usize>` - Optional top-k cap applied per query.
    /// - `&mut [Vec<BitOverlap>]` - Destination slice matching `queries.len()`.
    pub(crate) fn query_overlaps_batch_swar_into(
        &self,
        queries: &[&Sdr],
        thr: u32,
        top_k: Option<usize>,
        out: &mut [Vec<BitOverlap>],
    ) {
        if self.is_empty() || top_k == Some(0) {
            return;
        }
        let width: u16 = self.get_width();
        let min_bits: usize = thr as usize;
        let mut eligible: Vec<usize> = Vec::with_capacity(queries.len());
        for (q_idx, &query) in queries.iter().enumerate() {
            let is_fast: bool = query.get_width() == width
                && (min_bits..=SWAR_FAST_MAX_BITS).contains(&query.len());
            if is_fast {
                eligible.push(q_idx);
            } else {
                out[q_idx] = self.query_overlaps_swar(query, thr, top_k);
            }
        }
        if !eligible.is_empty() {
            self.eval_swar_batch_tiled_fast(queries, &mut eligible, thr, top_k, out);
        }
    }

    /// Evaluates a batch of queries against this matrix using 4x register-blocked SWAR / SIMD kernels.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap threshold (`0` is normalized to `1`).
    /// - `Option<usize>` - Optional top-k cap applied per query.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<BitOverlap>>` - Deterministically sorted hit lists per query.
    #[must_use]
    pub fn query_overlaps_batch_swar(
        &self,
        queries: &[&Sdr],
        min_overlap: usize,
        top_k: Option<usize>,
    ) -> Vec<Vec<BitOverlap>> {
        let thr: u32 = min_overlap.clamp(1, MAX_QUERY_THRESHOLD) as u32;
        let mut out: Vec<Vec<BitOverlap>> = vec![Vec::new(); queries.len()];
        self.query_overlaps_batch_swar_into(queries, thr, top_k, &mut out);
        out
    }

    /// Returns the packed `u32` slice for bit-plane row `bit`, or `None` when `bit >= width`.
    ///
    /// # Arguments
    ///
    /// - `u16` - Bit index within `0..width`.
    ///
    /// # Returns
    ///
    /// - `Option<&[u32]>` - Borrowed packed plane slice, or `None` if out of bounds.
    #[inline(always)]
    #[must_use]
    pub fn plane(&self, bit: u16) -> Option<&[u32]> {
        if bit >= self.get_width() {
            return None;
        }
        let wpp: usize = self.get_words_per_plane();
        let start: usize = usize::from(bit) * wpp;
        Some(&self.get_words()[start..start + wpp])
    }

    /// Returns `true` when the matrix contains no packed record words.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `words` is empty.
    #[inline(always)]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        let Self { words, .. }: &Self = self;
        words.is_empty()
    }
}
