use super::*;

/// Compares two [`InvertedBitIndex`] instances by logical width and posting lists, ignoring mutation revision.
impl PartialEq for InvertedBitIndex {
    /// Returns `true` when both indexes share the same width and identical posting lists.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other inverted index to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether logical index contents match regardless of `revision`.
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
            width,
            postings: vec![Vec::new(); usize::from(width)],
            revision: 0,
            item_degrees: BTreeMap::new(),
        }
    }

    /// Returns the exact count of distinct non-empty record identifiers currently indexed.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of distinct record identifiers present in at least one posting list.
    #[inline(always)]
    #[must_use]
    pub fn get_item_count(&self) -> usize {
        self.get_item_degrees().len()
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
            let entry: &mut u16 = self.get_mut_item_degrees().entry(id).or_insert(0);
            *entry = entry.saturating_add(added);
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
            let degrees: &mut BTreeMap<u32, u16> = self.get_mut_item_degrees();
            let remaining: u16 = degrees
                .get(&id)
                .copied()
                .unwrap_or(0)
                .saturating_sub(removed);
            if remaining == 0 {
                let _: Option<u16> = degrees.remove(&id);
            } else {
                let _: Option<u16> = degrees.insert(id, remaining);
            }
            let next_rev: u64 = self.get_revision().wrapping_add(1);
            *self.get_mut_revision() = next_rev;
        }
    }

    /// Removes all record identifiers contained in `ids` across every posting list in a single pass.
    ///
    /// # Arguments
    ///
    /// - `&BTreeSet<u32>` - Set of record identifiers to purge.
    pub(crate) fn remove_batch(&mut self, ids: &BTreeSet<u32>) {
        let id_list: Vec<u32> = ids.iter().copied().collect();
        let mut removed_any: bool = false;
        for list in self.get_mut_postings().iter_mut() {
            let before: usize = list.len();
            list.retain(|id: &u32| id_list.binary_search(id).is_err());
            removed_any |= list.len() != before;
        }
        let degrees: &mut BTreeMap<u32, u16> = self.get_mut_item_degrees();
        for id in id_list {
            let _: Option<u16> = degrees.remove(&id);
        }
        if removed_any {
            let next_rev: u64 = self.get_revision().wrapping_add(1);
            *self.get_mut_revision() = next_rev;
        }
    }

    /// Removes all indexed record identifiers while preserving the configured width.
    pub fn clear(&mut self) {
        let was_non_empty: bool = !self.get_item_degrees().is_empty();
        for list in self.get_mut_postings().iter_mut() {
            list.clear();
        }
        self.get_mut_item_degrees().clear();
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

    /// Computes overlaps of at least `min_overlap` against `query`, sorted by descending overlap then ascending ID.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `u32` - Inclusive minimum overlap required (`0` is treated as `1`).
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Matching identifiers and overlap counts in deterministic order.
    #[must_use]
    pub fn query_overlaps_min(&self, query: &Sdr, min_overlap: u32) -> Vec<BitOverlap> {
        let (_, hits): (u32, Vec<BitOverlap>) =
            self.query_inner(query, min_overlap.max(1), false, None);
        hits
    }

    /// Executes a batch of overlap queries using `policy` and optional `accelerator`, with automatic CPU fallback.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap required (`0` is treated as `1`).
    /// - `&DispatchPolicy` - Threshold policy governing CPU 1T, CPU MT, and GPU dispatch.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend; falls back to CPU when `None`, unavailable, or returning `None`/mismatched length.
    ///
    /// # Returns
    ///
    /// - `Vec<Vec<BitOverlap>>` - Per-query hits sorted deterministically by `(overlap desc, id asc)`.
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

    /// Executes a batch of overlap queries using `policy` and optional `accelerator`, also reporting the backend actually used.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Batch of query sparse representations.
    /// - `usize` - Inclusive minimum overlap required (`0` is treated as `1`).
    /// - `&DispatchPolicy` - Threshold policy governing CPU 1T, CPU MT, and GPU dispatch.
    /// - `Option<&dyn SdrAccelerator>` - Optional GPU accelerator backend; falls back to CPU automatically when unsupported or failing.
    ///
    /// # Returns
    ///
    /// - `(Vec<Vec<BitOverlap>>, ComputeBackend)` - Sorted per-query hit lists paired with the executed [`ComputeBackend`].
    #[must_use]
    pub fn query_overlaps_batch_with_backend(
        &self,
        queries: &[&Sdr],
        min_overlap: usize,
        policy: &DispatchPolicy,
        accelerator: Option<&dyn SdrAccelerator>,
    ) -> (Vec<Vec<BitOverlap>>, ComputeBackend) {
        if queries.is_empty() {
            return (Vec::new(), ComputeBackend::CpuSingle);
        }
        let effective_min: usize = min_overlap.max(1);
        let corpus_len: usize = self.get_item_count();
        let cpu_backend: ComputeBackend = if let Some(acc) = accelerator {
            let gpu_available: bool = acc.is_available();
            let resident: bool = gpu_available && acc.is_resident(self.get_revision());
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
                    && self.validate_and_sort_gpu_rows(&mut rows, queries, effective_min)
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
            policy.run_cpu_multi(self, queries, effective_min)
        } else {
            (
                DispatchPolicy::run_cpu_single(self, queries, effective_min),
                ComputeBackend::CpuSingle,
            )
        }
    }

    /// Validates and canonically sorts accelerator batch rows, returning `false` on any malformed row.
    ///
    /// # Arguments
    ///
    /// - `&mut [Vec<BitOverlap>]` - Candidate per-query overlap rows returned by an accelerator.
    /// - `&[&Sdr]` - Corresponding query sparse representations (`queries.len() == rows.len()`).
    /// - `usize` - Normalized inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every row is valid and sorted by `(overlap desc, id asc)`.
    fn validate_and_sort_gpu_rows(
        &self,
        rows: &mut [Vec<BitOverlap>],
        queries: &[&Sdr],
        effective_min: usize,
    ) -> bool {
        let width: u16 = self.get_width();
        for (row, query) in rows.iter_mut().zip(queries.iter()) {
            if !row.is_empty() && query.get_width() != width {
                return false;
            }
            let max_ov: usize = query.len();
            row.sort_unstable_by_key(|hit: &BitOverlap| (hit.get_id(), Reverse(hit.get_overlap())));
            let mut prev_id: Option<u32> = None;
            for hit in row.iter() {
                let id: u32 = hit.get_id();
                let ov: usize = hit.get_overlap() as usize;
                if prev_id == Some(id) || !(effective_min..=max_ov).contains(&ov) {
                    return false;
                }
                prev_id = Some(id);
            }
            row.sort_unstable_by_key(|hit: &BitOverlap| (Reverse(hit.get_overlap()), hit.get_id()));
        }
        true
    }

    /// Computes overlaps meeting `min_overlap` while reusing caller-owned dense heap `scratch` capacity.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `usize` - Inclusive minimum overlap required (`0` is treated as `1`).
    /// - `&mut Vec<u8>` - Reusable dense counter buffer retained across batch queries.
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Matching identifiers and overlap counts sorted by `(overlap desc, id asc)`.
    #[inline(always)]
    #[must_use]
    pub(crate) fn query_overlaps_min_with_scratch(
        &self,
        query: &Sdr,
        min_overlap: usize,
        scratch: &mut Vec<u8>,
    ) -> Vec<BitOverlap> {
        let clamped: u32 = min_overlap.clamp(1, MAX_QUERY_THRESHOLD) as u32;
        let (_, hits): (u32, Vec<BitOverlap>) =
            self.query_inner(query, clamped, false, Some(scratch));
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
        let (max_ov, hits): (u32, Vec<BitOverlap>) = self.query_inner(query, clamped, true, None);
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
        size_of::<Self>() + outer + inner
    }

    /// Shared overlap accumulation backend returning `(max_overlap, sorted_hits)`.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Query sparse representation.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    /// - `bool` - When `true`, still computes the true global maximum overlap even if below `threshold`.
    /// - `Option<&mut Vec<u8>>` - Optional reusable heap `u8` counter buffer for IDs above `STACK_COUNT_U8_CAP`.
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Maximum overlap observed and hits `>= threshold` sorted by `(overlap desc, id asc)`.
    fn query_inner(
        &self,
        query: &Sdr,
        threshold: u32,
        need_max: bool,
        scratch: Option<&mut Vec<u8>>,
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
                );
            }
            if dense_len <= STACK_COUNT_U8_CAP {
                let mut counts: [u8; STACK_COUNT_U8_CAP] = [0; STACK_COUNT_U8_CAP];
                return Self::collect_dense_u8(
                    postings,
                    query_bits,
                    &mut counts[..dense_len],
                    threshold,
                );
            }
            if let Some(buf) = scratch {
                buf.clear();
                buf.resize(dense_len, 0);
                return Self::collect_dense_u8(postings, query_bits, buf.as_mut_slice(), threshold);
            }
            let mut counts: Vec<u8> = vec![0; dense_len];
            return Self::collect_dense_u8(postings, query_bits, &mut counts, threshold);
        }
        if query_bits.len() > usize::from(u8::MAX) && max_id <= DENSE_COUNT_MAX_ID && ratio_ok {
            let mut counts: Vec<u16> = vec![0; dense_len];
            return Self::collect_dense_u16(postings, query_bits, &mut counts, threshold);
        }
        let mut sort_buf: Vec<u32> = vec![0; total_postings];
        Self::collect_sorted_overlaps(postings, query_bits, &mut sort_buf, threshold)
    }

    /// Accumulates overlaps into a zeroed `u8` slice and returns hits sorted via `O(R + W)` counting sort.
    ///
    /// # Arguments
    ///
    /// - `&[Vec<u32>]` - Posting lists indexed by active bit.
    /// - `&[u16]` - Unique sorted query bit indices (`len <= 255`).
    /// - `&mut [u8]` - Zero-initialized counter slice covering `0..=max_id`.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and sorted hits `>= threshold`.
    fn collect_dense_u8(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        counts: &mut [u8],
        threshold: u32,
    ) -> (u32, Vec<BitOverlap>) {
        let threshold_u8: u8 = u8::try_from(threshold).unwrap_or(0);
        let mut max_count: u8 = 0;
        let mut out: Vec<BitOverlap> = Vec::new();
        for &bit in query_bits {
            for &id in &postings[usize::from(bit)] {
                let slot: usize = id as usize;
                let next: u8 = counts[slot] + 1;
                counts[slot] = next;
                max_count = max_count.max(next);
                if next == threshold_u8 {
                    out.push(BitOverlap::new(id, threshold));
                }
            }
        }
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
            return (max_u32, out);
        }
        let lo: usize = threshold as usize;
        let hi: usize = usize::from(max_count);
        let mut hist: [u32; U8_BUCKET_LEN] = [0; U8_BUCKET_LEN];
        for hit in &out {
            hist[usize::from(counts[hit.get_id() as usize])] += 1;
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
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and sorted hits `>= threshold`.
    fn collect_dense_u16(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        counts: &mut [u16],
        threshold: u32,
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
            Self::bucket_sort_overlaps(hits, threshold, max_u32),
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
    ///
    /// # Returns
    ///
    /// - `(u32, Vec<BitOverlap>)` - Global maximum overlap and sorted hits `>= threshold`.
    fn collect_sorted_overlaps(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        scratch: &mut [u32],
        threshold: u32,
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
            Self::bucket_sort_overlaps(hits, threshold, max_overlap),
        )
    }

    /// Stably orders ID-ascending overlap hits by descending overlap in `O(R + W)` time.
    ///
    /// # Arguments
    ///
    /// - `Vec<BitOverlap>` - Overlap entries already sorted strictly ascending by `id`.
    /// - `u32` - Inclusive minimum overlap threshold (`>= 1`).
    /// - `u32` - Maximum overlap present across `hits`.
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Entries sorted by `(overlap desc, id asc)`.
    fn bucket_sort_overlaps(
        hits: Vec<BitOverlap>,
        threshold: u32,
        max_overlap: u32,
    ) -> Vec<BitOverlap> {
        if hits.len() <= 1 || max_overlap <= threshold {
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
        out
    }
}
