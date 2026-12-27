use super::*;

/// Creates an empty zero-width [`InvertedBitIndex`] with a fresh unique instance identity.
impl Default for InvertedBitIndex {
    /// Returns an empty zero-width [`InvertedBitIndex`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty index with a fresh monotonic `instance_id`.
    #[inline(always)]
    fn default() -> Self {
        Self::with_width(0)
    }
}

/// Clones the logical postings and degree tables while assigning a fresh unique `instance_id`.
impl Clone for InvertedBitIndex {
    /// Produces an independent copy with a newly allocated `instance_id` to prevent GPU cache aliasing.
    ///
    /// # Returns
    ///
    /// - `Self` - Cloned index with distinct `instance_id`.
    fn clone(&self) -> Self {
        Self {
            instance_id: NEXT_INDEX_INSTANCE_ID.fetch_add(1, Ordering::Relaxed),
            width: self.get_width(),
            postings: self.get_postings().clone(),
            revision: self.get_revision(),
            item_count: self.get_item_count(),
            dense_degrees: self.get_dense_degrees().clone(),
            overflow_degrees: self.get_overflow_degrees().clone(),
        }
    }
}

/// Compares two [`InvertedBitIndex`] instances by logical width and posting lists, ignoring mutation revision and instance ID.
impl PartialEq for InvertedBitIndex {
    /// Returns `true` when both indexes share the same width and identical posting lists.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other inverted index to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether logical index contents match regardless of `revision` or `instance_id`.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        (self.get_width(), self.get_postings()) == (other.get_width(), other.get_postings())
    }
}

/// Indexing and overlap-query operations for [`InvertedBitIndex`].
impl InvertedBitIndex {
    /// Creates an empty inverted bit index for SDRs of the given width.
    ///
    /// # Arguments
    ///
    /// - `u16` - Fixed SDR width `N` accepted by this index.
    #[inline(always)]
    #[must_use]
    pub fn with_width(width: u16) -> Self {
        Self {
            instance_id: NEXT_INDEX_INSTANCE_ID.fetch_add(1, Ordering::Relaxed),
            width,
            postings: vec![Vec::new(); usize::from(width)],
            revision: 0,
            item_count: 0,
            dense_degrees: Vec::new(),
            overflow_degrees: HashMap::new(),
        }
    }

    /// Inserts a record identifier into the posting list of every active bit in `sdr`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Record identifier to index.
    /// - `&Sdr` - Sparse representation whose width must match the index width.
    pub fn insert(&mut self, id: u32, sdr: &Sdr) {
        if sdr.get_width() != self.get_width() {
            return;
        }
        let mut added: u16 = 0;
        let postings: &mut Vec<Vec<u32>> = self.get_mut_postings();
        for &bit in sdr.get_bits() {
            let list: &mut Vec<u32> = &mut postings[usize::from(bit)];
            match list.last().copied() {
                None => {
                    list.push(id);
                    added += 1;
                }
                Some(last) if id > last => {
                    list.push(id);
                    added += 1;
                }
                Some(last) if id == last => {}
                Some(_) => {
                    if let Err(position) = list.binary_search(&id) {
                        list.insert(position, id);
                        added += 1;
                    }
                }
            }
        }
        if added > 0 {
            self.add_item_degree(id, added);
            let next_rev: u64 = self.get_revision().wrapping_add(1);
            *self.get_mut_revision() = next_rev;
        }
    }

    /// Removes a record identifier from the posting list of every active bit in `sdr`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Record identifier to remove.
    /// - `&Sdr` - Sparse representation previously indexed for `id`.
    pub fn remove(&mut self, id: u32, sdr: &Sdr) {
        if sdr.get_width() != self.get_width() {
            return;
        }
        let mut removed: u16 = 0;
        let postings: &mut Vec<Vec<u32>> = self.get_mut_postings();
        for &bit in sdr.get_bits() {
            let list: &mut Vec<u32> = &mut postings[usize::from(bit)];
            if let Ok(position) = list.binary_search(&id) {
                list.remove(position);
                removed += 1;
            }
        }
        if removed > 0 {
            self.sub_item_degree(id, removed);
            let next_rev: u64 = self.get_revision().wrapping_add(1);
            *self.get_mut_revision() = next_rev;
        }
    }

    /// Removes all record identifiers contained in non-empty `ids` across every posting list in a single pass.
    ///
    /// # Arguments
    ///
    /// - `&BTreeSet<u32>` - Non-empty set of record identifiers to purge.
    pub(crate) fn remove_batch(&mut self, ids: &BTreeSet<u32>) {
        let id_list: Vec<u32> = ids.iter().copied().collect();
        let klen: usize = id_list.len();
        let min_id: u32 = id_list[0];
        let max_id: u32 = id_list[klen - 1];
        let mut removed_any: bool = false;
        for list in self.get_mut_postings().iter_mut() {
            if list.is_empty() {
                continue;
            }
            if list[0] > max_id || list[list.len() - 1] < min_id {
                continue;
            }
            let len: usize = list.len();
            let first: usize = list.partition_point(|&val: &u32| val < min_id);
            let mut write: usize = first;
            let mut read: usize = first;
            let mut kill: usize = 0;
            while read < len {
                if kill == klen {
                    let tail: usize = len - read;
                    if write != read {
                        list.copy_within(read..len, write);
                    }
                    write += tail;
                    break;
                }
                let val: u32 = list[read];
                while kill < klen && id_list[kill] < val {
                    kill += 1;
                }
                if kill < klen && id_list[kill] == val {
                    kill += 1;
                } else {
                    list[write] = val;
                    write += 1;
                }
                read += 1;
            }
            if write != len {
                list.truncate(write);
                removed_any = true;
            }
        }
        for id in id_list {
            self.clear_item_degree(id);
        }
        if removed_any {
            let next_rev: u64 = self.get_revision().wrapping_add(1);
            *self.get_mut_revision() = next_rev;
        }
    }

