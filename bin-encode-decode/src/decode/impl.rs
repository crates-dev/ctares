use super::*;

/// Inherent implementation of [`Decode`].
impl Decode {
    /// Returns whether runtime CPU detection confirms x86_64 AVX-512 VBMI + BW support.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when AVX-512 VBMI and AVX-512 BW are available.
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "avx512vbmi"))]
    #[cfg(not(debug_assertions))]
    #[inline(always)]
    fn has_x86_avx512vbmi() -> bool {
        is_x86_feature_detected!("avx512vbmi") && is_x86_feature_detected!("avx512bw")
    }

    /// Vectorized 512-bytes-in -> 128-bytes-out decoder using pure 512-bit x86_64 AVX-512 VBMI
    /// `_mm512_permutex2var_epi8` deinterleaving and 128B LUT lookup with 4 KiB chunked error reduction.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 256`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512vbmi", not(debug_assertions)))]
    #[target_feature(enable = "avx512vbmi,avx512bw,avx512f")]
    unsafe fn decode_avx512vbmi_impl<const CONTIG_C2: bool>(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        unsafe {
            let simd_ptr: *const u8 = cache.simd_decode_lut.as_ptr();
            let charset_ptr: *const u8 = cache.charset.as_ptr();
            let c0: u8 = *charset_ptr;
            let t0_vec: __m512i = _mm512_set1_epi8(c0 as i8);
            let t1_vec: __m512i = _mm512_set1_epi8(*charset_ptr.add(1) as i8);
            let t2_vec: __m512i = _mm512_set1_epi8(*charset_ptr.add(2) as i8);
            let t3_vec: __m512i = _mm512_set1_epi8(*charset_ptr.add(3) as i8);
            let lut_lo: __m512i = _mm512_loadu_si512(simd_ptr.cast::<__m512i>());
            let lut_hi: __m512i = _mm512_loadu_si512(simd_ptr.add(64).cast::<__m512i>());
            let c0_pair_512: __m512i = _mm512_set1_epi32(u32::from_ne_bytes([c0, c0, 0, 0]) as i32);
            let c0_mask_512: __m512i =
                _mm512_set1_epi32(u32::from_ne_bytes([0xFF, 0xFF, 0, 0]) as i32);
            let pair_idx: __m512i =
                _mm512_loadu_si512(VBMI_DEC_C2_C3_PAIR.as_ptr().cast::<__m512i>());
            let lo_halves_idx: __m512i = _mm512_setr_epi64(0, 1, 2, 3, 8, 9, 10, 11);
            let hi_halves_idx: __m512i = _mm512_setr_epi64(4, 5, 6, 7, 12, 13, 14, 15);
            let v40: __m512i = _mm512_set1_epi8(0x40);
            let v80: __m512i = _mm512_set1_epi8(0x80u8 as i8);
            let vfc: __m512i = _mm512_set1_epi8(0xFCu8 as i8);
            let vc0: __m512i = _mm512_set1_epi8(0xC0u8 as i8);
            let mask63: __m512i = _mm512_set1_epi8(SIX_BIT_MASK as i8);
            let zero: __m512i = _mm512_setzero_si512();
            let all_ones: __m512i = _mm512_set1_epi8(-1);
            let mut ascii_vec: __m512i = zero;
            let mut pos: usize = 0;
            let mut out_len: usize = 0;
            while pos + 256 <= len {
                let chunk_end: usize = len.min(pos + 4096);
                let mut cur_pos: usize = pos;
                let mut cur_out: usize = out_len;
                let mut p_acc: __m512i = zero;
                let mut c3_or: __m512i = zero;
                let mut r3_and: __m512i = all_ones;
                let mut d2_acc: __m512i = zero;
                let mut v2_err_mask: u64 = 0;
                let mut min_dec: __m512i = all_ones;
                let mut chunk_ascii: __m512i = zero;
                while cur_pos + 512 <= chunk_end {
                    let s: *const __m512i = in_ptr.add(cur_pos).cast::<__m512i>();
                    let v0: __m512i = _mm512_loadu_si512(s);
                    let v1: __m512i = _mm512_loadu_si512(s.add(1));
                    let v2: __m512i = _mm512_loadu_si512(s.add(2));
                    let v3: __m512i = _mm512_loadu_si512(s.add(3));
                    let v4: __m512i = _mm512_loadu_si512(s.add(4));
                    let v5: __m512i = _mm512_loadu_si512(s.add(5));
                    let v6: __m512i = _mm512_loadu_si512(s.add(6));
                    let v7: __m512i = _mm512_loadu_si512(s.add(7));
                    let pd0: __m512i = _mm512_or_si512(
                        _mm512_or_si512(
                            _mm512_xor_si512(v0, c0_pair_512),
                            _mm512_xor_si512(v1, c0_pair_512),
                        ),
                        _mm512_or_si512(
                            _mm512_xor_si512(v2, c0_pair_512),
                            _mm512_xor_si512(v3, c0_pair_512),
                        ),
                    );
                    let pd1: __m512i = _mm512_or_si512(
                        _mm512_or_si512(
                            _mm512_xor_si512(v4, c0_pair_512),
                            _mm512_xor_si512(v5, c0_pair_512),
                        ),
                        _mm512_or_si512(
                            _mm512_xor_si512(v6, c0_pair_512),
                            _mm512_xor_si512(v7, c0_pair_512),
                        ),
                    );
                    p_acc = _mm512_or_si512(p_acc, _mm512_or_si512(pd0, pd1));
                    let p01: __m512i = _mm512_permutex2var_epi8(v0, pair_idx, v1);
                    let p23: __m512i = _mm512_permutex2var_epi8(v2, pair_idx, v3);
                    let p45: __m512i = _mm512_permutex2var_epi8(v4, pair_idx, v5);
                    let p67: __m512i = _mm512_permutex2var_epi8(v6, pair_idx, v7);
                    let c2_a: __m512i = _mm512_permutex2var_epi64(p01, lo_halves_idx, p23);
                    let c3_a: __m512i = _mm512_permutex2var_epi64(p01, hi_halves_idx, p23);
                    let c2_b: __m512i = _mm512_permutex2var_epi64(p45, lo_halves_idx, p67);
                    let c3_b: __m512i = _mm512_permutex2var_epi64(p45, hi_halves_idx, p67);
                    c3_or = _mm512_or_si512(c3_or, _mm512_or_si512(c3_a, c3_b));
                    let r3_a: __m512i = _mm512_permutex2var_epi8(lut_lo, c3_a, lut_hi);
                    let r3_b: __m512i = _mm512_permutex2var_epi8(lut_lo, c3_b, lut_hi);
                    r3_and = _mm512_and_si512(r3_and, _mm512_and_si512(r3_a, r3_b));
                    let (dec_a, dec_b): (__m512i, __m512i) = if CONTIG_C2 {
                        let d2_a: __m512i = _mm512_sub_epi8(c2_a, t0_vec);
                        let d2_b: __m512i = _mm512_sub_epi8(c2_b, t0_vec);
                        d2_acc = _mm512_or_si512(d2_acc, _mm512_or_si512(d2_a, d2_b));
                        let hi2_a: __m512i = _mm512_and_si512(_mm512_slli_epi16::<6>(d2_a), vc0);
                        let hi2_b: __m512i = _mm512_and_si512(_mm512_slli_epi16::<6>(d2_b), vc0);
                        (
                            _mm512_or_si512(hi2_a, _mm512_and_si512(r3_a, mask63)),
                            _mm512_or_si512(hi2_b, _mm512_and_si512(r3_b, mask63)),
                        )
                    } else {
                        let q0_a: u64 = _mm512_cmpeq_epi8_mask(c2_a, t0_vec);
                        let q1_a: u64 = _mm512_cmpeq_epi8_mask(c2_a, t1_vec);
                        let q2_a: u64 = _mm512_cmpeq_epi8_mask(c2_a, t2_vec);
                        let q3_a: u64 = _mm512_cmpeq_epi8_mask(c2_a, t3_vec);
                        let q0_b: u64 = _mm512_cmpeq_epi8_mask(c2_b, t0_vec);
                        let q1_b: u64 = _mm512_cmpeq_epi8_mask(c2_b, t1_vec);
                        let q2_b: u64 = _mm512_cmpeq_epi8_mask(c2_b, t2_vec);
                        let q3_b: u64 = _mm512_cmpeq_epi8_mask(c2_b, t3_vec);
                        let va: u64 = (q0_a | q1_a) | (q2_a | q3_a);
                        let vb: u64 = (q0_b | q1_b) | (q2_b | q3_b);
                        v2_err_mask |= !(va & vb);
                        let lo_a: __m512i = _mm512_and_si512(r3_a, mask63);
                        let lo_b: __m512i = _mm512_and_si512(r3_b, mask63);
                        let m1_a: __m512i =
                            _mm512_or_si512(lo_a, _mm512_maskz_mov_epi8(q1_a | q3_a, v40));
                        let da: __m512i =
                            _mm512_or_si512(m1_a, _mm512_maskz_mov_epi8(q2_a | q3_a, v80));
                        let m1_b: __m512i =
                            _mm512_or_si512(lo_b, _mm512_maskz_mov_epi8(q1_b | q3_b, v40));
                        let db: __m512i =
                            _mm512_or_si512(m1_b, _mm512_maskz_mov_epi8(q2_b | q3_b, v80));
                        chunk_ascii = _mm512_or_si512(chunk_ascii, _mm512_or_si512(da, db));
                        (da, db)
                    };
                    min_dec = _mm512_min_epu8(min_dec, _mm512_min_epu8(dec_a, dec_b));
                    let dst: *mut __m512i = out_ptr.add(cur_out).cast::<__m512i>();
                    _mm512_storeu_si512(dst, dec_a);
                    _mm512_storeu_si512(dst.add(1), dec_b);
                    cur_out += 128;
                    cur_pos += 512;
                }
                while cur_pos + 256 <= chunk_end {
                    let s: *const __m512i = in_ptr.add(cur_pos).cast::<__m512i>();
                    let v0: __m512i = _mm512_loadu_si512(s);
                    let v1: __m512i = _mm512_loadu_si512(s.add(1));
                    let v2: __m512i = _mm512_loadu_si512(s.add(2));
                    let v3: __m512i = _mm512_loadu_si512(s.add(3));
                    let pd0: __m512i = _mm512_or_si512(
                        _mm512_or_si512(
                            _mm512_xor_si512(v0, c0_pair_512),
                            _mm512_xor_si512(v1, c0_pair_512),
                        ),
                        _mm512_or_si512(
                            _mm512_xor_si512(v2, c0_pair_512),
                            _mm512_xor_si512(v3, c0_pair_512),
                        ),
                    );
                    p_acc = _mm512_or_si512(p_acc, pd0);
                    let p01: __m512i = _mm512_permutex2var_epi8(v0, pair_idx, v1);
                    let p23: __m512i = _mm512_permutex2var_epi8(v2, pair_idx, v3);
                    let c2_a: __m512i = _mm512_permutex2var_epi64(p01, lo_halves_idx, p23);
                    let c3_a: __m512i = _mm512_permutex2var_epi64(p01, hi_halves_idx, p23);
                    c3_or = _mm512_or_si512(c3_or, c3_a);
                    let r3_a: __m512i = _mm512_permutex2var_epi8(lut_lo, c3_a, lut_hi);
                    r3_and = _mm512_and_si512(r3_and, r3_a);
                    let dec_a: __m512i = if CONTIG_C2 {
                        let d2_a: __m512i = _mm512_sub_epi8(c2_a, t0_vec);
                        d2_acc = _mm512_or_si512(d2_acc, d2_a);
                        let hi2_a: __m512i = _mm512_and_si512(_mm512_slli_epi16::<6>(d2_a), vc0);
                        _mm512_or_si512(hi2_a, _mm512_and_si512(r3_a, mask63))
                    } else {
                        let q0_a: u64 = _mm512_cmpeq_epi8_mask(c2_a, t0_vec);
                        let q1_a: u64 = _mm512_cmpeq_epi8_mask(c2_a, t1_vec);
                        let q2_a: u64 = _mm512_cmpeq_epi8_mask(c2_a, t2_vec);
                        let q3_a: u64 = _mm512_cmpeq_epi8_mask(c2_a, t3_vec);
                        let va: u64 = (q0_a | q1_a) | (q2_a | q3_a);
                        v2_err_mask |= !va;
                        let lo_a: __m512i = _mm512_and_si512(r3_a, mask63);
                        let m1_a: __m512i =
                            _mm512_or_si512(lo_a, _mm512_maskz_mov_epi8(q1_a | q3_a, v40));
                        let da: __m512i =
                            _mm512_or_si512(m1_a, _mm512_maskz_mov_epi8(q2_a | q3_a, v80));
                        chunk_ascii = _mm512_or_si512(chunk_ascii, da);
                        da
                    };
                    min_dec = _mm512_min_epu8(min_dec, dec_a);
                    _mm512_storeu_si512(out_ptr.add(cur_out).cast::<__m512i>(), dec_a);
                    cur_out += 64;
                    cur_pos += 256;
                }
                let p_err: __m512i = _mm512_and_si512(p_acc, c0_mask_512);
                let non_ascii: __m512i = _mm512_and_si512(c3_or, v80);
                let r3_err: __m512i = _mm512_andnot_si512(r3_and, v80);
                let r2_err: __m512i = if CONTIG_C2 {
                    _mm512_and_si512(d2_acc, vfc)
                } else {
                    zero
                };
                let vec_err: __m512i = _mm512_or_si512(
                    _mm512_or_si512(p_err, non_ascii),
                    _mm512_or_si512(r2_err, r3_err),
                );
                let zero_mask: u64 = _mm512_cmpeq_epi8_mask(min_dec, zero);
                let vec_mask: u64 = _mm512_test_epi8_mask(vec_err, vec_err);
                let any_err: u64 = (vec_mask | zero_mask) | v2_err_mask;
                if any_err != 0 {
                    break;
                }
                if CONTIG_C2 {
                    ascii_vec = _mm512_or_si512(ascii_vec, d2_acc);
                } else {
                    ascii_vec = _mm512_or_si512(ascii_vec, chunk_ascii);
                }
                pos = cur_pos;
                out_len = cur_out;
            }
            let ascii_flag: u8 = if CONTIG_C2 {
                if _mm512_test_epi8_mask(ascii_vec, _mm512_set1_epi8(0x02)) != 0 {
                    0x80
                } else {
                    0
                }
            } else if _mm512_test_epi8_mask(ascii_vec, v80) != 0 {
                0x80
            } else {
                0
            };
            (pos, out_len, ascii_flag)
        }
    }

    /// Dispatches AVX-512 VBMI decoding between contiguous `c2` extraction and general 4-way `c2` matching.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 256`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512vbmi", not(debug_assertions)))]
    #[target_feature(enable = "avx512vbmi,avx512bw,avx512f")]
    unsafe fn decode_avx512vbmi(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        if cache.c2_contiguous {
            unsafe { Self::decode_avx512vbmi_impl::<true>(cache, in_ptr, len, out_ptr) }
        } else {
            unsafe { Self::decode_avx512vbmi_impl::<false>(cache, in_ptr, len, out_ptr) }
        }
    }

    /// Returns whether runtime CPU detection confirms x86_64 AVX2 support.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when AVX2 is available.
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "avx2"))]
    #[cfg(not(debug_assertions))]
    #[inline(always)]
    fn has_x86_avx2() -> bool {
        is_x86_feature_detected!("avx2")
    }

    /// Evaluates a 128-byte ASCII decode lookup table across 32 ASCII bytes (`< 128`) using AVX2 `vpshufb`.
    ///
    /// # Arguments
    ///
    /// - `__m256i` - 32 input ASCII bytes (bit 7 guaranteed clear).
    /// - `&[__m256i; 8]` - Eight broadcast 16-byte slices of `simd_decode_lut[0..128]`.
    ///
    /// # Returns
    ///
    /// - `__m256i` - Looked-up decode values (`idx | 0x80` for valid charset bytes, `0` otherwise).
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn lut_lookup_128_avx2(x: __m256i, lut: &[__m256i; 8]) -> __m256i {
        let v15: __m256i = _mm256_set1_epi8(15);
        let v16: __m256i = _mm256_set1_epi8(16);
        let r0: __m256i =
            _mm256_shuffle_epi8(lut[0], _mm256_or_si256(x, _mm256_cmpgt_epi8(x, v15)));
        let x1: __m256i = _mm256_sub_epi8(x, v16);
        let r1: __m256i =
            _mm256_shuffle_epi8(lut[1], _mm256_or_si256(x1, _mm256_cmpgt_epi8(x1, v15)));
        let x2: __m256i = _mm256_sub_epi8(x1, v16);
        let r2: __m256i =
            _mm256_shuffle_epi8(lut[2], _mm256_or_si256(x2, _mm256_cmpgt_epi8(x2, v15)));
        let x3: __m256i = _mm256_sub_epi8(x2, v16);
        let r3: __m256i =
            _mm256_shuffle_epi8(lut[3], _mm256_or_si256(x3, _mm256_cmpgt_epi8(x3, v15)));
        let x4: __m256i = _mm256_sub_epi8(x3, v16);
        let r4: __m256i =
            _mm256_shuffle_epi8(lut[4], _mm256_or_si256(x4, _mm256_cmpgt_epi8(x4, v15)));
        let x5: __m256i = _mm256_sub_epi8(x4, v16);
        let r5: __m256i =
            _mm256_shuffle_epi8(lut[5], _mm256_or_si256(x5, _mm256_cmpgt_epi8(x5, v15)));
        let x6: __m256i = _mm256_sub_epi8(x5, v16);
        let r6: __m256i =
            _mm256_shuffle_epi8(lut[6], _mm256_or_si256(x6, _mm256_cmpgt_epi8(x6, v15)));
        let x7: __m256i = _mm256_sub_epi8(x6, v16);
        let r7: __m256i = _mm256_shuffle_epi8(lut[7], x7);
        let lo: __m256i = _mm256_or_si256(_mm256_or_si256(r0, r1), _mm256_or_si256(r2, r3));
        let hi: __m256i = _mm256_or_si256(_mm256_or_si256(r4, r5), _mm256_or_si256(r6, r7));
        _mm256_or_si256(lo, hi)
    }

    /// Vectorized 128-bytes-in -> 32-bytes-out affine decoder using x86_64 AVX2 3-`vpshufb` nibble LUTs.
    ///
    /// Specializes the inner loop via `TWO_EXC` to skip the second exception blend for 1-exception
    /// charsets (Standard Base64 / Base64URL), hoists mask checks out of the 4 KiB inner loop,
    /// merges zero/validity checks with `vpminub`, and derives ASCII status directly from `d2_all`.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache with `fast_decode_ok == true`.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 128`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn decode_avx2_affine_impl<const TWO_EXC: bool>(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        unsafe {
            let c0: u8 = cache.charset[0];
            let t0_vec: __m256i = _mm256_set1_epi8(c0 as i8);
            let valid_lo_v: __m256i = _mm256_broadcastsi128_si256(_mm_loadu_si128(
                cache.valid_lo.as_ptr().cast::<__m128i>(),
            ));
            let hi_bit_v: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(HI_BIT_LUT.as_ptr().cast::<__m128i>()));
            let delta_hi_v: __m256i = _mm256_broadcastsi128_si256(_mm_loadu_si128(
                cache.delta_hi.as_ptr().cast::<__m128i>(),
            ));
            let exc0_ch_v: __m256i = _mm256_set1_epi8(cache.exc0_ch as i8);
            let exc0_idx_v: __m256i = _mm256_set1_epi8(cache.exc0_idx as i8);
            let exc1_ch_v: __m256i = _mm256_set1_epi8(cache.exc1_ch as i8);
            let exc1_idx_v: __m256i = _mm256_set1_epi8(cache.exc1_idx as i8);
            let c0_pair_u32: __m256i = _mm256_set1_epi32(u32::from_ne_bytes([c0, c0, 0, 0]) as i32);
            let c0_mask_u32: __m256i =
                _mm256_set1_epi32(u32::from_ne_bytes([0xFF, 0xFF, 0, 0]) as i32);
            let shuf_lo: __m256i = _mm256_setr_epi8(
                2, 6, 10, 14, 3, 7, 11, 15, -1, -1, -1, -1, -1, -1, -1, -1, 2, 6, 10, 14, 3, 7, 11,
                15, -1, -1, -1, -1, -1, -1, -1, -1,
            );
            let shuf_hi: __m256i = _mm256_setr_epi8(
                -1, -1, -1, -1, -1, -1, -1, -1, 2, 6, 10, 14, 3, 7, 11, 15, -1, -1, -1, -1, -1, -1,
                -1, -1, 2, 6, 10, 14, 3, 7, 11, 15,
            );
            let perm_ord: __m256i = _mm256_setr_epi32(0, 4, 2, 6, 1, 5, 3, 7);
            let vfc: __m256i = _mm256_set1_epi8(0xFCu8 as i8);
            let vc0: __m256i = _mm256_set1_epi8(0xC0u8 as i8);
            let mask0f: __m256i = _mm256_set1_epi8(0x0F);
            let zero: __m256i = _mm256_setzero_si256();
            let all_ones: __m256i = _mm256_set1_epi8(-1);
            let mut d2_all: __m256i = zero;
            let mut pos: usize = 0;
            let mut out_len: usize = 0;
            while pos + 128 <= len {
                let chunk_end: usize = len.min(pos + 4096);
                let mut cur_pos: usize = pos;
                let mut cur_out: usize = out_len;
                let mut p_acc: __m256i = zero;
                let mut d2_acc: __m256i = zero;
                let mut min_nz: __m256i = all_ones;
                while cur_pos + 256 <= chunk_end {
                    let v0: __m256i = _mm256_loadu_si256(in_ptr.add(cur_pos).cast::<__m256i>());
                    let v1: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 32).cast::<__m256i>());
                    let v2: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 64).cast::<__m256i>());
                    let v3: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 96).cast::<__m256i>());
                    let v4: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 128).cast::<__m256i>());
                    let v5: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 160).cast::<__m256i>());
                    let v6: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 192).cast::<__m256i>());
                    let v7: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 224).cast::<__m256i>());
                    let pd0: __m256i = _mm256_or_si256(
                        _mm256_or_si256(
                            _mm256_xor_si256(v0, c0_pair_u32),
                            _mm256_xor_si256(v1, c0_pair_u32),
                        ),
                        _mm256_or_si256(
                            _mm256_xor_si256(v2, c0_pair_u32),
                            _mm256_xor_si256(v3, c0_pair_u32),
                        ),
                    );
                    let pd1: __m256i = _mm256_or_si256(
                        _mm256_or_si256(
                            _mm256_xor_si256(v4, c0_pair_u32),
                            _mm256_xor_si256(v5, c0_pair_u32),
                        ),
                        _mm256_or_si256(
                            _mm256_xor_si256(v6, c0_pair_u32),
                            _mm256_xor_si256(v7, c0_pair_u32),
                        ),
                    );
                    p_acc = _mm256_or_si256(p_acc, _mm256_or_si256(pd0, pd1));
                    let p01: __m256i = _mm256_permutevar8x32_epi32(
                        _mm256_or_si256(
                            _mm256_shuffle_epi8(v0, shuf_lo),
                            _mm256_shuffle_epi8(v1, shuf_hi),
                        ),
                        perm_ord,
                    );
                    let p23: __m256i = _mm256_permutevar8x32_epi32(
                        _mm256_or_si256(
                            _mm256_shuffle_epi8(v2, shuf_lo),
                            _mm256_shuffle_epi8(v3, shuf_hi),
                        ),
                        perm_ord,
                    );
                    let p45: __m256i = _mm256_permutevar8x32_epi32(
                        _mm256_or_si256(
                            _mm256_shuffle_epi8(v4, shuf_lo),
                            _mm256_shuffle_epi8(v5, shuf_hi),
                        ),
                        perm_ord,
                    );
                    let p67: __m256i = _mm256_permutevar8x32_epi32(
                        _mm256_or_si256(
                            _mm256_shuffle_epi8(v6, shuf_lo),
                            _mm256_shuffle_epi8(v7, shuf_hi),
                        ),
                        perm_ord,
                    );
                    let c2_a: __m256i = _mm256_permute2x128_si256::<0x20>(p01, p23);
                    let c3_a: __m256i = _mm256_permute2x128_si256::<0x31>(p01, p23);
                    let c2_b: __m256i = _mm256_permute2x128_si256::<0x20>(p45, p67);
                    let c3_b: __m256i = _mm256_permute2x128_si256::<0x31>(p45, p67);
                    let d2_a: __m256i = _mm256_sub_epi8(c2_a, t0_vec);
                    let d2_b: __m256i = _mm256_sub_epi8(c2_b, t0_vec);
                    d2_acc = _mm256_or_si256(d2_acc, _mm256_or_si256(d2_a, d2_b));
                    let hi2_a: __m256i = _mm256_and_si256(_mm256_slli_epi16(d2_a, 6), vc0);
                    let hi2_b: __m256i = _mm256_and_si256(_mm256_slli_epi16(d2_b, 6), vc0);
                    let hi3_a: __m256i = _mm256_and_si256(_mm256_srli_epi16(c3_a, 4), mask0f);
                    let lo3_a: __m256i = _mm256_and_si256(c3_a, mask0f);
                    let val3_a: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(valid_lo_v, lo3_a),
                        _mm256_shuffle_epi8(hi_bit_v, hi3_a),
                    );
                    let idx0_a: __m256i =
                        _mm256_add_epi8(c3_a, _mm256_shuffle_epi8(delta_hi_v, hi3_a));
                    let idx1_a: __m256i =
                        _mm256_blendv_epi8(idx0_a, exc0_idx_v, _mm256_cmpeq_epi8(c3_a, exc0_ch_v));
                    let idx3_a: __m256i = if TWO_EXC {
                        _mm256_blendv_epi8(idx1_a, exc1_idx_v, _mm256_cmpeq_epi8(c3_a, exc1_ch_v))
                    } else {
                        idx1_a
                    };
                    let hi3_b: __m256i = _mm256_and_si256(_mm256_srli_epi16(c3_b, 4), mask0f);
                    let lo3_b: __m256i = _mm256_and_si256(c3_b, mask0f);
                    let val3_b: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(valid_lo_v, lo3_b),
                        _mm256_shuffle_epi8(hi_bit_v, hi3_b),
                    );
                    let idx0_b: __m256i =
                        _mm256_add_epi8(c3_b, _mm256_shuffle_epi8(delta_hi_v, hi3_b));
                    let idx1_b: __m256i =
                        _mm256_blendv_epi8(idx0_b, exc0_idx_v, _mm256_cmpeq_epi8(c3_b, exc0_ch_v));
                    let idx3_b: __m256i = if TWO_EXC {
                        _mm256_blendv_epi8(idx1_b, exc1_idx_v, _mm256_cmpeq_epi8(c3_b, exc1_ch_v))
                    } else {
                        idx1_b
                    };
                    let dec_a: __m256i = _mm256_or_si256(hi2_a, idx3_a);
                    let dec_b: __m256i = _mm256_or_si256(hi2_b, idx3_b);
                    min_nz = _mm256_min_epu8(
                        min_nz,
                        _mm256_min_epu8(
                            _mm256_min_epu8(val3_a, val3_b),
                            _mm256_min_epu8(dec_a, dec_b),
                        ),
                    );
                    _mm256_storeu_si256(out_ptr.add(cur_out).cast::<__m256i>(), dec_a);
                    _mm256_storeu_si256(out_ptr.add(cur_out + 32).cast::<__m256i>(), dec_b);
                    cur_out += 64;
                    cur_pos += 256;
                }
                while cur_pos + 128 <= chunk_end {
                    let v0: __m256i = _mm256_loadu_si256(in_ptr.add(cur_pos).cast::<__m256i>());
                    let v1: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 32).cast::<__m256i>());
                    let v2: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 64).cast::<__m256i>());
                    let v3: __m256i =
                        _mm256_loadu_si256(in_ptr.add(cur_pos + 96).cast::<__m256i>());
                    let d0: __m256i = _mm256_xor_si256(v0, c0_pair_u32);
                    let d1: __m256i = _mm256_xor_si256(v1, c0_pair_u32);
                    let d2_p: __m256i = _mm256_xor_si256(v2, c0_pair_u32);
                    let d3: __m256i = _mm256_xor_si256(v3, c0_pair_u32);
                    p_acc = _mm256_or_si256(
                        p_acc,
                        _mm256_or_si256(_mm256_or_si256(d0, d1), _mm256_or_si256(d2_p, d3)),
                    );
                    let p01: __m256i = _mm256_permutevar8x32_epi32(
                        _mm256_or_si256(
                            _mm256_shuffle_epi8(v0, shuf_lo),
                            _mm256_shuffle_epi8(v1, shuf_hi),
                        ),
                        perm_ord,
                    );
                    let p23: __m256i = _mm256_permutevar8x32_epi32(
                        _mm256_or_si256(
                            _mm256_shuffle_epi8(v2, shuf_lo),
                            _mm256_shuffle_epi8(v3, shuf_hi),
                        ),
                        perm_ord,
                    );
                    let c2: __m256i = _mm256_permute2x128_si256::<0x20>(p01, p23);
                    let c3: __m256i = _mm256_permute2x128_si256::<0x31>(p01, p23);
                    let d2: __m256i = _mm256_sub_epi8(c2, t0_vec);
                    d2_acc = _mm256_or_si256(d2_acc, d2);
                    let hi2: __m256i = _mm256_and_si256(_mm256_slli_epi16(d2, 6), vc0);
                    let hi3: __m256i = _mm256_and_si256(_mm256_srli_epi16(c3, 4), mask0f);
                    let lo3: __m256i = _mm256_and_si256(c3, mask0f);
                    let val3: __m256i = _mm256_and_si256(
                        _mm256_shuffle_epi8(valid_lo_v, lo3),
                        _mm256_shuffle_epi8(hi_bit_v, hi3),
                    );
                    let idx0: __m256i = _mm256_add_epi8(c3, _mm256_shuffle_epi8(delta_hi_v, hi3));
                    let idx1: __m256i =
                        _mm256_blendv_epi8(idx0, exc0_idx_v, _mm256_cmpeq_epi8(c3, exc0_ch_v));
                    let idx3: __m256i = if TWO_EXC {
                        _mm256_blendv_epi8(idx1, exc1_idx_v, _mm256_cmpeq_epi8(c3, exc1_ch_v))
                    } else {
                        idx1
                    };
                    let dec: __m256i = _mm256_or_si256(hi2, idx3);
                    min_nz = _mm256_min_epu8(min_nz, _mm256_min_epu8(val3, dec));
                    _mm256_storeu_si256(out_ptr.add(cur_out).cast::<__m256i>(), dec);
                    cur_out += 32;
                    cur_pos += 128;
                }
                let err_acc: __m256i = _mm256_or_si256(
                    _mm256_or_si256(
                        _mm256_and_si256(p_acc, c0_mask_u32),
                        _mm256_and_si256(d2_acc, vfc),
                    ),
                    _mm256_cmpeq_epi8(min_nz, zero),
                );
                if _mm256_movemask_epi8(_mm256_cmpeq_epi8(err_acc, zero)) != -1i32 {
                    break;
                }
                d2_all = _mm256_or_si256(d2_all, d2_acc);
                pos = cur_pos;
                out_len = cur_out;
            }
            let hi_bit: __m256i = _mm256_and_si256(d2_all, _mm256_set1_epi8(0x02));
            let ascii_flag: u8 = if _mm256_movemask_epi8(_mm256_cmpeq_epi8(hi_bit, zero)) != -1i32 {
                0x80
            } else {
                0
            };
            (pos, out_len, ascii_flag)
        }
    }

    /// Dispatches AVX2 affine decoding between 1-exception and 2-exception specializations.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache with `fast_decode_ok == true`.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 128`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn decode_avx2_affine(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        if cache.exc1_ch == INVALID_DECODE_VAL {
            unsafe { Self::decode_avx2_affine_impl::<false>(cache, in_ptr, len, out_ptr) }
        } else {
            unsafe { Self::decode_avx2_affine_impl::<true>(cache, in_ptr, len, out_ptr) }
        }
    }

    /// Vectorized 128-bytes-in -> 32-bytes-out decoder using x86_64 AVX2 `vpshufb`.
    ///
    /// Synthesizes the 2 high bits of each byte directly from 4-way equality against
    /// `charset[0..4]`, eliminating half of all 128-byte LUT lookups, and stops cleanly
    /// before any non-canonical prefix, invalid symbol, NUL byte, or non-ASCII byte.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - 128-byte `simd_decode_lut` pointer.
    /// - `*const u8` - 64-byte ASCII charset pointer.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 128`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn decode_avx2(
        simd_ptr: *const u8,
        charset_ptr: *const u8,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        unsafe {
            let c0: u8 = *charset_ptr;
            let t0_vec: __m256i = _mm256_set1_epi8(c0 as i8);
            let t1_vec: __m256i = _mm256_set1_epi8(*charset_ptr.add(1) as i8);
            let t2_vec: __m256i = _mm256_set1_epi8(*charset_ptr.add(2) as i8);
            let t3_vec: __m256i = _mm256_set1_epi8(*charset_ptr.add(3) as i8);
            let lut: [__m256i; 8] = [
                _mm256_broadcastsi128_si256(_mm_loadu_si128(simd_ptr.cast::<__m128i>())),
                _mm256_broadcastsi128_si256(_mm_loadu_si128(simd_ptr.add(16).cast::<__m128i>())),
                _mm256_broadcastsi128_si256(_mm_loadu_si128(simd_ptr.add(32).cast::<__m128i>())),
                _mm256_broadcastsi128_si256(_mm_loadu_si128(simd_ptr.add(48).cast::<__m128i>())),
                _mm256_broadcastsi128_si256(_mm_loadu_si128(simd_ptr.add(64).cast::<__m128i>())),
                _mm256_broadcastsi128_si256(_mm_loadu_si128(simd_ptr.add(80).cast::<__m128i>())),
                _mm256_broadcastsi128_si256(_mm_loadu_si128(simd_ptr.add(96).cast::<__m128i>())),
                _mm256_broadcastsi128_si256(_mm_loadu_si128(simd_ptr.add(112).cast::<__m128i>())),
            ];
            let c0_pair_u32: __m256i = _mm256_set1_epi32(u32::from_ne_bytes([c0, c0, 0, 0]) as i32);
            let c0_mask_u32: __m256i =
                _mm256_set1_epi32(u32::from_ne_bytes([0xFF, 0xFF, 0, 0]) as i32);
            let shuf_lo: __m256i = _mm256_setr_epi8(
                2, 6, 10, 14, 3, 7, 11, 15, -1, -1, -1, -1, -1, -1, -1, -1, 2, 6, 10, 14, 3, 7, 11,
                15, -1, -1, -1, -1, -1, -1, -1, -1,
            );
            let shuf_hi: __m256i = _mm256_setr_epi8(
                -1, -1, -1, -1, -1, -1, -1, -1, 2, 6, 10, 14, 3, 7, 11, 15, -1, -1, -1, -1, -1, -1,
                -1, -1, 2, 6, 10, 14, 3, 7, 11, 15,
            );
            let perm_ord: __m256i = _mm256_setr_epi32(0, 4, 2, 6, 1, 5, 3, 7);
            let v40: __m256i = _mm256_set1_epi8(0x40);
            let v80: __m256i = _mm256_set1_epi8(0x80u8 as i8);
            let mask63: __m256i = _mm256_set1_epi8(SIX_BIT_MASK as i8);
            let zero: __m256i = _mm256_setzero_si256();
            let mut ascii_vec: __m256i = zero;
            let mut pos: usize = 0;
            let mut out_len: usize = 0;
            while pos + 128 <= len {
                let v0: __m256i = _mm256_loadu_si256(in_ptr.add(pos).cast::<__m256i>());
                let v1: __m256i = _mm256_loadu_si256(in_ptr.add(pos + 32).cast::<__m256i>());
                let v2: __m256i = _mm256_loadu_si256(in_ptr.add(pos + 64).cast::<__m256i>());
                let v3: __m256i = _mm256_loadu_si256(in_ptr.add(pos + 96).cast::<__m256i>());
                let d0: __m256i = _mm256_xor_si256(v0, c0_pair_u32);
                let d1: __m256i = _mm256_xor_si256(v1, c0_pair_u32);
                let d2: __m256i = _mm256_xor_si256(v2, c0_pair_u32);
                let d3: __m256i = _mm256_xor_si256(v3, c0_pair_u32);
                let p_diff: __m256i = _mm256_and_si256(
                    _mm256_or_si256(_mm256_or_si256(d0, d1), _mm256_or_si256(d2, d3)),
                    c0_mask_u32,
                );
                let p01: __m256i = _mm256_permutevar8x32_epi32(
                    _mm256_or_si256(
                        _mm256_shuffle_epi8(v0, shuf_lo),
                        _mm256_shuffle_epi8(v1, shuf_hi),
                    ),
                    perm_ord,
                );
                let p23: __m256i = _mm256_permutevar8x32_epi32(
                    _mm256_or_si256(
                        _mm256_shuffle_epi8(v2, shuf_lo),
                        _mm256_shuffle_epi8(v3, shuf_hi),
                    ),
                    perm_ord,
                );
                let c2: __m256i = _mm256_permute2x128_si256::<0x20>(p01, p23);
                let c3: __m256i = _mm256_permute2x128_si256::<0x31>(p01, p23);
                let q0: __m256i = _mm256_cmpeq_epi8(c2, t0_vec);
                let q1: __m256i = _mm256_cmpeq_epi8(c2, t1_vec);
                let q2: __m256i = _mm256_cmpeq_epi8(c2, t2_vec);
                let q3: __m256i = _mm256_cmpeq_epi8(c2, t3_vec);
                let valid2: __m256i =
                    _mm256_or_si256(_mm256_or_si256(q0, q1), _mm256_or_si256(q2, q3));
                let hi2: __m256i = _mm256_or_si256(
                    _mm256_and_si256(_mm256_or_si256(q1, q3), v40),
                    _mm256_and_si256(_mm256_or_si256(q2, q3), v80),
                );
                let non_ascii: __m256i = _mm256_and_si256(c3, v80);
                let r3: __m256i = Self::lut_lookup_128_avx2(c3, &lut);
                let dec: __m256i = _mm256_or_si256(hi2, _mm256_and_si256(r3, mask63));
                let r2_err: __m256i = _mm256_andnot_si256(valid2, v80);
                let r3_err: __m256i = _mm256_andnot_si256(r3, v80);
                let zero_err: __m256i = _mm256_cmpeq_epi8(dec, zero);
                let err: __m256i = _mm256_or_si256(
                    _mm256_or_si256(p_diff, non_ascii),
                    _mm256_or_si256(_mm256_or_si256(r2_err, r3_err), zero_err),
                );
                if _mm256_movemask_epi8(_mm256_cmpeq_epi8(err, zero)) != -1i32 {
                    break;
                }
                ascii_vec = _mm256_or_si256(ascii_vec, dec);
                _mm256_storeu_si256(out_ptr.add(out_len).cast::<__m256i>(), dec);
                out_len += 32;
                pos += 128;
            }
            let ascii_flag: u8 = if _mm256_movemask_epi8(ascii_vec) != 0 {
                0x80
            } else {
                0
            };
            (pos, out_len, ascii_flag)
        }
    }

    /// Vectorized 128-bytes-in -> 32-bytes-out affine decoder using aarch64 NEON 1-register `vqtbl1q_u8` and `vsliq_n_u8::<6>`.
    ///
    /// Specializes via `TWO_EXC` to skip the second exception blend for 1-exception charsets
    /// (Standard Base64 / Base64URL), hoists `0xFC` validation out of the 4 KiB loop, uses `vminq_u8`
    /// NUL detection, and derives ASCII status directly from `d2_all`.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache with `fast_decode_ok == true`.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 64`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn decode_neon_affine_impl<const TWO_EXC: bool>(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        unsafe {
            let c0_vec: uint8x16_t = vdupq_n_u8(cache.charset[0]);
            let valid_lo_v: uint8x16_t = vld1q_u8(cache.valid_lo.as_ptr());
            let hi_bit_v: uint8x16_t = vld1q_u8(HI_BIT_LUT.as_ptr());
            let delta_hi_v: uint8x16_t = vld1q_u8(cache.delta_hi.as_ptr());
            let exc0_ch_v: uint8x16_t = vdupq_n_u8(cache.exc0_ch);
            let exc0_idx_v: uint8x16_t = vdupq_n_u8(cache.exc0_idx);
            let exc1_ch_v: uint8x16_t = vdupq_n_u8(cache.exc1_ch);
            let exc1_idx_v: uint8x16_t = vdupq_n_u8(cache.exc1_idx);
            let mask0f: uint8x16_t = vdupq_n_u8(0x0F);
            let mut d2_all: uint8x16_t = vdupq_n_u8(0);
            let mut pos: usize = 0;
            let mut out_len: usize = 0;
            while pos + 128 <= len {
                let chunk_end: usize = len.min(pos + 65536);
                let mut cur_pos: usize = pos;
                let mut cur_out: usize = out_len;
                let mut p_acc: uint8x16_t = vdupq_n_u8(0);
                let mut d2_acc: uint8x16_t = vdupq_n_u8(0);
                let mut min_nz: uint8x16_t = vdupq_n_u8(0xFF);
                while cur_pos + 128 <= chunk_end {
                    let s: *const u8 = in_ptr.add(cur_pos);
                    let r0: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s));
                    let r1: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(16)));
                    let r2: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(32)));
                    let r3: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(48)));
                    let r4: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(64)));
                    let r5: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(80)));
                    let r6: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(96)));
                    let r7: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(112)));
                    let a0_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r0, r1));
                    let a0_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r0, r1));
                    let b0_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r2, r3));
                    let b0_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r2, r3));
                    let a1_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r4, r5));
                    let a1_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r4, r5));
                    let b1_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r6, r7));
                    let b1_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r6, r7));
                    let p0: uint8x16_t = vorrq_u8(veorq_u8(a0_0, c0_vec), veorq_u8(b0_0, c0_vec));
                    let p1: uint8x16_t = vorrq_u8(veorq_u8(a1_0, c0_vec), veorq_u8(b1_0, c0_vec));
                    let c2_0: uint8x16_t = vuzp1q_u8(a0_1, b0_1);
                    let c3_0: uint8x16_t = vuzp2q_u8(a0_1, b0_1);
                    let c2_1: uint8x16_t = vuzp1q_u8(a1_1, b1_1);
                    let c3_1: uint8x16_t = vuzp2q_u8(a1_1, b1_1);
                    let d2_0: uint8x16_t = vsubq_u8(c2_0, c0_vec);
                    let d2_1: uint8x16_t = vsubq_u8(c2_1, c0_vec);
                    let hi3_0: uint8x16_t = vshrq_n_u8::<4>(c3_0);
                    let hi3_1: uint8x16_t = vshrq_n_u8::<4>(c3_1);
                    let ok3_0: uint8x16_t = vandq_u8(
                        vqtbl1q_u8(valid_lo_v, vandq_u8(c3_0, mask0f)),
                        vqtbl1q_u8(hi_bit_v, hi3_0),
                    );
                    let ok3_1: uint8x16_t = vandq_u8(
                        vqtbl1q_u8(valid_lo_v, vandq_u8(c3_1, mask0f)),
                        vqtbl1q_u8(hi_bit_v, hi3_1),
                    );
                    let i0_base: uint8x16_t = vbslq_u8(
                        vceqq_u8(c3_0, exc0_ch_v),
                        exc0_idx_v,
                        vaddq_u8(c3_0, vqtbl1q_u8(delta_hi_v, hi3_0)),
                    );
                    let i1_base: uint8x16_t = vbslq_u8(
                        vceqq_u8(c3_1, exc0_ch_v),
                        exc0_idx_v,
                        vaddq_u8(c3_1, vqtbl1q_u8(delta_hi_v, hi3_1)),
                    );
                    let i0: uint8x16_t = if TWO_EXC {
                        vbslq_u8(vceqq_u8(c3_0, exc1_ch_v), exc1_idx_v, i0_base)
                    } else {
                        i0_base
                    };
                    let i1: uint8x16_t = if TWO_EXC {
                        vbslq_u8(vceqq_u8(c3_1, exc1_ch_v), exc1_idx_v, i1_base)
                    } else {
                        i1_base
                    };
                    let dec0: uint8x16_t = vsliq_n_u8::<6>(i0, d2_0);
                    let dec1: uint8x16_t = vsliq_n_u8::<6>(i1, d2_1);
                    vst1q_u8(out_ptr.add(cur_out), dec0);
                    vst1q_u8(out_ptr.add(cur_out + 16), dec1);
                    p_acc = vorrq_u8(p_acc, vorrq_u8(p0, p1));
                    d2_acc = vorrq_u8(d2_acc, vorrq_u8(d2_0, d2_1));
                    min_nz = vminq_u8(
                        min_nz,
                        vminq_u8(vminq_u8(ok3_0, ok3_1), vminq_u8(dec0, dec1)),
                    );
                    cur_out += 32;
                    cur_pos += 128;
                }
                if (vmaxvq_u8(p_acc) | (vmaxvq_u8(d2_acc) & 0xFC)) != 0 || vminvq_u8(min_nz) == 0 {
                    break;
                }
                d2_all = vorrq_u8(d2_all, d2_acc);
                pos = cur_pos;
                out_len = cur_out;
            }
            while pos + 64 <= len {
                let chunk: uint8x16x4_t = vld4q_u8(in_ptr.add(pos));
                let p_diff: uint8x16_t =
                    vorrq_u8(veorq_u8(chunk.0, c0_vec), veorq_u8(chunk.1, c0_vec));
                let d2: uint8x16_t = vsubq_u8(chunk.2, c0_vec);
                let hi3: uint8x16_t = vshrq_n_u8::<4>(chunk.3);
                let ok3: uint8x16_t = vandq_u8(
                    vqtbl1q_u8(valid_lo_v, vandq_u8(chunk.3, mask0f)),
                    vqtbl1q_u8(hi_bit_v, hi3),
                );
                let idx3_base: uint8x16_t = vbslq_u8(
                    vceqq_u8(chunk.3, exc0_ch_v),
                    exc0_idx_v,
                    vaddq_u8(chunk.3, vqtbl1q_u8(delta_hi_v, hi3)),
                );
                let idx3: uint8x16_t = if TWO_EXC {
                    vbslq_u8(vceqq_u8(chunk.3, exc1_ch_v), exc1_idx_v, idx3_base)
                } else {
                    idx3_base
                };
                let dec: uint8x16_t = vsliq_n_u8::<6>(idx3, d2);
                if (vmaxvq_u8(p_diff) | (vmaxvq_u8(d2) & 0xFC)) != 0
                    || vminvq_u8(vminq_u8(ok3, dec)) == 0
                {
                    break;
                }
                d2_all = vorrq_u8(d2_all, d2);
                vst1q_u8(out_ptr.add(out_len), dec);
                out_len += 16;
                pos += 64;
            }
            if pos < len && pos + 64 > len && (len & 3) == 0 {
                let tail_pos: usize = len - 64;
                let chunk: uint8x16x4_t = vld4q_u8(in_ptr.add(tail_pos));
                let p_diff: uint8x16_t =
                    vorrq_u8(veorq_u8(chunk.0, c0_vec), veorq_u8(chunk.1, c0_vec));
                let d2: uint8x16_t = vsubq_u8(chunk.2, c0_vec);
                let hi3: uint8x16_t = vshrq_n_u8::<4>(chunk.3);
                let ok3: uint8x16_t = vandq_u8(
                    vqtbl1q_u8(valid_lo_v, vandq_u8(chunk.3, mask0f)),
                    vqtbl1q_u8(hi_bit_v, hi3),
                );
                let idx3_base: uint8x16_t = vbslq_u8(
                    vceqq_u8(chunk.3, exc0_ch_v),
                    exc0_idx_v,
                    vaddq_u8(chunk.3, vqtbl1q_u8(delta_hi_v, hi3)),
                );
                let idx3: uint8x16_t = if TWO_EXC {
                    vbslq_u8(vceqq_u8(chunk.3, exc1_ch_v), exc1_idx_v, idx3_base)
                } else {
                    idx3_base
                };
                let dec: uint8x16_t = vsliq_n_u8::<6>(idx3, d2);
                if (vmaxvq_u8(p_diff) | (vmaxvq_u8(d2) & 0xFC)) == 0
                    && vminvq_u8(vminq_u8(ok3, dec)) != 0
                {
                    d2_all = vorrq_u8(d2_all, d2);
                    vst1q_u8(out_ptr.add(tail_pos >> 2), dec);
                    out_len = len >> 2;
                    pos = len;
                }
            }
            (pos, out_len, (vmaxvq_u8(d2_all) & 0x02) << 6)
        }
    }

    /// Decodes contiguous-`c2` charsets whose 64 symbols span `<= 80` ASCII codes using 4-stream
    /// zero-spill 256B->64B `vld1q_u8` + `vuzp` deinterleaving and shifted `vqtbl4q_u8` + `vqtbx1q_u8` LUTs.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache with `compact_80_ok == true`.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 64`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn decode_neon_compact80(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        unsafe {
            let base_ptr: *const u8 = cache.simd_decode_lut.as_ptr().add(cache.min_ch as usize);
            let lut64: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(base_ptr),
                vld1q_u8(base_ptr.add(16)),
                vld1q_u8(base_ptr.add(32)),
                vld1q_u8(base_ptr.add(48)),
            );
            let lut16: uint8x16_t = vld1q_u8(base_ptr.add(64));
            let c0_vec: uint8x16_t = vdupq_n_u8(cache.charset[0]);
            let min_v: uint8x16_t = vdupq_n_u8(cache.min_ch);
            let min64_v: uint8x16_t = vdupq_n_u8(cache.min_ch.wrapping_add(64));
            let mut d2_all: uint8x16_t = vdupq_n_u8(0);
            let mut pos: usize = 0;
            let mut out_len: usize = 0;
            while pos + 128 <= len {
                let chunk_end: usize = len.min(pos + 65536);
                let mut cur_pos: usize = pos;
                let mut cur_out: usize = out_len;
                let mut p_acc: uint8x16_t = vdupq_n_u8(0);
                let mut d2_acc: uint8x16_t = vdupq_n_u8(0);
                let mut min_nz: uint8x16_t = vdupq_n_u8(0xFF);
                while cur_pos + 128 <= chunk_end {
                    let s: *const u8 = in_ptr.add(cur_pos);
                    let r0: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s));
                    let r1: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(16)));
                    let r2: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(32)));
                    let r3: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(48)));
                    let r4: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(64)));
                    let r5: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(80)));
                    let r6: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(96)));
                    let r7: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(112)));
                    let a0_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r0, r1));
                    let a0_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r0, r1));
                    let b0_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r2, r3));
                    let b0_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r2, r3));
                    let a1_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r4, r5));
                    let a1_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r4, r5));
                    let b1_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r6, r7));
                    let b1_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r6, r7));
                    let p0: uint8x16_t = vorrq_u8(veorq_u8(a0_0, c0_vec), veorq_u8(b0_0, c0_vec));
                    let p1: uint8x16_t = vorrq_u8(veorq_u8(a1_0, c0_vec), veorq_u8(b1_0, c0_vec));
                    let c2_0: uint8x16_t = vuzp1q_u8(a0_1, b0_1);
                    let c3_0: uint8x16_t = vuzp2q_u8(a0_1, b0_1);
                    let c2_1: uint8x16_t = vuzp1q_u8(a1_1, b1_1);
                    let c3_1: uint8x16_t = vuzp2q_u8(a1_1, b1_1);
                    let d2_0: uint8x16_t = vsubq_u8(c2_0, c0_vec);
                    let d2_1: uint8x16_t = vsubq_u8(c2_1, c0_vec);
                    let v0: uint8x16_t = vqtbx1q_u8(
                        vqtbl4q_u8(lut64, vsubq_u8(c3_0, min_v)),
                        lut16,
                        vsubq_u8(c3_0, min64_v),
                    );
                    let v1: uint8x16_t = vqtbx1q_u8(
                        vqtbl4q_u8(lut64, vsubq_u8(c3_1, min_v)),
                        lut16,
                        vsubq_u8(c3_1, min64_v),
                    );
                    let dec0: uint8x16_t = vsliq_n_u8::<6>(v0, d2_0);
                    let dec1: uint8x16_t = vsliq_n_u8::<6>(v1, d2_1);
                    vst1q_u8(out_ptr.add(cur_out), dec0);
                    vst1q_u8(out_ptr.add(cur_out + 16), dec1);
                    p_acc = vorrq_u8(p_acc, vorrq_u8(p0, p1));
                    d2_acc = vorrq_u8(d2_acc, vorrq_u8(d2_0, d2_1));
                    min_nz = vminq_u8(min_nz, vminq_u8(vminq_u8(v0, v1), vminq_u8(dec0, dec1)));
                    cur_out += 32;
                    cur_pos += 128;
                }
                if (vmaxvq_u8(p_acc) | (vmaxvq_u8(d2_acc) & 0xFC)) != 0 || vminvq_u8(min_nz) == 0 {
                    break;
                }
                d2_all = vorrq_u8(d2_all, d2_acc);
                pos = cur_pos;
                out_len = cur_out;
            }
            while pos + 64 <= len {
                let s: *const u8 = in_ptr.add(pos);
                let r0: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s));
                let r1: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(16)));
                let r2: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(32)));
                let r3: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(48)));
                let a0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r0, r1));
                let a1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r0, r1));
                let b0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r2, r3));
                let b1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r2, r3));
                let p_diff: uint8x16_t = vorrq_u8(veorq_u8(a0, c0_vec), veorq_u8(b0, c0_vec));
                let c2: uint8x16_t = vuzp1q_u8(a1, b1);
                let c3: uint8x16_t = vuzp2q_u8(a1, b1);
                let d2: uint8x16_t = vsubq_u8(c2, c0_vec);
                let val: uint8x16_t = vqtbx1q_u8(
                    vqtbl4q_u8(lut64, vsubq_u8(c3, min_v)),
                    lut16,
                    vsubq_u8(c3, min64_v),
                );
                let dec: uint8x16_t = vsliq_n_u8::<6>(val, d2);
                if (vmaxvq_u8(p_diff) | (vmaxvq_u8(d2) & 0xFC)) != 0
                    || vminvq_u8(vminq_u8(val, dec)) == 0
                {
                    break;
                }
                d2_all = vorrq_u8(d2_all, d2);
                vst1q_u8(out_ptr.add(out_len), dec);
                out_len += 16;
                pos += 64;
            }
            if pos < len && pos + 64 > len && (len & 3) == 0 {
                let tail_pos: usize = len - 64;
                let s: *const u8 = in_ptr.add(tail_pos);
                let r0: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s));
                let r1: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(16)));
                let r2: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(32)));
                let r3: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(48)));
                let a0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r0, r1));
                let a1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r0, r1));
                let b0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r2, r3));
                let b1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r2, r3));
                let p_diff: uint8x16_t = vorrq_u8(veorq_u8(a0, c0_vec), veorq_u8(b0, c0_vec));
                let c2: uint8x16_t = vuzp1q_u8(a1, b1);
                let c3: uint8x16_t = vuzp2q_u8(a1, b1);
                let d2: uint8x16_t = vsubq_u8(c2, c0_vec);
                let val: uint8x16_t = vqtbx1q_u8(
                    vqtbl4q_u8(lut64, vsubq_u8(c3, min_v)),
                    lut16,
                    vsubq_u8(c3, min64_v),
                );
                let dec: uint8x16_t = vsliq_n_u8::<6>(val, d2);
                if (vmaxvq_u8(p_diff) | (vmaxvq_u8(d2) & 0xFC)) == 0
                    && vminvq_u8(vminq_u8(val, dec)) != 0
                {
                    d2_all = vorrq_u8(d2_all, d2);
                    vst1q_u8(out_ptr.add(tail_pos >> 2), dec);
                    out_len = len >> 2;
                    pos = len;
                }
            }
            (pos, out_len, (vmaxvq_u8(d2_all) & 0x02) << 6)
        }
    }

    /// Maps a 16-byte `c2` lane vector to `0..=3` (or `>= 4` on invalid byte) via subtraction for contiguous `c2`.
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - 16 `c2` encoded bytes.
    /// - `uint8x16_t` - Broadcast `charset[0]` byte.
    /// - `uint8x16x4_t` - Unused low 64-byte SIMD decode LUT.
    /// - `uint8x16x4_t` - Unused high 64-byte SIMD decode LUT.
    /// - `(uint8x16_t, uint8x16_t)` - Unused broadcast `(64, 0x80)` constants.
    ///
    /// # Returns
    ///
    /// - `uint8x16_t` - Decoded 2-bit high index (`0..=3`), or `>= 4` on any invalid byte.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn decode_c2_contig_neon(
        c2: uint8x16_t,
        c0_v: uint8x16_t,
        _lut_lo: uint8x16x4_t,
        _lut_hi: uint8x16x4_t,
        _consts: (uint8x16_t, uint8x16_t),
    ) -> uint8x16_t {
        unsafe { vsubq_u8(c2, c0_v) }
    }

    /// Maps a 16-byte `c2` lane vector to `0..=3` (or `>= 4` on invalid byte) via dual `vqtbl4q_u8` LUT lookups.
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - 16 `c2` encoded bytes.
    /// - `uint8x16_t` - Unused broadcast `charset[0]` byte.
    /// - `uint8x16x4_t` - Low 64-byte SIMD decode LUT.
    /// - `uint8x16x4_t` - High 64-byte SIMD decode LUT.
    /// - `(uint8x16_t, uint8x16_t)` - Broadcast `(64, 0x80)` constants.
    ///
    /// # Returns
    ///
    /// - `uint8x16_t` - Decoded 2-bit high index (`0..=3`), or `>= 4` on any invalid byte.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn decode_c2_lut_neon(
        c2: uint8x16_t,
        _c0_v: uint8x16_t,
        lut_lo: uint8x16x4_t,
        lut_hi: uint8x16x4_t,
        consts: (uint8x16_t, uint8x16_t),
    ) -> uint8x16_t {
        unsafe {
            let (v64, v80): (uint8x16_t, uint8x16_t) = consts;
            veorq_u8(
                vorrq_u8(
                    vqtbl4q_u8(lut_lo, c2),
                    vqtbl4q_u8(lut_hi, vsubq_u8(c2, v64)),
                ),
                v80,
            )
        }
    }

    /// Decodes general 64-byte ASCII charsets on `aarch64` NEON using a monomorphized `c2` mapper.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 64`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    /// - `F` - Zero-cost monomorphized `c2` vector decoder.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn decode_neon_general<F>(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
        decode_c2: F,
    ) -> (usize, usize, u8)
    where
        F: Fn(
            uint8x16_t,
            uint8x16_t,
            uint8x16x4_t,
            uint8x16x4_t,
            (uint8x16_t, uint8x16_t),
        ) -> uint8x16_t,
    {
        unsafe {
            let simd_ptr: *const u8 = cache.simd_decode_lut.as_ptr();
            let lut_lo: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(simd_ptr),
                vld1q_u8(simd_ptr.add(16)),
                vld1q_u8(simd_ptr.add(32)),
                vld1q_u8(simd_ptr.add(48)),
            );
            let lut_hi: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(simd_ptr.add(64)),
                vld1q_u8(simd_ptr.add(80)),
                vld1q_u8(simd_ptr.add(96)),
                vld1q_u8(simd_ptr.add(112)),
            );
            let c0_vec: uint8x16_t = vdupq_n_u8(cache.charset[0]);
            let v64: uint8x16_t = vdupq_n_u8(64);
            let v80: uint8x16_t = vdupq_n_u8(0x80);
            let c2_consts: (uint8x16_t, uint8x16_t) = (v64, v80);
            let mut d2_all: uint8x16_t = vdupq_n_u8(0);
            let mut pos: usize = 0;
            let mut out_len: usize = 0;
            while pos + 128 <= len {
                let chunk_end: usize = len.min(pos + 65536);
                let mut cur_pos: usize = pos;
                let mut cur_out: usize = out_len;
                let mut p_acc: uint8x16_t = vdupq_n_u8(0);
                let mut d2_acc: uint8x16_t = vdupq_n_u8(0);
                let mut min_nz: uint8x16_t = vdupq_n_u8(0xFF);
                while cur_pos + 128 <= chunk_end {
                    let s: *const u8 = in_ptr.add(cur_pos);
                    let r0: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s));
                    let r1: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(16)));
                    let r2: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(32)));
                    let r3: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(48)));
                    let r4: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(64)));
                    let r5: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(80)));
                    let r6: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(96)));
                    let r7: uint16x8_t = vreinterpretq_u16_u8(vld1q_u8(s.add(112)));
                    let a0_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r0, r1));
                    let a0_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r0, r1));
                    let b0_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r2, r3));
                    let b0_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r2, r3));
                    let a1_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r4, r5));
                    let a1_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r4, r5));
                    let b1_0: uint8x16_t = vreinterpretq_u8_u16(vuzp1q_u16(r6, r7));
                    let b1_1: uint8x16_t = vreinterpretq_u8_u16(vuzp2q_u16(r6, r7));
                    let p0: uint8x16_t = vorrq_u8(veorq_u8(a0_0, c0_vec), veorq_u8(b0_0, c0_vec));
                    let p1: uint8x16_t = vorrq_u8(veorq_u8(a1_0, c0_vec), veorq_u8(b1_0, c0_vec));
                    let c2_0: uint8x16_t = vuzp1q_u8(a0_1, b0_1);
                    let c3_0: uint8x16_t = vuzp2q_u8(a0_1, b0_1);
                    let c2_1: uint8x16_t = vuzp1q_u8(a1_1, b1_1);
                    let c3_1: uint8x16_t = vuzp2q_u8(a1_1, b1_1);
                    let d2_0: uint8x16_t = decode_c2(c2_0, c0_vec, lut_lo, lut_hi, c2_consts);
                    let d2_1: uint8x16_t = decode_c2(c2_1, c0_vec, lut_lo, lut_hi, c2_consts);
                    let a3: uint8x16_t = vorrq_u8(
                        vqtbl4q_u8(lut_lo, c3_0),
                        vqtbl4q_u8(lut_hi, vsubq_u8(c3_0, v64)),
                    );
                    let b3: uint8x16_t = vorrq_u8(
                        vqtbl4q_u8(lut_lo, c3_1),
                        vqtbl4q_u8(lut_hi, vsubq_u8(c3_1, v64)),
                    );
                    let dec0: uint8x16_t = vsliq_n_u8::<6>(a3, d2_0);
                    let dec1: uint8x16_t = vsliq_n_u8::<6>(b3, d2_1);
                    vst1q_u8(out_ptr.add(cur_out), dec0);
                    vst1q_u8(out_ptr.add(cur_out + 16), dec1);
                    p_acc = vorrq_u8(p_acc, vorrq_u8(p0, p1));
                    d2_acc = vorrq_u8(d2_acc, vorrq_u8(d2_0, d2_1));
                    min_nz = vminq_u8(min_nz, vminq_u8(vminq_u8(a3, b3), vminq_u8(dec0, dec1)));
                    cur_out += 32;
                    cur_pos += 128;
                }
                if (vmaxvq_u8(p_acc) | (vmaxvq_u8(d2_acc) & 0xFC)) != 0 || vminvq_u8(min_nz) == 0 {
                    break;
                }
                d2_all = vorrq_u8(d2_all, d2_acc);
                pos = cur_pos;
                out_len = cur_out;
            }
            while pos + 64 <= len {
                let ch: uint8x16x4_t = vld4q_u8(in_ptr.add(pos));
                let p_diff: uint8x16_t = vorrq_u8(veorq_u8(ch.0, c0_vec), veorq_u8(ch.1, c0_vec));
                let d2: uint8x16_t = decode_c2(ch.2, c0_vec, lut_lo, lut_hi, c2_consts);
                let r3: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(lut_lo, ch.3),
                    vqtbl4q_u8(lut_hi, vsubq_u8(ch.3, v64)),
                );
                let dec: uint8x16_t = vsliq_n_u8::<6>(r3, d2);
                if (vmaxvq_u8(p_diff) | (vmaxvq_u8(d2) & 0xFC)) != 0
                    || vminvq_u8(vminq_u8(r3, dec)) == 0
                {
                    break;
                }
                d2_all = vorrq_u8(d2_all, d2);
                vst1q_u8(out_ptr.add(out_len), dec);
                out_len += 16;
                pos += 64;
            }
            if pos < len && pos + 64 > len && (len & 3) == 0 {
                let tail_pos: usize = len - 64;
                let ch: uint8x16x4_t = vld4q_u8(in_ptr.add(tail_pos));
                let p_diff: uint8x16_t = vorrq_u8(veorq_u8(ch.0, c0_vec), veorq_u8(ch.1, c0_vec));
                let d2: uint8x16_t = decode_c2(ch.2, c0_vec, lut_lo, lut_hi, c2_consts);
                let r3: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(lut_lo, ch.3),
                    vqtbl4q_u8(lut_hi, vsubq_u8(ch.3, v64)),
                );
                let dec: uint8x16_t = vsliq_n_u8::<6>(r3, d2);
                if (vmaxvq_u8(p_diff) | (vmaxvq_u8(d2) & 0xFC)) == 0
                    && vminvq_u8(vminq_u8(r3, dec)) != 0
                {
                    d2_all = vorrq_u8(d2_all, d2);
                    vst1q_u8(out_ptr.add(tail_pos >> 2), dec);
                    out_len = len >> 2;
                    pos = len;
                }
            }
            (pos, out_len, (vmaxvq_u8(d2_all) & 0x02) << 6)
        }
    }

    /// Decodes a contiguous 64-byte ASCII charset (`charset[i] == c0 + i`) using baseline `x86_64` SSE2.
    ///
    /// # Arguments
    ///
    /// - `u8` - Base byte `charset[0]`.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 64`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "x86_64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn decode_sse2_contiguous(
        c0: u8,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        unsafe {
            let c0_vec: __m128i = _mm_set1_epi8(c0 as i8);
            let zero: __m128i = _mm_setzero_si128();
            let mask_lo16: __m128i = _mm_set1_epi32(0x0000_FFFF);
            let mask_00ff: __m128i = _mm_set1_epi16(0x00FF);
            let mask_fc: __m128i = _mm_set1_epi8(0xFCu8 as i8);
            let mask_c0: __m128i = _mm_set1_epi8(0xC0u8 as i8);
            let mask_02: __m128i = _mm_set1_epi8(0x02);
            let mut d2_all: __m128i = zero;
            let mut pos: usize = 0;
            let mut out_len: usize = 0;
            while pos + 64 <= len {
                let s: *const u8 = in_ptr.add(pos);
                let v0: __m128i = _mm_loadu_si128(s.cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(s.add(16).cast::<__m128i>());
                let v2: __m128i = _mm_loadu_si128(s.add(32).cast::<__m128i>());
                let v3: __m128i = _mm_loadu_si128(s.add(48).cast::<__m128i>());
                let any_hi: __m128i = _mm_or_si128(_mm_or_si128(v0, v1), _mm_or_si128(v2, v3));
                if _mm_movemask_epi8(any_hi) != 0 {
                    break;
                }
                let p_xor: __m128i = _mm_or_si128(
                    _mm_or_si128(_mm_xor_si128(v0, c0_vec), _mm_xor_si128(v1, c0_vec)),
                    _mm_or_si128(_mm_xor_si128(v2, c0_vec), _mm_xor_si128(v3, c0_vec)),
                );
                let p_err: __m128i = _mm_and_si128(p_xor, mask_lo16);
                let hi01: __m128i =
                    _mm_packs_epi32(_mm_srli_epi32::<16>(v0), _mm_srli_epi32::<16>(v1));
                let hi23: __m128i =
                    _mm_packs_epi32(_mm_srli_epi32::<16>(v2), _mm_srli_epi32::<16>(v3));
                let c2: __m128i = _mm_packus_epi16(
                    _mm_and_si128(hi01, mask_00ff),
                    _mm_and_si128(hi23, mask_00ff),
                );
                let c3: __m128i =
                    _mm_packus_epi16(_mm_srli_epi16::<8>(hi01), _mm_srli_epi16::<8>(hi23));
                let d2: __m128i = _mm_sub_epi8(c2, c0_vec);
                let d3: __m128i = _mm_sub_epi8(c3, c0_vec);
                let dec: __m128i =
                    _mm_or_si128(_mm_and_si128(_mm_slli_epi16::<6>(d2), mask_c0), d3);
                let err: __m128i = _mm_or_si128(
                    _mm_or_si128(p_err, _mm_cmpeq_epi8(dec, zero)),
                    _mm_or_si128(_mm_and_si128(d2, mask_fc), _mm_and_si128(d3, mask_c0)),
                );
                if _mm_movemask_epi8(_mm_cmpeq_epi8(err, zero)) != 0xFFFF {
                    break;
                }
                d2_all = _mm_or_si128(d2_all, d2);
                _mm_storeu_si128(out_ptr.add(out_len).cast::<__m128i>(), dec);
                out_len += 16;
                pos += 64;
            }
            let non_ascii: u8 =
                if _mm_movemask_epi8(_mm_slli_epi16::<6>(_mm_and_si128(d2_all, mask_02))) != 0 {
                    0x80
                } else {
                    0
                };
            (pos, out_len, non_ascii)
        }
    }

    /// Dispatches aarch64 NEON affine decoding between 1-exception and 2-exception specializations.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache with `fast_decode_ok == true`.
    /// - `*const u8` - Input encoded byte pointer.
    /// - `usize` - Total input byte length (`>= 64`).
    /// - `*mut u8` - Output decoded byte pointer with capacity `>= len >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn decode_neon_affine(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        if cache.exc1_ch == INVALID_DECODE_VAL {
            unsafe { Self::decode_neon_affine_impl::<false>(cache, in_ptr, len, out_ptr) }
        } else {
            unsafe { Self::decode_neon_affine_impl::<true>(cache, in_ptr, len, out_ptr) }
        }
    }

    /// Emits up to 3 decoded non-zero bytes from four charset symbol indices.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination decoded byte buffer.
    /// - `usize` - First symbol index.
    /// - `usize` - Second symbol index.
    /// - `usize` - Third symbol index.
    /// - `usize` - Fourth symbol index.
    #[inline(always)]
    fn push_decoded_group(decoded: &mut Vec<u8>, v0: usize, v1: usize, v2: usize, v3: usize) {
        let high_bits: usize = v0 | v1;
        let low_high: usize = (v2 >> 2) | (v3 >> 6);
        if (high_bits | low_high) == 0 {
            let b2: u8 = ((v2 << 6) | v3) as u8;
            if b2 != 0 {
                decoded.push(b2);
            }
            return;
        }
        let combined: usize = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        let b0: u8 = (combined >> 16) as u8;
        let b1: u8 = (combined >> 8) as u8;
        let b2: u8 = combined as u8;
        if b0 != 0 {
            decoded.push(b0);
        }
        if b1 != 0 {
            decoded.push(b1);
        }
        if b2 != 0 {
            decoded.push(b2);
        }
    }

    /// Ensures the thread-local 64-byte ASCII charset cache matches `charset_bytes`.
    ///
    /// # Arguments
    ///
    /// - `&mut AsciiCharsetCache` - Thread-local cache slot.
    /// - `&str` - Candidate 64-byte charset string.
    /// - `&[u8]` - Raw byte view of `charset` (length `CHARSET_LEN`).
    ///
    /// # Returns
    ///
    /// - `Option<Result<(), DecodeError>>` - `None` if non-ASCII, `Some(Err)` if invalid, `Some(Ok(()))` when cached.
    #[inline(always)]
    fn ensure_ascii_cache(
        cache: &mut AsciiCharsetCache,
        charset: &str,
        charset_bytes: &[u8],
    ) -> Option<Result<(), DecodeError>> {
        #[cfg(target_arch = "aarch64")]
        let cache_hit: bool = cache.valid
            && unsafe {
                let a: *const u8 = cache.charset.as_ptr();
                let b: *const u8 = charset_bytes.as_ptr();
                let d0: uint8x16_t = veorq_u8(vld1q_u8(a), vld1q_u8(b));
                let d1: uint8x16_t = veorq_u8(vld1q_u8(a.add(16)), vld1q_u8(b.add(16)));
                let d2: uint8x16_t = veorq_u8(vld1q_u8(a.add(32)), vld1q_u8(b.add(32)));
                let d3: uint8x16_t = veorq_u8(vld1q_u8(a.add(48)), vld1q_u8(b.add(48)));
                vmaxvq_u8(vorrq_u8(vorrq_u8(d0, d1), vorrq_u8(d2, d3))) == 0
            };
        #[cfg(target_arch = "x86_64")]
        let cache_hit: bool = cache.valid
            && unsafe {
                let a: *const u8 = cache.charset.as_ptr();
                let b: *const u8 = charset_bytes.as_ptr();
                let d0: __m128i = _mm_xor_si128(
                    _mm_loadu_si128(a.cast::<__m128i>()),
                    _mm_loadu_si128(b.cast::<__m128i>()),
                );
                let d1: __m128i = _mm_xor_si128(
                    _mm_loadu_si128(a.add(16).cast::<__m128i>()),
                    _mm_loadu_si128(b.add(16).cast::<__m128i>()),
                );
                let d2: __m128i = _mm_xor_si128(
                    _mm_loadu_si128(a.add(32).cast::<__m128i>()),
                    _mm_loadu_si128(b.add(32).cast::<__m128i>()),
                );
                let d3: __m128i = _mm_xor_si128(
                    _mm_loadu_si128(a.add(48).cast::<__m128i>()),
                    _mm_loadu_si128(b.add(48).cast::<__m128i>()),
                );
                let diff: __m128i = _mm_or_si128(_mm_or_si128(d0, d1), _mm_or_si128(d2, d3));
                _mm_movemask_epi8(_mm_cmpeq_epi8(diff, _mm_set1_epi8(0))) == 0xFFFF
            };
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let cache_hit: bool = cache.valid && cache.charset.as_slice() == charset_bytes;
        if !cache_hit {
            if !charset.is_ascii() {
                return None;
            }
            let Some(lut) = Charset::build_ascii_decode_lut_exact(charset_bytes) else {
                return Some(Err(DecodeError::CharsetError));
            };
            Charset::populate_ascii_cache(cache, charset_bytes, lut);
        }
        Some(Ok(()))
    }

    /// Decodes `bytes` into `decoded` (which must be empty with capacity `>= bytes.len() >> 2`) using a cached 64-byte ASCII charset.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache.
    /// - `&[u8]` - Encoded input bytes.
    /// - `&mut Vec<u8>` - Empty output buffer with capacity `>= bytes.len() >> 2`.
    #[inline(always)]
    fn decode_ascii_cached(cache: &AsciiCharsetCache, bytes: &[u8], decoded: &mut Vec<u8>) {
        let lut: &[u8; DECODE_LUT_LEN] = &cache.decode_lut;
        let c0: u8 = cache.charset[0];
        let c0_pair: u16 = u16::from_ne_bytes([c0, c0]);
        let mut pos: usize = 0;
        let len: usize = bytes.len();
        let in_ptr: *const u8 = bytes.as_ptr();
        let lut_ptr: *const u8 = lut.as_ptr();
        let out_ptr: *mut u8 = decoded.as_mut_ptr();
        let mut out_len: usize = 0;
        let mut ascii_or: u8 = 0;
        #[cfg(target_arch = "aarch64")]
        if len >= 64 && cache.compact_80_ok {
            let (c_pos, c_out, c_ascii): (usize, usize, u8) =
                unsafe { Self::decode_neon_compact80(cache, in_ptr, len, out_ptr) };
            pos = c_pos;
            out_len = c_out;
            ascii_or |= c_ascii;
        } else if len >= 64 && cache.fast_decode_ok {
            let (c_pos, c_out, c_ascii): (usize, usize, u8) =
                unsafe { Self::decode_neon_affine(cache, in_ptr, len, out_ptr) };
            pos = c_pos;
            out_len = c_out;
            ascii_or |= c_ascii;
        } else if len >= 64 {
            let (c_pos, c_out, c_ascii): (usize, usize, u8) = if cache.c2_contiguous {
                unsafe {
                    Self::decode_neon_general(
                        cache,
                        in_ptr,
                        len,
                        out_ptr,
                        Self::decode_c2_contig_neon,
                    )
                }
            } else {
                unsafe {
                    Self::decode_neon_general(cache, in_ptr, len, out_ptr, Self::decode_c2_lut_neon)
                }
            };
            pos = c_pos;
            out_len = c_out;
            ascii_or |= c_ascii;
        } else if len >= 32 && (len & 3) == 0 {
            unsafe {
                let c0_vec: uint8x8_t = vdup_n_u8(c0);
                let vfc: uint8x8_t = vdup_n_u8(0xFC);
                let vzero: uint8x8_t = vdup_n_u8(0);
                if cache.all_contiguous {
                    let mask_c0: uint8x8_t = vdup_n_u8(0xC0);
                    let chunk0: uint8x8x4_t = vld4_u8(in_ptr);
                    let p_diff0: uint8x8_t =
                        vorr_u8(veor_u8(chunk0.0, c0_vec), veor_u8(chunk0.1, c0_vec));
                    let d2_0: uint8x8_t = vsub_u8(chunk0.2, c0_vec);
                    let d3_0: uint8x8_t = vsub_u8(chunk0.3, c0_vec);
                    let dec0: uint8x8_t = vsli_n_u8::<6>(d3_0, d2_0);
                    let err0: uint8x8_t = vorr_u8(
                        vorr_u8(p_diff0, vand_u8(d2_0, vfc)),
                        vorr_u8(vand_u8(d3_0, mask_c0), vceq_u8(dec0, vzero)),
                    );
                    if vmaxv_u8(err0) == 0 {
                        vst1_u8(out_ptr, dec0);
                        ascii_or |= vmaxv_u8(dec0);
                        pos = 32;
                        out_len = 8;
                        if len > 32 {
                            let tail_pos: usize = len - 32;
                            let chunk1: uint8x8x4_t = vld4_u8(in_ptr.add(tail_pos));
                            let p_diff1: uint8x8_t =
                                vorr_u8(veor_u8(chunk1.0, c0_vec), veor_u8(chunk1.1, c0_vec));
                            let d2_1: uint8x8_t = vsub_u8(chunk1.2, c0_vec);
                            let d3_1: uint8x8_t = vsub_u8(chunk1.3, c0_vec);
                            let dec1: uint8x8_t = vsli_n_u8::<6>(d3_1, d2_1);
                            let err1: uint8x8_t = vorr_u8(
                                vorr_u8(p_diff1, vand_u8(d2_1, vfc)),
                                vorr_u8(vand_u8(d3_1, mask_c0), vceq_u8(dec1, vzero)),
                            );
                            if vmaxv_u8(err1) == 0 {
                                vst1_u8(out_ptr.add(tail_pos >> 2), dec1);
                                ascii_or |= vmaxv_u8(dec1);
                                pos = len;
                                out_len = len >> 2;
                            }
                        }
                    }
                } else if cache.compact_80_ok {
                    let base_ptr: *const u8 =
                        cache.simd_decode_lut.as_ptr().add(cache.min_ch as usize);
                    let lut64: uint8x16x4_t = uint8x16x4_t(
                        vld1q_u8(base_ptr),
                        vld1q_u8(base_ptr.add(16)),
                        vld1q_u8(base_ptr.add(32)),
                        vld1q_u8(base_ptr.add(48)),
                    );
                    let lut16: uint8x16_t = vld1q_u8(base_ptr.add(64));
                    let min_v: uint8x8_t = vdup_n_u8(cache.min_ch);
                    let min64_v: uint8x8_t = vdup_n_u8(cache.min_ch.wrapping_add(64));
                    let chunk0: uint8x8x4_t = vld4_u8(in_ptr);
                    let p_diff0: uint8x8_t =
                        vorr_u8(veor_u8(chunk0.0, c0_vec), veor_u8(chunk0.1, c0_vec));
                    let d2_0: uint8x8_t = vsub_u8(chunk0.2, c0_vec);
                    let v0: uint8x8_t = vqtbx1_u8(
                        vqtbl4_u8(lut64, vsub_u8(chunk0.3, min_v)),
                        lut16,
                        vsub_u8(chunk0.3, min64_v),
                    );
                    let dec0: uint8x8_t = vsli_n_u8::<6>(v0, d2_0);
                    if (vmaxv_u8(p_diff0) | (vmaxv_u8(d2_0) & 0xFC)) == 0
                        && vminv_u8(vmin_u8(v0, dec0)) != 0
                    {
                        vst1_u8(out_ptr, dec0);
                        ascii_or |= (vmaxv_u8(d2_0) & 0x02) << 6;
                        pos = 32;
                        out_len = 8;
                        if len > 32 {
                            let tail_pos: usize = len - 32;
                            let chunk1: uint8x8x4_t = vld4_u8(in_ptr.add(tail_pos));
                            let p_diff1: uint8x8_t =
                                vorr_u8(veor_u8(chunk1.0, c0_vec), veor_u8(chunk1.1, c0_vec));
                            let d2_1: uint8x8_t = vsub_u8(chunk1.2, c0_vec);
                            let v1: uint8x8_t = vqtbx1_u8(
                                vqtbl4_u8(lut64, vsub_u8(chunk1.3, min_v)),
                                lut16,
                                vsub_u8(chunk1.3, min64_v),
                            );
                            let dec1: uint8x8_t = vsli_n_u8::<6>(v1, d2_1);
                            if (vmaxv_u8(p_diff1) | (vmaxv_u8(d2_1) & 0xFC)) == 0
                                && vminv_u8(vmin_u8(v1, dec1)) != 0
                            {
                                vst1_u8(out_ptr.add(tail_pos >> 2), dec1);
                                ascii_or |= (vmaxv_u8(d2_1) & 0x02) << 6;
                                pos = len;
                                out_len = len >> 2;
                            }
                        }
                    }
                } else {
                    let simd_ptr: *const u8 = cache.simd_decode_lut.as_ptr();
                    let lut_lo: uint8x16x4_t = uint8x16x4_t(
                        vld1q_u8(simd_ptr),
                        vld1q_u8(simd_ptr.add(16)),
                        vld1q_u8(simd_ptr.add(32)),
                        vld1q_u8(simd_ptr.add(48)),
                    );
                    let lut_hi: uint8x16x4_t = uint8x16x4_t(
                        vld1q_u8(simd_ptr.add(64)),
                        vld1q_u8(simd_ptr.add(80)),
                        vld1q_u8(simd_ptr.add(96)),
                        vld1q_u8(simd_ptr.add(112)),
                    );
                    let v64: uint8x8_t = vdup_n_u8(64);
                    let v80: uint8x8_t = vdup_n_u8(0x80);
                    let mask63: uint8x8_t = vdup_n_u8(SIX_BIT_MASK);
                    let chunk0: uint8x8x4_t = vld4_u8(in_ptr);
                    let p_diff0: uint8x8_t =
                        vorr_u8(veor_u8(chunk0.0, c0_vec), veor_u8(chunk0.1, c0_vec));
                    let r2_0: uint8x8_t = vorr_u8(
                        vqtbl4_u8(lut_lo, chunk0.2),
                        vqtbl4_u8(lut_hi, vsub_u8(chunk0.2, v64)),
                    );
                    let r3_0: uint8x8_t = vorr_u8(
                        vqtbl4_u8(lut_lo, chunk0.3),
                        vqtbl4_u8(lut_hi, vsub_u8(chunk0.3, v64)),
                    );
                    let dec0: uint8x8_t = vorr_u8(vshl_n_u8(r2_0, 6), vand_u8(r3_0, mask63));
                    let err0: uint8x8_t = vorr_u8(
                        vorr_u8(p_diff0, vand_u8(veor_u8(r2_0, v80), vfc)),
                        vorr_u8(vbic_u8(v80, r3_0), vceq_u8(dec0, vzero)),
                    );
                    if vmaxv_u8(err0) == 0 {
                        vst1_u8(out_ptr, dec0);
                        ascii_or |= vmaxv_u8(dec0);
                        pos = 32;
                        out_len = 8;
                        if len > 32 {
                            let tail_pos: usize = len - 32;
                            let chunk1: uint8x8x4_t = vld4_u8(in_ptr.add(tail_pos));
                            let p_diff1: uint8x8_t =
                                vorr_u8(veor_u8(chunk1.0, c0_vec), veor_u8(chunk1.1, c0_vec));
                            let r2_1: uint8x8_t = vorr_u8(
                                vqtbl4_u8(lut_lo, chunk1.2),
                                vqtbl4_u8(lut_hi, vsub_u8(chunk1.2, v64)),
                            );
                            let r3_1: uint8x8_t = vorr_u8(
                                vqtbl4_u8(lut_lo, chunk1.3),
                                vqtbl4_u8(lut_hi, vsub_u8(chunk1.3, v64)),
                            );
                            let dec1: uint8x8_t =
                                vorr_u8(vshl_n_u8(r2_1, 6), vand_u8(r3_1, mask63));
                            let err1: uint8x8_t = vorr_u8(
                                vorr_u8(p_diff1, vand_u8(veor_u8(r2_1, v80), vfc)),
                                vorr_u8(vbic_u8(v80, r3_1), vceq_u8(dec1, vzero)),
                            );
                            if vmaxv_u8(err1) == 0 {
                                vst1_u8(out_ptr.add(tail_pos >> 2), dec1);
                                ascii_or |= vmaxv_u8(dec1);
                                pos = len;
                                out_len = len >> 2;
                            }
                        }
                    }
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "avx512vbmi", not(debug_assertions)))]
        if len >= 256 {
            let use_vbmi: bool = {
                #[cfg(target_feature = "avx512vbmi")]
                {
                    true
                }
                #[cfg(not(target_feature = "avx512vbmi"))]
                {
                    Self::has_x86_avx512vbmi()
                }
            };
            if use_vbmi {
                let (c_pos, c_out, c_ascii): (usize, usize, u8) =
                    unsafe { Self::decode_avx512vbmi(cache, in_ptr, len, out_ptr) };
                pos = c_pos;
                out_len = c_out;
                ascii_or |= c_ascii;
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
        if pos + 128 <= len {
            let use_avx2: bool = {
                #[cfg(target_feature = "avx2")]
                {
                    true
                }
                #[cfg(not(target_feature = "avx2"))]
                {
                    Self::has_x86_avx2()
                }
            };
            if use_avx2 {
                let (c_pos, c_out, c_ascii): (usize, usize, u8) = if cache.fast_decode_ok {
                    unsafe {
                        Self::decode_avx2_affine(
                            cache,
                            in_ptr.add(pos),
                            len - pos,
                            out_ptr.add(out_len),
                        )
                    }
                } else {
                    unsafe {
                        Self::decode_avx2(
                            cache.simd_decode_lut.as_ptr(),
                            cache.charset.as_ptr(),
                            in_ptr.add(pos),
                            len - pos,
                            out_ptr.add(out_len),
                        )
                    }
                };
                pos += c_pos;
                out_len += c_out;
                ascii_or |= c_ascii;
            }
        }
        #[cfg(target_arch = "x86_64")]
        if pos + 64 <= len && cache.all_contiguous {
            let (c_pos, c_out, c_ascii): (usize, usize, u8) = unsafe {
                Self::decode_sse2_contiguous(c0, in_ptr.add(pos), len - pos, out_ptr.add(out_len))
            };
            pos += c_pos;
            out_len += c_out;
            ascii_or |= c_ascii;
        }
        #[cfg(not(target_arch = "aarch64"))]
        while pos + 16 <= len {
            unsafe {
                let p0: u16 = in_ptr.add(pos).cast::<u16>().read_unaligned();
                let p1: u16 = in_ptr.add(pos + 4).cast::<u16>().read_unaligned();
                let p2: u16 = in_ptr.add(pos + 8).cast::<u16>().read_unaligned();
                let p3: u16 = in_ptr.add(pos + 12).cast::<u16>().read_unaligned();
                let diff01: u16 = (p0 ^ c0_pair) | (p1 ^ c0_pair);
                let diff23: u16 = (p2 ^ c0_pair) | (p3 ^ c0_pair);
                if (diff01 | diff23) != 0 {
                    break;
                }
                let a2: u8 = *lut_ptr.add(*in_ptr.add(pos + 2) as usize);
                let a3: u8 = *lut_ptr.add(*in_ptr.add(pos + 3) as usize);
                let b2: u8 = *lut_ptr.add(*in_ptr.add(pos + 6) as usize);
                let b3: u8 = *lut_ptr.add(*in_ptr.add(pos + 7) as usize);
                let c2: u8 = *lut_ptr.add(*in_ptr.add(pos + 10) as usize);
                let c3: u8 = *lut_ptr.add(*in_ptr.add(pos + 11) as usize);
                let d2: u8 = *lut_ptr.add(*in_ptr.add(pos + 14) as usize);
                let d3: u8 = *lut_ptr.add(*in_ptr.add(pos + 15) as usize);
                let ab2: u8 = a2 | b2;
                let cd2: u8 = c2 | d2;
                let ab3: u8 = a3 | b3;
                let cd3: u8 = c3 | d3;
                let hi2: u8 = (ab2 | cd2) >> 2;
                let hi3: u8 = (ab3 | cd3) & !SIX_BIT_MASK;
                if (hi2 | hi3) != 0 {
                    break;
                }
                let r0: u8 = (a2 << 6) | a3;
                let r1: u8 = (b2 << 6) | b3;
                let r2: u8 = (c2 << 6) | c3;
                let r3: u8 = (d2 << 6) | d3;
                if r0 != 0 && r1 != 0 && r2 != 0 && r3 != 0 {
                    let or01: u8 = r0 | r1;
                    let or23: u8 = r2 | r3;
                    ascii_or |= or01 | or23;
                    out_ptr
                        .add(out_len)
                        .cast::<u32>()
                        .write_unaligned(u32::from_ne_bytes([r0, r1, r2, r3]));
                    out_len += 4;
                    pos += 16;
                    continue;
                }
            }
            break;
        }
        while pos + 4 <= len {
            unsafe {
                let p0: u16 = in_ptr.add(pos).cast::<u16>().read_unaligned();
                if p0 != c0_pair {
                    break;
                }
                let v2: u8 = *lut_ptr.add(*in_ptr.add(pos + 2) as usize);
                let v3: u8 = *lut_ptr.add(*in_ptr.add(pos + 3) as usize);
                if ((v2 >> 2) | (v3 & !SIX_BIT_MASK)) != 0 {
                    break;
                }
                let byte_out: u8 = (v2 << 6) | v3;
                ascii_or |= byte_out;
                *out_ptr.add(out_len) = byte_out;
                out_len += usize::from(byte_out != 0);
                pos += 4;
            }
        }
        unsafe {
            decoded.set_len(out_len);
        }
        if pos == len && (ascii_or & 0x80) == 0 {
            return;
        }
        let mut group: [usize; 4] = [0usize; 4];
        let mut group_len: usize = 0;
        for &byte in &bytes[pos..] {
            let val: u8 = lut[byte as usize];
            if val != INVALID_DECODE_VAL {
                group[group_len] = val as usize;
                group_len += 1;
                if group_len == 4 {
                    Self::push_decoded_group(decoded, group[0], group[1], group[2], group[3]);
                    group_len = 0;
                }
            }
        }
        if from_utf8(decoded).is_err() {
            decoded.clear();
        }
    }

    /// Looks up a Unicode scalar value in the 128-slot open-addressed decode table.
    ///
    /// # Arguments
    ///
    /// - `&[(u32, u32); UNICODE_HASH_SLOTS]` - Precomputed Unicode scalar-to-position table.
    /// - `u32` - Unicode scalar value to locate.
    ///
    /// # Returns
    ///
    /// - `u32` - Symbol index in `0..64`, or `UNICODE_EMPTY_SLOT` if absent.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn lookup_unicode_scalar(table: &[(u32, u32); UNICODE_HASH_SLOTS], key: u32) -> u32 {
        let mut slot: usize =
            (key.wrapping_mul(UNICODE_HASH_MULT) >> 25) as usize & UNICODE_HASH_MASK;
        loop {
            let entry: (u32, u32) = unsafe { *table.get_unchecked(slot) };
            if entry.1 == UNICODE_EMPTY_SLOT {
                return UNICODE_EMPTY_SLOT;
            }
            if entry.0 == key {
                return entry.1;
            }
            slot = (slot + 1) & UNICODE_HASH_MASK;
        }
    }

    /// Decodes 64 single-prefix UTF-8 tail bytes into 16 output bytes using NEON `vuzp` + `vqtbl4q_u8`.
    ///
    /// # Arguments
    ///
    /// - `[uint8x16_t; 4]` - Four 16-byte vectors of trailing UTF-8 bytes from 64 consecutive characters.
    /// - `uint8x16_t` - Non-zero lanes flagging any UTF-8 prefix mismatch across the 64 characters.
    /// - `uint8x16_t` - Broadcast expected trailing byte of `charset[0]`.
    /// - `uint8x16x4_t` - 64-byte NEON lookup table from `single_prefix_tail_lut`.
    ///
    /// # Returns
    ///
    /// - `Option<uint8x16_t>` - 16 decoded non-zero output bytes, or `None` on any invalid/special symbol.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn neon_decode_single_prefix_tails_16(
        m: [uint8x16_t; 4],
        pre_err: uint8x16_t,
        v_c0_last: uint8x16_t,
        tbl: uint8x16x4_t,
    ) -> Option<uint8x16_t> {
        unsafe {
            let p0: uint8x16_t = vuzp1q_u8(m[0], m[1]);
            let q0: uint8x16_t = vuzp2q_u8(m[0], m[1]);
            let p1: uint8x16_t = vuzp1q_u8(m[2], m[3]);
            let q1: uint8x16_t = vuzp2q_u8(m[2], m[3]);
            let t0: uint8x16_t = vuzp1q_u8(p0, p1);
            let t2: uint8x16_t = vuzp2q_u8(p0, p1);
            let t1: uint8x16_t = vuzp1q_u8(q0, q1);
            let t3: uint8x16_t = vuzp2q_u8(q0, q1);
            let v_c0_mask: uint8x16_t = vdupq_n_u8(0xC0);
            let v_80: uint8x16_t = vdupq_n_u8(0x80);
            let v_3f: uint8x16_t = vdupq_n_u8(SIX_BIT_MASK);
            let c0_err: uint8x16_t = vorrq_u8(veorq_u8(t0, v_c0_last), veorq_u8(t1, v_c0_last));
            let cont_err: uint8x16_t = vorrq_u8(
                veorq_u8(vandq_u8(t2, v_c0_mask), v_80),
                veorq_u8(vandq_u8(t3, v_c0_mask), v_80),
            );
            let v2: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(t2, v_3f));
            let v3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(t3, v_3f));
            let sym_err: uint8x16_t = vorrq_u8(vshrq_n_u8::<2>(v2), vshrq_n_u8::<6>(v3));
            let any_err: uint8x16_t =
                vorrq_u8(vorrq_u8(pre_err, c0_err), vorrq_u8(cont_err, sym_err));
            let out_v: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v2), v3);
            if vmaxvq_u8(any_err) != 0 || vminvq_u8(out_v) == 0 {
                return None;
            }
            Some(out_v)
        }
    }

    /// Decodes 64 dual-prefix UTF-8 tail bytes into 16 output bytes using NEON `vuzp`, `vqtbl4q_u8`, and `vbslq_u8`.
    ///
    /// # Arguments
    ///
    /// - `[uint8x16_t; 4]` - Four 16-byte vectors of trailing UTF-8 bytes from 64 consecutive characters.
    /// - `[uint8x16_t; 4]` - Four 16-byte masks (`0xFF` = prefix B, `0x00` = prefix A) for those 64 characters.
    /// - `uint8x16_t` - Non-zero lanes flagging any character whose prefix matched neither A nor B.
    /// - `uint8x16_t` - Broadcast expected trailing byte of `charset[0]` (always prefix A).
    /// - `(uint8x16x4_t, uint8x16x4_t)` - `(tbl_a, tbl_b)` 64-byte NEON tail LUTs.
    ///
    /// # Returns
    ///
    /// - `Option<uint8x16_t>` - 16 decoded non-zero output bytes, or `None` on any invalid/special symbol.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    unsafe fn neon_decode_dual_prefix_tails_16(
        m: [uint8x16_t; 4],
        is_b: [uint8x16_t; 4],
        pre_err: uint8x16_t,
        v_c0_last: uint8x16_t,
        tbls: (uint8x16x4_t, uint8x16x4_t),
    ) -> Option<uint8x16_t> {
        unsafe {
            let (tbl_a, tbl_b): (uint8x16x4_t, uint8x16x4_t) = tbls;
            let p0: uint8x16_t = vuzp1q_u8(m[0], m[1]);
            let q0: uint8x16_t = vuzp2q_u8(m[0], m[1]);
            let p1: uint8x16_t = vuzp1q_u8(m[2], m[3]);
            let q1: uint8x16_t = vuzp2q_u8(m[2], m[3]);
            let t0: uint8x16_t = vuzp1q_u8(p0, p1);
            let t2: uint8x16_t = vuzp2q_u8(p0, p1);
            let t1: uint8x16_t = vuzp1q_u8(q0, q1);
            let t3: uint8x16_t = vuzp2q_u8(q0, q1);
            let bp0: uint8x16_t = vuzp1q_u8(is_b[0], is_b[1]);
            let bq0: uint8x16_t = vuzp2q_u8(is_b[0], is_b[1]);
            let bp1: uint8x16_t = vuzp1q_u8(is_b[2], is_b[3]);
            let bq1: uint8x16_t = vuzp2q_u8(is_b[2], is_b[3]);
            let b0: uint8x16_t = vuzp1q_u8(bp0, bp1);
            let b2: uint8x16_t = vuzp2q_u8(bp0, bp1);
            let b1: uint8x16_t = vuzp1q_u8(bq0, bq1);
            let b3: uint8x16_t = vuzp2q_u8(bq0, bq1);
            let v_c0_mask: uint8x16_t = vdupq_n_u8(0xC0);
            let v_80: uint8x16_t = vdupq_n_u8(0x80);
            let v_3f: uint8x16_t = vdupq_n_u8(SIX_BIT_MASK);
            let c0_err: uint8x16_t = vorrq_u8(
                vorrq_u8(veorq_u8(t0, v_c0_last), veorq_u8(t1, v_c0_last)),
                vorrq_u8(b0, b1),
            );
            let cont_err: uint8x16_t = vorrq_u8(
                veorq_u8(vandq_u8(t2, v_c0_mask), v_80),
                veorq_u8(vandq_u8(t3, v_c0_mask), v_80),
            );
            let idx2: uint8x16_t = vandq_u8(t2, v_3f);
            let idx3: uint8x16_t = vandq_u8(t3, v_3f);
            let v2: uint8x16_t = vbslq_u8(b2, vqtbl4q_u8(tbl_b, idx2), vqtbl4q_u8(tbl_a, idx2));
            let v3: uint8x16_t = vbslq_u8(b3, vqtbl4q_u8(tbl_b, idx3), vqtbl4q_u8(tbl_a, idx3));
            let sym_err: uint8x16_t = vorrq_u8(vshrq_n_u8::<2>(v2), vshrq_n_u8::<6>(v3));
            let any_err: uint8x16_t =
                vorrq_u8(vorrq_u8(pre_err, c0_err), vorrq_u8(cont_err, sym_err));
            let out_v: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v2), v3);
            if vmaxvq_u8(any_err) != 0 || vminvq_u8(out_v) == 0 {
                return None;
            }
            Some(out_v)
        }
    }

    /// Vectorized 16-bytes-out NEON decoder for uniform dual-prefix Unicode charsets (`w = 2, 3, 4`).
    ///
    /// # Arguments
    ///
    /// - `&UnicodeCharsetCache` - Populated dual-prefix uniform Unicode charset cache.
    /// - `*const u8` - Input UTF-8 byte pointer.
    /// - `usize` - Total input byte length.
    /// - `*mut u8` - Output decoded byte pointer.
    /// - `usize` - Uniform UTF-8 width (`2`, `3`, or `4`).
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_input_bytes, written_output_bytes, ascii_or_flag)`.
    #[cfg(target_arch = "aarch64")]
    #[inline]
    unsafe fn decode_unicode_dual_prefix_neon(
        cache: &UnicodeCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
        w: usize,
    ) -> (usize, usize, u8) {
        unsafe {
            let la: *const u8 = cache.dual_prefix_tail_lut_a.as_ptr();
            let lb: *const u8 = cache.dual_prefix_tail_lut_b.as_ptr();
            let tbl_a: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(la),
                vld1q_u8(la.add(16)),
                vld1q_u8(la.add(32)),
                vld1q_u8(la.add(48)),
            );
            let tbl_b: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(lb),
                vld1q_u8(lb.add(16)),
                vld1q_u8(lb.add(32)),
                vld1q_u8(lb.add(48)),
            );
            let pa: [u8; 4] = cache.utf8_bufs[0];
            let pb: [u8; 4] = cache.dual_prefix_b;
            let va0: uint8x16_t = vdupq_n_u8(pa[0]);
            let va1: uint8x16_t = vdupq_n_u8(pa[1]);
            let va2: uint8x16_t = vdupq_n_u8(pa[2]);
            let vb0: uint8x16_t = vdupq_n_u8(pb[0]);
            let vb1: uint8x16_t = vdupq_n_u8(pb[1]);
            let vb2: uint8x16_t = vdupq_n_u8(pb[2]);
            let vc0: uint8x16_t = vdupq_n_u8(pa[w - 1]);
            let mut ascii_vec: uint8x16_t = vdupq_n_u8(0);
            let mut pos: usize = 0;
            let mut out_len: usize = 0;
            if w == 3 {
                if pa[0] == pb[0] {
                    while pos + 192 <= len {
                        let p: *const u8 = in_ptr.add(pos);
                        let r0: uint8x16x3_t = vld3q_u8(p);
                        let r1: uint8x16x3_t = vld3q_u8(p.add(48));
                        let r2: uint8x16x3_t = vld3q_u8(p.add(96));
                        let r3: uint8x16x3_t = vld3q_u8(p.add(144));
                        let e0: uint8x16_t = vorrq_u8(
                            vorrq_u8(veorq_u8(r0.0, va0), veorq_u8(r1.0, va0)),
                            vorrq_u8(veorq_u8(r2.0, va0), veorq_u8(r3.0, va0)),
                        );
                        let a0: uint8x16_t = vceqq_u8(r0.1, va1);
                        let b0: uint8x16_t = vceqq_u8(r0.1, vb1);
                        let a1: uint8x16_t = vceqq_u8(r1.1, va1);
                        let b1: uint8x16_t = vceqq_u8(r1.1, vb1);
                        let a2: uint8x16_t = vceqq_u8(r2.1, va1);
                        let b2: uint8x16_t = vceqq_u8(r2.1, vb1);
                        let a3: uint8x16_t = vceqq_u8(r3.1, va1);
                        let b3: uint8x16_t = vceqq_u8(r3.1, vb1);
                        let ok1: uint8x16_t = vandq_u8(
                            vandq_u8(vorrq_u8(a0, b0), vorrq_u8(a1, b1)),
                            vandq_u8(vorrq_u8(a2, b2), vorrq_u8(a3, b3)),
                        );
                        let Some(out_v) = Self::neon_decode_dual_prefix_tails_16(
                            [r0.2, r1.2, r2.2, r3.2],
                            [b0, b1, b2, b3],
                            vorrq_u8(e0, vmvnq_u8(ok1)),
                            vc0,
                            (tbl_a, tbl_b),
                        ) else {
                            break;
                        };
                        ascii_vec = vorrq_u8(ascii_vec, out_v);
                        vst1q_u8(out_ptr.add(out_len), out_v);
                        out_len += 16;
                        pos += 192;
                    }
                } else {
                    while pos + 192 <= len {
                        let p: *const u8 = in_ptr.add(pos);
                        let r0: uint8x16x3_t = vld3q_u8(p);
                        let r1: uint8x16x3_t = vld3q_u8(p.add(48));
                        let r2: uint8x16x3_t = vld3q_u8(p.add(96));
                        let r3: uint8x16x3_t = vld3q_u8(p.add(144));
                        let a0: uint8x16_t = vandq_u8(vceqq_u8(r0.0, va0), vceqq_u8(r0.1, va1));
                        let b0: uint8x16_t = vandq_u8(vceqq_u8(r0.0, vb0), vceqq_u8(r0.1, vb1));
                        let a1: uint8x16_t = vandq_u8(vceqq_u8(r1.0, va0), vceqq_u8(r1.1, va1));
                        let b1: uint8x16_t = vandq_u8(vceqq_u8(r1.0, vb0), vceqq_u8(r1.1, vb1));
                        let a2: uint8x16_t = vandq_u8(vceqq_u8(r2.0, va0), vceqq_u8(r2.1, va1));
                        let b2: uint8x16_t = vandq_u8(vceqq_u8(r2.0, vb0), vceqq_u8(r2.1, vb1));
                        let a3: uint8x16_t = vandq_u8(vceqq_u8(r3.0, va0), vceqq_u8(r3.1, va1));
                        let b3: uint8x16_t = vandq_u8(vceqq_u8(r3.0, vb0), vceqq_u8(r3.1, vb1));
                        let ok_all: uint8x16_t = vandq_u8(
                            vandq_u8(vorrq_u8(a0, b0), vorrq_u8(a1, b1)),
                            vandq_u8(vorrq_u8(a2, b2), vorrq_u8(a3, b3)),
                        );
                        let Some(out_v) = Self::neon_decode_dual_prefix_tails_16(
                            [r0.2, r1.2, r2.2, r3.2],
                            [b0, b1, b2, b3],
                            vmvnq_u8(ok_all),
                            vc0,
                            (tbl_a, tbl_b),
                        ) else {
                            break;
                        };
                        ascii_vec = vorrq_u8(ascii_vec, out_v);
                        vst1q_u8(out_ptr.add(out_len), out_v);
                        out_len += 16;
                        pos += 192;
                    }
                }
            } else if w == 2 {
                while pos + 128 <= len {
                    let p: *const u8 = in_ptr.add(pos);
                    let r0: uint8x16x2_t = vld2q_u8(p);
                    let r1: uint8x16x2_t = vld2q_u8(p.add(32));
                    let r2: uint8x16x2_t = vld2q_u8(p.add(64));
                    let r3: uint8x16x2_t = vld2q_u8(p.add(96));
                    let a0: uint8x16_t = vceqq_u8(r0.0, va0);
                    let b0: uint8x16_t = vceqq_u8(r0.0, vb0);
                    let a1: uint8x16_t = vceqq_u8(r1.0, va0);
                    let b1: uint8x16_t = vceqq_u8(r1.0, vb0);
                    let a2: uint8x16_t = vceqq_u8(r2.0, va0);
                    let b2: uint8x16_t = vceqq_u8(r2.0, vb0);
                    let a3: uint8x16_t = vceqq_u8(r3.0, va0);
                    let b3: uint8x16_t = vceqq_u8(r3.0, vb0);
                    let ok_all: uint8x16_t = vandq_u8(
                        vandq_u8(vorrq_u8(a0, b0), vorrq_u8(a1, b1)),
                        vandq_u8(vorrq_u8(a2, b2), vorrq_u8(a3, b3)),
                    );
                    let Some(out_v) = Self::neon_decode_dual_prefix_tails_16(
                        [r0.1, r1.1, r2.1, r3.1],
                        [b0, b1, b2, b3],
                        vmvnq_u8(ok_all),
                        vc0,
                        (tbl_a, tbl_b),
                    ) else {
                        break;
                    };
                    ascii_vec = vorrq_u8(ascii_vec, out_v);
                    vst1q_u8(out_ptr.add(out_len), out_v);
                    out_len += 16;
                    pos += 128;
                }
            } else {
                while pos + 256 <= len {
                    let p: *const u8 = in_ptr.add(pos);
                    let r0: uint8x16x4_t = vld4q_u8(p);
                    let r1: uint8x16x4_t = vld4q_u8(p.add(64));
                    let r2: uint8x16x4_t = vld4q_u8(p.add(128));
                    let r3: uint8x16x4_t = vld4q_u8(p.add(192));
                    let a0: uint8x16_t = vandq_u8(
                        vandq_u8(vceqq_u8(r0.0, va0), vceqq_u8(r0.1, va1)),
                        vceqq_u8(r0.2, va2),
                    );
                    let b0: uint8x16_t = vandq_u8(
                        vandq_u8(vceqq_u8(r0.0, vb0), vceqq_u8(r0.1, vb1)),
                        vceqq_u8(r0.2, vb2),
                    );
                    let a1: uint8x16_t = vandq_u8(
                        vandq_u8(vceqq_u8(r1.0, va0), vceqq_u8(r1.1, va1)),
                        vceqq_u8(r1.2, va2),
                    );
                    let b1: uint8x16_t = vandq_u8(
                        vandq_u8(vceqq_u8(r1.0, vb0), vceqq_u8(r1.1, vb1)),
                        vceqq_u8(r1.2, vb2),
                    );
                    let a2: uint8x16_t = vandq_u8(
                        vandq_u8(vceqq_u8(r2.0, va0), vceqq_u8(r2.1, va1)),
                        vceqq_u8(r2.2, va2),
                    );
                    let b2: uint8x16_t = vandq_u8(
                        vandq_u8(vceqq_u8(r2.0, vb0), vceqq_u8(r2.1, vb1)),
                        vceqq_u8(r2.2, vb2),
                    );
                    let a3: uint8x16_t = vandq_u8(
                        vandq_u8(vceqq_u8(r3.0, va0), vceqq_u8(r3.1, va1)),
                        vceqq_u8(r3.2, va2),
                    );
                    let b3: uint8x16_t = vandq_u8(
                        vandq_u8(vceqq_u8(r3.0, vb0), vceqq_u8(r3.1, vb1)),
                        vceqq_u8(r3.2, vb2),
                    );
                    let ok_all: uint8x16_t = vandq_u8(
                        vandq_u8(vorrq_u8(a0, b0), vorrq_u8(a1, b1)),
                        vandq_u8(vorrq_u8(a2, b2), vorrq_u8(a3, b3)),
                    );
                    let Some(out_v) = Self::neon_decode_dual_prefix_tails_16(
                        [r0.3, r1.3, r2.3, r3.3],
                        [b0, b1, b2, b3],
                        vmvnq_u8(ok_all),
                        vc0,
                        (tbl_a, tbl_b),
                    ) else {
                        break;
                    };
                    ascii_vec = vorrq_u8(ascii_vec, out_v);
                    vst1q_u8(out_ptr.add(out_len), out_v);
                    out_len += 16;
                    pos += 256;
                }
            }
            (pos, out_len, vmaxvq_u8(ascii_vec))
        }
    }

    /// Matches a raw packed UTF-8 pattern against the 4 valid `c2` charset symbols without hashing.
    ///
    /// # Arguments
    ///
    /// - `&[u32; 4]` - Raw packed UTF-8 bytes of `charset[0..4]`.
    /// - `u32` - Candidate raw packed UTF-8 bytes.
    ///
    /// # Returns
    ///
    /// - `u32` - Matched index in `0..4`, or `UNICODE_EMPTY_SLOT` if absent.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn match_c2_raw(c2_pats: &[u32; 4], raw: u32) -> u32 {
        if raw == c2_pats[0] {
            0
        } else if raw == c2_pats[1] {
            1
        } else if raw == c2_pats[2] {
            2
        } else if raw == c2_pats[3] {
            3
        } else {
            UNICODE_EMPTY_SLOT
        }
    }

    /// Decodes a uniform-width (`2`, `3`, or `4` bytes/char) Unicode-encoded stream prefix directly into `decoded`.
    ///
    /// Uses a direct 64-byte tail LUT with 4-way unrolled word validation when all 64 symbols share
    /// the same UTF-8 prefix bytes, and raw-UTF8 byte hashing with zero-hash `c2` matching otherwise.
    ///
    /// # Arguments
    ///
    /// - `&UnicodeCharsetCache` - Populated uniform-width Unicode charset cache.
    /// - `&[u8]` - Full UTF-8 encoded input bytes.
    /// - `&mut Vec<u8>` - Empty output buffer with capacity `>= bytes.len() / (4 * width)`.
    ///
    /// # Returns
    ///
    /// - `(usize, u8)` - `(consumed_input_bytes, ascii_or_flag)`.
    #[inline]
    fn decode_unicode_uniform(
        cache: &UnicodeCharsetCache,
        bytes: &[u8],
        decoded: &mut Vec<u8>,
    ) -> (usize, u8) {
        let w: usize = cache.uniform_char_len as usize;
        let len: usize = bytes.len();
        let in_ptr: *const u8 = bytes.as_ptr();
        let out_ptr: *mut u8 = decoded.as_mut_ptr();
        let mut pos: usize = 0;
        let mut out_len: usize = 0;
        let mut ascii_or: u8 = 0;
        if cache.uniform_single_prefix {
            let tail_lut: *const u8 = cache.single_prefix_tail_lut.as_ptr();
            let c0: [u8; 4] = cache.utf8_bufs[0];
            if w == 3 {
                #[cfg(target_arch = "aarch64")]
                if len >= 192 {
                    unsafe {
                        let tbl: uint8x16x4_t = uint8x16x4_t(
                            vld1q_u8(tail_lut),
                            vld1q_u8(tail_lut.add(16)),
                            vld1q_u8(tail_lut.add(32)),
                            vld1q_u8(tail_lut.add(48)),
                        );
                        let vp0: uint8x16_t = vdupq_n_u8(c0[0]);
                        let vp1: uint8x16_t = vdupq_n_u8(c0[1]);
                        let vc0: uint8x16_t = vdupq_n_u8(c0[2]);
                        let mut ascii_vec: uint8x16_t = vdupq_n_u8(0);
                        while pos + 192 <= len {
                            let p: *const u8 = in_ptr.add(pos);
                            let r0: uint8x16x3_t = vld3q_u8(p);
                            let r1: uint8x16x3_t = vld3q_u8(p.add(48));
                            let r2: uint8x16x3_t = vld3q_u8(p.add(96));
                            let r3: uint8x16x3_t = vld3q_u8(p.add(144));
                            let e0: uint8x16_t = vorrq_u8(
                                vorrq_u8(veorq_u8(r0.0, vp0), veorq_u8(r1.0, vp0)),
                                vorrq_u8(veorq_u8(r2.0, vp0), veorq_u8(r3.0, vp0)),
                            );
                            let e1: uint8x16_t = vorrq_u8(
                                vorrq_u8(veorq_u8(r0.1, vp1), veorq_u8(r1.1, vp1)),
                                vorrq_u8(veorq_u8(r2.1, vp1), veorq_u8(r3.1, vp1)),
                            );
                            let Some(out_v) = Self::neon_decode_single_prefix_tails_16(
                                [r0.2, r1.2, r2.2, r3.2],
                                vorrq_u8(e0, e1),
                                vc0,
                                tbl,
                            ) else {
                                break;
                            };
                            ascii_vec = vorrq_u8(ascii_vec, out_v);
                            vst1q_u8(out_ptr.add(out_len), out_v);
                            out_len += 16;
                            pos += 192;
                        }
                        ascii_or |= vmaxvq_u8(ascii_vec);
                    }
                }
                let expect_lo: u64 =
                    u64::from_le_bytes([c0[0], c0[1], c0[2], c0[0], c0[1], c0[2], c0[0], c0[1]]);
                let mask_hi: u32 = u32::from_le_bytes([0xC0, 0xFF, 0xFF, 0xC0]);
                let expect_hi: u32 = u32::from_le_bytes([0x80, c0[0], c0[1], 0x80]);
                while pos + 48 <= len {
                    unsafe {
                        let p: *const u8 = in_ptr.add(pos);
                        let l0: u64 = u64::from_le(p.cast::<u64>().read_unaligned());
                        let h0: u32 = u32::from_le(p.add(8).cast::<u32>().read_unaligned());
                        let l1: u64 = u64::from_le(p.add(12).cast::<u64>().read_unaligned());
                        let h1: u32 = u32::from_le(p.add(20).cast::<u32>().read_unaligned());
                        let l2: u64 = u64::from_le(p.add(24).cast::<u64>().read_unaligned());
                        let h2: u32 = u32::from_le(p.add(32).cast::<u32>().read_unaligned());
                        let l3: u64 = u64::from_le(p.add(36).cast::<u64>().read_unaligned());
                        let h3: u32 = u32::from_le(p.add(44).cast::<u32>().read_unaligned());
                        let bad_lo: u64 = ((l0 ^ expect_lo) | (l1 ^ expect_lo))
                            | ((l2 ^ expect_lo) | (l3 ^ expect_lo));
                        let bad_hi: u32 = (((h0 & mask_hi) ^ expect_hi)
                            | ((h1 & mask_hi) ^ expect_hi))
                            | (((h2 & mask_hi) ^ expect_hi) | ((h3 & mask_hi) ^ expect_hi));
                        if (bad_lo | u64::from(bad_hi)) != 0 {
                            break;
                        }
                        let a2: u8 = *tail_lut.add((h0 & 0x3F) as usize);
                        let a3: u8 = *tail_lut.add(((h0 >> 24) & 0x3F) as usize);
                        let b2: u8 = *tail_lut.add((h1 & 0x3F) as usize);
                        let b3: u8 = *tail_lut.add(((h1 >> 24) & 0x3F) as usize);
                        let c2: u8 = *tail_lut.add((h2 & 0x3F) as usize);
                        let c3: u8 = *tail_lut.add(((h2 >> 24) & 0x3F) as usize);
                        let d2: u8 = *tail_lut.add((h3 & 0x3F) as usize);
                        let d3: u8 = *tail_lut.add(((h3 >> 24) & 0x3F) as usize);
                        let hi2: u8 = ((a2 | b2) | (c2 | d2)) >> 2;
                        let hi3: u8 = ((a3 | b3) | (c3 | d3)) >> 6;
                        if (hi2 | hi3) != 0 {
                            break;
                        }
                        let r0: u8 = (a2 << 6) | a3;
                        let r1: u8 = (b2 << 6) | b3;
                        let r2: u8 = (c2 << 6) | c3;
                        let r3: u8 = (d2 << 6) | d3;
                        if (r0 == 0 || r1 == 0) || (r2 == 0 || r3 == 0) {
                            break;
                        }
                        ascii_or |= (r0 | r1) | (r2 | r3);
                        out_ptr
                            .add(out_len)
                            .cast::<u32>()
                            .write_unaligned(u32::from_ne_bytes([r0, r1, r2, r3]));
                        out_len += 4;
                        pos += 48;
                    }
                }
                while pos + 12 <= len {
                    unsafe {
                        let p: *const u8 = in_ptr.add(pos);
                        let l0: u64 = u64::from_le(p.cast::<u64>().read_unaligned());
                        let h0: u32 = u32::from_le(p.add(8).cast::<u32>().read_unaligned());
                        if l0 != expect_lo || (h0 & mask_hi) != expect_hi {
                            break;
                        }
                        let v2: u8 = *tail_lut.add((h0 & 0x3F) as usize);
                        let v3: u8 = *tail_lut.add(((h0 >> 24) & 0x3F) as usize);
                        if ((v2 >> 2) | (v3 >> 6)) != 0 {
                            break;
                        }
                        let b: u8 = (v2 << 6) | v3;
                        if b == 0 {
                            break;
                        }
                        ascii_or |= b;
                        *out_ptr.add(out_len) = b;
                        out_len += 1;
                        pos += 12;
                    }
                }
            } else if w == 2 {
                #[cfg(target_arch = "aarch64")]
                if len >= 128 {
                    unsafe {
                        let tbl: uint8x16x4_t = uint8x16x4_t(
                            vld1q_u8(tail_lut),
                            vld1q_u8(tail_lut.add(16)),
                            vld1q_u8(tail_lut.add(32)),
                            vld1q_u8(tail_lut.add(48)),
                        );
                        let vp0: uint8x16_t = vdupq_n_u8(c0[0]);
                        let vc0: uint8x16_t = vdupq_n_u8(c0[1]);
                        let mut ascii_vec: uint8x16_t = vdupq_n_u8(0);
                        while pos + 128 <= len {
                            let p: *const u8 = in_ptr.add(pos);
                            let r0: uint8x16x2_t = vld2q_u8(p);
                            let r1: uint8x16x2_t = vld2q_u8(p.add(32));
                            let r2: uint8x16x2_t = vld2q_u8(p.add(64));
                            let r3: uint8x16x2_t = vld2q_u8(p.add(96));
                            let pre_err: uint8x16_t = vorrq_u8(
                                vorrq_u8(veorq_u8(r0.0, vp0), veorq_u8(r1.0, vp0)),
                                vorrq_u8(veorq_u8(r2.0, vp0), veorq_u8(r3.0, vp0)),
                            );
                            let Some(out_v) = Self::neon_decode_single_prefix_tails_16(
                                [r0.1, r1.1, r2.1, r3.1],
                                pre_err,
                                vc0,
                                tbl,
                            ) else {
                                break;
                            };
                            ascii_vec = vorrq_u8(ascii_vec, out_v);
                            vst1q_u8(out_ptr.add(out_len), out_v);
                            out_len += 16;
                            pos += 128;
                        }
                        ascii_or |= vmaxvq_u8(ascii_vec);
                    }
                }
                let mask_w: u64 =
                    u64::from_le_bytes([0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xC0, 0xFF, 0xC0]);
                let expect_w: u64 =
                    u64::from_le_bytes([c0[0], c0[1], c0[0], c0[1], c0[0], 0x80, c0[0], 0x80]);
                while pos + 32 <= len {
                    unsafe {
                        let p: *const u64 = in_ptr.add(pos).cast::<u64>();
                        let w0: u64 = u64::from_le(p.read_unaligned());
                        let w1: u64 = u64::from_le(p.add(1).read_unaligned());
                        let w2: u64 = u64::from_le(p.add(2).read_unaligned());
                        let w3: u64 = u64::from_le(p.add(3).read_unaligned());
                        let bad: u64 = (((w0 & mask_w) ^ expect_w) | ((w1 & mask_w) ^ expect_w))
                            | (((w2 & mask_w) ^ expect_w) | ((w3 & mask_w) ^ expect_w));
                        if bad != 0 {
                            break;
                        }
                        let a2: u8 = *tail_lut.add(((w0 >> 40) & 0x3F) as usize);
                        let a3: u8 = *tail_lut.add(((w0 >> 56) & 0x3F) as usize);
                        let b2: u8 = *tail_lut.add(((w1 >> 40) & 0x3F) as usize);
                        let b3: u8 = *tail_lut.add(((w1 >> 56) & 0x3F) as usize);
                        let c2: u8 = *tail_lut.add(((w2 >> 40) & 0x3F) as usize);
                        let c3: u8 = *tail_lut.add(((w2 >> 56) & 0x3F) as usize);
                        let d2: u8 = *tail_lut.add(((w3 >> 40) & 0x3F) as usize);
                        let d3: u8 = *tail_lut.add(((w3 >> 56) & 0x3F) as usize);
                        let hi2: u8 = ((a2 | b2) | (c2 | d2)) >> 2;
                        let hi3: u8 = ((a3 | b3) | (c3 | d3)) >> 6;
                        if (hi2 | hi3) != 0 {
                            break;
                        }
                        let r0: u8 = (a2 << 6) | a3;
                        let r1: u8 = (b2 << 6) | b3;
                        let r2: u8 = (c2 << 6) | c3;
                        let r3: u8 = (d2 << 6) | d3;
                        if (r0 == 0 || r1 == 0) || (r2 == 0 || r3 == 0) {
                            break;
                        }
                        ascii_or |= (r0 | r1) | (r2 | r3);
                        out_ptr
                            .add(out_len)
                            .cast::<u32>()
                            .write_unaligned(u32::from_ne_bytes([r0, r1, r2, r3]));
                        out_len += 4;
                        pos += 32;
                    }
                }
                while pos + 8 <= len {
                    unsafe {
                        let w0: u64 = u64::from_le(in_ptr.add(pos).cast::<u64>().read_unaligned());
                        if (w0 & mask_w) != expect_w {
                            break;
                        }
                        let v2: u8 = *tail_lut.add(((w0 >> 40) & 0x3F) as usize);
                        let v3: u8 = *tail_lut.add(((w0 >> 56) & 0x3F) as usize);
                        if ((v2 >> 2) | (v3 >> 6)) != 0 {
                            break;
                        }
                        let b: u8 = (v2 << 6) | v3;
                        if b == 0 {
                            break;
                        }
                        ascii_or |= b;
                        *out_ptr.add(out_len) = b;
                        out_len += 1;
                        pos += 8;
                    }
                }
            } else {
                #[cfg(target_arch = "aarch64")]
                if len >= 256 {
                    unsafe {
                        let tbl: uint8x16x4_t = uint8x16x4_t(
                            vld1q_u8(tail_lut),
                            vld1q_u8(tail_lut.add(16)),
                            vld1q_u8(tail_lut.add(32)),
                            vld1q_u8(tail_lut.add(48)),
                        );
                        let vp0: uint8x16_t = vdupq_n_u8(c0[0]);
                        let vp1: uint8x16_t = vdupq_n_u8(c0[1]);
                        let vp2: uint8x16_t = vdupq_n_u8(c0[2]);
                        let vc0: uint8x16_t = vdupq_n_u8(c0[3]);
                        let mut ascii_vec: uint8x16_t = vdupq_n_u8(0);
                        while pos + 256 <= len {
                            let p: *const u8 = in_ptr.add(pos);
                            let r0: uint8x16x4_t = vld4q_u8(p);
                            let r1: uint8x16x4_t = vld4q_u8(p.add(64));
                            let r2: uint8x16x4_t = vld4q_u8(p.add(128));
                            let r3: uint8x16x4_t = vld4q_u8(p.add(192));
                            let e0: uint8x16_t = vorrq_u8(
                                vorrq_u8(veorq_u8(r0.0, vp0), veorq_u8(r1.0, vp0)),
                                vorrq_u8(veorq_u8(r2.0, vp0), veorq_u8(r3.0, vp0)),
                            );
                            let e1: uint8x16_t = vorrq_u8(
                                vorrq_u8(veorq_u8(r0.1, vp1), veorq_u8(r1.1, vp1)),
                                vorrq_u8(veorq_u8(r2.1, vp1), veorq_u8(r3.1, vp1)),
                            );
                            let e2: uint8x16_t = vorrq_u8(
                                vorrq_u8(veorq_u8(r0.2, vp2), veorq_u8(r1.2, vp2)),
                                vorrq_u8(veorq_u8(r2.2, vp2), veorq_u8(r3.2, vp2)),
                            );
                            let Some(out_v) = Self::neon_decode_single_prefix_tails_16(
                                [r0.3, r1.3, r2.3, r3.3],
                                vorrq_u8(vorrq_u8(e0, e1), e2),
                                vc0,
                                tbl,
                            ) else {
                                break;
                            };
                            ascii_vec = vorrq_u8(ascii_vec, out_v);
                            vst1q_u8(out_ptr.add(out_len), out_v);
                            out_len += 16;
                            pos += 256;
                        }
                        ascii_or |= vmaxvq_u8(ascii_vec);
                    }
                }
                let expect_lo: u64 =
                    u64::from_le_bytes([c0[0], c0[1], c0[2], c0[3], c0[0], c0[1], c0[2], c0[3]]);
                let mask_hi: u32 = u32::from_le_bytes([0xFF, 0xFF, 0xFF, 0xC0]);
                let expect_hi: u32 = u32::from_le_bytes([c0[0], c0[1], c0[2], 0x80]);
                while pos + 64 <= len {
                    unsafe {
                        let p: *const u8 = in_ptr.add(pos);
                        let l0: u64 = u64::from_le(p.cast::<u64>().read_unaligned());
                        let u0: u32 = u32::from_le(p.add(8).cast::<u32>().read_unaligned());
                        let v0: u32 = u32::from_le(p.add(12).cast::<u32>().read_unaligned());
                        let l1: u64 = u64::from_le(p.add(16).cast::<u64>().read_unaligned());
                        let u1: u32 = u32::from_le(p.add(24).cast::<u32>().read_unaligned());
                        let v1: u32 = u32::from_le(p.add(28).cast::<u32>().read_unaligned());
                        let l2: u64 = u64::from_le(p.add(32).cast::<u64>().read_unaligned());
                        let u2: u32 = u32::from_le(p.add(40).cast::<u32>().read_unaligned());
                        let v2w: u32 = u32::from_le(p.add(44).cast::<u32>().read_unaligned());
                        let l3: u64 = u64::from_le(p.add(48).cast::<u64>().read_unaligned());
                        let u3: u32 = u32::from_le(p.add(56).cast::<u32>().read_unaligned());
                        let v3w: u32 = u32::from_le(p.add(60).cast::<u32>().read_unaligned());
                        let bad_lo: u64 = ((l0 ^ expect_lo) | (l1 ^ expect_lo))
                            | ((l2 ^ expect_lo) | (l3 ^ expect_lo));
                        let bad_u: u32 = (((u0 & mask_hi) ^ expect_hi)
                            | ((u1 & mask_hi) ^ expect_hi))
                            | (((u2 & mask_hi) ^ expect_hi) | ((u3 & mask_hi) ^ expect_hi));
                        let bad_v: u32 = (((v0 & mask_hi) ^ expect_hi)
                            | ((v1 & mask_hi) ^ expect_hi))
                            | (((v2w & mask_hi) ^ expect_hi) | ((v3w & mask_hi) ^ expect_hi));
                        if (bad_lo | u64::from(bad_u | bad_v)) != 0 {
                            break;
                        }
                        let a2: u8 = *tail_lut.add(((u0 >> 24) & 0x3F) as usize);
                        let a3: u8 = *tail_lut.add(((v0 >> 24) & 0x3F) as usize);
                        let b2: u8 = *tail_lut.add(((u1 >> 24) & 0x3F) as usize);
                        let b3: u8 = *tail_lut.add(((v1 >> 24) & 0x3F) as usize);
                        let c2: u8 = *tail_lut.add(((u2 >> 24) & 0x3F) as usize);
                        let c3: u8 = *tail_lut.add(((v2w >> 24) & 0x3F) as usize);
                        let d2: u8 = *tail_lut.add(((u3 >> 24) & 0x3F) as usize);
                        let d3: u8 = *tail_lut.add(((v3w >> 24) & 0x3F) as usize);
                        let hi2: u8 = ((a2 | b2) | (c2 | d2)) >> 2;
                        let hi3: u8 = ((a3 | b3) | (c3 | d3)) >> 6;
                        if (hi2 | hi3) != 0 {
                            break;
                        }
                        let r0: u8 = (a2 << 6) | a3;
                        let r1: u8 = (b2 << 6) | b3;
                        let r2: u8 = (c2 << 6) | c3;
                        let r3: u8 = (d2 << 6) | d3;
                        if (r0 == 0 || r1 == 0) || (r2 == 0 || r3 == 0) {
                            break;
                        }
                        ascii_or |= (r0 | r1) | (r2 | r3);
                        out_ptr
                            .add(out_len)
                            .cast::<u32>()
                            .write_unaligned(u32::from_ne_bytes([r0, r1, r2, r3]));
                        out_len += 4;
                        pos += 64;
                    }
                }
                while pos + 16 <= len {
                    unsafe {
                        let p: *const u8 = in_ptr.add(pos);
                        let l0: u64 = u64::from_le(p.cast::<u64>().read_unaligned());
                        let u0: u32 = u32::from_le(p.add(8).cast::<u32>().read_unaligned());
                        let v0: u32 = u32::from_le(p.add(12).cast::<u32>().read_unaligned());
                        if l0 != expect_lo
                            || (u0 & mask_hi) != expect_hi
                            || (v0 & mask_hi) != expect_hi
                        {
                            break;
                        }
                        let v2: u8 = *tail_lut.add(((u0 >> 24) & 0x3F) as usize);
                        let v3: u8 = *tail_lut.add(((v0 >> 24) & 0x3F) as usize);
                        if ((v2 >> 2) | (v3 >> 6)) != 0 {
                            break;
                        }
                        let b: u8 = (v2 << 6) | v3;
                        if b == 0 {
                            break;
                        }
                        ascii_or |= b;
                        *out_ptr.add(out_len) = b;
                        out_len += 1;
                        pos += 16;
                    }
                }
            }
            unsafe {
                decoded.set_len(out_len);
            }
            return (pos, ascii_or);
        }
        #[cfg(target_arch = "aarch64")]
        if cache.uniform_dual_prefix && len >= w * 64 {
            let (done_pos, done_out, done_ascii): (usize, usize, u8) =
                unsafe { Self::decode_unicode_dual_prefix_neon(cache, in_ptr, len, out_ptr, w) };
            pos = done_pos;
            out_len = done_out;
            ascii_or |= done_ascii;
        }
        let raw_table: &[(u32, u32); UNICODE_HASH_SLOTS] = &cache.raw_decode_table;
        let c2_pats: &[u32; 4] = &cache.c2_raw_patterns;
        let c0_pair_ptr: *const u8 = cache.prefixes[0].as_ptr();
        if w == 3 {
            let expect_lo: u32 = unsafe { c0_pair_ptr.cast::<u32>().read_unaligned() };
            let expect_hi: u16 = unsafe { c0_pair_ptr.add(4).cast::<u16>().read_unaligned() };
            let expect_6: u64 =
                u64::from(u32::from_le(expect_lo)) | (u64::from(u16::from_le(expect_hi)) << 32);
            while pos + 16 <= len {
                unsafe {
                    let p: *const u8 = in_ptr.add(pos);
                    let w0: u64 = u64::from_le(p.cast::<u64>().read_unaligned());
                    if (w0 & 0x0000_FFFF_FFFF_FFFF) != expect_6 {
                        break;
                    }
                    let raw2: u32 =
                        u32::from_le(p.add(6).cast::<u32>().read_unaligned()) & 0x00FF_FFFF;
                    let raw3: u32 =
                        u32::from_le(p.add(9).cast::<u32>().read_unaligned()) & 0x00FF_FFFF;
                    let v2: u32 = Self::match_c2_raw(c2_pats, raw2);
                    let v3: u32 = Self::lookup_unicode_scalar(raw_table, raw3);
                    if ((v2 >> 2) | (v3 >> 6)) != 0 {
                        break;
                    }
                    let b: u8 = ((v2 << 6) | v3) as u8;
                    if b == 0 {
                        break;
                    }
                    ascii_or |= b;
                    *out_ptr.add(out_len) = b;
                    out_len += 1;
                    pos += 12;
                }
            }
            while pos + 12 <= len {
                unsafe {
                    let p: *const u8 = in_ptr.add(pos);
                    if p.cast::<u32>().read_unaligned() != expect_lo
                        || p.add(4).cast::<u16>().read_unaligned() != expect_hi
                    {
                        break;
                    }
                    let raw2: u32 = u32::from_le_bytes([*p.add(6), *p.add(7), *p.add(8), 0]);
                    let raw3: u32 = u32::from_le_bytes([*p.add(9), *p.add(10), *p.add(11), 0]);
                    let v2: u32 = Self::match_c2_raw(c2_pats, raw2);
                    let v3: u32 = Self::lookup_unicode_scalar(raw_table, raw3);
                    if ((v2 >> 2) | (v3 >> 6)) != 0 {
                        break;
                    }
                    let b: u8 = ((v2 << 6) | v3) as u8;
                    if b == 0 {
                        break;
                    }
                    ascii_or |= b;
                    *out_ptr.add(out_len) = b;
                    out_len += 1;
                    pos += 12;
                }
            }
        } else if w == 2 {
            let expect_pair: u32 = unsafe { c0_pair_ptr.cast::<u32>().read_unaligned() };
            while pos + 8 <= len {
                unsafe {
                    let p: *const u8 = in_ptr.add(pos);
                    if p.cast::<u32>().read_unaligned() != expect_pair {
                        break;
                    }
                    let raw2: u32 =
                        u32::from(u16::from_le(p.add(4).cast::<u16>().read_unaligned()));
                    let raw3: u32 =
                        u32::from(u16::from_le(p.add(6).cast::<u16>().read_unaligned()));
                    let v2: u32 = Self::match_c2_raw(c2_pats, raw2);
                    let v3: u32 = Self::lookup_unicode_scalar(raw_table, raw3);
                    if ((v2 >> 2) | (v3 >> 6)) != 0 {
                        break;
                    }
                    let b: u8 = ((v2 << 6) | v3) as u8;
                    if b == 0 {
                        break;
                    }
                    ascii_or |= b;
                    *out_ptr.add(out_len) = b;
                    out_len += 1;
                    pos += 8;
                }
            }
        } else {
            let expect_pair: u64 = unsafe { c0_pair_ptr.cast::<u64>().read_unaligned() };
            while pos + 16 <= len {
                unsafe {
                    let p: *const u8 = in_ptr.add(pos);
                    if p.cast::<u64>().read_unaligned() != expect_pair {
                        break;
                    }
                    let raw2: u32 = u32::from_le(p.add(8).cast::<u32>().read_unaligned());
                    let raw3: u32 = u32::from_le(p.add(12).cast::<u32>().read_unaligned());
                    let v2: u32 = Self::match_c2_raw(c2_pats, raw2);
                    let v3: u32 = Self::lookup_unicode_scalar(raw_table, raw3);
                    if ((v2 >> 2) | (v3 >> 6)) != 0 {
                        break;
                    }
                    let b: u8 = ((v2 << 6) | v3) as u8;
                    if b == 0 {
                        break;
                    }
                    ascii_or |= b;
                    *out_ptr.add(out_len) = b;
                    out_len += 1;
                    pos += 16;
                }
            }
        }
        unsafe {
            decoded.set_len(out_len);
        }
        (pos, ascii_or)
    }

    /// Decodes a mixed-length Unicode-encoded stream prefix directly into `decoded` without `.chars()` iteration.
    ///
    /// Matches the `c0 + c0` pair and `c2` directly against precomputed UTF-8 byte prefixes and resolves
    /// `c3` via a direct 128-byte ASCII LUT or raw UTF-8 scalar hash probe.
    ///
    /// # Arguments
    ///
    /// - `&UnicodeCharsetCache` - Populated mixed-length Unicode charset cache (`uniform_char_len == 0`).
    /// - `&[u8]` - Full UTF-8 encoded input bytes.
    /// - `&mut Vec<u8>` - Empty output buffer with capacity `>= bytes.len() >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, u8)` - `(consumed_input_bytes, ascii_or_flag)`.
    #[inline]
    fn decode_unicode_mixed(
        cache: &UnicodeCharsetCache,
        bytes: &[u8],
        decoded: &mut Vec<u8>,
    ) -> (usize, u8) {
        let len: usize = bytes.len();
        let in_ptr: *const u8 = bytes.as_ptr();
        let out_ptr: *mut u8 = decoded.as_mut_ptr();
        let c0_pair_len: usize = (cache.utf8_lens[0] as usize) * 2;
        let c0_pair: &[u8] = &cache.prefixes[0][..c0_pair_len];
        let c2_lens: [usize; 4] = [
            cache.utf8_lens[0] as usize,
            cache.utf8_lens[1] as usize,
            cache.utf8_lens[2] as usize,
            cache.utf8_lens[3] as usize,
        ];
        let table: &[(u32, u32); UNICODE_HASH_SLOTS] = &cache.decode_table;
        let ascii_lut: &[u8; 128] = &cache.mixed_ascii_lut;
        let c0_mask: u64 = if c0_pair_len == 8 {
            u64::MAX
        } else {
            (1u64 << (c0_pair_len * 8)) - 1
        };
        let mut c0_buf: [u8; 8] = [0u8; 8];
        c0_buf[..c0_pair_len].copy_from_slice(c0_pair);
        let c0_expect_u64: u64 = u64::from_le_bytes(c0_buf);
        let mut c2_vals: [u32; 4] = [0u32; 4];
        let mut c2_masks: [u32; 4] = [0u32; 4];
        let mut k: usize = 0;
        while k < 4 {
            let cl: usize = c2_lens[k];
            c2_masks[k] = if cl == 4 {
                u32::MAX
            } else {
                (1u32 << (cl * 8)) - 1
            };
            c2_vals[k] = u32::from_le_bytes(cache.utf8_bufs[k]) & c2_masks[k];
            k += 1;
        }
        let mut pos: usize = 0;
        let mut out_len: usize = 0;
        let mut ascii_or: u8 = 0;
        let fast_margin: usize = c0_pair_len + 8;
        while pos + fast_margin <= len {
            let w0: u64 = u64::from_le(unsafe { in_ptr.add(pos).cast::<u64>().read_unaligned() });
            if (w0 & c0_mask) != c0_expect_u64 {
                break;
            }
            let p2: usize = pos + c0_pair_len;
            let w2: u32 = u32::from_le(unsafe { in_ptr.add(p2).cast::<u32>().read_unaligned() });
            let (v2, l2): (u32, usize) = if (w2 & c2_masks[0]) == c2_vals[0] {
                (0, c2_lens[0])
            } else if (w2 & c2_masks[1]) == c2_vals[1] {
                (1, c2_lens[1])
            } else if (w2 & c2_masks[2]) == c2_vals[2] {
                (2, c2_lens[2])
            } else if (w2 & c2_masks[3]) == c2_vals[3] {
                (3, c2_lens[3])
            } else {
                break;
            };
            let p3: usize = p2 + l2;
            let b0: u8 = unsafe { *in_ptr.add(p3) };
            let (v3, l3): (u32, usize) = if b0 < 0x80 {
                let av: u8 = unsafe { *ascii_lut.get_unchecked(b0 as usize) };
                let val: u32 = if av == INVALID_DECODE_VAL {
                    UNICODE_EMPTY_SLOT
                } else {
                    u32::from(av)
                };
                (val, 1)
            } else if b0 < 0xE0 {
                let b1: u8 = unsafe { *in_ptr.add(p3 + 1) };
                let key: u32 = (u32::from(b0 & 0x1F) << 6) | u32::from(b1 & 0x3F);
                (Self::lookup_unicode_scalar(table, key), 2)
            } else if b0 < 0xF0 {
                let b1: u8 = unsafe { *in_ptr.add(p3 + 1) };
                let b2: u8 = unsafe { *in_ptr.add(p3 + 2) };
                let key: u32 = ((u32::from(b0 & 0x0F) << 12) | (u32::from(b1 & 0x3F) << 6))
                    | u32::from(b2 & 0x3F);
                (Self::lookup_unicode_scalar(table, key), 3)
            } else {
                let b1: u8 = unsafe { *in_ptr.add(p3 + 1) };
                let b2: u8 = unsafe { *in_ptr.add(p3 + 2) };
                let b3: u8 = unsafe { *in_ptr.add(p3 + 3) };
                let key: u32 = (((u32::from(b0 & 0x07) << 18) | (u32::from(b1 & 0x3F) << 12))
                    | (u32::from(b2 & 0x3F) << 6))
                    | u32::from(b3 & 0x3F);
                (Self::lookup_unicode_scalar(table, key), 4)
            };
            if v3 >= CHARSET_LEN as u32 {
                break;
            }
            let b: u8 = ((v2 << 6) | v3) as u8;
            if b == 0 {
                break;
            }
            ascii_or |= b;
            unsafe {
                *out_ptr.add(out_len) = b;
            }
            out_len += 1;
            pos = p3 + l3;
        }
        while pos + c0_pair_len + 2 <= len {
            if unsafe { bytes.get_unchecked(pos..pos + c0_pair_len) } != c0_pair {
                break;
            }
            let p2: usize = pos + c0_pair_len;
            let mut v2: u32 = UNICODE_EMPTY_SLOT;
            let mut l2: usize = 0;
            let mut c2_idx: usize = 0;
            while c2_idx < 4 {
                let cl: usize = c2_lens[c2_idx];
                if p2 + cl < len
                    && unsafe { bytes.get_unchecked(p2..p2 + cl) } == &cache.utf8_bufs[c2_idx][..cl]
                {
                    v2 = c2_idx as u32;
                    l2 = cl;
                    break;
                }
                c2_idx += 1;
            }
            if v2 == UNICODE_EMPTY_SLOT {
                break;
            }
            let p3: usize = p2 + l2;
            let b0: u8 = unsafe { *in_ptr.add(p3) };
            let (v3, l3): (u32, usize) = if b0 < 0x80 {
                let av: u8 = unsafe { *ascii_lut.get_unchecked(b0 as usize) };
                let val: u32 = if av == INVALID_DECODE_VAL {
                    UNICODE_EMPTY_SLOT
                } else {
                    u32::from(av)
                };
                (val, 1)
            } else if b0 < 0xE0 {
                let b1: u8 = unsafe { *in_ptr.add(p3 + 1) };
                let key: u32 = (u32::from(b0 & 0x1F) << 6) | u32::from(b1 & 0x3F);
                (Self::lookup_unicode_scalar(table, key), 2)
            } else if b0 < 0xF0 {
                let b1: u8 = unsafe { *in_ptr.add(p3 + 1) };
                let b2: u8 = unsafe { *in_ptr.add(p3 + 2) };
                let key: u32 = ((u32::from(b0 & 0x0F) << 12) | (u32::from(b1 & 0x3F) << 6))
                    | u32::from(b2 & 0x3F);
                (Self::lookup_unicode_scalar(table, key), 3)
            } else {
                let b1: u8 = unsafe { *in_ptr.add(p3 + 1) };
                let b2: u8 = unsafe { *in_ptr.add(p3 + 2) };
                let b3: u8 = unsafe { *in_ptr.add(p3 + 3) };
                let key: u32 = (((u32::from(b0 & 0x07) << 18) | (u32::from(b1 & 0x3F) << 12))
                    | (u32::from(b2 & 0x3F) << 6))
                    | u32::from(b3 & 0x3F);
                (Self::lookup_unicode_scalar(table, key), 4)
            };
            if v3 >= CHARSET_LEN as u32 {
                break;
            }
            let b: u8 = ((v2 << 6) | v3) as u8;
            if b == 0 {
                break;
            }
            ascii_or |= b;
            unsafe {
                *out_ptr.add(out_len) = b;
            }
            out_len += 1;
            pos = p3 + l3;
        }
        unsafe {
            decoded.set_len(out_len);
        }
        (pos, ascii_or)
    }

    /// Decodes 64-byte aligned non-64 ASCII encoded blocks for contiguous 64-symbol charsets (`charset[i] == c0 + i`) using pure NEON subtraction.
    ///
    /// # Arguments
    ///
    /// - `u8` - First charset byte (`charset[0]`) corresponding to index `0`.
    /// - `&[u8]` - Encoded input bytes (`len >= 32`).
    /// - `*mut u8` - Destination pointer with capacity `>= bytes.len() >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_in, written_out, ascii_or)` before the first non-fast block or tail.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn decode_non64_ascii_contig_neon(
        c0: u8,
        bytes: &[u8],
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        let in_len: usize = bytes.len();
        let in_ptr: *const u8 = bytes.as_ptr();
        let mut pos: usize = 0;
        let mut out_len: usize = 0;
        unsafe {
            let vc0: uint8x16_t = vdupq_n_u8(c0);
            let v3_max: uint8x16_t = vdupq_n_u8(3);
            let v63_max: uint8x16_t = vdupq_n_u8(63);
            let mut ascii_v: uint8x16_t = vdupq_n_u8(0);
            while pos + 128 <= in_len {
                let q0: uint8x16x4_t = vld4q_u8(in_ptr.add(pos));
                let q1: uint8x16x4_t = vld4q_u8(in_ptr.add(pos + 64));
                let ok0_c01: uint8x16_t = vandq_u8(vceqq_u8(q0.0, vc0), vceqq_u8(q0.1, vc0));
                let v0_2: uint8x16_t = vsubq_u8(q0.2, vc0);
                let v0_3: uint8x16_t = vsubq_u8(q0.3, vc0);
                let ok0_c23: uint8x16_t = vandq_u8(vcleq_u8(v0_2, v3_max), vcleq_u8(v0_3, v63_max));
                let out0: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v0_2), v0_3);
                let ok0: uint8x16_t = vminq_u8(vandq_u8(ok0_c01, ok0_c23), out0);
                let ok1_c01: uint8x16_t = vandq_u8(vceqq_u8(q1.0, vc0), vceqq_u8(q1.1, vc0));
                let v1_2: uint8x16_t = vsubq_u8(q1.2, vc0);
                let v1_3: uint8x16_t = vsubq_u8(q1.3, vc0);
                let ok1_c23: uint8x16_t = vandq_u8(vcleq_u8(v1_2, v3_max), vcleq_u8(v1_3, v63_max));
                let out1: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v1_2), v1_3);
                let ok1: uint8x16_t = vminq_u8(vandq_u8(ok1_c01, ok1_c23), out1);
                if vminvq_u8(vminq_u8(ok0, ok1)) == 0 {
                    break;
                }
                vst1q_u8(out_ptr.add(out_len), out0);
                vst1q_u8(out_ptr.add(out_len + 16), out1);
                ascii_v = vorrq_u8(ascii_v, vorrq_u8(out0, out1));
                pos += 128;
                out_len += 32;
            }
            while pos + 64 <= in_len {
                let q: uint8x16x4_t = vld4q_u8(in_ptr.add(pos));
                let ok_c01: uint8x16_t = vandq_u8(vceqq_u8(q.0, vc0), vceqq_u8(q.1, vc0));
                let v2: uint8x16_t = vsubq_u8(q.2, vc0);
                let v3: uint8x16_t = vsubq_u8(q.3, vc0);
                let ok_c23: uint8x16_t = vandq_u8(vcleq_u8(v2, v3_max), vcleq_u8(v3, v63_max));
                let out_b: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v2), v3);
                if vminvq_u8(vminq_u8(vandq_u8(ok_c01, ok_c23), out_b)) == 0 {
                    break;
                }
                vst1q_u8(out_ptr.add(out_len), out_b);
                ascii_v = vorrq_u8(ascii_v, out_b);
                pos += 64;
                out_len += 16;
            }
            let mut ascii_or: u8 = vmaxvq_u8(ascii_v);
            if pos + 32 <= in_len {
                let vc0_8: uint8x8_t = vdup_n_u8(c0);
                let q: uint8x8x4_t = vld4_u8(in_ptr.add(pos));
                let ok_c01: uint8x8_t = vand_u8(vceq_u8(q.0, vc0_8), vceq_u8(q.1, vc0_8));
                let v2: uint8x8_t = vsub_u8(q.2, vc0_8);
                let v3: uint8x8_t = vsub_u8(q.3, vc0_8);
                let ok_c2: uint8x8_t = vceq_u8(vshr_n_u8::<2>(v2), vdup_n_u8(0));
                let ok_c3: uint8x8_t = vceq_u8(vshr_n_u8::<6>(v3), vdup_n_u8(0));
                let out_b: uint8x8_t = vorr_u8(vshl_n_u8::<6>(v2), v3);
                if vminv_u8(vmin_u8(vand_u8(ok_c01, vand_u8(ok_c2, ok_c3)), out_b)) != 0 {
                    vst1_u8(out_ptr.add(out_len), out_b);
                    ascii_or |= vmaxv_u8(out_b);
                    pos += 32;
                    out_len += 8;
                }
            }
            (pos, out_len, ascii_or)
        }
    }

    /// Decodes 64-byte aligned non-64 ASCII encoded blocks with contiguous `charset[0..4]` using half the NEON table lookups.
    ///
    /// # Arguments
    ///
    /// - `&[u8; 64]` - Precomputed NEON shifted table for ASCII `0..64`.
    /// - `&[u8; 64]` - Precomputed NEON shifted table for ASCII `64..128`.
    /// - `u8` - First charset byte (`charset[0]`) corresponding to index `0`.
    /// - `&[u8]` - Encoded input bytes (`len >= 64`).
    /// - `*mut u8` - Destination pointer with capacity `>= bytes.len() >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_in, written_out, ascii_or)` before the first non-fast block or tail.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn decode_non64_ascii_c2_neon(
        lo_tbl: &[u8; 64],
        hi_tbl: &[u8; 64],
        c0: u8,
        bytes: &[u8],
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        let lo_ptr: *const u8 = lo_tbl.as_ptr();
        let hi_ptr: *const u8 = hi_tbl.as_ptr();
        let in_len: usize = bytes.len();
        let in_ptr: *const u8 = bytes.as_ptr();
        let mut pos: usize = 0;
        let mut out_len: usize = 0;
        unsafe {
            let v1: uint8x16_t = vdupq_n_u8(1);
            let tbl_lo: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(lo_ptr),
                vld1q_u8(lo_ptr.add(16)),
                vld1q_u8(lo_ptr.add(32)),
                vld1q_u8(lo_ptr.add(48)),
            );
            let tbl_hi: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(hi_ptr),
                vld1q_u8(hi_ptr.add(16)),
                vld1q_u8(hi_ptr.add(32)),
                vld1q_u8(hi_ptr.add(48)),
            );
            let vc0: uint8x16_t = vdupq_n_u8(c0);
            let v64: uint8x16_t = vdupq_n_u8(64);
            let v3_max: uint8x16_t = vdupq_n_u8(3);
            let mut ascii_v: uint8x16_t = vdupq_n_u8(0);
            while pos + 128 <= in_len {
                let q0: uint8x16x4_t = vld4q_u8(in_ptr.add(pos));
                let q1: uint8x16x4_t = vld4q_u8(in_ptr.add(pos + 64));
                let ok0_c01: uint8x16_t = vandq_u8(vceqq_u8(q0.0, vc0), vceqq_u8(q0.1, vc0));
                let v0_2: uint8x16_t = vsubq_u8(q0.2, vc0);
                let ok0_c2: uint8x16_t = vcleq_u8(v0_2, v3_max);
                let r0_3: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q0.3),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q0.3, v64)),
                );
                let v0_3: uint8x16_t = vsubq_u8(r0_3, v1);
                let out0: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v0_2), v0_3);
                let ok0: uint8x16_t = vminq_u8(vandq_u8(ok0_c01, ok0_c2), vminq_u8(r0_3, out0));
                let ok1_c01: uint8x16_t = vandq_u8(vceqq_u8(q1.0, vc0), vceqq_u8(q1.1, vc0));
                let v1_2: uint8x16_t = vsubq_u8(q1.2, vc0);
                let ok1_c2: uint8x16_t = vcleq_u8(v1_2, v3_max);
                let r1_3: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q1.3),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q1.3, v64)),
                );
                let v1_3: uint8x16_t = vsubq_u8(r1_3, v1);
                let out1: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v1_2), v1_3);
                let ok1: uint8x16_t = vminq_u8(vandq_u8(ok1_c01, ok1_c2), vminq_u8(r1_3, out1));
                if vminvq_u8(vminq_u8(ok0, ok1)) == 0 {
                    break;
                }
                vst1q_u8(out_ptr.add(out_len), out0);
                vst1q_u8(out_ptr.add(out_len + 16), out1);
                ascii_v = vorrq_u8(ascii_v, vorrq_u8(out0, out1));
                pos += 128;
                out_len += 32;
            }
            if pos + 64 <= in_len {
                let q: uint8x16x4_t = vld4q_u8(in_ptr.add(pos));
                let ok_c01: uint8x16_t = vandq_u8(vceqq_u8(q.0, vc0), vceqq_u8(q.1, vc0));
                let v2: uint8x16_t = vsubq_u8(q.2, vc0);
                let ok_c2: uint8x16_t = vcleq_u8(v2, v3_max);
                let r3: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q.3),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q.3, v64)),
                );
                let v3: uint8x16_t = vsubq_u8(r3, v1);
                let out_b: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v2), v3);
                let ok_all: uint8x16_t = vminq_u8(vandq_u8(ok_c01, ok_c2), vminq_u8(r3, out_b));
                if vminvq_u8(ok_all) != 0 {
                    vst1q_u8(out_ptr.add(out_len), out_b);
                    ascii_v = vorrq_u8(ascii_v, out_b);
                    pos += 64;
                    out_len += 16;
                }
            }
            let mut ascii_or: u8 = vmaxvq_u8(ascii_v);
            if pos + 32 <= in_len {
                let vc0_8: uint8x8_t = vdup_n_u8(c0);
                let v1_8: uint8x8_t = vdup_n_u8(1);
                let v64_8: uint8x8_t = vdup_n_u8(64);
                let q: uint8x8x4_t = vld4_u8(in_ptr.add(pos));
                let ok_c01: uint8x8_t = vand_u8(vceq_u8(q.0, vc0_8), vceq_u8(q.1, vc0_8));
                let v2: uint8x8_t = vsub_u8(q.2, vc0_8);
                let ok_c2: uint8x8_t = vceq_u8(vshr_n_u8::<2>(v2), vdup_n_u8(0));
                let r3: uint8x8_t = vorr_u8(
                    vqtbl4_u8(tbl_lo, q.3),
                    vqtbl4_u8(tbl_hi, vsub_u8(q.3, v64_8)),
                );
                let v3: uint8x8_t = vsub_u8(r3, v1_8);
                let out_b: uint8x8_t = vorr_u8(vshl_n_u8::<6>(v2), v3);
                let ok_all: uint8x8_t = vmin_u8(vand_u8(ok_c01, ok_c2), vmin_u8(r3, out_b));
                if vminv_u8(ok_all) != 0 {
                    vst1_u8(out_ptr.add(out_len), out_b);
                    ascii_or |= vmaxv_u8(out_b);
                    pos += 32;
                    out_len += 8;
                }
            }
            (pos, out_len, ascii_or)
        }
    }

    /// Decodes 64-byte aligned non-64 ASCII encoded blocks using cached NEON tables and 2x unrolled `vld4q_u8`.
    ///
    /// # Arguments
    ///
    /// - `&[u8; 64]` - Precomputed NEON shifted table for ASCII `0..64`.
    /// - `&[u8; 64]` - Precomputed NEON shifted table for ASCII `64..128`.
    /// - `u8` - First charset byte (`charset[0]`) corresponding to index `0`.
    /// - `&[u8]` - Encoded input bytes (`len >= 64`).
    /// - `*mut u8` - Destination pointer with capacity `>= bytes.len() >> 2`.
    ///
    /// # Returns
    ///
    /// - `(usize, usize, u8)` - `(consumed_in, written_out, ascii_or)` before the first non-fast block or tail.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn decode_non64_ascii_neon(
        lo_tbl: &[u8; 64],
        hi_tbl: &[u8; 64],
        c0: u8,
        bytes: &[u8],
        out_ptr: *mut u8,
    ) -> (usize, usize, u8) {
        let lo_ptr: *const u8 = lo_tbl.as_ptr();
        let hi_ptr: *const u8 = hi_tbl.as_ptr();
        let in_len: usize = bytes.len();
        let in_ptr: *const u8 = bytes.as_ptr();
        let mut pos: usize = 0;
        let mut out_len: usize = 0;
        unsafe {
            let v1: uint8x16_t = vdupq_n_u8(1);
            let tbl_lo: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(lo_ptr),
                vld1q_u8(lo_ptr.add(16)),
                vld1q_u8(lo_ptr.add(32)),
                vld1q_u8(lo_ptr.add(48)),
            );
            let tbl_hi: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(hi_ptr),
                vld1q_u8(hi_ptr.add(16)),
                vld1q_u8(hi_ptr.add(32)),
                vld1q_u8(hi_ptr.add(48)),
            );
            let vc0: uint8x16_t = vdupq_n_u8(c0);
            let v64: uint8x16_t = vdupq_n_u8(64);
            let v3_max: uint8x16_t = vdupq_n_u8(3);
            let mut ascii_v: uint8x16_t = vdupq_n_u8(0);
            while pos + 128 <= in_len {
                let q0: uint8x16x4_t = vld4q_u8(in_ptr.add(pos));
                let q1: uint8x16x4_t = vld4q_u8(in_ptr.add(pos + 64));
                let ok0_c01: uint8x16_t = vandq_u8(vceqq_u8(q0.0, vc0), vceqq_u8(q0.1, vc0));
                let r0_2: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q0.2),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q0.2, v64)),
                );
                let v0_2: uint8x16_t = vsubq_u8(r0_2, v1);
                let ok0_c2: uint8x16_t = vcleq_u8(v0_2, v3_max);
                let r0_3: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q0.3),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q0.3, v64)),
                );
                let v0_3: uint8x16_t = vsubq_u8(r0_3, v1);
                let out0: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v0_2), v0_3);
                let ok0: uint8x16_t = vminq_u8(vandq_u8(ok0_c01, ok0_c2), vminq_u8(r0_3, out0));
                let ok1_c01: uint8x16_t = vandq_u8(vceqq_u8(q1.0, vc0), vceqq_u8(q1.1, vc0));
                let r1_2: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q1.2),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q1.2, v64)),
                );
                let v1_2: uint8x16_t = vsubq_u8(r1_2, v1);
                let ok1_c2: uint8x16_t = vcleq_u8(v1_2, v3_max);
                let r1_3: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q1.3),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q1.3, v64)),
                );
                let v1_3: uint8x16_t = vsubq_u8(r1_3, v1);
                let out1: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v1_2), v1_3);
                let ok1: uint8x16_t = vminq_u8(vandq_u8(ok1_c01, ok1_c2), vminq_u8(r1_3, out1));
                if vminvq_u8(vminq_u8(ok0, ok1)) == 0 {
                    break;
                }
                vst1q_u8(out_ptr.add(out_len), out0);
                vst1q_u8(out_ptr.add(out_len + 16), out1);
                ascii_v = vorrq_u8(ascii_v, vorrq_u8(out0, out1));
                pos += 128;
                out_len += 32;
            }
            if pos + 64 <= in_len {
                let q: uint8x16x4_t = vld4q_u8(in_ptr.add(pos));
                let ok_c01: uint8x16_t = vandq_u8(vceqq_u8(q.0, vc0), vceqq_u8(q.1, vc0));
                let r2: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q.2),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q.2, v64)),
                );
                let v2: uint8x16_t = vsubq_u8(r2, v1);
                let ok_c2: uint8x16_t = vcleq_u8(v2, v3_max);
                let r3: uint8x16_t = vorrq_u8(
                    vqtbl4q_u8(tbl_lo, q.3),
                    vqtbl4q_u8(tbl_hi, vsubq_u8(q.3, v64)),
                );
                let v3: uint8x16_t = vsubq_u8(r3, v1);
                let out_b: uint8x16_t = vorrq_u8(vshlq_n_u8::<6>(v2), v3);
                let ok_all: uint8x16_t = vminq_u8(vandq_u8(ok_c01, ok_c2), vminq_u8(r3, out_b));
                if vminvq_u8(ok_all) != 0 {
                    vst1q_u8(out_ptr.add(out_len), out_b);
                    ascii_v = vorrq_u8(ascii_v, out_b);
                    pos += 64;
                    out_len += 16;
                }
            }
            let mut ascii_or: u8 = vmaxvq_u8(ascii_v);
            if pos + 32 <= in_len {
                let vc0_8: uint8x8_t = vdup_n_u8(c0);
                let v1_8: uint8x8_t = vdup_n_u8(1);
                let v64_8: uint8x8_t = vdup_n_u8(64);
                let q: uint8x8x4_t = vld4_u8(in_ptr.add(pos));
                let ok_c01: uint8x8_t = vand_u8(vceq_u8(q.0, vc0_8), vceq_u8(q.1, vc0_8));
                let r2: uint8x8_t = vorr_u8(
                    vqtbl4_u8(tbl_lo, q.2),
                    vqtbl4_u8(tbl_hi, vsub_u8(q.2, v64_8)),
                );
                let v2: uint8x8_t = vsub_u8(r2, v1_8);
                let ok_c2: uint8x8_t = vceq_u8(vshr_n_u8::<2>(v2), vdup_n_u8(0));
                let r3: uint8x8_t = vorr_u8(
                    vqtbl4_u8(tbl_lo, q.3),
                    vqtbl4_u8(tbl_hi, vsub_u8(q.3, v64_8)),
                );
                let v3: uint8x8_t = vsub_u8(r3, v1_8);
                let out_b: uint8x8_t = vorr_u8(vshl_n_u8::<6>(v2), v3);
                let ok_all: uint8x8_t = vmin_u8(vand_u8(ok_c01, ok_c2), vmin_u8(r3, out_b));
                if vminv_u8(ok_all) != 0 {
                    vst1_u8(out_ptr.add(out_len), out_b);
                    ascii_or |= vmaxv_u8(out_b);
                    pos += 32;
                    out_len += 8;
                }
            }
            (pos, out_len, ascii_or)
        }
    }

    /// Decodes an encoded string using specified character set directly into a reusable output buffer.
    ///
    /// Clears `out_str` and reuses its heap capacity to avoid per-call allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - The character set used for decoding.
    /// - `&str` - The string to decode.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    ///
    /// # Returns
    ///
    /// - `Result<(), DecodeError>` - `Ok(())` on success or charset validation error.
    pub fn execute_into(
        charset: &str,
        decode_str: &str,
        out_str: &mut String,
    ) -> Result<(), DecodeError> {
        out_str.clear();
        let charset_bytes: &[u8] = charset.as_bytes();
        let bytes: &[u8] = decode_str.as_bytes();
        if charset_bytes.len() == CHARSET_LEN {
            let cached_res: Option<Result<(), DecodeError>> = ASCII_CHARSET_CACHE.with(
                |cell: &UnsafeCell<AsciiCharsetCache>| -> Option<Result<(), DecodeError>> {
                    let cache: &mut AsciiCharsetCache = unsafe { &mut *cell.get() };
                    match Self::ensure_ascii_cache(cache, charset, charset_bytes) {
                        None => return None,
                        Some(Err(err)) => return Some(Err(err)),
                        Some(Ok(())) => {}
                    }
                    let max_out: usize = bytes.len() >> 2;
                    let decoded: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
                    if decoded.capacity() < max_out {
                        decoded.reserve_exact(max_out);
                    }
                    Self::decode_ascii_cached(cache, bytes, decoded);
                    Some(Ok(()))
                },
            );
            if let Some(res) = cached_res {
                return res;
            }
        } else if charset.is_ascii() {
            let max_out: usize = bytes.len() >> 2;
            let decoded: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
            if decoded.capacity() < max_out {
                decoded.reserve_exact(max_out);
            }
            if charset_bytes.len() <= 255 {
                let in_len: usize = bytes.len();
                let in_ptr: *const u8 = bytes.as_ptr();
                let out_ptr: *mut u8 = decoded.as_mut_ptr();
                let mut pos: usize = 0;
                let mut out_len: usize = 0;
                let mut ascii_or: u8 = 0;
                let cache_res: Result<(), DecodeError> = NON64_ASCII_CACHE.with(
                    |cell: &UnsafeCell<Non64AsciiCache>| -> Result<(), DecodeError> {
                        let cache: &mut Non64AsciiCache = unsafe { &mut *cell.get() };
                        if cache.raw.as_slice() != charset_bytes
                            && !Charset::populate_non64_ascii_cache(cache, charset_bytes)
                        {
                            return Err(DecodeError::CharsetError);
                        }
                        let lut: &[u8; DECODE_LUT_LEN] = &cache.decode_lut;
                        #[cfg(target_arch = "aarch64")]
                        if in_len >= 32 {
                            let (done_pos, done_out, done_or): (usize, usize, u8) = if cache
                                .all_contiguous
                            {
                                unsafe {
                                    Self::decode_non64_ascii_contig_neon(cache.c0, bytes, out_ptr)
                                }
                            } else if cache.c2_contiguous {
                                unsafe {
                                    Self::decode_non64_ascii_c2_neon(
                                        &cache.neon_tbl_lo,
                                        &cache.neon_tbl_hi,
                                        cache.c0,
                                        bytes,
                                        out_ptr,
                                    )
                                }
                            } else {
                                unsafe {
                                    Self::decode_non64_ascii_neon(
                                        &cache.neon_tbl_lo,
                                        &cache.neon_tbl_hi,
                                        cache.c0,
                                        bytes,
                                        out_ptr,
                                    )
                                }
                            };
                            pos = done_pos;
                            out_len = done_out;
                            ascii_or = done_or;
                        }
                        while pos + 16 <= in_len {
                            let (v00, v01, v02, v03): (u8, u8, u8, u8) = unsafe {
                                (
                                    *lut.get_unchecked(*in_ptr.add(pos) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 1) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 2) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 3) as usize),
                                )
                            };
                            let (v10, v11, v12, v13): (u8, u8, u8, u8) = unsafe {
                                (
                                    *lut.get_unchecked(*in_ptr.add(pos + 4) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 5) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 6) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 7) as usize),
                                )
                            };
                            let (v20, v21, v22, v23): (u8, u8, u8, u8) = unsafe {
                                (
                                    *lut.get_unchecked(*in_ptr.add(pos + 8) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 9) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 10) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 11) as usize),
                                )
                            };
                            let (v30, v31, v32, v33): (u8, u8, u8, u8) = unsafe {
                                (
                                    *lut.get_unchecked(*in_ptr.add(pos + 12) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 13) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 14) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 15) as usize),
                                )
                            };
                            let hi0: u8 = (v00 | v01) | ((v02 >> 2) | (v03 >> 6));
                            let hi1: u8 = (v10 | v11) | ((v12 >> 2) | (v13 >> 6));
                            let hi2: u8 = (v20 | v21) | ((v22 >> 2) | (v23 >> 6));
                            let hi3: u8 = (v30 | v31) | ((v32 >> 2) | (v33 >> 6));
                            if ((hi0 | hi1) | (hi2 | hi3)) != 0 {
                                break;
                            }
                            let b0: u8 = (v02 << 6) | v03;
                            let b1: u8 = (v12 << 6) | v13;
                            let b2: u8 = (v22 << 6) | v23;
                            let b3: u8 = (v32 << 6) | v33;
                            if ((b0 == 0) | (b1 == 0)) | ((b2 == 0) | (b3 == 0)) {
                                break;
                            }
                            ascii_or |= (b0 | b1) | (b2 | b3);
                            let w: u32 = u32::from_ne_bytes([b0, b1, b2, b3]);
                            unsafe {
                                out_ptr.add(out_len).cast::<u32>().write_unaligned(w);
                            }
                            out_len += 4;
                            pos += 16;
                        }
                        while pos + 4 <= in_len {
                            let (v0, v1, v2, v3): (u8, u8, u8, u8) = unsafe {
                                (
                                    *lut.get_unchecked(*in_ptr.add(pos) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 1) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 2) as usize),
                                    *lut.get_unchecked(*in_ptr.add(pos + 3) as usize),
                                )
                            };
                            let hi: u8 = (v0 | v1) | ((v2 >> 2) | (v3 >> 6));
                            if hi != 0 {
                                break;
                            }
                            let b: u8 = (v2 << 6) | v3;
                            if b == 0 {
                                break;
                            }
                            ascii_or |= b;
                            unsafe {
                                *out_ptr.add(out_len) = b;
                            }
                            out_len += 1;
                            pos += 4;
                        }
                        unsafe {
                            decoded.set_len(out_len);
                        }
                        if pos < in_len {
                            let mut group: [usize; 4] = [0usize; 4];
                            let mut group_len: usize = 0;
                            for &byte in &bytes[pos..] {
                                let val: u8 = lut[byte as usize];
                                if val != INVALID_DECODE_VAL {
                                    group[group_len] = usize::from(val);
                                    group_len += 1;
                                    if group_len == 4 {
                                        ascii_or = 0x80;
                                        Self::push_decoded_group(
                                            decoded, group[0], group[1], group[2], group[3],
                                        );
                                        group_len = 0;
                                    }
                                }
                            }
                        }
                        Ok(())
                    },
                );
                cache_res?;
                if (ascii_or & 0x80) != 0 && from_utf8(decoded).is_err() {
                    decoded.clear();
                }
                return Ok(());
            }
            let lut: [usize; DECODE_LUT_LEN] =
                Charset::build_ascii_decode_lut_general(charset_bytes)
                    .ok_or(DecodeError::CharsetError)?;
            let mut group: [usize; 4] = [0usize; 4];
            let mut group_len: usize = 0;
            for &byte in bytes {
                let val: usize = lut[byte as usize];
                if val != INVALID_DECODE_INDEX {
                    group[group_len] = val;
                    group_len += 1;
                    if group_len == 4 {
                        Self::push_decoded_group(decoded, group[0], group[1], group[2], group[3]);
                        group_len = 0;
                    }
                }
            }
            if from_utf8(decoded).is_err() {
                decoded.clear();
            }
            return Ok(());
        }
        Self::decode_unicode_into(charset, charset_bytes, decode_str, bytes, out_str)
    }

    /// Decodes a Unicode-charset encoded string directly into `out_str` using the thread-local Unicode cache.
    ///
    /// # Arguments
    ///
    /// - `&str` - Unicode character set string.
    /// - `&[u8]` - Raw UTF-8 bytes of `charset`.
    /// - `&str` - Encoded string to decode.
    /// - `&[u8]` - Raw UTF-8 bytes of `decode_str`.
    /// - `&mut String` - Cleared destination string buffer.
    ///
    /// # Returns
    ///
    /// - `Result<(), DecodeError>` - `Ok(())` on success or charset validation error.
    #[inline]
    fn decode_unicode_into(
        charset: &str,
        charset_bytes: &[u8],
        decode_str: &str,
        bytes: &[u8],
        out_str: &mut String,
    ) -> Result<(), DecodeError> {
        UNICODE_CHARSET_CACHE.with(
            |cell: &UnsafeCell<UnicodeCharsetCache>| -> Result<(), DecodeError> {
                let cache: &mut UnicodeCharsetCache = unsafe { &mut *cell.get() };
                if cache.raw.as_slice() != charset_bytes {
                    Charset::populate_unicode_cache(cache, charset, charset_bytes)
                        .ok_or(DecodeError::CharsetError)?;
                }
                let table: &[(u32, u32); UNICODE_HASH_SLOTS] = &cache.decode_table;
                let ulen: usize = cache.uniform_char_len as usize;
                let max_out: usize = if ulen != 0 {
                    bytes.len() / (ulen * 4)
                } else {
                    bytes.len() >> 2
                };
                let decoded: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
                if decoded.capacity() < max_out {
                    decoded.reserve_exact(max_out);
                }
                let (mut pos, mut ascii_or): (usize, u8) = if ulen != 0 {
                    Self::decode_unicode_uniform(cache, bytes, decoded)
                } else {
                    Self::decode_unicode_mixed(cache, bytes, decoded)
                };
                if pos < bytes.len() {
                    let mut group: [usize; 4] = [0usize; 4];
                    let mut group_len: usize = 0;
                    for ch in decode_str[pos..].chars() {
                        let key: u32 = ch as u32;
                        let found: u32 = Self::lookup_unicode_scalar(table, key);
                        if found != UNICODE_EMPTY_SLOT {
                            group[group_len] = found as usize;
                            group_len += 1;
                            if group_len == 4 {
                                let v0: usize = group[0];
                                let v1: usize = group[1];
                                let v2: usize = group[2];
                                let v3: usize = group[3];
                                let hi_a: usize = v0 | v1;
                                let hi_b: usize = (v2 >> 2) | (v3 >> 6);
                                if (hi_a | hi_b) == 0 {
                                    let b2: u8 = ((v2 << 6) | v3) as u8;
                                    if b2 != 0 {
                                        ascii_or |= b2;
                                        decoded.push(b2);
                                    }
                                } else {
                                    ascii_or = 0x80;
                                    Self::push_decoded_group(decoded, v0, v1, v2, v3);
                                }
                                group_len = 0;
                            }
                        }
                    }
                    pos = bytes.len();
                }
                let _: usize = pos;
                if (ascii_or & 0x80) != 0 && from_utf8(decoded).is_err() {
                    decoded.clear();
                }
                Ok(())
            },
        )
    }

    /// Decodes an encoded string using specified character set.
    ///
    /// Processes 4-character groups to reconstruct original bytes by mapping each
    /// character to its position in the charset.
    ///
    /// # Arguments
    ///
    /// - `&str` - The character set used for decoding.
    /// - `&str` - The string to decode.
    ///
    /// # Returns
    ///
    /// - `Result<String, DecodeError>` - Result of decoding operation.
    #[inline]
    pub fn execute(charset: &str, decode_str: &str) -> Result<String, DecodeError> {
        let charset_bytes: &[u8] = charset.as_bytes();
        let bytes: &[u8] = decode_str.as_bytes();
        if charset_bytes.len() == CHARSET_LEN {
            let cached_res: Option<Result<String, DecodeError>> = ASCII_CHARSET_CACHE.with(
                |cell: &UnsafeCell<AsciiCharsetCache>| -> Option<Result<String, DecodeError>> {
                    let cache: &mut AsciiCharsetCache = unsafe { &mut *cell.get() };
                    match Self::ensure_ascii_cache(cache, charset, charset_bytes) {
                        None => return None,
                        Some(Err(err)) => return Some(Err(err)),
                        Some(Ok(())) => {}
                    }
                    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len() >> 2);
                    Self::decode_ascii_cached(cache, bytes, &mut decoded);
                    Some(Ok(unsafe { String::from_utf8_unchecked(decoded) }))
                },
            );
            if let Some(res) = cached_res {
                return res;
            }
        }
        if !charset.is_ascii() {
            let mut out: String = String::new();
            Self::decode_unicode_into(charset, charset_bytes, decode_str, bytes, &mut out)?;
            return Ok(out);
        }
        let mut out: String = String::with_capacity(bytes.len() >> 2);
        Self::execute_into(charset, decode_str, &mut out)?;
        Ok(out)
    }
}
