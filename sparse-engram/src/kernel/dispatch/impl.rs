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

/// Default empirical crossover thresholds calibrated on unified-memory CPU vs Metal GPU benchmarks.
impl Default for DispatchPolicy {
    /// Returns the default empirical [`DispatchPolicy`].
    ///
    /// # Returns
    ///
    /// - `Self` - Policy initialized with default single-thread, multi-thread, and GPU crossover thresholds.
    #[inline(always)]
    fn default() -> Self {
        Self {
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
    /// - `Self` - Default dispatch policy.
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`DispatchPolicy`] that disables GPU dispatch by raising all GPU thresholds to `usize::MAX`.
    ///
    /// # Returns
    ///
    /// - `Self` - CPU-only dispatch policy preserving default single- vs multi-threaded CPU boundaries.
    #[inline(always)]
    #[must_use]
    pub fn cpu_only() -> Self {
        let mut policy: Self = Self::default();
        let _: &mut Self = policy
            .set_batch_gpu_resident_work(usize::MAX)
            .set_batch_gpu_cold_min_queries(usize::MAX)
            .set_batch_gpu_min_overlap(usize::MAX)
            .set_pairwise_gpu_min_items(usize::MAX)
            .set_cortex_gpu_single_min_segments(usize::MAX)
            .set_cortex_gpu_batch_work(usize::MAX)
            .set_cortex_gpu_batch_min_queries(usize::MAX);
        policy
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
        let work: usize = corpus_len.saturating_mul(query_count);
        if gpu_available
            && Self::meets_gpu_threshold(min_overlap, self.get_batch_gpu_min_overlap())
            && Self::meets_gpu_threshold(work, self.get_batch_gpu_resident_work())
            && (resident
                || Self::meets_gpu_threshold(query_count, self.get_batch_gpu_cold_min_queries()))
        {
            ComputeBackend::Gpu
        } else {
            self.select_cpu_batch_backend(corpus_len, query_count)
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
        if gpu_available
            && resident
            && Self::meets_gpu_threshold(item_count, self.get_pairwise_gpu_min_items())
        {
            ComputeBackend::Gpu
        } else if self.get_max_cpu_threads() != 1
            && item_count >= self.get_pairwise_cpu_mt_min_items()
        {
            ComputeBackend::CpuMulti
        } else {
            ComputeBackend::CpuSingle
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
        if batch_size <= 1 {
            if gpu_available
                && resident
                && Self::meets_gpu_threshold(
                    segment_count,
                    self.get_cortex_gpu_single_min_segments(),
                )
            {
                ComputeBackend::Gpu
            } else {
                ComputeBackend::CpuSingle
            }
        } else {
            let work: usize = segment_count.saturating_mul(batch_size);
            if gpu_available
                && resident
                && Self::meets_gpu_threshold(batch_size, self.get_cortex_gpu_batch_min_queries())
                && Self::meets_gpu_threshold(work, self.get_cortex_gpu_batch_work())
            {
                ComputeBackend::Gpu
            } else if self.get_max_cpu_threads() != 1 && work >= self.get_cortex_cpu_mt_batch_work()
            {
                ComputeBackend::CpuMulti
            } else {
                ComputeBackend::CpuSingle
            }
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

    /// Executes `queries` on `index` using a single thread and one reused dense `u8` scratch buffer.
    ///
    /// # Arguments
    ///
    /// - `&InvertedBitIndex` - Target inverted index.
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap threshold.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<BitOverlap>>` - Deterministically sorted overlap hits per query.
    #[must_use]
    pub(crate) fn run_cpu_single(
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
    ) -> Vec<Vec<BitOverlap>> {
        let mut scratch: Vec<u8> = Vec::new();
        let mut out: Vec<Vec<BitOverlap>> = Vec::with_capacity(queries.len());
        for query in queries {
            out.push(index.query_overlaps_min_with_scratch(query, min_overlap, &mut scratch));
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
    ) -> (Vec<Vec<BitOverlap>>, ComputeBackend) {
        let workers: usize = self.resolve_cpu_workers(queries.len());
        if workers <= 1 {
            return (
                Self::run_cpu_single(index, queries, min_overlap),
                ComputeBackend::CpuSingle,
            );
        }
        let chunk_len: usize = queries.len().div_ceil(workers);
        let mut out: Vec<Vec<BitOverlap>> = vec![Vec::new(); queries.len()];
        thread::scope(|scope: &Scope<'_, '_>| {
            for (out_chunk, q_chunk) in out.chunks_mut(chunk_len).zip(queries.chunks(chunk_len)) {
                let _: ScopedJoinHandle<'_, ()> = scope.spawn(move || {
                    let mut scratch: Vec<u8> = Vec::new();
                    for (slot, query) in out_chunk.iter_mut().zip(q_chunk.iter()) {
                        *slot =
                            index.query_overlaps_min_with_scratch(query, min_overlap, &mut scratch);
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
    ) -> (Vec<Vec<BitOverlap>>, ComputeBackend) {
        (
            Self::run_cpu_single(index, queries, min_overlap),
            ComputeBackend::CpuSingle,
        )
    }
}

/// Construction and plane-slice inspection for [`BitPlaneMatrix`].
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
        if total_bytes_u64 > MAX_BIT_PLANE_BYTES as u64 {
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