    /// Removes all indexed record identifiers while preserving the configured width.
    pub fn clear(&mut self) {
        let was_non_empty: bool = self.get_item_count() > 0;
        for list in self.get_mut_postings().iter_mut() {
            list.clear();
        }
        self.get_mut_dense_degrees().clear();
        self.get_mut_overflow_degrees().clear();
        *self.get_mut_item_count() = 0;
        if was_non_empty {
            let next_rev: u64 = self.get_revision().wrapping_add(1);
            *self.get_mut_revision() = next_rev;
        }
    }

    /// Computes non-zero overlaps against `query`, sorted by descending overlap then ascending ID.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Matching identifiers and overlap counts in deterministic order.
    #[inline(always)]
    #[must_use]
    pub fn query_overlaps(&self, query: &Sdr) -> Vec<BitOverlap> {
        self.query_overlaps_min(query, 1)
    }

    /// Computes overlaps meeting `min_overlap` against `query`, sorted by descending overlap then ascending ID.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `u32` - Inclusive minimum overlap required (`0` is treated as `1`).
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Matching identifiers and overlap counts in deterministic order.
    #[inline(always)]
    #[must_use]
    pub fn query_overlaps_min(&self, query: &Sdr, min_overlap: u32) -> Vec<BitOverlap> {
        let (_, hits): (u32, Vec<BitOverlap>) =
            self.query_inner(query, min_overlap.max(1), false, None, None);
        hits
    }

    /// Computes up to `top_k` highest-overlap hits meeting `min_overlap` using early bucket-descending pruning.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `u32` - Inclusive minimum overlap required (`0` is treated as `1`).
    /// - `usize` - Maximum number of top-ranked hits to return.
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Up to `top_k` hits sorted by `(overlap desc, id asc)`.
    #[inline(always)]
    #[must_use]
    pub fn query_top_k_min(&self, query: &Sdr, min_overlap: u32, top_k: usize) -> Vec<BitOverlap> {
        if top_k == 0 {
            return Vec::new();
        }
        let (_, hits): (u32, Vec<BitOverlap>) =
            self.query_inner(query, min_overlap.max(1), false, Some(top_k), None);
        hits
    }

