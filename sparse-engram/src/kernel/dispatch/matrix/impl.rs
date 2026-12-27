use super::*;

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
                packed32: Vec::new(),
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
        let packed32: Vec<u32> = Self::build_packed32_tiles(
            usize::from(width),
            words_per_plane,
            total_bytes_u64,
            max_bytes,
            &words,
        );
        Ok(Self {
            width,
            item_capacity,
            words_per_plane,
            revision,
            words,
            packed32,
        })
    }

    /// Builds a persistent tile-major `[tiles_256][width][8 u32]` L1D layout once per snapshot when within memory budget.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of bit-plane rows (`width`).
    /// - `usize` - Words per bit-plane row (`words_per_plane`).
    /// - `u64` - Byte size of the row-major `words` array.
    /// - `usize` - Maximum allowed byte budget.
    /// - `&[u32]` - Populated row-major `[width][words_per_plane]` bit-plane words.
    ///
    /// # Returns
    ///
    /// - `Vec<u32>` - Tile-major packed buffer, or empty when below packing thresholds or budget.
    fn build_packed32_tiles(
        planes: usize,
        wpp: usize,
        total_bytes_u64: u64,
        max_bytes: usize,
        words: &[u32],
    ) -> Vec<u32> {
        if wpp < SWAR_PACK_MIN_WPP
            || planes > SWAR_PACK_MAX_WIDTH
            || total_bytes_u64.saturating_mul(2) > max_bytes as u64
        {
            return Vec::new();
        }
        let tiles_256: usize = wpp / SWAR_PACK_TILE_WORDS;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let tile_stride: usize = (planes * 4 + 32) * 2;
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        let tile_stride: usize = planes * SWAR_PACK_TILE_WORDS;
        let mut packed: Vec<u32> = vec![0; tiles_256 * tile_stride];
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let half_stride: usize = planes * 4 + 32;
            let mut t: usize = 0;
            while t + 8 <= tiles_256 {
                let w_off: usize = t * SWAR_PACK_TILE_WORDS;
                let base0: usize = t * tile_stride;
                for plane in 0..planes {
                    let row: &[u32] = &words[plane * wpp + w_off..plane * wpp + w_off + 64];
                    let p_off: usize = plane * 4;
                    for sub in 0..8usize {
                        let dst_lo: usize = base0 + sub * tile_stride + p_off;
                        let dst_hi: usize = dst_lo + half_stride;
                        let src_start: usize = sub * SWAR_PACK_TILE_WORDS;
                        packed[dst_lo..dst_lo + 4].copy_from_slice(&row[src_start..src_start + 4]);
                        packed[dst_hi..dst_hi + 4]
                            .copy_from_slice(&row[src_start + 4..src_start + 8]);
                    }
                }
                t += 8;
            }
            while t < tiles_256 {
                let w_off: usize = t * SWAR_PACK_TILE_WORDS;
                let base: usize = t * tile_stride;
                for plane in 0..planes {
                    let src_start: usize = plane * wpp + w_off;
                    let dst_lo: usize = base + plane * 4;
                    let dst_hi: usize = dst_lo + half_stride;
                    packed[dst_lo..dst_lo + 4].copy_from_slice(&words[src_start..src_start + 4]);
                    packed[dst_hi..dst_hi + 4]
                        .copy_from_slice(&words[src_start + 4..src_start + 8]);
                }
                t += 1;
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let mut t: usize = 0;
            while t + 8 <= tiles_256 {
                let w_off: usize = t * SWAR_PACK_TILE_WORDS;
                let base0: usize = t * tile_stride;
                for plane in 0..planes {
                    let row: &[u32] = &words[plane * wpp + w_off..plane * wpp + w_off + 64];
                    let p_off: usize = plane * SWAR_PACK_TILE_WORDS;
                    for sub in 0..8usize {
                        let dst_start: usize = base0 + sub * tile_stride + p_off;
                        let src_start: usize = sub * SWAR_PACK_TILE_WORDS;
                        packed[dst_start..dst_start + SWAR_PACK_TILE_WORDS]
                            .copy_from_slice(&row[src_start..src_start + SWAR_PACK_TILE_WORDS]);
                    }
                }
                t += 8;
            }
            while t < tiles_256 {
                let w_off: usize = t * SWAR_PACK_TILE_WORDS;
                let base: usize = t * tile_stride;
                for plane in 0..planes {
                    let src_start: usize = plane * wpp + w_off;
                    let dst_start: usize = base + plane * SWAR_PACK_TILE_WORDS;
                    packed[dst_start..dst_start + SWAR_PACK_TILE_WORDS]
                        .copy_from_slice(&words[src_start..src_start + SWAR_PACK_TILE_WORDS]);
                }
                t += 1;
            }
        }
        packed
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
    pub(crate) fn emit_fast_lane_hits(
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
    pub(crate) fn make_fast_masks(thr: u32) -> [u64; 6] {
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
    pub(crate) fn compute_prune_plan(q_len: usize, eff_thr: u32) -> (usize, u32) {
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
    pub(crate) fn raise_top_k_threshold(
        hits: &[BitOverlap],
        k: usize,
        cur_thr: u32,
        max_ov: u32,
    ) -> u32 {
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
    pub(crate) fn build_packed_query_remap(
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

    /// Flattens original query bit indices directly without plane remapping when using pre-packed `packed32` tiles.
    ///
    /// # Arguments
    ///
    /// - `&[&Sdr]` - Full batch of query sparse representations.
    /// - `&[usize]` - Eligible fast query indices.
    ///
    /// # Returns
    ///
    /// - `(Vec<u16>, Vec<(usize, usize)>)` - `(flat_query_bits, per_query_ranges)`.
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
    pub(crate) fn build_direct_query_slices(
        queries: &[&Sdr],
        q_indices: &[usize],
    ) -> (Vec<u16>, Vec<(usize, usize)>) {
        let mut flat: Vec<u16> = Vec::with_capacity(q_indices.len() * 32);
        let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(q_indices.len());
        for &q_idx in q_indices {
            let start: usize = flat.len();
            flat.extend_from_slice(queries[q_idx].get_bits().as_slice());
            ranges.push((start, flat.len()));
        }
        (flat, ranges)
    }

    /// Emits a merged shared/unique Jaccard pair `(slot_a, slot_b)` into `(pair_bits, pairs)`.
    ///
    /// # Arguments
    ///
    /// - `usize` - First query slot index.
    /// - `usize` - Second query slot index.
    /// - `&[u16]` - Sorted active bit-plane indices of `slot_a`.
    /// - `&[u16]` - Sorted active bit-plane indices of `slot_b`.
    /// - `&mut Vec<u16>` - Destination flat pair bit-plane buffer.
    /// - `&mut Vec<JaccardPairDesc>` - Destination pair descriptor vector.
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
    #[inline(always)]
    fn push_jaccard_pair(
        slot_a: usize,
        slot_b: usize,
        a_bits: &[u16],
        b_bits: &[u16],
        pair_bits: &mut Vec<u16>,
        pairs: &mut Vec<JaccardPairDesc>,
    ) {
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
        pairs.push((slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len));
    }

    /// Pairs batch queries by exact maximum bit-plane overlap using a branchless inverted index with single-scan cluster batch-pairing.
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
    pub(crate) fn build_packed_jaccard_pairs(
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
        let mut alive: Vec<u8> = vec![0xFF; num_q];
        let mut ov_counts: Vec<u8> = vec![0; num_q];
        let mut pair_bits: Vec<u16> = Vec::with_capacity(q_remapped.len());
        let mut pairs: Vec<JaccardPairDesc> = Vec::with_capacity(num_q.div_ceil(2));
        let mut next_scan: usize = 0;
        let mut next_seed: usize = usize::MAX;
        let mut cluster_peers: [usize; 32] = [0; 32];
        let mut low_ov_streak: usize = 0;
        loop {
            let slot_a: usize = if next_seed != usize::MAX {
                next_seed
            } else {
                while next_scan < num_q && alive[next_scan] == 0 {
                    next_scan += 1;
                }
                if next_scan >= num_q {
                    break;
                }
                let chosen: usize = next_scan;
                next_scan += 1;
                chosen
            };
            alive[slot_a] = 0;
            let (a_start, a_end): (usize, usize) = q_ranges[slot_a];
            let a_bits: &[u16] = &q_remapped[a_start..a_end];
            let postings_ptr: *const u32 = postings.as_ptr();
            let ov_ptr: *mut u8 = ov_counts.as_mut_ptr();
            for &bit in a_bits {
                let p: usize = usize::from(bit);
                let p_start: usize = offsets[p] as usize;
                let p_end: usize = offsets[p + 1] as usize;
                let mut k: usize = p_start;
                while k < p_end {
                    // SAFETY: `k < p_end <= postings.len()` and every posting stores a valid query slot `< num_q`.
                    unsafe {
                        let cand: usize = *postings_ptr.add(k) as usize;
                        let cell: *mut u8 = ov_ptr.add(cand);
                        *cell = (*cell).wrapping_add(1);
                    }
                    k += 1;
                }
            }
            let cluster_min: u8 = ((a_bits.len() >> 1) as u8).max(8);
            let mut best_b: usize = usize::MAX;
            let mut best_ov: u8 = 0;
            let mut second_b: usize = usize::MAX;
            let mut second_ov: u8 = 0;
            let mut peer_cnt: usize = 0;
            let mut cand: usize = 0;
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                let alive_ptr: *const u8 = alive.as_ptr();
                // SAFETY: NEON is baseline on little-endian aarch64 and `cand + 16 <= num_q`.
                unsafe {
                    let zero16: uint8x16_t = vdupq_n_u8(0);
                    while cand + 16 <= num_q {
                        let ov_v: uint8x16_t = vld1q_u8(ov_ptr.add(cand));
                        let al_v: uint8x16_t = vld1q_u8(alive_ptr.add(cand));
                        vst1q_u8(ov_ptr.add(cand), zero16);
                        let masked: uint8x16_t = vandq_u8(ov_v, al_v);
                        let chunk_max: u8 = vmaxvq_u8(masked);
                        if chunk_max > second_ov || chunk_max >= cluster_min {
                            let mut lane_buf: [u8; 16] = [0; 16];
                            vst1q_u8(lane_buf.as_mut_ptr(), masked);
                            let mut lane: usize = 0;
                            while lane < 16 {
                                let c: u8 = lane_buf[lane];
                                if c != 0 {
                                    let idx_c: usize = cand + lane;
                                    if c >= cluster_min && peer_cnt < cluster_peers.len() {
                                        cluster_peers[peer_cnt] = idx_c;
                                        peer_cnt += 1;
                                    }
                                    if c > best_ov {
                                        second_ov = best_ov;
                                        second_b = best_b;
                                        best_ov = c;
                                        best_b = idx_c;
                                    } else if c > second_ov {
                                        second_ov = c;
                                        second_b = idx_c;
                                    }
                                }
                                lane += 1;
                            }
                        }
                        cand += 16;
                    }
                }
            }
            while cand < num_q {
                let raw: u8 = ov_counts[cand];
                ov_counts[cand] = 0;
                let c: u8 = raw & alive[cand];
                if c != 0 {
                    if c >= cluster_min && peer_cnt < cluster_peers.len() {
                        cluster_peers[peer_cnt] = cand;
                        peer_cnt += 1;
                    }
                    if c > best_ov {
                        second_ov = best_ov;
                        second_b = best_b;
                        best_ov = c;
                        best_b = cand;
                    } else if c > second_ov {
                        second_ov = c;
                        second_b = cand;
                    }
                }
                cand += 1;
            }
            if peer_cnt >= 3 {
                low_ov_streak = 0;
                let first_b: usize = cluster_peers[0];
                alive[first_b] = 0;
                let (b_start, b_end): (usize, usize) = q_ranges[first_b];
                Self::push_jaccard_pair(
                    slot_a,
                    first_b,
                    a_bits,
                    &q_remapped[b_start..b_end],
                    &mut pair_bits,
                    &mut pairs,
                );
                let mut peer_idx: usize = 1;
                while peer_idx + 1 < peer_cnt {
                    let pa: usize = cluster_peers[peer_idx];
                    let pb: usize = cluster_peers[peer_idx + 1];
                    alive[pa] = 0;
                    alive[pb] = 0;
                    let (pa_s, pa_e): (usize, usize) = q_ranges[pa];
                    let (pb_s, pb_e): (usize, usize) = q_ranges[pb];
                    Self::push_jaccard_pair(
                        pa,
                        pb,
                        &q_remapped[pa_s..pa_e],
                        &q_remapped[pb_s..pb_e],
                        &mut pair_bits,
                        &mut pairs,
                    );
                    peer_idx += 2;
                }
                next_seed = if peer_idx < peer_cnt {
                    cluster_peers[peer_idx]
                } else {
                    usize::MAX
                };
            } else if usize::from(best_ov) >= SWAR_JACCARD_PAIR_MIN_SHARED {
                if best_ov < 6 && num_q >= 128 {
                    low_ov_streak += 1;
                    if low_ov_streak >= 4 {
                        pairs.push((slot_a, usize::MAX, 0, 0, a_start, a_end - a_start, 0, 0));
                        for rem_slot in 0..num_q {
                            if alive[rem_slot] != 0 {
                                alive[rem_slot] = 0;
                                let (rs, re): (usize, usize) = q_ranges[rem_slot];
                                pairs.push((rem_slot, usize::MAX, 0, 0, rs, re - rs, 0, 0));
                            }
                        }
                        break;
                    }
                } else {
                    low_ov_streak = 0;
                }
                alive[best_b] = 0;
                next_seed = second_b;
                let (b_start, b_end): (usize, usize) = q_ranges[best_b];
                Self::push_jaccard_pair(
                    slot_a,
                    best_b,
                    a_bits,
                    &q_remapped[b_start..b_end],
                    &mut pair_bits,
                    &mut pairs,
                );
            } else {
                next_seed = best_b;
                pairs.push((slot_a, usize::MAX, 0, 0, a_start, a_end - a_start, 0, 0));
            }
        }
        (pair_bits, pairs)
    }

    /// Fuses consecutive locality-chained Jaccard pairs into 2-level (root -> sub-group -> pair) 4..=16-query shared-prefix trees using an exact plane-load cost model.
    ///
    /// # Arguments
    ///
    /// - `&[u16]` - Flat bit-plane buffer backing `fast_pairs`.
    /// - `&[JaccardPairDesc]` - Paired queries (`slot_b != usize::MAX`) in locality-chained order.
    ///
    /// # Returns
    ///
    /// - `JaccardGroupPlan` - `(group_bits, groups, sub_groups, group_members, solo_pairs)` encoding the 2-level shared-prefix tree and remaining standalone pairs.
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
    pub(crate) fn build_packed_jaccard_groups(
        pair_bits: &[u16],
        fast_pairs: &[JaccardPairDesc],
    ) -> JaccardGroupPlan {
        let total: usize = fast_pairs.len();
        let mut l1_bits: Vec<u16> = Vec::new();
        let mut l1_nodes: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(total);
        let mut g_cur: [u16; 64] = [0; 64];
        let mut g_next: [u16; 64] = [0; 64];
        let mut idx: usize = 0;
        while idx < total {
            let p0: JaccardPairDesc = fast_pairs[idx];
            let s0: &[u16] = &pair_bits[p0.2..p0.2 + p0.3];
            let mut g_len: usize = s0.len();
            g_cur[..g_len].copy_from_slice(s0);
            let mut end: usize = idx + 1;
            while end < total {
                let pk: JaccardPairDesc = fast_pairs[end];
                let sk: &[u16] = &pair_bits[pk.2..pk.2 + pk.3];
                let mut n_len: usize = 0;
                let mut ia: usize = 0;
                let mut ib: usize = 0;
                while ia < g_len && ib < sk.len() {
                    let va: u16 = g_cur[ia];
                    let vb: u16 = sk[ib];
                    if va == vb {
                        g_next[n_len] = va;
                        n_len += 1;
                        ia += 1;
                        ib += 1;
                    } else if va < vb {
                        ia += 1;
                    } else {
                        ib += 1;
                    }
                }
                let m: usize = end - idx;
                if n_len < SWAR_JACCARD_QUAD_MIN_SHARED || m * n_len <= (m - 1) * g_len {
                    break;
                }
                g_cur[..n_len].copy_from_slice(&g_next[..n_len]);
                g_len = n_len;
                end += 1;
            }
            let off: usize = l1_bits.len();
            l1_bits.extend_from_slice(&g_cur[..g_len]);
            l1_nodes.push((off, g_len, idx, end - idx));
            idx = end;
        }
        let mut group_bits: Vec<u16> = Vec::new();
        let mut groups: Vec<JaccardGroupDesc> = Vec::new();
        let mut sub_groups: Vec<JaccardSubGroupDesc> = Vec::new();
        let mut group_members: Vec<JaccardPairDesc> = Vec::new();
        let mut solo_pairs: Vec<JaccardPairDesc> = Vec::with_capacity(total);
        let mut extra_tmp: [u16; 64] = [0; 64];
        let mut r_cur: [u16; 64] = [0; 64];
        let mut r_next: [u16; 64] = [0; 64];
        let l1_total: usize = l1_nodes.len();
        let mut ni: usize = 0;
        while ni < l1_total {
            let (off0, len0, p_start0, p_cnt0): (usize, usize, usize, usize) = l1_nodes[ni];
            let mut r_len: usize = len0;
            r_cur[..r_len].copy_from_slice(&l1_bits[off0..off0 + len0]);
            let mut n_end: usize = ni + 1;
            let max_end: usize = (ni + 4).min(l1_total);
            while n_end < max_end {
                let (offk, lenk, _, _): (usize, usize, usize, usize) = l1_nodes[n_end];
                let sk: &[u16] = &l1_bits[offk..offk + lenk];
                let mut n_len: usize = 0;
                let mut ia: usize = 0;
                let mut ib: usize = 0;
                while ia < r_len && ib < sk.len() {
                    let va: u16 = r_cur[ia];
                    let vb: u16 = sk[ib];
                    if va == vb {
                        r_next[n_len] = va;
                        n_len += 1;
                        ia += 1;
                        ib += 1;
                    } else if va < vb {
                        ia += 1;
                    } else {
                        ib += 1;
                    }
                }
                let k_sub: usize = n_end - ni;
                if n_len < SWAR_JACCARD_QUAD_MIN_SHARED || k_sub * n_len <= (k_sub - 1) * r_len {
                    break;
                }
                r_cur[..n_len].copy_from_slice(&r_next[..n_len]);
                r_len = n_len;
                n_end += 1;
            }
            if n_end - ni >= 2 {
                let r_off: usize = group_bits.len();
                group_bits.extend_from_slice(&r_cur[..r_len]);
                let sg_start: usize = sub_groups.len();
                for &(sub_off, sub_len, p_start, p_cnt) in &l1_nodes[ni..n_end] {
                    let sub_slice: &[u16] = &l1_bits[sub_off..sub_off + sub_len];
                    let mut sg_len: usize = 0;
                    let mut isub: usize = 0;
                    let mut ir: usize = 0;
                    while isub < sub_slice.len() {
                        let vs: u16 = sub_slice[isub];
                        if ir < r_len && r_cur[ir] == vs {
                            ir += 1;
                        } else {
                            extra_tmp[sg_len] = vs;
                            sg_len += 1;
                        }
                        isub += 1;
                    }
                    let sg_off: usize = group_bits.len();
                    group_bits.extend_from_slice(&extra_tmp[..sg_len]);
                    let m_start: usize = group_members.len();
                    for &p in &fast_pairs[p_start..p_start + p_cnt] {
                        let ps: &[u16] = &pair_bits[p.2..p.2 + p.3];
                        let mut e_len: usize = 0;
                        let mut ip: usize = 0;
                        let mut ig: usize = 0;
                        while ip < ps.len() {
                            let vp: u16 = ps[ip];
                            if ig < sub_slice.len() && sub_slice[ig] == vp {
                                ig += 1;
                            } else {
                                extra_tmp[e_len] = vp;
                                e_len += 1;
                            }
                            ip += 1;
                        }
                        let se_off: usize = group_bits.len();
                        group_bits.extend_from_slice(&extra_tmp[..e_len]);
                        group_members.push((p.0, p.1, se_off, e_len, p.4, p.5, p.6, p.7));
                    }
                    sub_groups.push((sg_off, sg_len, m_start, p_cnt));
                }
                groups.push((r_off, r_len, sg_start, n_end - ni));
            } else if p_cnt0 >= 2 {
                let r_off: usize = group_bits.len();
                group_bits.extend_from_slice(&r_cur[..r_len]);
                let sg_start: usize = sub_groups.len();
                let m_start: usize = group_members.len();
                for &p in &fast_pairs[p_start0..p_start0 + p_cnt0] {
                    let ps: &[u16] = &pair_bits[p.2..p.2 + p.3];
                    let mut e_len: usize = 0;
                    let mut ip: usize = 0;
                    let mut ig: usize = 0;
                    while ip < ps.len() {
                        let vp: u16 = ps[ip];
                        if ig < r_len && r_cur[ig] == vp {
                            ig += 1;
                        } else {
                            extra_tmp[e_len] = vp;
                            e_len += 1;
                        }
                        ip += 1;
                    }
                    let se_off: usize = group_bits.len();
                    group_bits.extend_from_slice(&extra_tmp[..e_len]);
                    group_members.push((p.0, p.1, se_off, e_len, p.4, p.5, p.6, p.7));
                }
                sub_groups.push((0, 0, m_start, p_cnt0));
                groups.push((r_off, r_len, sg_start, 1));
            } else {
                solo_pairs.push(fast_pairs[p_start0]);
            }
            ni = n_end;
        }
        (group_bits, groups, sub_groups, group_members, solo_pairs)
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
    pub(crate) fn build_swar_shared_plan(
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
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if !(wpp >= SWAR_PACK_MIN_WPP && q_indices.len() >= SWAR_PACK_MIN_QUERIES) {
            self.cluster_swar_queries(queries, q_indices);
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        self.cluster_swar_queries(queries, q_indices);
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
