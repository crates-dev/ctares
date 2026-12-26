use super::*;

/// x86_64 AVX2 and AVX-512F SIMD vertical-adder and packed bit-plane kernels for [`BitPlaneMatrix`].
impl BitPlaneMatrix {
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
    pub(crate) unsafe fn eval_swar_fast_avx512(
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
    pub(crate) unsafe fn eval_swar_fast_avx2(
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

    /// Reduces eight pre-scaled `64B`-per-plane offsets into lanes `acc[0..2]` of a saturating 4-plane AVX-512F accumulator using 1-op `vpternlogq` 3:2 CSA.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `64B`-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32; 8]` - Eight pre-scaled byte offsets (`compact_idx << 6`).
    /// - `&mut [__m512i; 4]` - Saturating 4-plane AVX-512F vertical accumulator `[a0, a1, a2, ge8]`.
    ///
    /// # Returns
    ///
    /// - `(__m512i, __m512i)` - Bit-2 carry pair `(d0, d1)`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_sat4_stage8_packed64(
        base: *const u8,
        oct: &[u32; 8],
        acc: &mut [__m512i; 4],
    ) -> (__m512i, __m512i) {
        unsafe {
            let w0: __m512i = _mm512_loadu_si512(base.add(oct[0] as usize).cast::<__m512i>());
            let w1: __m512i = _mm512_loadu_si512(base.add(oct[1] as usize).cast::<__m512i>());
            let s0: __m512i = _mm512_ternarylogic_epi64::<0x96>(acc[0], w0, w1);
            let c0: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[0], w0, w1);
            let w2: __m512i = _mm512_loadu_si512(base.add(oct[2] as usize).cast::<__m512i>());
            let w3: __m512i = _mm512_loadu_si512(base.add(oct[3] as usize).cast::<__m512i>());
            let w4: __m512i = _mm512_loadu_si512(base.add(oct[4] as usize).cast::<__m512i>());
            let s1: __m512i = _mm512_ternarylogic_epi64::<0x96>(w2, w3, w4);
            let c1: __m512i = _mm512_ternarylogic_epi64::<0xE8>(w2, w3, w4);
            let t0: __m512i = _mm512_ternarylogic_epi64::<0x96>(acc[1], c0, c1);
            let d0: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[1], c0, c1);
            let w5: __m512i = _mm512_loadu_si512(base.add(oct[5] as usize).cast::<__m512i>());
            let w6: __m512i = _mm512_loadu_si512(base.add(oct[6] as usize).cast::<__m512i>());
            let w7: __m512i = _mm512_loadu_si512(base.add(oct[7] as usize).cast::<__m512i>());
            let s2: __m512i = _mm512_ternarylogic_epi64::<0x96>(w5, w6, w7);
            let c2: __m512i = _mm512_ternarylogic_epi64::<0xE8>(w5, w6, w7);
            acc[0] = _mm512_ternarylogic_epi64::<0x96>(s0, s1, s2);
            let c3: __m512i = _mm512_ternarylogic_epi64::<0xE8>(s0, s1, s2);
            acc[1] = _mm512_ternarylogic_epi64::<0x96>(t0, c2, c3);
            let d1: __m512i = _mm512_ternarylogic_epi64::<0xE8>(t0, c2, c3);
            (d0, d1)
        }
    }

    /// Accumulates arbitrary `64B`-per-plane offsets into a saturating 4-plane AVX-512F accumulator `[a0, a1, a2, ge8]`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `64B`-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32]` - Pre-scaled byte offsets (`compact_idx << 6`).
    /// - `&mut [__m512i; 4]` - Saturating 4-plane AVX-512F vertical accumulator.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_accum_sat4_packed64(base: *const u8, offs: &[u32], acc: &mut [__m512i; 4]) {
        let mut rest: &[u32] = offs;
        unsafe {
            while rest.len() >= 16 {
                let lo8: &[u32; 8] = &*(rest.as_ptr().cast::<[u32; 8]>());
                let hi8: &[u32; 8] = &*(rest.as_ptr().add(8).cast::<[u32; 8]>());
                let (d0, d1): (__m512i, __m512i) =
                    Self::avx512_sat4_stage8_packed64(base, lo8, acc);
                let (d2, d3): (__m512i, __m512i) =
                    Self::avx512_sat4_stage8_packed64(base, hi8, acc);
                let t2: __m512i = _mm512_ternarylogic_epi64::<0x96>(acc[2], d0, d1);
                let e0: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[2], d0, d1);
                acc[2] = _mm512_ternarylogic_epi64::<0x96>(t2, d2, d3);
                let e1: __m512i = _mm512_ternarylogic_epi64::<0xE8>(t2, d2, d3);
                acc[3] = _mm512_ternarylogic_epi64::<0xFE>(acc[3], e0, e1);
                rest = rest.get_unchecked(16..);
            }
            if rest.len() >= 8 {
                let oct: &[u32; 8] = &*(rest.as_ptr().cast::<[u32; 8]>());
                let (d0, d1): (__m512i, __m512i) =
                    Self::avx512_sat4_stage8_packed64(base, oct, acc);
                let e0: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[2], d0, d1);
                acc[2] = _mm512_ternarylogic_epi64::<0x96>(acc[2], d0, d1);
                acc[3] = _mm512_or_si512(acc[3], e0);
                rest = rest.get_unchecked(8..);
            }
            if rest.len() >= 4 {
                let w0: __m512i =
                    _mm512_loadu_si512(base.add(*rest.get_unchecked(0) as usize).cast::<__m512i>());
                let w1: __m512i =
                    _mm512_loadu_si512(base.add(*rest.get_unchecked(1) as usize).cast::<__m512i>());
                let w2: __m512i =
                    _mm512_loadu_si512(base.add(*rest.get_unchecked(2) as usize).cast::<__m512i>());
                let w3: __m512i =
                    _mm512_loadu_si512(base.add(*rest.get_unchecked(3) as usize).cast::<__m512i>());
                let s0: __m512i = _mm512_ternarylogic_epi64::<0x96>(acc[0], w0, w1);
                let k1a: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[0], w0, w1);
                acc[0] = _mm512_ternarylogic_epi64::<0x96>(s0, w2, w3);
                let k1b: __m512i = _mm512_ternarylogic_epi64::<0xE8>(s0, w2, w3);
                let k2: __m512i = _mm512_ternarylogic_epi64::<0xE8>(acc[1], k1a, k1b);
                acc[1] = _mm512_ternarylogic_epi64::<0x96>(acc[1], k1a, k1b);
                acc[3] = _mm512_ternarylogic_epi64::<0xEA>(acc[2], k2, acc[3]);
                acc[2] = _mm512_xor_si512(acc[2], k2);
                rest = rest.get_unchecked(4..);
            }
            for &off in rest {
                let w: __m512i = _mm512_loadu_si512(base.add(off as usize).cast::<__m512i>());
                let k1: __m512i = _mm512_and_si512(acc[0], w);
                acc[0] = _mm512_xor_si512(acc[0], w);
                let k2: __m512i = _mm512_and_si512(acc[1], k1);
                acc[1] = _mm512_xor_si512(acc[1], k1);
                acc[3] = _mm512_ternarylogic_epi64::<0xEA>(acc[2], k2, acc[3]);
                acc[2] = _mm512_xor_si512(acc[2], k2);
            }
        }
    }

    /// Initializes a saturating 4-plane AVX-512F accumulator `[a0, a1, a2, ge8]` from `1..=63` pre-scaled `64B` offsets.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `64B`-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32]` - Pre-scaled byte offsets (`1 <= len <= 63`).
    /// - `__m512i` - Zero vector.
    ///
    /// # Returns
    ///
    /// - `[__m512i; 4]` - Populated saturating 4-plane accumulator.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_init_sat4_packed64(
        base: *const u8,
        offs: &[u32],
        zero: __m512i,
    ) -> [__m512i; 4] {
        let len: usize = offs.len();
        unsafe {
            let w0: __m512i =
                _mm512_loadu_si512(base.add(*offs.get_unchecked(0) as usize).cast::<__m512i>());
            if len == 1 {
                return [w0, zero, zero, zero];
            }
            let w1: __m512i =
                _mm512_loadu_si512(base.add(*offs.get_unchecked(1) as usize).cast::<__m512i>());
            if len == 2 {
                return [
                    _mm512_xor_si512(w0, w1),
                    _mm512_and_si512(w0, w1),
                    zero,
                    zero,
                ];
            }
            let w2: __m512i =
                _mm512_loadu_si512(base.add(*offs.get_unchecked(2) as usize).cast::<__m512i>());
            let mut acc: [__m512i; 4] = [
                _mm512_ternarylogic_epi64::<0x96>(w0, w1, w2),
                _mm512_ternarylogic_epi64::<0xE8>(w0, w1, w2),
                zero,
                zero,
            ];
            if len > 3 {
                Self::avx512_accum_sat4_packed64(base, offs.get_unchecked(3..), &mut acc);
            }
            acc
        }
    }

    /// Computes a compile-time specialized 1-to-2 op `vpternlogq` `>= THR` bitmask for a saturating 4-plane AVX-512F accumulator (`1 <= THR <= 8`).
    ///
    /// # Arguments
    ///
    /// - `&[__m512i; 4]` - Saturating 4-plane vertical accumulator `[a0, a1, a2, ge8]`.
    ///
    /// # Returns
    ///
    /// - `__m512i` - 512-lane bitmask of lanes meeting or exceeding `THR`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_threshold_ge_sat4<const THR: u32>(acc: &[__m512i; 4]) -> __m512i {
        match THR {
            1 => _mm512_or_si512(
                _mm512_ternarylogic_epi64::<0xFE>(acc[0], acc[1], acc[2]),
                acc[3],
            ),
            2 => _mm512_ternarylogic_epi64::<0xFE>(acc[1], acc[2], acc[3]),
            3 => _mm512_or_si512(
                _mm512_ternarylogic_epi64::<0xEA>(acc[0], acc[1], acc[2]),
                acc[3],
            ),
            4 => _mm512_or_si512(acc[2], acc[3]),
            5 => _mm512_ternarylogic_epi64::<0xEA>(_mm512_or_si512(acc[0], acc[1]), acc[2], acc[3]),
            6 => _mm512_ternarylogic_epi64::<0xEA>(acc[1], acc[2], acc[3]),
            7 => {
                _mm512_ternarylogic_epi64::<0xEA>(_mm512_and_si512(acc[0], acc[1]), acc[2], acc[3])
            }
            _ => acc[3],
        }
    }

    /// Cold exact-count recomputation and hit emission for a 512-doc AVX-512F sub-tile when the saturating 4-plane filter hits.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `64B`-per-plane L1D sub-tile base byte pointer.
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for the 512-doc block.
    /// - `&[u16]` - Complete remapped query bit indices.
    /// - `__m512i` - Exact threshold hit mask `ge`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[cold]
    #[inline(never)]
    #[target_feature(enable = "avx512f")]
    unsafe fn avx512_recompute_emit_hits_cold(
        base: *const u8,
        doc_cap: (usize, usize),
        q_bits: &[u16],
        ge: __m512i,
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        let zero: __m512i = _mm512_set1_epi64(0);
        let mut acc: [__m512i; 6] = [zero; 6];
        unsafe {
            Self::avx512_accum_single_bits(base.cast::<u32>(), 16, 0, q_bits, &mut acc);
            Self::avx512_emit_block_hits(base_doc, cap, ge, &acc, hits, max_ov);
        }
    }

    /// Evaluates uniform-threshold (`1..=8`) 2-level prefix trees, Jaccard pairs, and singles over packed `64B` AVX-512F sub-tiles using saturating 4-plane `vpternlogq` with streaming L2 prefetching.
    ///
    /// # Arguments
    ///
    /// - `(&[(*const u32, usize)], usize, usize)` - Packed `64B` sub-tile `(buf_ptr, block_idx)` descriptors, item capacity, and sub-tile byte stride `tile_bytes`.
    /// - `X86GroupCtx<'_>` - Group offsets (`<< 6`), root group descriptors, sub-group descriptors, and grouped members.
    /// - `(&[u32], &[JaccardPairDesc])` - Pair offsets (`<< 6`) and standalone pairs.
    /// - `(&[(usize, usize, usize)], &[u32], &[u16], &[(usize, usize)])` - Singles, pre-scaled query offsets, remapped query bits, and per-slot ranges.
    /// - `&[usize]` - Slot-to-query index mapping.
    /// - `&mut [Vec<BitOverlap>]` - Destination hit lists.
    /// - `&mut [u32]` - Running per-slot maximum overlap slice.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx512f")]
    unsafe fn eval_swar_packed64_uniform_avx512<const THR: u32>(
        tile_ctx: (&[(*const u32, usize)], usize, usize),
        group_ctx: X86GroupCtx<'_>,
        pair_ctx: (&[u32], &[JaccardPairDesc]),
        singles_ctx: (&[(usize, usize, usize)], &[u32], &[u16], &[(usize, usize)]),
        q_indices: &[usize],
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) {
        let (sub_tiles, cap, tile_bytes): (&[(*const u32, usize)], usize, usize) = tile_ctx;
        let (g_offs, fast_groups, sub_groups, group_members): X86GroupCtx<'_> = group_ctx;
        let (pair_offs, fast_pairs): (&[u32], &[JaccardPairDesc]) = pair_ctx;
        let (fast_singles, q_offs64, q_remapped, q_ranges): (
            &[(usize, usize, usize)],
            &[u32],
            &[u16],
            &[(usize, usize)],
        ) = singles_ctx;
        let out_ptr: *mut Vec<BitOverlap> = out.as_mut_ptr();
        let max_ptr: *mut u32 = max_ovs.as_mut_ptr();
        let zero: __m512i = _mm512_set1_epi64(0);
        let sub_len: usize = sub_tiles.len();
        unsafe {
            for (sub_idx, &(buf_ptr, block_idx)) in sub_tiles.iter().enumerate() {
                let base: *const u8 = buf_ptr.cast::<u8>();
                let pf_base: *const i8 = if sub_idx + 1 < sub_len {
                    sub_tiles.get_unchecked(sub_idx + 1).0.cast::<i8>()
                } else {
                    base.cast::<i8>()
                };
                let mut pf_off: usize = 0;
                let base_doc: usize = block_idx * 512;
                for &(g_off, g_len, sg_start, sg_cnt) in fast_groups {
                    let g_acc: [__m512i; 4] = Self::avx512_init_sat4_packed64(
                        base,
                        g_offs.get_unchecked(g_off..g_off + g_len),
                        zero,
                    );
                    let sgs: &[JaccardSubGroupDesc] =
                        sub_groups.get_unchecked(sg_start..sg_start + sg_cnt);
                    for &(sg_off, sg_len, m_start, m_len) in sgs {
                        let sg_acc: [__m512i; 4] = if sg_len == 0 {
                            g_acc
                        } else {
                            let mut s: [__m512i; 4] = g_acc;
                            Self::avx512_accum_sat4_packed64(
                                base,
                                g_offs.get_unchecked(sg_off..sg_off + sg_len),
                                &mut s,
                            );
                            s
                        };
                        let members: &[JaccardPairDesc] =
                            group_members.get_unchecked(m_start..m_start + m_len);
                        let mut mi: usize = 0;
                        while mi + 2 <= m_len {
                            if pf_off + 256 <= tile_bytes {
                                _mm_prefetch(pf_base.add(pf_off), _MM_HINT_T1);
                                _mm_prefetch(pf_base.add(pf_off + 64), _MM_HINT_T1);
                                _mm_prefetch(pf_base.add(pf_off + 128), _MM_HINT_T1);
                                _mm_prefetch(pf_base.add(pf_off + 192), _MM_HINT_T1);
                                pf_off += 256;
                            }
                            let (sa0, sb0, se0_o, se0_l, ua0_o, ua0_l, ub0_o, ub0_l): JaccardPairDesc =
                                *members.get_unchecked(mi);
                            let (sa1, sb1, se1_o, se1_l, ua1_o, ua1_l, ub1_o, ub1_l): JaccardPairDesc =
                                *members.get_unchecked(mi + 1);
                            let p0: [__m512i; 4] = if se0_l == 0 {
                                sg_acc
                            } else {
                                let mut t: [__m512i; 4] = sg_acc;
                                Self::avx512_accum_sat4_packed64(
                                    base,
                                    g_offs.get_unchecked(se0_o..se0_o + se0_l),
                                    &mut t,
                                );
                                t
                            };
                            let mut a0: [__m512i; 4] = p0;
                            Self::avx512_accum_sat4_packed64(
                                base,
                                pair_offs.get_unchecked(ua0_o..ua0_o + ua0_l),
                                &mut a0,
                            );
                            let ge_a0: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&a0);
                            let mut b0: [__m512i; 4] = p0;
                            Self::avx512_accum_sat4_packed64(
                                base,
                                pair_offs.get_unchecked(ub0_o..ub0_o + ub0_l),
                                &mut b0,
                            );
                            let ge_b0: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&b0);
                            let p1: [__m512i; 4] = if se1_l == 0 {
                                sg_acc
                            } else {
                                let mut t: [__m512i; 4] = sg_acc;
                                Self::avx512_accum_sat4_packed64(
                                    base,
                                    g_offs.get_unchecked(se1_o..se1_o + se1_l),
                                    &mut t,
                                );
                                t
                            };
                            let mut a1: [__m512i; 4] = p1;
                            Self::avx512_accum_sat4_packed64(
                                base,
                                pair_offs.get_unchecked(ua1_o..ua1_o + ua1_l),
                                &mut a1,
                            );
                            let ge_a1: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&a1);
                            let mut b1: [__m512i; 4] = p1;
                            Self::avx512_accum_sat4_packed64(
                                base,
                                pair_offs.get_unchecked(ub1_o..ub1_o + ub1_l),
                                &mut b1,
                            );
                            let ge_b1: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&b1);
                            let any4: __m512i = _mm512_or_si512(
                                _mm512_or_si512(ge_a0, ge_b0),
                                _mm512_or_si512(ge_a1, ge_b1),
                            );
                            if _mm512_test_epi64_mask(any4, any4) != 0 {
                                for (slot, ge) in
                                    [(sa0, ge_a0), (sb0, ge_b0), (sa1, ge_a1), (sb1, ge_b1)]
                                {
                                    if _mm512_test_epi64_mask(ge, ge) != 0 {
                                        let q_idx: usize = *q_indices.get_unchecked(slot);
                                        let (rs, re): (usize, usize) =
                                            *q_ranges.get_unchecked(slot);
                                        Self::avx512_recompute_emit_hits_cold(
                                            base,
                                            (base_doc, cap),
                                            q_remapped.get_unchecked(rs..re),
                                            ge,
                                            &mut *out_ptr.add(q_idx),
                                            &mut *max_ptr.add(slot),
                                        );
                                    }
                                }
                            }
                            mi += 2;
                        }
                        if mi < m_len {
                            let (slot_a, slot_b, se_off, se_len, ua_off, ua_len, ub_off, ub_len): JaccardPairDesc =
                                *members.get_unchecked(mi);
                            if pf_off + 128 <= tile_bytes {
                                _mm_prefetch(pf_base.add(pf_off), _MM_HINT_T1);
                                _mm_prefetch(pf_base.add(pf_off + 64), _MM_HINT_T1);
                                pf_off += 128;
                            }
                            let p_acc: [__m512i; 4] = if se_len == 0 {
                                sg_acc
                            } else {
                                let mut t: [__m512i; 4] = sg_acc;
                                Self::avx512_accum_sat4_packed64(
                                    base,
                                    g_offs.get_unchecked(se_off..se_off + se_len),
                                    &mut t,
                                );
                                t
                            };
                            let mut a: [__m512i; 4] = p_acc;
                            Self::avx512_accum_sat4_packed64(
                                base,
                                pair_offs.get_unchecked(ua_off..ua_off + ua_len),
                                &mut a,
                            );
                            let ge_a: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&a);
                            let mut b: [__m512i; 4] = p_acc;
                            Self::avx512_accum_sat4_packed64(
                                base,
                                pair_offs.get_unchecked(ub_off..ub_off + ub_len),
                                &mut b,
                            );
                            let ge_b: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&b);
                            let pair_any: __m512i = _mm512_or_si512(ge_a, ge_b);
                            if _mm512_test_epi64_mask(pair_any, pair_any) != 0 {
                                for (slot, ge) in [(slot_a, ge_a), (slot_b, ge_b)] {
                                    if _mm512_test_epi64_mask(ge, ge) != 0 {
                                        let q_idx: usize = *q_indices.get_unchecked(slot);
                                        let (rs, re): (usize, usize) =
                                            *q_ranges.get_unchecked(slot);
                                        Self::avx512_recompute_emit_hits_cold(
                                            base,
                                            (base_doc, cap),
                                            q_remapped.get_unchecked(rs..re),
                                            ge,
                                            &mut *out_ptr.add(q_idx),
                                            &mut *max_ptr.add(slot),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                for &(slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len) in fast_pairs {
                    if pf_off + 128 <= tile_bytes {
                        _mm_prefetch(pf_base.add(pf_off), _MM_HINT_T1);
                        _mm_prefetch(pf_base.add(pf_off + 64), _MM_HINT_T1);
                        pf_off += 128;
                    }
                    let s_acc: [__m512i; 4] = Self::avx512_init_sat4_packed64(
                        base,
                        pair_offs.get_unchecked(s_off..s_off + s_len),
                        zero,
                    );
                    let mut a: [__m512i; 4] = s_acc;
                    Self::avx512_accum_sat4_packed64(
                        base,
                        pair_offs.get_unchecked(ua_off..ua_off + ua_len),
                        &mut a,
                    );
                    let ge_a: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&a);
                    if _mm512_test_epi64_mask(ge_a, ge_a) != 0 {
                        let q_idx_a: usize = *q_indices.get_unchecked(slot_a);
                        let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot_a);
                        Self::avx512_recompute_emit_hits_cold(
                            base,
                            (base_doc, cap),
                            q_remapped.get_unchecked(rs..re),
                            ge_a,
                            &mut *out_ptr.add(q_idx_a),
                            &mut *max_ptr.add(slot_a),
                        );
                    }
                    let mut b: [__m512i; 4] = s_acc;
                    Self::avx512_accum_sat4_packed64(
                        base,
                        pair_offs.get_unchecked(ub_off..ub_off + ub_len),
                        &mut b,
                    );
                    let ge_b: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&b);
                    if _mm512_test_epi64_mask(ge_b, ge_b) != 0 {
                        let q_idx_b: usize = *q_indices.get_unchecked(slot_b);
                        let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot_b);
                        Self::avx512_recompute_emit_hits_cold(
                            base,
                            (base_doc, cap),
                            q_remapped.get_unchecked(rs..re),
                            ge_b,
                            &mut *out_ptr.add(q_idx_b),
                            &mut *max_ptr.add(slot_b),
                        );
                    }
                }
                for &(slot_a, r_start, r_end) in fast_singles {
                    if pf_off + 64 <= tile_bytes {
                        _mm_prefetch(pf_base.add(pf_off), _MM_HINT_T1);
                        pf_off += 64;
                    }
                    let a: [__m512i; 4] = Self::avx512_init_sat4_packed64(
                        base,
                        q_offs64.get_unchecked(r_start..r_end),
                        zero,
                    );
                    let ge_a: __m512i = Self::avx512_threshold_ge_sat4::<THR>(&a);
                    if _mm512_test_epi64_mask(ge_a, ge_a) != 0 {
                        let q_idx_a: usize = *q_indices.get_unchecked(slot_a);
                        Self::avx512_recompute_emit_hits_cold(
                            base,
                            (base_doc, cap),
                            q_remapped.get_unchecked(r_start..r_end),
                            ge_a,
                            &mut *out_ptr.add(q_idx_a),
                            &mut *max_ptr.add(slot_a),
                        );
                    }
                }
            }
        }
    }

    /// Reduces eight pre-scaled `32B`-per-plane offsets into lanes `acc[0..2]` of a saturating 4-plane AVX2 accumulator.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32; 8]` - Eight pre-scaled byte offsets (`plane_idx << 5`).
    /// - `&mut [__m256i; 4]` - Saturating 4-plane AVX2 vertical accumulator `[a0, a1, a2, ge8]`.
    ///
    /// # Returns
    ///
    /// - `(__m256i, __m256i)` - Bit-2 carry pair `(d0, d1)`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_sat4_stage8_packed32(
        base: *const u8,
        oct: &[u32; 8],
        acc: &mut [__m256i; 4],
    ) -> (__m256i, __m256i) {
        unsafe {
            let w0: __m256i = _mm256_loadu_si256(base.add(oct[0] as usize).cast::<__m256i>());
            let w1: __m256i = _mm256_loadu_si256(base.add(oct[1] as usize).cast::<__m256i>());
            let ab0: __m256i = _mm256_xor_si256(acc[0], w0);
            let s0: __m256i = _mm256_xor_si256(ab0, w1);
            let c0: __m256i =
                _mm256_or_si256(_mm256_and_si256(acc[0], w0), _mm256_and_si256(ab0, w1));
            let w2: __m256i = _mm256_loadu_si256(base.add(oct[2] as usize).cast::<__m256i>());
            let w3: __m256i = _mm256_loadu_si256(base.add(oct[3] as usize).cast::<__m256i>());
            let w4: __m256i = _mm256_loadu_si256(base.add(oct[4] as usize).cast::<__m256i>());
            let ab1: __m256i = _mm256_xor_si256(w2, w3);
            let s1: __m256i = _mm256_xor_si256(ab1, w4);
            let c1: __m256i = _mm256_or_si256(_mm256_and_si256(w2, w3), _mm256_and_si256(ab1, w4));
            let cd0: __m256i = _mm256_xor_si256(acc[1], c0);
            let t0: __m256i = _mm256_xor_si256(cd0, c1);
            let d0: __m256i =
                _mm256_or_si256(_mm256_and_si256(acc[1], c0), _mm256_and_si256(cd0, c1));
            let w5: __m256i = _mm256_loadu_si256(base.add(oct[5] as usize).cast::<__m256i>());
            let w6: __m256i = _mm256_loadu_si256(base.add(oct[6] as usize).cast::<__m256i>());
            let w7: __m256i = _mm256_loadu_si256(base.add(oct[7] as usize).cast::<__m256i>());
            let ab2: __m256i = _mm256_xor_si256(w5, w6);
            let s2: __m256i = _mm256_xor_si256(ab2, w7);
            let c2: __m256i = _mm256_or_si256(_mm256_and_si256(w5, w6), _mm256_and_si256(ab2, w7));
            let ab3: __m256i = _mm256_xor_si256(s0, s1);
            acc[0] = _mm256_xor_si256(ab3, s2);
            let c3: __m256i = _mm256_or_si256(_mm256_and_si256(s0, s1), _mm256_and_si256(ab3, s2));
            let cd1: __m256i = _mm256_xor_si256(t0, c2);
            acc[1] = _mm256_xor_si256(cd1, c3);
            let d1: __m256i = _mm256_or_si256(_mm256_and_si256(t0, c2), _mm256_and_si256(cd1, c3));
            (d0, d1)
        }
    }

    /// Accumulates arbitrary `32B`-per-plane offsets into a saturating 4-plane AVX2 accumulator `[a0, a1, a2, ge8]`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32]` - Pre-scaled byte offsets (`plane_idx << 5`).
    /// - `&mut [__m256i; 4]` - Saturating 4-plane AVX2 vertical accumulator.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_accum_sat4_packed32(base: *const u8, offs: &[u32], acc: &mut [__m256i; 4]) {
        let mut rest: &[u32] = offs;
        unsafe {
            while rest.len() >= 16 {
                let lo8: &[u32; 8] = &*(rest.as_ptr().cast::<[u32; 8]>());
                let hi8: &[u32; 8] = &*(rest.as_ptr().add(8).cast::<[u32; 8]>());
                let (d0, d1): (__m256i, __m256i) = Self::avx2_sat4_stage8_packed32(base, lo8, acc);
                let (d2, d3): (__m256i, __m256i) = Self::avx2_sat4_stage8_packed32(base, hi8, acc);
                let ef0: __m256i = _mm256_xor_si256(acc[2], d0);
                let t2: __m256i = _mm256_xor_si256(ef0, d1);
                let e0: __m256i =
                    _mm256_or_si256(_mm256_and_si256(acc[2], d0), _mm256_and_si256(ef0, d1));
                let ef1: __m256i = _mm256_xor_si256(t2, d2);
                acc[2] = _mm256_xor_si256(ef1, d3);
                let e1: __m256i =
                    _mm256_or_si256(_mm256_and_si256(t2, d2), _mm256_and_si256(ef1, d3));
                acc[3] = _mm256_or_si256(acc[3], _mm256_or_si256(e0, e1));
                rest = rest.get_unchecked(16..);
            }
            if rest.len() >= 8 {
                let oct: &[u32; 8] = &*(rest.as_ptr().cast::<[u32; 8]>());
                let (d0, d1): (__m256i, __m256i) = Self::avx2_sat4_stage8_packed32(base, oct, acc);
                let ef0: __m256i = _mm256_xor_si256(acc[2], d0);
                let e0: __m256i =
                    _mm256_or_si256(_mm256_and_si256(acc[2], d0), _mm256_and_si256(ef0, d1));
                acc[2] = _mm256_xor_si256(ef0, d1);
                acc[3] = _mm256_or_si256(acc[3], e0);
                rest = rest.get_unchecked(8..);
            }
            if rest.len() >= 4 {
                let w0: __m256i =
                    _mm256_loadu_si256(base.add(*rest.get_unchecked(0) as usize).cast::<__m256i>());
                let w1: __m256i =
                    _mm256_loadu_si256(base.add(*rest.get_unchecked(1) as usize).cast::<__m256i>());
                let w2: __m256i =
                    _mm256_loadu_si256(base.add(*rest.get_unchecked(2) as usize).cast::<__m256i>());
                let w3: __m256i =
                    _mm256_loadu_si256(base.add(*rest.get_unchecked(3) as usize).cast::<__m256i>());
                let ab0: __m256i = _mm256_xor_si256(acc[0], w0);
                let s0: __m256i = _mm256_xor_si256(ab0, w1);
                let k1a: __m256i =
                    _mm256_or_si256(_mm256_and_si256(acc[0], w0), _mm256_and_si256(ab0, w1));
                let ab1: __m256i = _mm256_xor_si256(s0, w2);
                acc[0] = _mm256_xor_si256(ab1, w3);
                let k1b: __m256i =
                    _mm256_or_si256(_mm256_and_si256(s0, w2), _mm256_and_si256(ab1, w3));
                let ab2: __m256i = _mm256_xor_si256(acc[1], k1a);
                let k2: __m256i =
                    _mm256_or_si256(_mm256_and_si256(acc[1], k1a), _mm256_and_si256(ab2, k1b));
                acc[1] = _mm256_xor_si256(ab2, k1b);
                acc[3] = _mm256_or_si256(acc[3], _mm256_and_si256(acc[2], k2));
                acc[2] = _mm256_xor_si256(acc[2], k2);
                rest = rest.get_unchecked(4..);
            }
            for &off in rest {
                let w: __m256i = _mm256_loadu_si256(base.add(off as usize).cast::<__m256i>());
                let k1: __m256i = _mm256_and_si256(acc[0], w);
                acc[0] = _mm256_xor_si256(acc[0], w);
                let k2: __m256i = _mm256_and_si256(acc[1], k1);
                acc[1] = _mm256_xor_si256(acc[1], k1);
                acc[3] = _mm256_or_si256(acc[3], _mm256_and_si256(acc[2], k2));
                acc[2] = _mm256_xor_si256(acc[2], k2);
            }
        }
    }

    /// Initializes a saturating 4-plane AVX2 accumulator `[a0, a1, a2, ge8]` from `1..=63` pre-scaled `32B` offsets.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base byte pointer.
    /// - `&[u32]` - Pre-scaled byte offsets (`1 <= len <= 63`).
    /// - `__m256i` - Zero vector.
    ///
    /// # Returns
    ///
    /// - `[__m256i; 4]` - Populated saturating 4-plane accumulator.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_init_sat4_packed32(
        base: *const u8,
        offs: &[u32],
        zero: __m256i,
    ) -> [__m256i; 4] {
        let len: usize = offs.len();
        unsafe {
            let w0: __m256i =
                _mm256_loadu_si256(base.add(*offs.get_unchecked(0) as usize).cast::<__m256i>());
            if len == 1 {
                return [w0, zero, zero, zero];
            }
            let w1: __m256i =
                _mm256_loadu_si256(base.add(*offs.get_unchecked(1) as usize).cast::<__m256i>());
            if len == 2 {
                return [
                    _mm256_xor_si256(w0, w1),
                    _mm256_and_si256(w0, w1),
                    zero,
                    zero,
                ];
            }
            let w2: __m256i =
                _mm256_loadu_si256(base.add(*offs.get_unchecked(2) as usize).cast::<__m256i>());
            let ab: __m256i = _mm256_xor_si256(w0, w1);
            let mut acc: [__m256i; 4] = [
                _mm256_xor_si256(ab, w2),
                _mm256_or_si256(_mm256_and_si256(w0, w1), _mm256_and_si256(ab, w2)),
                zero,
                zero,
            ];
            if len > 3 {
                Self::avx2_accum_sat4_packed32(base, offs.get_unchecked(3..), &mut acc);
            }
            acc
        }
    }

    /// Computes a compile-time specialized branchless AVX2 `>= THR` bitmask for a saturating 4-plane accumulator (`1 <= THR <= 8`).
    ///
    /// # Arguments
    ///
    /// - `&[__m256i; 4]` - Saturating 4-plane vertical accumulator `[a0, a1, a2, ge8]`.
    ///
    /// # Returns
    ///
    /// - `__m256i` - 256-lane bitmask of lanes meeting or exceeding `THR`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_threshold_ge_sat4<const THR: u32>(acc: &[__m256i; 4]) -> __m256i {
        match THR {
            1 => _mm256_or_si256(
                _mm256_or_si256(_mm256_or_si256(acc[0], acc[1]), acc[2]),
                acc[3],
            ),
            2 => _mm256_or_si256(_mm256_or_si256(acc[1], acc[2]), acc[3]),
            3 => _mm256_or_si256(
                _mm256_or_si256(_mm256_and_si256(acc[0], acc[1]), acc[2]),
                acc[3],
            ),
            4 => _mm256_or_si256(acc[2], acc[3]),
            5 => _mm256_or_si256(
                _mm256_and_si256(_mm256_or_si256(acc[0], acc[1]), acc[2]),
                acc[3],
            ),
            6 => _mm256_or_si256(_mm256_and_si256(acc[1], acc[2]), acc[3]),
            7 => _mm256_or_si256(
                _mm256_and_si256(_mm256_and_si256(acc[0], acc[1]), acc[2]),
                acc[3],
            ),
            _ => acc[3],
        }
    }

    /// Cold exact-count recomputation and hit emission for a 256-doc AVX2 sub-tile when the saturating 4-plane filter hits.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Packed `32B`-per-plane L1D sub-tile base byte pointer.
    /// - `(usize, usize)` - `(base_doc, item_capacity)` for the 256-doc block.
    /// - `&[u32]` - Complete pre-scaled `32B` query plane offsets.
    /// - `__m256i` - Exact threshold hit mask `ge`.
    /// - `&mut Vec<BitOverlap>` - Output hit collector.
    /// - `&mut u32` - Running maximum observed overlap.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[cold]
    #[inline(never)]
    #[target_feature(enable = "avx2")]
    unsafe fn avx2_recompute_emit_hits_cold(
        base: *const u8,
        doc_cap: (usize, usize),
        q_offs: &[u32],
        ge: __m256i,
        hits: &mut Vec<BitOverlap>,
        max_ov: &mut u32,
    ) {
        let (base_doc, cap): (usize, usize) = doc_cap;
        let zero: __m256i = _mm256_set1_epi64x(0);
        let mut acc: [__m256i; 6] = [zero; 6];
        unsafe {
            Self::avx2_accum_single6_packed32_off(base, q_offs, &mut acc);
            Self::avx2_emit_block_hits(base_doc, cap, ge, &acc, hits, max_ov);
        }
    }

    /// Evaluates uniform-threshold (`1..=8`) 2-level prefix trees, Jaccard pairs, and singles over persistent `32B` AVX2 sub-tiles using saturating 4-plane CSA with streaming L2 prefetching.
    ///
    /// # Arguments
    ///
    /// - `(&[(*const u8, usize)], usize, *const u8, usize)` - Packed `32B` sub-tile `(base_ptr, base_doc)` descriptors, item capacity, next-chunk prefetch pointer, and sub-tile byte stride `tile_bytes`.
    /// - `X86GroupCtx<'_>` - Group offsets (`<< 5`), root group descriptors, sub-group descriptors, and grouped members.
    /// - `(&[u32], &[JaccardPairDesc])` - Pair offsets (`<< 5`) and standalone pairs.
    /// - `(&[(usize, usize, usize)], &[u32], &[(usize, usize)])` - Singles, pre-scaled query offsets, and per-slot ranges.
    /// - `&[usize]` - Slot-to-query index mapping.
    /// - `&mut [Vec<BitOverlap>]` - Destination hit lists.
    /// - `&mut [u32]` - Running per-slot maximum overlap slice.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn eval_swar_packed32_uniform_avx2<const THR: u32>(
        tile_ctx: (&[(*const u8, usize)], usize, *const u8, usize),
        group_ctx: X86GroupCtx<'_>,
        pair_ctx: (&[u32], &[JaccardPairDesc]),
        singles_ctx: (&[(usize, usize, usize)], &[u32], &[(usize, usize)]),
        q_indices: &[usize],
        out: &mut [Vec<BitOverlap>],
        max_ovs: &mut [u32],
    ) {
        let (sub_tiles, cap, next_chunk_ptr, tile_bytes): (
            &[(*const u8, usize)],
            usize,
            *const u8,
            usize,
        ) = tile_ctx;
        let (g_offs, fast_groups, sub_groups, group_members): X86GroupCtx<'_> = group_ctx;
        let (pair_offs, fast_pairs): (&[u32], &[JaccardPairDesc]) = pair_ctx;
        let (fast_singles, q_offs32, q_ranges): (
            &[(usize, usize, usize)],
            &[u32],
            &[(usize, usize)],
        ) = singles_ctx;
        let out_ptr: *mut Vec<BitOverlap> = out.as_mut_ptr();
        let max_ptr: *mut u32 = max_ovs.as_mut_ptr();
        let zero: __m256i = _mm256_set1_epi64x(0);
        let sub_len: usize = sub_tiles.len();
        unsafe {
            for (sub_idx, &(base, base_doc)) in sub_tiles.iter().enumerate() {
                let pf_base: *const i8 = if sub_idx + 1 < sub_len {
                    sub_tiles.get_unchecked(sub_idx + 1).0.cast::<i8>()
                } else {
                    next_chunk_ptr.cast::<i8>()
                };
                let mut pf_off: usize = 0;
                for &(g_off, g_len, sg_start, sg_cnt) in fast_groups {
                    let g_acc: [__m256i; 4] = Self::avx2_init_sat4_packed32(
                        base,
                        g_offs.get_unchecked(g_off..g_off + g_len),
                        zero,
                    );
                    let sgs: &[JaccardSubGroupDesc] =
                        sub_groups.get_unchecked(sg_start..sg_start + sg_cnt);
                    for &(sg_off, sg_len, m_start, m_len) in sgs {
                        let sg_acc: [__m256i; 4] = if sg_len == 0 {
                            g_acc
                        } else {
                            let mut s: [__m256i; 4] = g_acc;
                            Self::avx2_accum_sat4_packed32(
                                base,
                                g_offs.get_unchecked(sg_off..sg_off + sg_len),
                                &mut s,
                            );
                            s
                        };
                        let members: &[JaccardPairDesc] =
                            group_members.get_unchecked(m_start..m_start + m_len);
                        let mut mi: usize = 0;
                        while mi + 2 <= m_len {
                            if pf_off + 256 <= tile_bytes {
                                _mm_prefetch(pf_base.add(pf_off), _MM_HINT_T1);
                                _mm_prefetch(pf_base.add(pf_off + 64), _MM_HINT_T1);
                                _mm_prefetch(pf_base.add(pf_off + 128), _MM_HINT_T1);
                                _mm_prefetch(pf_base.add(pf_off + 192), _MM_HINT_T1);
                                pf_off += 256;
                            }
                            let (sa0, sb0, se0_o, se0_l, ua0_o, ua0_l, ub0_o, ub0_l): JaccardPairDesc =
                                *members.get_unchecked(mi);
                            let (sa1, sb1, se1_o, se1_l, ua1_o, ua1_l, ub1_o, ub1_l): JaccardPairDesc =
                                *members.get_unchecked(mi + 1);
                            let p0: [__m256i; 4] = if se0_l == 0 {
                                sg_acc
                            } else {
                                let mut t: [__m256i; 4] = sg_acc;
                                Self::avx2_accum_sat4_packed32(
                                    base,
                                    g_offs.get_unchecked(se0_o..se0_o + se0_l),
                                    &mut t,
                                );
                                t
                            };
                            let mut a0: [__m256i; 4] = p0;
                            Self::avx2_accum_sat4_packed32(
                                base,
                                pair_offs.get_unchecked(ua0_o..ua0_o + ua0_l),
                                &mut a0,
                            );
                            let ge_a0: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&a0);
                            let mut b0: [__m256i; 4] = p0;
                            Self::avx2_accum_sat4_packed32(
                                base,
                                pair_offs.get_unchecked(ub0_o..ub0_o + ub0_l),
                                &mut b0,
                            );
                            let ge_b0: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&b0);
                            let p1: [__m256i; 4] = if se1_l == 0 {
                                sg_acc
                            } else {
                                let mut t: [__m256i; 4] = sg_acc;
                                Self::avx2_accum_sat4_packed32(
                                    base,
                                    g_offs.get_unchecked(se1_o..se1_o + se1_l),
                                    &mut t,
                                );
                                t
                            };
                            let mut a1: [__m256i; 4] = p1;
                            Self::avx2_accum_sat4_packed32(
                                base,
                                pair_offs.get_unchecked(ua1_o..ua1_o + ua1_l),
                                &mut a1,
                            );
                            let ge_a1: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&a1);
                            let mut b1: [__m256i; 4] = p1;
                            Self::avx2_accum_sat4_packed32(
                                base,
                                pair_offs.get_unchecked(ub1_o..ub1_o + ub1_l),
                                &mut b1,
                            );
                            let ge_b1: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&b1);
                            let any4: __m256i = _mm256_or_si256(
                                _mm256_or_si256(ge_a0, ge_b0),
                                _mm256_or_si256(ge_a1, ge_b1),
                            );
                            if _mm256_testz_si256(any4, any4) == 0 {
                                for (slot, ge) in
                                    [(sa0, ge_a0), (sb0, ge_b0), (sa1, ge_a1), (sb1, ge_b1)]
                                {
                                    if _mm256_testz_si256(ge, ge) == 0 {
                                        let q_idx: usize = *q_indices.get_unchecked(slot);
                                        let (rs, re): (usize, usize) =
                                            *q_ranges.get_unchecked(slot);
                                        Self::avx2_recompute_emit_hits_cold(
                                            base,
                                            (base_doc, cap),
                                            q_offs32.get_unchecked(rs..re),
                                            ge,
                                            &mut *out_ptr.add(q_idx),
                                            &mut *max_ptr.add(slot),
                                        );
                                    }
                                }
                            }
                            mi += 2;
                        }
                        if mi < m_len {
                            let (slot_a, slot_b, se_off, se_len, ua_off, ua_len, ub_off, ub_len): JaccardPairDesc =
                                *members.get_unchecked(mi);
                            if pf_off + 128 <= tile_bytes {
                                _mm_prefetch(pf_base.add(pf_off), _MM_HINT_T1);
                                _mm_prefetch(pf_base.add(pf_off + 64), _MM_HINT_T1);
                                pf_off += 128;
                            }
                            let p_acc: [__m256i; 4] = if se_len == 0 {
                                sg_acc
                            } else {
                                let mut t: [__m256i; 4] = sg_acc;
                                Self::avx2_accum_sat4_packed32(
                                    base,
                                    g_offs.get_unchecked(se_off..se_off + se_len),
                                    &mut t,
                                );
                                t
                            };
                            let mut a: [__m256i; 4] = p_acc;
                            Self::avx2_accum_sat4_packed32(
                                base,
                                pair_offs.get_unchecked(ua_off..ua_off + ua_len),
                                &mut a,
                            );
                            let ge_a: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&a);
                            let mut b: [__m256i; 4] = p_acc;
                            Self::avx2_accum_sat4_packed32(
                                base,
                                pair_offs.get_unchecked(ub_off..ub_off + ub_len),
                                &mut b,
                            );
                            let ge_b: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&b);
                            let pair_any: __m256i = _mm256_or_si256(ge_a, ge_b);
                            if _mm256_testz_si256(pair_any, pair_any) == 0 {
                                for (slot, ge) in [(slot_a, ge_a), (slot_b, ge_b)] {
                                    if _mm256_testz_si256(ge, ge) == 0 {
                                        let q_idx: usize = *q_indices.get_unchecked(slot);
                                        let (rs, re): (usize, usize) =
                                            *q_ranges.get_unchecked(slot);
                                        Self::avx2_recompute_emit_hits_cold(
                                            base,
                                            (base_doc, cap),
                                            q_offs32.get_unchecked(rs..re),
                                            ge,
                                            &mut *out_ptr.add(q_idx),
                                            &mut *max_ptr.add(slot),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                for &(slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len) in fast_pairs {
                    if pf_off + 128 <= tile_bytes {
                        _mm_prefetch(pf_base.add(pf_off), _MM_HINT_T1);
                        _mm_prefetch(pf_base.add(pf_off + 64), _MM_HINT_T1);
                        pf_off += 128;
                    }
                    let s_acc: [__m256i; 4] = Self::avx2_init_sat4_packed32(
                        base,
                        pair_offs.get_unchecked(s_off..s_off + s_len),
                        zero,
                    );
                    let mut a: [__m256i; 4] = s_acc;
                    Self::avx2_accum_sat4_packed32(
                        base,
                        pair_offs.get_unchecked(ua_off..ua_off + ua_len),
                        &mut a,
                    );
                    let ge_a: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&a);
                    if _mm256_testz_si256(ge_a, ge_a) == 0 {
                        let q_idx_a: usize = *q_indices.get_unchecked(slot_a);
                        let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot_a);
                        Self::avx2_recompute_emit_hits_cold(
                            base,
                            (base_doc, cap),
                            q_offs32.get_unchecked(rs..re),
                            ge_a,
                            &mut *out_ptr.add(q_idx_a),
                            &mut *max_ptr.add(slot_a),
                        );
                    }
                    let mut b: [__m256i; 4] = s_acc;
                    Self::avx2_accum_sat4_packed32(
                        base,
                        pair_offs.get_unchecked(ub_off..ub_off + ub_len),
                        &mut b,
                    );
                    let ge_b: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&b);
                    if _mm256_testz_si256(ge_b, ge_b) == 0 {
                        let q_idx_b: usize = *q_indices.get_unchecked(slot_b);
                        let (rs, re): (usize, usize) = *q_ranges.get_unchecked(slot_b);
                        Self::avx2_recompute_emit_hits_cold(
                            base,
                            (base_doc, cap),
                            q_offs32.get_unchecked(rs..re),
                            ge_b,
                            &mut *out_ptr.add(q_idx_b),
                            &mut *max_ptr.add(slot_b),
                        );
                    }
                }
                for &(slot_a, r_start, r_end) in fast_singles {
                    if pf_off + 64 <= tile_bytes {
                        _mm_prefetch(pf_base.add(pf_off), _MM_HINT_T1);
                        pf_off += 64;
                    }
                    let a: [__m256i; 4] = Self::avx2_init_sat4_packed32(
                        base,
                        q_offs32.get_unchecked(r_start..r_end),
                        zero,
                    );
                    let ge_a: __m256i = Self::avx2_threshold_ge_sat4::<THR>(&a);
                    if _mm256_testz_si256(ge_a, ge_a) == 0 {
                        let q_idx_a: usize = *q_indices.get_unchecked(slot_a);
                        Self::avx2_recompute_emit_hits_cold(
                            base,
                            (base_doc, cap),
                            q_offs32.get_unchecked(r_start..r_end),
                            ge_a,
                            &mut *out_ptr.add(q_idx_a),
                            &mut *max_ptr.add(slot_a),
                        );
                    }
                }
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
    pub(crate) fn eval_swar_batch_x86_tiles(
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
                let mut paired_all: Vec<JaccardPairDesc> = Vec::with_capacity(pairs.len());
                let mut fast_singles: Vec<(usize, usize, usize)> = Vec::new();
                for &desc in &pairs {
                    let (slot_a, slot_b, _, _, _, _, _, _): JaccardPairDesc = desc;
                    if slot_b != usize::MAX {
                        paired_all.push(desc);
                    } else {
                        let (rs, re): (usize, usize) = q_ranges[slot_a];
                        fast_singles.push((slot_a, rs, re));
                    }
                }
                let (group_bits, fast_groups, sub_groups, group_members, mut fast_pairs): JaccardGroupPlan =
                    Self::build_packed_jaccard_groups(&pair_bits, &paired_all);
                fast_pairs.sort_unstable_by_key(|d: &JaccardPairDesc| (d.3, d.5, d.7));
                let g_offs64: Vec<u32> = group_bits
                    .iter()
                    .map(|&bit: &u16| u32::from(bit) << 6)
                    .collect();
                let pair_offs64: Vec<u32> = pair_bits
                    .iter()
                    .map(|&bit: &u16| u32::from(bit) << 6)
                    .collect();
                let q_offs64: Vec<u32> = q_remapped
                    .iter()
                    .map(|&bit: &u16| u32::from(bit) << 6)
                    .collect();
                let first_thr: u32 = eff_thrs[0];
                let mut uniform_fast_thr: u32 = if (1..=8).contains(&first_thr) {
                    first_thr
                } else {
                    0
                };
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
                    if uniform_fast_thr != 0 {
                        let tile_bytes: usize = active_count * 64;
                        let tile_ctx: (&[(*const u32, usize)], usize, usize) =
                            (&sub_tiles[..sub_cnt], cap, tile_bytes);
                        let group_ctx: X86GroupCtx<'_> =
                            (&g_offs64, &fast_groups, &sub_groups, &group_members);
                        let pair_ctx: (&[u32], &[JaccardPairDesc]) = (&pair_offs64, &fast_pairs);
                        let singles_ctx: (
                            &[(usize, usize, usize)],
                            &[u32],
                            &[u16],
                            &[(usize, usize)],
                        ) = (&fast_singles, &q_offs64, &q_remapped, &q_ranges);
                        unsafe {
                            match uniform_fast_thr {
                                1 => Self::eval_swar_packed64_uniform_avx512::<1>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                2 => Self::eval_swar_packed64_uniform_avx512::<2>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                3 => Self::eval_swar_packed64_uniform_avx512::<3>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                4 => Self::eval_swar_packed64_uniform_avx512::<4>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                5 => Self::eval_swar_packed64_uniform_avx512::<5>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                6 => Self::eval_swar_packed64_uniform_avx512::<6>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                7 => Self::eval_swar_packed64_uniform_avx512::<7>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                                _ => Self::eval_swar_packed64_uniform_avx512::<8>(
                                    tile_ctx,
                                    group_ctx,
                                    pair_ctx,
                                    singles_ctx,
                                    q_indices,
                                    out,
                                    max_ovs,
                                ),
                            }
                        }
                        if let Some(k) = top_k {
                            let raise_floor: usize = k.saturating_mul(8);
                            for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                                if out[q_idx].len() >= raise_floor {
                                    let cur_thr: u32 = eff_thrs[slot_idx];
                                    let new_thr: u32 = Self::raise_top_k_threshold(
                                        &out[q_idx],
                                        k,
                                        cur_thr,
                                        max_ovs[slot_idx],
                                    );
                                    if new_thr != cur_thr {
                                        let (rs, re): (usize, usize) = q_ranges[slot_idx];
                                        eff_thrs[slot_idx] = new_thr;
                                        q_masks_cache[slot_idx] = Self::make_fast_masks(new_thr);
                                        q_prune_cache[slot_idx] =
                                            Self::compute_prune_plan(re - rs, new_thr);
                                        uniform_fast_thr = 0;
                                    }
                                }
                            }
                        }
                        tile_start += sub_cnt;
                        continue;
                    }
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
                let Self { packed32, .. }: &Self = self;
                if done_chunks == 0 && !packed32.is_empty() {
                    let planes: usize = usize::from(self.get_width());
                    let (q_flat, q_direct_ranges): (Vec<u16>, Vec<(usize, usize)>) =
                        Self::build_direct_query_slices(queries, q_indices);
                    let (d_pair_bits, d_pairs): JaccardPairPlan =
                        Self::build_packed_jaccard_pairs(planes, &q_flat, &q_direct_ranges);
                    let d_pair_offs32: Vec<u32> = d_pair_bits
                        .iter()
                        .map(|&bit: &u16| u32::from(bit) << 5)
                        .collect();
                    let mut d_paired_all: Vec<JaccardPairDesc> = Vec::with_capacity(d_pairs.len());
                    let mut d_fast_singles: Vec<(usize, usize, usize)> = Vec::new();
                    for &desc in &d_pairs {
                        let (slot_a, slot_b, _, _, _, _, _, _): JaccardPairDesc = desc;
                        if slot_b != usize::MAX {
                            d_paired_all.push(desc);
                        } else {
                            let (rs, re): (usize, usize) = q_direct_ranges[slot_a];
                            d_fast_singles.push((slot_a, rs, re));
                        }
                    }
                    let (
                        d_group_bits,
                        d_fast_groups,
                        d_sub_groups,
                        d_group_members,
                        mut d_fast_pairs,
                    ): JaccardGroupPlan =
                        Self::build_packed_jaccard_groups(&d_pair_bits, &d_paired_all);
                    d_fast_pairs.sort_unstable_by_key(|d: &JaccardPairDesc| (d.3, d.5, d.7));
                    let d_g_offs32: Vec<u32> = d_group_bits
                        .iter()
                        .map(|&bit: &u16| u32::from(bit) << 5)
                        .collect();
                    let d_q_offs32: Vec<u32> = q_flat
                        .iter()
                        .map(|&bit: &u16| u32::from(bit) << 5)
                        .collect();
                    let first_thr: u32 = eff_thrs[0];
                    let mut uniform_fast_thr: u32 = if (1..=8).contains(&first_thr) {
                        first_thr
                    } else {
                        0
                    };
                    let tile_stride: usize = planes * SWAR_PACK_TILE_WORDS;
                    let packed_ptr: *const u32 = packed32.as_ptr();
                    let mut block_idx: usize = 0;
                    while block_idx < avx2_chunks {
                        if uniform_fast_thr != 0 {
                            let sub_cnt: usize = (avx2_chunks - block_idx).min(8);
                            let mut sub_tiles: [(*const u8, usize); 8] =
                                [(packed_ptr.cast::<u8>(), 0); 8];
                            for (sub, slot) in sub_tiles.iter_mut().take(sub_cnt).enumerate() {
                                let t: usize = block_idx + sub;
                                *slot = (
                                    unsafe { packed_ptr.add(t * tile_stride).cast::<u8>() },
                                    t * 256,
                                );
                            }
                            let next_chunk_ptr: *const u8 = if block_idx + sub_cnt < avx2_chunks {
                                unsafe {
                                    packed_ptr
                                        .add((block_idx + sub_cnt) * tile_stride)
                                        .cast::<u8>()
                                }
                            } else {
                                sub_tiles[sub_cnt - 1].0
                            };
                            let tile_bytes: usize = tile_stride * size_of::<u32>();
                            let tile_ctx: (&[(*const u8, usize)], usize, *const u8, usize) =
                                (&sub_tiles[..sub_cnt], cap, next_chunk_ptr, tile_bytes);
                            let group_ctx: X86GroupCtx<'_> =
                                (&d_g_offs32, &d_fast_groups, &d_sub_groups, &d_group_members);
                            let pair_ctx: (&[u32], &[JaccardPairDesc]) =
                                (&d_pair_offs32, &d_fast_pairs);
                            let singles_ctx: (&[(usize, usize, usize)], &[u32], &[(usize, usize)]) =
                                (&d_fast_singles, &d_q_offs32, &q_direct_ranges);
                            unsafe {
                                match uniform_fast_thr {
                                    1 => Self::eval_swar_packed32_uniform_avx2::<1>(
                                        tile_ctx,
                                        group_ctx,
                                        pair_ctx,
                                        singles_ctx,
                                        q_indices,
                                        out,
                                        max_ovs,
                                    ),
                                    2 => Self::eval_swar_packed32_uniform_avx2::<2>(
                                        tile_ctx,
                                        group_ctx,
                                        pair_ctx,
                                        singles_ctx,
                                        q_indices,
                                        out,
                                        max_ovs,
                                    ),
                                    3 => Self::eval_swar_packed32_uniform_avx2::<3>(
                                        tile_ctx,
                                        group_ctx,
                                        pair_ctx,
                                        singles_ctx,
                                        q_indices,
                                        out,
                                        max_ovs,
                                    ),
                                    4 => Self::eval_swar_packed32_uniform_avx2::<4>(
                                        tile_ctx,
                                        group_ctx,
                                        pair_ctx,
                                        singles_ctx,
                                        q_indices,
                                        out,
                                        max_ovs,
                                    ),
                                    5 => Self::eval_swar_packed32_uniform_avx2::<5>(
                                        tile_ctx,
                                        group_ctx,
                                        pair_ctx,
                                        singles_ctx,
                                        q_indices,
                                        out,
                                        max_ovs,
                                    ),
                                    6 => Self::eval_swar_packed32_uniform_avx2::<6>(
                                        tile_ctx,
                                        group_ctx,
                                        pair_ctx,
                                        singles_ctx,
                                        q_indices,
                                        out,
                                        max_ovs,
                                    ),
                                    7 => Self::eval_swar_packed32_uniform_avx2::<7>(
                                        tile_ctx,
                                        group_ctx,
                                        pair_ctx,
                                        singles_ctx,
                                        q_indices,
                                        out,
                                        max_ovs,
                                    ),
                                    _ => Self::eval_swar_packed32_uniform_avx2::<8>(
                                        tile_ctx,
                                        group_ctx,
                                        pair_ctx,
                                        singles_ctx,
                                        q_indices,
                                        out,
                                        max_ovs,
                                    ),
                                }
                            }
                            if let Some(k) = top_k {
                                let raise_floor: usize = k.saturating_mul(8);
                                for (slot_idx, &q_idx) in q_indices.iter().enumerate() {
                                    if out[q_idx].len() >= raise_floor {
                                        let cur_thr: u32 = eff_thrs[slot_idx];
                                        let new_thr: u32 = Self::raise_top_k_threshold(
                                            &out[q_idx],
                                            k,
                                            cur_thr,
                                            max_ovs[slot_idx],
                                        );
                                        if new_thr != cur_thr {
                                            let (rs, re): (usize, usize) =
                                                q_direct_ranges[slot_idx];
                                            eff_thrs[slot_idx] = new_thr;
                                            q_masks_cache[slot_idx] =
                                                Self::make_fast_masks(new_thr);
                                            q_prune_cache[slot_idx] =
                                                Self::compute_prune_plan(re - rs, new_thr);
                                            uniform_fast_thr = 0;
                                        }
                                    }
                                }
                            }
                            block_idx += sub_cnt;
                            continue;
                        }
                        // SAFETY: `avx2_chunks == wpp / 8` and `(block_idx + 1) * tile_stride <= packed32.len()`.
                        let buf_ptr: *const u32 =
                            unsafe { packed_ptr.add(block_idx * tile_stride) };
                        let base_doc: usize = block_idx * 256;
                        for &(slot_a, slot_b, s_off, s_len, ua_off, ua_len, ub_off, ub_len) in
                            &d_pairs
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
                                                &d_pair_offs32[s_off..s_off + s_len],
                                                &d_pair_offs32[ua_off..ua_off + ua_len],
                                                &d_pair_offs32[ub_off..ub_off + ub_len],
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
                                    let (r_start, r_end): (usize, usize) =
                                        q_direct_ranges[slot_idx];
                                    let q_bits: &[u16] = &q_flat[r_start..r_end];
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
                            let (r_start, r_end): (usize, usize) = q_direct_ranges[slot_a];
                            let q_bits: &[u16] = &q_flat[r_start..r_end];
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
                        block_idx += 1;
                    }
                    return avx2_chunks * 4;
                }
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
}