    /// Computes overlaps for a batch of `queries` across single-thread CPU, multi-thread CPU, or optional GPU accelerator.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap required (`0` is normalized to `1`).
    /// - `&DispatchPolicy` - Threshold policy governing CPU 1T, CPU MT, and GPU dispatch.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend; `None` executes on CPU.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<BitOverlap>>` - Per-query overlap hits sorted deterministically by `(overlap desc, id asc)`.
    #[inline(always)]
    #[must_use]
    pub fn query_overlaps_batch(
        &self,
        queries: &[&Sdr],
        min_overlap: usize,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> Vec<Vec<BitOverlap>> {
        self.query_overlaps_batch_with_backend(queries, min_overlap, policy, accelerator)
            .0
    }

    /// Computes overlaps for a batch of `queries` and reports which [`ComputeBackend`] actually executed the work.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap required (`0` is normalized to `1`).
    /// - `&DispatchPolicy` - Threshold policy governing CPU 1T, CPU MT, and GPU dispatch.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend; `None` executes on CPU.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<BitOverlap>>, ComputeBackend)` - Deterministically sorted hits per query and the executed backend.
    #[inline(always)]
    #[must_use]
    pub fn query_overlaps_batch_with_backend(
        &self,
        queries: &[&Sdr],
        min_overlap: usize,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> (Vec<Vec<BitOverlap>>, ComputeBackend) {
        self.query_batch_core(queries, min_overlap, None, policy, accelerator)
    }

    /// Computes up to `top_k` overlaps per query and reports which [`ComputeBackend`] executed the batch.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap required (`0` is normalized to `1`).
    /// - `usize` - Maximum number of top-ranked hits retained per query.
    /// - `&DispatchPolicy` - Threshold policy governing CPU 1T, CPU MT, and GPU dispatch.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend; `None` executes on CPU.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<BitOverlap>>, ComputeBackend)` - Top-`k` hits per query paired with the executed backend.
    #[inline(always)]
    #[must_use]
    pub fn query_top_k_batch_with_backend(
        &self,
        queries: &[&Sdr],
        min_overlap: usize,
        top_k: usize,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> (Vec<Vec<BitOverlap>>, ComputeBackend) {
        self.query_batch_core(queries, min_overlap, Some(top_k), policy, accelerator)
    }

    /// Shared three-tier batch query engine supporting both unbounded and top-`k` bounded retrieval.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap required (`0` is normalized to `1`).
    /// - `Option<usize>` - Optional per-query top-`k` cap.
    /// - `&DispatchPolicy` - Threshold policy governing CPU 1T, CPU MT, and GPU dispatch.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<BitOverlap>>, ComputeBackend)` - Sorted per-query hit lists paired with the executed backend.
    fn query_batch_core(
        &self,
        queries: &[&Sdr],
        min_overlap: usize,
        top_k: Option<usize>,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> (Vec<Vec<BitOverlap>>, ComputeBackend) {
        if queries.is_empty() {
            return (Vec::new(), ComputeBackend::CpuSingle);
        }
        if top_k == Some(0) {
            return (vec![Vec::new(); queries.len()], ComputeBackend::CpuSingle);
        }
        let effective_min: usize = min_overlap.max(1);
        let corpus_len: usize = self.get_item_count();
        let may_use_gpu: bool =
            policy.select_batch_backend(corpus_len, queries.len(), effective_min, true, true)
                == ComputeBackend::Gpu;
        let cpu_backend: ComputeBackend = if may_use_gpu && let Some(acc) = accelerator {
            let gpu_available: bool = acc.is_available();
            let resident: bool = gpu_available && acc.is_resident(self);
            let selected: ComputeBackend = policy.select_batch_backend(
                corpus_len,
                queries.len(),
                effective_min,
                gpu_available,
                resident,
            );
            if selected == ComputeBackend::Gpu {
                if let Some(mut rows) = acc.query_batch(self, queries, effective_min)
                    && rows.len() == queries.len()
                    && self.validate_and_sort_gpu_rows(&mut rows, queries, effective_min, top_k)
                {
                    return (rows, ComputeBackend::Gpu);
                }
                policy.select_cpu_batch_backend(corpus_len, queries.len())
            } else {
                selected
            }
        } else {
            policy.select_cpu_batch_backend(corpus_len, queries.len())
        };
        if cpu_backend == ComputeBackend::CpuMulti {
            policy.run_cpu_multi(self, queries, effective_min, top_k)
        } else {
            (
                DispatchPolicy::run_cpu_single(self, queries, effective_min, top_k),
                ComputeBackend::CpuSingle,
            )
        }
    }

    /// Validates accelerator batch rows in a single `O(N)` pass, sorting only if a row is not already canonical.
    ///
    /// # Arguments
    ///
    /// - `&mut [Vec<BitOverlap>]` - Candidate per-query overlap rows returned by an accelerator.
    /// - `&[&Sdr]` - Corresponding query sparse representations (`queries.len() == rows.len()`).
    /// - `usize` - Normalized inclusive minimum overlap threshold (`>= 1`).
    /// - `Option<usize>` - Optional per-query top-`k` cap applied after canonical validation.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every row is valid and sorted by `(overlap desc, id asc)`.
    fn validate_and_sort_gpu_rows(
        &self,
        rows: &mut [Vec<BitOverlap>],
        queries: &[&Sdr],
        effective_min: usize,
        top_k: Option<usize>,
    ) -> bool {
        let width: u16 = self.get_width();
        let mut seen: HashSet<u32> = HashSet::new();
        for (row, query) in rows.iter_mut().zip(queries.iter()) {
            if !row.is_empty() && query.get_width() != width {
                return false;
            }
            let max_ov: usize = query.len();
            seen.clear();
            let mut already_sorted: bool = true;
            let mut prev_key: Option<(Reverse<u32>, u32)> = None;
            for hit in row.iter() {
                let id: u32 = hit.get_id();
                let ov_u32: u32 = hit.get_overlap();
                let ov: usize = ov_u32 as usize;
                if !(effective_min..=max_ov).contains(&ov) || !seen.insert(id) {
                    return false;
                }
                let key: (Reverse<u32>, u32) = (Reverse(ov_u32), id);
                if let Some(prev) = prev_key
                    && prev > key
                {
                    already_sorted = false;
                }
                prev_key = Some(key);
            }
            if !already_sorted {
                row.sort_unstable_by_key(|hit: &BitOverlap| {
                    (Reverse(hit.get_overlap()), hit.get_id())
                });
            }
            if let Some(limit) = top_k {
                row.truncate(limit);
            }
        }
        true
    }

    /// Computes overlaps meeting `min_overlap` while reusing caller-owned sparse-reset [`DenseScratch`] capacity.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `usize` - Inclusive minimum overlap required (`0` is treated as `1`).
    /// - `Option<usize>` - Optional top-`k` cap.
    /// - `&mut DenseScratch` - Reusable dense counter and touched-slot reset buffers.
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Matching identifiers and overlap counts sorted by `(overlap desc, id asc)`.
    #[inline(always)]
    #[must_use]
    pub(crate) fn query_top_k_min_with_scratch(
        &self,
        query: &Sdr,
        min_overlap: usize,
        top_k: Option<usize>,
        scratch: &mut DenseScratch,
    ) -> Vec<BitOverlap> {
        let clamped: u32 = min_overlap.clamp(1, MAX_QUERY_THRESHOLD) as u32;
        let (_, hits): (u32, Vec<BitOverlap>) =
            self.query_inner(query, clamped, false, top_k, Some(scratch));
        hits
    }

    /// Computes the global maximum overlap and all hits meeting `min_overlap` against `query`.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `usize` - Inclusive minimum overlap required for returned hits (`0` is treated as `1`).
    ///
    /// # Returns
    ///
    /// - `(usize, Vec<BitOverlap>)` - Global maximum overlap and sorted hits meeting `min_overlap`.
    #[must_use]
    pub(crate) fn query_max_and_min(
        &self,
        query: &Sdr,
        min_overlap: usize,
    ) -> (usize, Vec<BitOverlap>) {
        let clamped: u32 = min_overlap.clamp(1, MAX_QUERY_THRESHOLD) as u32;
        let (max_ov, hits): (u32, Vec<BitOverlap>) =
            self.query_inner(query, clamped, true, None, None);
        (max_ov as usize, hits)
    }

    /// Estimates the resident heap and stack memory footprint of this index in bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate allocated memory size in bytes.
    #[must_use]
    pub fn estimated_ram_bytes(&self) -> usize {
        let postings: &Vec<Vec<u32>> = self.get_postings();
        let outer: usize = postings.capacity() * size_of::<Vec<u32>>();
        let inner: usize = postings
            .iter()
            .map(|list: &Vec<u32>| list.capacity() * size_of::<u32>())
            .sum();
        let dense_bytes: usize = self.get_dense_degrees().capacity() * size_of::<u16>();
        let overflow_bytes: usize =
            self.get_overflow_degrees().capacity() * (size_of::<u32>() + size_of::<u16>());
        size_of::<Self>() + outer + inner + dense_bytes + overflow_bytes
    }

    /// Increments the active posting-list degree for `id` in `O(1)` dense storage or sparse overflow map.
    ///
    /// # Arguments
    ///
    /// - `u32` - Record identifier receiving additional postings.
    /// - `u16` - Positive number of active bits inserted for `id`.
    fn add_item_degree(&mut self, id: u32, delta: u16) {
        let Self {
            item_count,
            dense_degrees,
            overflow_degrees,
            ..
        }: &mut Self = self;
        if id <= DENSE_COUNT_HEAP_MAX_ID {
            let slot: usize = id as usize;
            if slot >= dense_degrees.len() {
                dense_degrees.resize(slot + 1, 0);
            }
            let prev: u16 = dense_degrees[slot];
            if prev == 0 {
                *item_count += 1;
            }
            dense_degrees[slot] = prev.saturating_add(delta);
        } else {
            let entry: &mut u16 = overflow_degrees.entry(id).or_insert(0);
            if *entry == 0 {
                *item_count += 1;
            }
            *entry = entry.saturating_add(delta);
        }
    }

    /// Decrements the active posting-list degree for `id`, updating `item_count` when it drops to zero.
    ///
    /// # Arguments
    ///
    /// - `u32` - Record identifier losing postings.
    /// - `u16` - Positive number of active bits removed for `id`.
    fn sub_item_degree(&mut self, id: u32, delta: u16) {
        let Self {
            item_count,
            dense_degrees,
            overflow_degrees,
            ..
        }: &mut Self = self;
        if id <= DENSE_COUNT_HEAP_MAX_ID {
            let slot: usize = id as usize;
            let remaining: u16 = dense_degrees[slot].saturating_sub(delta);
            dense_degrees[slot] = remaining;
            if remaining == 0 {
                *item_count -= 1;
            }
        } else {
            let remaining: u16 = overflow_degrees
                .get(&id)
                .copied()
                .unwrap_or(0)
                .saturating_sub(delta);
            if remaining == 0 {
                let _: Option<u16> = overflow_degrees.remove(&id);
                *item_count -= 1;
            } else {
                let _: Option<u16> = overflow_degrees.insert(id, remaining);
            }
        }
    }

    /// Clears any tracked degree for `id` during bulk purge operations, decrementing `item_count` if live.
    ///
    /// # Arguments
    ///
    /// - `u32` - Record identifier purged from all posting lists.
    fn clear_item_degree(&mut self, id: u32) {
        let Self {
            item_count,
            dense_degrees,
            overflow_degrees,
            ..
        }: &mut Self = self;
        if id <= DENSE_COUNT_HEAP_MAX_ID {
            let slot: usize = id as usize;
            if let Some(cell) = dense_degrees.get_mut(slot)
                && *cell > 0
            {
                *cell = 0;
                *item_count -= 1;
            }
        } else if overflow_degrees.remove(&id).is_some() {
            *item_count -= 1;
        }
    }

    /// Shared overlap accumulation backend returning `(max_overlap, sorted_hits)`.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    /// - `bool` - When `true`, still computes the true global maximum overlap even if below `threshold`.
    /// - `Option<usize>` - Optional top-`k` hit cap.
    /// - `Option<&mut DenseScratch>` - Optional reusable heap `u8` counter and touched-slot buffers.
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Maximum overlap observed and hits `>= threshold` sorted by `(overlap desc, id asc)`.
    fn query_inner(
        &self,
        query: &Sdr,
        threshold: u32,
        need_max: bool,
        top_k: Option<usize>,
        scratch: Option<&mut DenseScratch>,
    ) -> (u32, Vec<BitOverlap>) {
        let query_bits: &[u16] = query.get_bits().as_slice();
        if query.get_width() != self.get_width()
            || query_bits.is_empty()
            || (!need_max && (query_bits.len() as u32) < threshold)
        {
            return (0, Vec::new());
        }
        let postings: &Vec<Vec<u32>> = self.get_postings();
        let mut total_postings: usize = 0;
        let mut max_id: u32 = 0;
        for &bit in query_bits {
            let list: &Vec<u32> = &postings[usize::from(bit)];
            if let Some(&last) = list.last() {
                total_postings = total_postings.saturating_add(list.len());
                if last > max_id {
                    max_id = last;
                }
            }
        }
        let min_needed: usize = if need_max { 1 } else { threshold as usize };
        if total_postings < min_needed {
            return (0, Vec::new());
        }
        if total_postings <= STACK_SORT_CAP {
            let mut stack_buf: [u32; STACK_SORT_CAP] = [0; STACK_SORT_CAP];
            return Self::collect_sorted_overlaps(
                postings,
                query_bits,
                &mut stack_buf[..total_postings],
                threshold,
                top_k,
            );
        }
        let dense_len: usize = (max_id as usize).saturating_add(1);
        let ratio_ok: bool = dense_len <= total_postings.saturating_mul(DENSE_SPARSE_RATIO);
        if query_bits.len() <= usize::from(u8::MAX) && max_id <= DENSE_COUNT_HEAP_MAX_ID && ratio_ok
        {
            if dense_len <= STACK_COUNT_U8_SMALL_CAP {
                let mut counts: [u8; STACK_COUNT_U8_SMALL_CAP] = [0; STACK_COUNT_U8_SMALL_CAP];
                return Self::collect_dense_u8(
                    postings,
                    query_bits,
                    &mut counts[..dense_len],
                    threshold,
                    top_k,
                );
            }
            if dense_len <= STACK_COUNT_U8_CAP {
                let mut counts: [u8; STACK_COUNT_U8_CAP] = [0; STACK_COUNT_U8_CAP];
                return Self::collect_dense_u8(
                    postings,
                    query_bits,
                    &mut counts[..dense_len],
                    threshold,
                    top_k,
                );
            }
            if let Some(buf) = scratch {
                return Self::collect_dense_u8_scratch(
                    postings,
                    query_bits,
                    dense_len,
                    total_postings,
                    buf,
                    threshold,
                    top_k,
                );
            }
            return THREAD_DENSE_SCRATCH.with(|cell: &RefCell<DenseScratch>| {
                let mut buf: RefMut<'_, DenseScratch> = cell.borrow_mut();
                Self::collect_dense_u8_scratch(
                    postings,
                    query_bits,
                    dense_len,
                    total_postings,
                    &mut buf,
                    threshold,
                    top_k,
                )
            });
        }
        if query_bits.len() > usize::from(u8::MAX) && max_id <= DENSE_COUNT_MAX_ID && ratio_ok {
            let mut counts: Vec<u16> = vec![0; dense_len];
            return Self::collect_dense_u16(postings, query_bits, &mut counts, threshold, top_k);
        }
        let mut sort_buf: Vec<u32> = vec![0; total_postings];
        Self::collect_sorted_overlaps(postings, query_bits, &mut sort_buf, threshold, top_k)
    }

    /// Accumulates overlaps into a zeroed `u8` slice and returns hits sorted via `O(R + W)` counting or top-`k` pruning.
    ///
    /// # Arguments
    ///
    /// - `&[Vec<u32>]` - Posting lists indexed by active bit.
    /// - `&[u16]` - Unique sorted query bit indices (`len <= 255`).
    /// - `&mut [u8]` - Zero-initialized counter slice covering `0..=max_id`.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    /// - `Option<usize>` - Optional top-`k` hit cap.
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and sorted hits `>= threshold`.
    fn collect_dense_u8(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        counts: &mut [u8],
        threshold: u32,
        top_k: Option<usize>,
    ) -> (u32, Vec<BitOverlap>) {
        let counts_ptr: *mut u8 = counts.as_mut_ptr();
        for &bit in query_bits {
            let list: &[u32] = postings[usize::from(bit)].as_slice();
            let (quads, rem): (&[[u32; 4]], &[u32]) = list.as_chunks::<4>();
            for quad in quads {
                // SAFETY: `query_inner` sizes `counts` to `max_id + 1` where `max_id` is the maximum sorted posting id.
                unsafe {
                    let p0: *mut u8 = counts_ptr.add(quad[0] as usize);
                    *p0 = (*p0).wrapping_add(1);
                    let p1: *mut u8 = counts_ptr.add(quad[1] as usize);
                    *p1 = (*p1).wrapping_add(1);
                    let p2: *mut u8 = counts_ptr.add(quad[2] as usize);
                    *p2 = (*p2).wrapping_add(1);
                    let p3: *mut u8 = counts_ptr.add(quad[3] as usize);
                    *p3 = (*p3).wrapping_add(1);
                }
            }
            for &id in rem {
                // SAFETY: `query_inner` sizes `counts` to `max_id + 1` where `max_id` is the maximum sorted posting id.
                unsafe {
                    let p: *mut u8 = counts_ptr.add(id as usize);
                    *p = (*p).wrapping_add(1);
                }
            }
        }
        if let Some(limit) = top_k
            && (1..=DENSE_TOP_K_STACK_CAP).contains(&limit)
            && query_bits.len() < usize::from(u8::MAX)
        {
            return Self::scan_dense_u8_top_k(counts, threshold as u8, limit);
        }
        let (max_count, out): (u8, Vec<BitOverlap>) = Self::scan_dense_u8_counts(counts, threshold);
        let threshold_u8: u8 = u8::try_from(threshold).unwrap_or(0);
        Self::finalize_dense_u8(counts, out, max_count, threshold, threshold_u8, top_k)
    }

    /// Locates the lowest-priority slot in `top[..limit]` (smallest overlap, largest id on ties).
    ///
    /// # Arguments
    ///
    /// - `&[(u8, u32)]` - Active top-`k` candidate slice (`len >= 1`).
    ///
    /// # Returns
    ///
    /// - `usize` - Index of the worst candidate to evict next.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn find_worst_top_k_slot(top: &[(u8, u32)]) -> usize {
        let mut worst_idx: usize = 0;
        let mut worst_ov: u8 = top[0].0;
        let mut worst_id: u32 = top[0].1;
        let mut i: usize = 1;
        let len: usize = top.len();
        while i < len {
            let (ov, id): (u8, u32) = top[i];
            if ov < worst_ov || (ov == worst_ov && id > worst_id) {
                worst_idx = i;
                worst_ov = ov;
                worst_id = id;
            }
            i += 1;
        }
        worst_idx
    }

    /// Inserts `(val, id)` into a bounded top-`k` stack buffer in ascending `id` order, tightening `cur_thr` when full.
    ///
    /// # Arguments
    ///
    /// - `&mut [(u8, u32); DENSE_TOP_K_STACK_CAP]` - Stack candidate storage.
    /// - `&mut usize` - Current candidate count (`0..=limit`).
    /// - `&mut usize` - Cached worst-slot index once `*top_len == limit`.
    /// - `usize` - Target `top_k` cap (`1..=DENSE_TOP_K_STACK_CAP`).
    /// - `&mut u8` - Dynamic inclusive overlap threshold raised once full.
    /// - `(u8, u32)` - Candidate `(overlap, id)` meeting `*cur_thr`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn push_top_k_candidate(
        top: &mut [(u8, u32); DENSE_TOP_K_STACK_CAP],
        top_len: &mut usize,
        worst_idx: &mut usize,
        limit: usize,
        cur_thr: &mut u8,
        cand: (u8, u32),
    ) {
        let (val, id): (u8, u32) = cand;
        if *top_len < limit {
            top[*top_len] = (val, id);
            *top_len += 1;
            if *top_len == limit {
                let wi: usize = Self::find_worst_top_k_slot(&top[..limit]);
                *worst_idx = wi;
                *cur_thr = top[wi].0.saturating_add(1);
            }
        } else {
            top[*worst_idx] = (val, id);
            let wi: usize = Self::find_worst_top_k_slot(&top[..limit]);
            *worst_idx = wi;
            *cur_thr = top[wi].0.saturating_add(1);
        }
    }

    /// Extracts the global maximum overlap and top-`k` hits `>= threshold_u8` in a single pass using dynamic SIMD threshold raising.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Accumulated overlap counts indexed by record identifier.
    /// - `u8` - Inclusive minimum overlap threshold (`1..=255`).
    /// - `usize` - Maximum number of hits to keep (`1..=DENSE_TOP_K_STACK_CAP`).
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and canonically sorted top-`k` hits.
    fn scan_dense_u8_top_k(
        counts: &[u8],
        threshold_u8: u8,
        limit: usize,
    ) -> (u32, Vec<BitOverlap>) {
        let mut top: [(u8, u32); DENSE_TOP_K_STACK_CAP] = [(0, 0); DENSE_TOP_K_STACK_CAP];
        let mut top_len: usize = 0;
        let mut worst_idx: usize = 0;
        let mut cur_thr: u8 = threshold_u8;
        let max_count: u8 = {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                // SAFETY: NEON is baseline on little-endian aarch64; all loads stay within `counts.len()`.
                unsafe {
                    let ptr: *const u8 = counts.as_ptr();
                    let len: usize = counts.len();
                    let mut vthr: uint8x16_t = vdupq_n_u8(cur_thr);
                    let mut vmax: uint8x16_t = vdupq_n_u8(0);
                    let mut idx: usize = 0;
                    while idx + 32 <= len {
                        let v0: uint8x16_t = vld1q_u8(ptr.add(idx));
                        let v1: uint8x16_t = vld1q_u8(ptr.add(idx + 16));
                        vmax = vmaxq_u8(vmax, vmaxq_u8(v0, v1));
                        let ge_any: uint8x16_t = vorrq_u8(vcgeq_u8(v0, vthr), vcgeq_u8(v1, vthr));
                        if vmaxvq_u32(vreinterpretq_u32_u8(ge_any)) != 0 {
                            let prev_thr: u8 = cur_thr;
                            let mut off: usize = 0;
                            while off < 32 {
                                let val: u8 = *ptr.add(idx + off);
                                if val >= cur_thr {
                                    Self::push_top_k_candidate(
                                        &mut top,
                                        &mut top_len,
                                        &mut worst_idx,
                                        limit,
                                        &mut cur_thr,
                                        (val, (idx + off) as u32),
                                    );
                                }
                                off += 1;
                            }
                            if cur_thr != prev_thr {
                                vthr = vdupq_n_u8(cur_thr);
                            }
                        }
                        idx += 32;
                    }
                    let mut mc: u8 = vmaxvq_u8(vmax);
                    while idx < len {
                        let val: u8 = *ptr.add(idx);
                        if val > mc {
                            mc = val;
                        }
                        if val >= cur_thr {
                            Self::push_top_k_candidate(
                                &mut top,
                                &mut top_len,
                                &mut worst_idx,
                                limit,
                                &mut cur_thr,
                                (val, idx as u32),
                            );
                        }
                        idx += 1;
                    }
                    mc
                }
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                let mut mc: u8 = 0;
                let (chunks, rem): (&[[u8; 8]], &[u8]) = counts.as_chunks::<8>();
                let mut base: usize = 0;
                for chunk in chunks {
                    if u64::from_ne_bytes(*chunk) != 0 {
                        for (off, &val) in chunk.iter().enumerate() {
                            if val > mc {
                                mc = val;
                            }
                            if val >= cur_thr {
                                Self::push_top_k_candidate(
                                    &mut top,
                                    &mut top_len,
                                    &mut worst_idx,
                                    limit,
                                    &mut cur_thr,
                                    (val, (base + off) as u32),
                                );
                            }
                        }
                    }
                    base += 8;
                }
                for (off, &val) in rem.iter().enumerate() {
                    if val > mc {
                        mc = val;
                    }
                    if val >= cur_thr {
                        Self::push_top_k_candidate(
                            &mut top,
                            &mut top_len,
                            &mut worst_idx,
                            limit,
                            &mut cur_thr,
                            (val, (base + off) as u32),
                        );
                    }
                }
                mc
            }
        };
        let active: &mut [(u8, u32)] = &mut top[..top_len];
        active.sort_unstable_by_key(|&(ov, id): &(u8, u32)| (Reverse(ov), id));
        let mut out: Vec<BitOverlap> = Vec::with_capacity(top_len);
        for &(ov, id) in active.iter() {
            out.push(BitOverlap::new(id, u32::from(ov)));
        }
        (u32::from(max_count), out)
    }

    /// Scans accumulated `u8` overlap counters to find the global maximum and all ids meeting `threshold`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Accumulated overlap counts indexed by record identifier.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `(u8, Vec<BitOverlap>)` - Global maximum count and hits `>= threshold` in ascending id order.
    fn scan_dense_u8_counts(counts: &[u8], threshold: u32) -> (u8, Vec<BitOverlap>) {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            // SAFETY: NEON is baseline on little-endian aarch64.
            unsafe { Self::scan_dense_u8_counts_neon(counts, threshold) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            Self::scan_dense_u8_counts_scalar(counts, threshold)
        }
    }

    /// Vectorized NEON scan over `counts` extracting `max_count` and all hits `>= threshold` in 32-byte strides.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Accumulated overlap counts indexed by record identifier.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `(u8, Vec<BitOverlap>)` - Global maximum count and hits `>= threshold` in ascending id order.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn scan_dense_u8_counts_neon(counts: &[u8], threshold: u32) -> (u8, Vec<BitOverlap>) {
        // SAFETY: NEON is baseline on little-endian aarch64; all loads stay within `counts.len()`.
        unsafe {
            let ptr: *const u8 = counts.as_ptr();
            let len: usize = counts.len();
            let thr_clamped: u8 = threshold.min(u32::from(u8::MAX)) as u8;
            let vthr: uint8x16_t = vdupq_n_u8(thr_clamped);
            let mut vmax: uint8x16_t = vdupq_n_u8(0);
            let mut out: Vec<BitOverlap> = Vec::new();
            let mut idx: usize = 0;
            while idx + 32 <= len {
                let v0: uint8x16_t = vld1q_u8(ptr.add(idx));
                let v1: uint8x16_t = vld1q_u8(ptr.add(idx + 16));
                vmax = vmaxq_u8(vmax, vmaxq_u8(v0, v1));
                let ge_any: uint8x16_t = vorrq_u8(vcgeq_u8(v0, vthr), vcgeq_u8(v1, vthr));
                if vmaxvq_u32(vreinterpretq_u32_u8(ge_any)) != 0 {
                    for off in 0..32usize {
                        let val: u8 = *ptr.add(idx + off);
                        if u32::from(val) >= threshold {
                            out.push(BitOverlap::new((idx + off) as u32, u32::from(val)));
                        }
                    }
                }
                idx += 32;
            }
            let mut max_count: u8 = vmaxvq_u8(vmax);
            while idx < len {
                let val: u8 = *ptr.add(idx);
                if val > max_count {
                    max_count = val;
                }
                if u32::from(val) >= threshold {
                    out.push(BitOverlap::new(idx as u32, u32::from(val)));
                }
                idx += 1;
            }
            (max_count, out)
        }
    }

