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

    /// Builds a compact [`BitPlaneMatrix`] for amortized 64-bit SWAR batch execution when batch heuristics qualify.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index.
    /// - `usize` - Number of queries in the batch.
    /// - `usize` - Inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Option<BitPlaneMatrix>` - Compact matrix for SWAR evaluation, or `None` to use posting traversal.
    fn try_swar_matrix(
        index: &InvertedBitIndex,
        query_count: usize,
        min_overlap: usize,
    ) -> Option<BitPlaneMatrix> {
        let eligible: bool = (query_count >= SWAR_BATCH_MIN_QUERIES)
            & (index.get_item_count() >= SWAR_BATCH_MIN_CORPUS)
            & (min_overlap >= 2);
        if !eligible {
            return None;
        }
        BitPlaneMatrix::from_index_bounded(index, SWAR_AUTO_MAX_BYTES)
    }

    /// Executes `queries` on `index` using a single thread, choosing SWAR bit-planes or sparse-reset dense scratch.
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
        if let Some(matrix) = Self::try_swar_matrix(index, queries.len(), min_overlap) {
            return matrix.query_overlaps_batch_swar(queries, min_overlap, top_k);
        }
        let mut scratch: DenseScratch = DenseScratch::default();
        let mut out: Vec<Vec<BitOverlap>> = Vec::with_capacity(queries.len());
        for query in queries {
            out.push(index.query_top_k_min_with_scratch(query, min_overlap, top_k, &mut scratch));
        }
        out
    }

    /// Executes `queries` across scoped CPU worker threads, falling back to single-threaded execution when `workers <= 1`.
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
        let swar_matrix: Option<BitPlaneMatrix> =
            Self::try_swar_matrix(index, queries.len(), min_overlap);
        let chunk_len: usize = queries.len().div_ceil(workers);
        let mut out: Vec<Vec<BitOverlap>> = vec![Vec::new(); queries.len()];
        let clamped_min: u32 = min_overlap.clamp(1, MAX_QUERY_THRESHOLD) as u32;
        thread::scope(|scope: &Scope<'_, '_>| {
            for (out_chunk, q_chunk) in out.chunks_mut(chunk_len).zip(queries.chunks(chunk_len)) {
                let matrix_ref: Option<&BitPlaneMatrix> = swar_matrix.as_ref();
                let _: ScopedJoinHandle<'_, ()> = scope.spawn(move || {
                    if let Some(matrix) = matrix_ref {
                        for (slot, query) in out_chunk.iter_mut().zip(q_chunk.iter()) {
                            *slot = matrix.query_overlaps_swar(query, clamped_min, top_k);
                        }
                    } else {
                        let mut scratch: DenseScratch = DenseScratch::default();
                        for (slot, query) in out_chunk.iter_mut().zip(q_chunk.iter()) {
                            *slot = index.query_top_k_min_with_scratch(
                                query,
                                min_overlap,
                                top_k,
                                &mut scratch,
                            );
                        }
                    }
                });
            }
        });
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
        let cap: usize = self.get_item_capacity();
        let words: &[u32] = self.get_words().as_slice();
        let chunk_count: usize = wpp.div_ceil(2);
        let mut hits: Vec<BitOverlap> = Vec::new();
        let mut max_ov: u32 = 0;
        if q_bits.len() <= SWAR_FAST_MAX_BITS {
            let m0: u64 = 0_u64.wrapping_sub(u64::from(thr & 1));
            let m1: u64 = 0_u64.wrapping_sub(u64::from((thr >> 1) & 1));
            let m2: u64 = 0_u64.wrapping_sub(u64::from((thr >> 2) & 1));
            let m3: u64 = 0_u64.wrapping_sub(u64::from((thr >> 3) & 1));
            let m4: u64 = 0_u64.wrapping_sub(u64::from((thr >> 4) & 1));
            let m5: u64 = 0_u64.wrapping_sub(u64::from((thr >> 5) & 1));
            for chunk_idx in 0..chunk_count {
                let w0: usize = chunk_idx * 2;
                let w1: usize = w0 + 1;
                let base_doc: usize = chunk_idx * SWAR_CHUNK_BITS;
                let remaining: usize = cap - base_doc;
                let valid_mask: u64 = if remaining >= SWAR_CHUNK_BITS {
                    u64::MAX
                } else {
                    (1_u64 << remaining) - 1
                };
                let mut c0: u64 = 0;
                let mut c1: u64 = 0;
                let mut c2: u64 = 0;
                let mut c3: u64 = 0;
                let mut c4: u64 = 0;
                let mut c5: u64 = 0;
                for &bit in q_bits {
                    let row_off: usize = usize::from(bit) * wpp;
                    let lo: u64 = u64::from(words[row_off + w0]);
                    let hi: u64 = if w1 < wpp {
                        u64::from(words[row_off + w1]) << BIT_PLANE_WORD_BITS
                    } else {
                        0
                    };
                    let w: u64 = (lo | hi) & valid_mask;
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
                let mut ge: u64 = u64::MAX;
                ge = (c0 & ge) | (!m0 & (c0 | ge));
                ge = (c1 & ge) | (!m1 & (c1 | ge));
                ge = (c2 & ge) | (!m2 & (c2 | ge));
                ge = (c3 & ge) | (!m3 & (c3 | ge));
                ge = (c4 & ge) | (!m4 & (c4 | ge));
                ge = (c5 & ge) | (!m5 & (c5 | ge));
                let mut hit_mask: u64 = ge & valid_mask;
                while hit_mask != 0 {
                    let lane: u32 = hit_mask.trailing_zeros();
                    hit_mask &= hit_mask - 1;
                    let ov: u32 = (((c0 >> lane) & 1)
                        | (((c1 >> lane) & 1) << 1)
                        | (((c2 >> lane) & 1) << 2)
                        | (((c3 >> lane) & 1) << 3)
                        | (((c4 >> lane) & 1) << 4)
                        | (((c5 >> lane) & 1) << 5)) as u32;
                    max_ov = max_ov.max(ov);
                    hits.push(BitOverlap::new((base_doc + lane as usize) as u32, ov));
                }
            }
        } else {
            let mut thr_masks: [u64; SWAR_WIDE_PLANES] = [0; SWAR_WIDE_PLANES];
            for (p, slot) in thr_masks.iter_mut().enumerate() {
                *slot = 0_u64.wrapping_sub(u64::from((thr >> p) & 1));
            }
            for chunk_idx in 0..chunk_count {
                let w0: usize = chunk_idx * 2;
                let w1: usize = w0 + 1;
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
                    let hi: u64 = if w1 < wpp {
                        u64::from(words[row_off + w1]) << BIT_PLANE_WORD_BITS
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
                    max_ov = max_ov.max(ov);
                    hits.push(BitOverlap::new((base_doc + lane as usize) as u32, ov));
                }
            }
        }
        InvertedBitIndex::finalize_id_sorted_overlaps(hits, thr, max_ov, top_k)
    }

    /// Evaluates a batch of queries against this matrix using the portable 64-bit SWAR kernel.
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
        let mut out: Vec<Vec<BitOverlap>> = Vec::with_capacity(queries.len());
        for query in queries {
            out.push(self.query_overlaps_swar(query, thr, top_k));
        }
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
