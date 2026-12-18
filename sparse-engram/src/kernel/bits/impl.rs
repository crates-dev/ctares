use super::*;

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
        let postings: &mut Vec<Vec<u32>> = self.get_mut_postings();
        for &bit in sdr.get_bits() {
            let list: &mut Vec<u32> = &mut postings[usize::from(bit)];
            match list.last().copied() {
                None => list.push(id),
                Some(last) if id > last => list.push(id),
                Some(last) if id == last => {}
                Some(_) => {
                    if let Err(position) = list.binary_search(&id) {
                        list.insert(position, id);
                    }
                }
            }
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
        let postings: &mut Vec<Vec<u32>> = self.get_mut_postings();
        for &bit in sdr.get_bits() {
            let list: &mut Vec<u32> = &mut postings[usize::from(bit)];
            if let Ok(position) = list.binary_search(&id) {
                list.remove(position);
            }
        }
    }

    /// Removes all indexed record identifiers while preserving the configured width.
    pub fn clear(&mut self) {
        for list in self.get_mut_postings().iter_mut() {
            list.clear();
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
        let threshold: u32 = min_overlap.max(1);
        let query_bits: &[u16] = query.get_bits().as_slice();
        if query.get_width() != self.get_width()
            || query_bits.is_empty()
            || (query_bits.len() as u32) < threshold
        {
            return Vec::new();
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
        if total_postings < (threshold as usize) {
            return Vec::new();
        }
        let dense_len: usize = (max_id as usize).saturating_add(1);
        let mut results: Vec<BitOverlap> = if total_postings <= STACK_SORT_CAP {
            let mut scratch: [u32; STACK_SORT_CAP] = [0; STACK_SORT_CAP];
            Self::collect_sorted_overlaps(
                postings,
                query_bits,
                &mut scratch[..total_postings],
                threshold,
            )
        } else if dense_len <= STACK_COUNT_CAP {
            let mut counts: [u16; STACK_COUNT_CAP] = [0; STACK_COUNT_CAP];
            Self::collect_dense_overlaps(postings, query_bits, &mut counts[..dense_len], threshold)
        } else if max_id <= DENSE_COUNT_MAX_ID
            && dense_len <= total_postings.saturating_mul(DENSE_SPARSE_RATIO)
        {
            let mut counts: Vec<u16> = vec![0; dense_len];
            Self::collect_dense_overlaps(postings, query_bits, &mut counts, threshold)
        } else {
            let mut scratch: Vec<u32> = vec![0; total_postings];
            Self::collect_sorted_overlaps(postings, query_bits, &mut scratch, threshold)
        };
        results.sort_unstable_by_key(|entry: &BitOverlap| {
            (Reverse(entry.get_overlap()), entry.get_id())
        });
        results
    }

    /// Accumulates posting counts into a caller-supplied zeroed dense slice and emits hits `>= threshold`.
    ///
    /// # Arguments
    ///
    /// - `&[Vec<u32>]` - Posting lists indexed by active bit.
    /// - `&[u16]` - Unique sorted query bit indices.
    /// - `&mut [u16]` - Zero-initialized dense counter slice covering `0..=max_id`.
    /// - `u32` - Inclusive minimum overlap threshold (`1..=u16::MAX`).
    ///
    /// # Returns
    ///
    /// - `Vec<BitOverlap>` - Unsorted overlap entries meeting `threshold`.
    fn collect_dense_overlaps(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        counts: &mut [u16],
        threshold: u32,
    ) -> Vec<BitOverlap> {
        let trigger: u16 = (threshold - 1) as u16;
        let mut results: Vec<BitOverlap> = Vec::new();
        for &bit in query_bits {
            for &id in &postings[usize::from(bit)] {
                let slot: usize = id as usize;
                let prev: u16 = counts[slot];
                counts[slot] = prev.saturating_add(1);
                if prev == trigger {
                    results.push(BitOverlap::new(id, 0));
                }
            }
        }
        for entry in &mut results {
            let id: u32 = entry.get_id();
            *entry = BitOverlap::new(id, u32::from(counts[id as usize]));
        }
        results
    }

    /// Copies query postings into `scratch`, sorts them, and run-length counts hits `>= threshold`.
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
    /// - `Vec<BitOverlap>` - Unsorted overlap entries meeting `threshold`.
    fn collect_sorted_overlaps(
        postings: &[Vec<u32>],
        query_bits: &[u16],
        scratch: &mut [u32],
        threshold: u32,
    ) -> Vec<BitOverlap> {
        let mut cursor: usize = 0;
        for &bit in query_bits {
            let list: &Vec<u32> = &postings[usize::from(bit)];
            if !list.is_empty() {
                let end: usize = cursor + list.len();
                scratch[cursor..end].copy_from_slice(list.as_slice());
                cursor = end;
            }
        }
        scratch.sort_unstable();
        let mut results: Vec<BitOverlap> = Vec::new();
        let mut current: u32 = scratch[0];
        let mut run_len: u32 = 1;
        for &id in &scratch[1..] {
            if id == current {
                run_len = run_len.saturating_add(1);
            } else {
                if run_len >= threshold {
                    results.push(BitOverlap::new(current, run_len));
                }
                current = id;
                run_len = 1;
            }
        }
        if run_len >= threshold {
            results.push(BitOverlap::new(current, run_len));
        }
        results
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
}