    /// Portable SWAR 8-byte zero-skipping scan over `counts` extracting `max_count` and hits `>= threshold`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Accumulated overlap counts indexed by record identifier.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `(u8, Vec<BitOverlap>)` - Global maximum count and hits `>= threshold` in ascending id order.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    fn scan_dense_u8_counts_scalar(counts: &[u8], threshold: u32) -> (u8, Vec<BitOverlap>) {
        let mut max_count: u8 = 0;
        let mut out: Vec<BitOverlap> = Vec::new();
        let (chunks, rem): (&[[u8; 8]], &[u8]) = counts.as_chunks::<8>();
        let mut base: usize = 0;
        for chunk in chunks {
            if u64::from_ne_bytes(*chunk) != 0 {
                for (off, &val) in chunk.iter().enumerate() {
                    if val > max_count {
                        max_count = val;
                    }
                    if u32::from(val) >= threshold {
                        out.push(BitOverlap::new((base + off) as u32, u32::from(val)));
                    }
                }
            }
            base += 8;
        }
        for (off, &val) in rem.iter().enumerate() {
            if val > max_count {
                max_count = val;
            }
            if u32::from(val) >= threshold {
                out.push(BitOverlap::new((base + off) as u32, u32::from(val)));
            }
        }
        (max_count, out)
    }

    /// Accumulates overlaps into a reusable [`DenseScratch`] using branchless SIMD scan when dense or touched-slot reset when sparse.
    ///
    /// # Arguments
    ///
    /// - `&[Vec<u32>]` - Posting lists indexed by active bit.
    /// - `&[u16]` - Unique sorted query bit indices (`len <= 255`).
    /// - `usize` - Active dense counter length `max_id + 1`.
    /// - `usize` - Total posting entries across `query_bits`.
    /// - `&mut DenseScratch` - Zero-restored reusable counter and touched-slot reset buffers.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    /// - `Option<usize>` - Optional top-`k` hit cap.
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and sorted hits `>= threshold`.
    fn collect_dense_u8_scratch(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        dense_len: usize,
        total_postings: usize,
        scratch: &mut DenseScratch,
        threshold: u32,
        top_k: Option<usize>,
    ) -> (u32, Vec<BitOverlap>) {
        if scratch.counts.len() < dense_len {
            scratch.counts.resize(dense_len, 0);
        }
        let counts: &mut [u8] = &mut scratch.counts[..dense_len];
        if total_postings.saturating_mul(4) >= dense_len {
            let result: (u32, Vec<BitOverlap>) =
                Self::collect_dense_u8(postings, query_bits, counts, threshold, top_k);
            counts.fill(0);
            return result;
        }
        let touched: &mut Vec<u32> = &mut scratch.touched;
        touched.clear();
        touched.reserve(total_postings);
        let counts_ptr: *mut u8 = counts.as_mut_ptr();
        let threshold_u8: u8 = u8::try_from(threshold).unwrap_or(0);
        let mut max_count: u8 = 0;
        let mut out: Vec<BitOverlap> = Vec::new();
        for &bit in query_bits {
            for &id in &postings[usize::from(bit)] {
                let slot: usize = id as usize;
                // SAFETY: `query_inner` sizes `counts` to `max_id + 1` where `max_id` is the maximum posting id.
                let prev: u8 = unsafe { *counts_ptr.add(slot) };
                if prev == 0 {
                    touched.push(id);
                }
                let next: u8 = prev + 1;
                // SAFETY: `slot < dense_len == counts.len()`.
                unsafe {
                    *counts_ptr.add(slot) = next;
                }
                max_count = max_count.max(next);
                if next == threshold_u8 {
                    out.push(BitOverlap::new(id, threshold));
                }
            }
        }
        let result: (u32, Vec<BitOverlap>) =
            Self::finalize_dense_u8(counts, out, max_count, threshold, threshold_u8, top_k);
        for id in touched.drain(..) {
            // SAFETY: Every `id` in `touched` came from `postings`, so `(id as usize) < dense_len`.
            unsafe {
                *counts_ptr.add(id as usize) = 0;
            }
        }
        result
    }

    /// Finalizes `u8` dense overlap counts using small-set sort, bucket-descending top-`k` cutoff, or `O(R + W)` counting sort.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Accumulated overlap counts indexed by record identifier.
    /// - `Vec<BitOverlap>` - Candidate identifiers that crossed `threshold_u8`.
    /// - `u8` - Maximum observed count across all identifiers.
    /// - `u32` - Inclusive minimum overlap threshold.
    /// - `u8` - Byte-narrowed `threshold`.
    /// - `Option<usize>` - Optional top-`k` hit cap.
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and deterministically sorted hits.
    fn finalize_dense_u8(
        counts: &[u8],
        mut out: Vec<BitOverlap>,
        max_count: u8,
        threshold: u32,
        threshold_u8: u8,
        top_k: Option<usize>,
    ) -> (u32, Vec<BitOverlap>) {
        let max_u32: u32 = u32::from(max_count);
        if out.is_empty() {
            return (max_u32, out);
        }
        if out.len() <= U8_SMALL_SORT_CAP {
            for hit in &mut out {
                let id: u32 = hit.get_id();
                *hit = BitOverlap::new(id, u32::from(counts[id as usize]));
            }
            out.sort_unstable_by_key(|hit: &BitOverlap| (Reverse(hit.get_overlap()), hit.get_id()));
            if let Some(limit) = top_k {
                out.truncate(limit);
            }
            return (max_u32, out);
        }
        let lo: usize = threshold as usize;
        let hi: usize = usize::from(max_count);
        let mut hist: [u32; U8_BUCKET_LEN] = [0; U8_BUCKET_LEN];
        for hit in &out {
            hist[usize::from(counts[hit.get_id() as usize])] += 1;
        }
        if let Some(limit) = top_k
            && limit < out.len()
        {
            let mut kept: usize = 0;
            let mut cut_ov: usize = lo;
            for bucket in (lo..=hi).rev() {
                kept += hist[bucket] as usize;
                if kept >= limit {
                    cut_ov = bucket;
                    break;
                }
            }
            let cut_u8: u8 = cut_ov as u8;
            let mut pruned: Vec<BitOverlap> = Vec::with_capacity(kept);
            for hit in out {
                let id: u32 = hit.get_id();
                let count: u8 = counts[id as usize];
                if count >= cut_u8 {
                    pruned.push(BitOverlap::new(id, u32::from(count)));
                }
            }
            pruned.sort_unstable_by_key(|hit: &BitOverlap| {
                (Reverse(hit.get_overlap()), hit.get_id())
            });
            pruned.truncate(limit);
            return (max_u32, pruned);
        }
        let mut offsets: [u32; U8_BUCKET_LEN] = [0; U8_BUCKET_LEN];
        let mut cursor: u32 = 0;
        for bucket in (lo..=hi).rev() {
            offsets[bucket] = cursor;
            cursor += hist[bucket];
        }
        let mut sorted: Vec<BitOverlap> = vec![BitOverlap::default(); out.len()];
        for (slot, &count) in counts.iter().enumerate() {
            if count >= threshold_u8 {
                let idx: usize = usize::from(count);
                sorted[offsets[idx] as usize] = BitOverlap::new(slot as u32, u32::from(count));
                offsets[idx] += 1;
            }
        }
        (max_u32, sorted)
    }

    /// Accumulates overlaps into a zeroed `u16` slice for wide queries (`len > 255`) and bucket-sorts hits.
    ///
    /// # Arguments
    ///
    /// - `&[Vec<u32>]` - Posting lists indexed by active bit.
    /// - `&[u16]` - Unique sorted query bit indices.
    /// - `&mut [u16]` - Zero-initialized counter slice covering `0..=max_id`.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    /// - `Option<usize>` - Optional top-`k` hit cap.
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and sorted hits `>= threshold`.
    fn collect_dense_u16(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        counts: &mut [u16],
        threshold: u32,
        top_k: Option<usize>,
    ) -> (u32, Vec<BitOverlap>) {
        let mut max_count: u16 = 0;
        for &bit in query_bits {
            for &id in &postings[usize::from(bit)] {
                let slot: usize = id as usize;
                let next: u16 = counts[slot] + 1;
                counts[slot] = next;
                max_count = max_count.max(next);
            }
        }
        let max_u32: u32 = u32::from(max_count);
        if max_u32 < threshold {
            return (max_u32, Vec::new());
        }
        let mut hits: Vec<BitOverlap> = Vec::new();
        for (slot, &count) in counts.iter().enumerate() {
            let ov: u32 = u32::from(count);
            if ov >= threshold {
                hits.push(BitOverlap::new(slot as u32, ov));
            }
        }
        (
            max_u32,
            Self::finalize_id_sorted_overlaps(hits, threshold, max_u32, top_k),
        )
    }

    /// Copies query postings into `scratch`, sorts them, run-length counts, and bucket-sorts hits.
    ///
    /// # Arguments
    ///
    /// - `&[Vec<u32>]` - Posting lists indexed by active bit.
    /// - `&[u16]` - Unique sorted query bit indices.
    /// - `&mut [u32]` - Scratch buffer sized to the exact total posting count.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    /// - `Option<usize>` - Optional top-`k` hit cap.
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and sorted hits `>= threshold`.
    fn collect_sorted_overlaps(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        scratch: &mut [u32],
        threshold: u32,
        top_k: Option<usize>,
    ) -> (u32, Vec<BitOverlap>) {
        let mut cursor: usize = 0;
        for &bit in query_bits {
            let list: &Vec<u32> = &postings[usize::from(bit)];
            let end: usize = cursor + list.len();
            scratch[cursor..end].copy_from_slice(list.as_slice());
            cursor = end;
        }
        scratch.sort_unstable();
        let mut hits: Vec<BitOverlap> = Vec::new();
        let mut current: u32 = scratch[0];
        let mut run_len: u32 = 1;
        let mut max_overlap: u32 = 1;
        for &id in &scratch[1..] {
            if id == current {
                run_len += 1;
            } else {
                max_overlap = max_overlap.max(run_len);
                if run_len >= threshold {
                    hits.push(BitOverlap::new(current, run_len));
                }
                current = id;
                run_len = 1;
            }
        }
        max_overlap = max_overlap.max(run_len);
        if run_len >= threshold {
            hits.push(BitOverlap::new(current, run_len));
        }
        (
            max_overlap,
            Self::finalize_id_sorted_overlaps(hits, threshold, max_overlap, top_k),
        )
    }

    /// Stably orders ID-ascending overlap hits by descending overlap in `O(R + W)` and applies an optional `top_k` cap.
    ///
    /// # Arguments
    ///
    /// - `Vec<BitOverlap>` - Overlap entries already sorted strictly ascending by `id`.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    /// - `u32` - Maximum overlap present across `hits`.
    /// - `Option<usize>` - Optional top-`k` hit cap.
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Entries sorted by `(overlap desc, id asc)`, truncated to `top_k` when specified.
    pub(crate) fn finalize_id_sorted_overlaps(
        mut hits: Vec<BitOverlap>,
        threshold: u32,
        max_overlap: u32,
        top_k: Option<usize>,
    ) -> Vec<BitOverlap> {
        if hits.len() <= 1 || max_overlap <= threshold {
            if let Some(limit) = top_k {
                hits.truncate(limit);
            }
            return hits;
        }
        let lo: usize = threshold as usize;
        let span: usize = (max_overlap - threshold) as usize + 1;
        let mut stack_hist: [usize; U8_BUCKET_LEN] = [0; U8_BUCKET_LEN];
        let mut heap_hist: Vec<usize> = if span > U8_BUCKET_LEN {
            vec![0; span]
        } else {
            Vec::new()
        };
        let hist: &mut [usize] = if heap_hist.is_empty() {
            &mut stack_hist[..span]
        } else {
            heap_hist.as_mut_slice()
        };
        for hit in &hits {
            hist[(hit.get_overlap() as usize) - lo] += 1;
        }
        let mut cursor: usize = 0;
        for slot in hist.iter_mut().rev() {
            let count: usize = *slot;
            *slot = cursor;
            cursor += count;
        }
        let mut out: Vec<BitOverlap> = vec![BitOverlap::default(); hits.len()];
        for hit in hits {
            let bucket: usize = (hit.get_overlap() as usize) - lo;
            out[hist[bucket]] = hit;
            hist[bucket] += 1;
        }
        if let Some(limit) = top_k {
            out.truncate(limit);
        }
        out
    }
}
