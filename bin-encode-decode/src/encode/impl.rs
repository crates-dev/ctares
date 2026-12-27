use super::*;

/// Provides encoding functionality.
impl Encode {
    /// Compares two 64-byte charset slices for equality using x86_64 SSE2 128-bit vectors.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - First 64-byte buffer.
    /// - `*const u8` - Second 64-byte buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all 64 bytes match.
    #[cfg(target_arch = "x86_64")]
    #[inline(always)]
    unsafe fn eq_64_sse2(a: *const u8, b: *const u8) -> bool {
        unsafe {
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
            let any: __m128i = _mm_or_si128(_mm_or_si128(d0, d1), _mm_or_si128(d2, d3));
            _mm_movemask_epi8(_mm_cmpeq_epi8(any, _mm_set1_epi8(0))) == 0xFFFF
        }
    }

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

    /// Vectorized 128-bytes-in -> 512-bytes-out encoder using pure 512-bit x86_64 AVX-512 VBMI
    /// `_mm512_permutexvar_epi8` and `_mm512_permutex2var_epi8`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - 64-byte ASCII charset pointer.
    /// - `*const u8` - Input byte slice pointer.
    /// - `usize` - Input byte length (`>= 64`).
    /// - `*mut u8` - Output buffer pointer with capacity `>= len * 4`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512vbmi", not(debug_assertions)))]
    #[target_feature(enable = "avx512vbmi,avx512bw,avx512f")]
    unsafe fn encode_avx512vbmi_impl<const C2_CONTIG: bool>(
        tbl_ptr: *const u8,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) {
        unsafe {
            let tbl: __m512i = _mm512_loadu_si512(tbl_ptr.cast::<__m512i>());
            let c0_512: __m512i = _mm512_set1_epi8(*tbl_ptr as i8);
            let mask3: __m512i = _mm512_set1_epi8(3);
            let mask63: __m512i = _mm512_set1_epi8(SIX_BIT_MASK as i8);
            let pair_lo_idx: __m512i =
                _mm512_loadu_si512(VBMI_ENC_PAIR_LO.as_ptr().cast::<__m512i>());
            let pair_hi_idx: __m512i =
                _mm512_loadu_si512(VBMI_ENC_PAIR_HI.as_ptr().cast::<__m512i>());
            let quad_lo_idx: __m512i =
                _mm512_loadu_si512(VBMI_ENC_QUAD_LO.as_ptr().cast::<__m512i>());
            let quad_hi_idx: __m512i =
                _mm512_loadu_si512(VBMI_ENC_QUAD_HI.as_ptr().cast::<__m512i>());
            let mut idx: usize = 0;
            while idx + 128 <= len {
                let raw0: __m512i = _mm512_loadu_si512(in_ptr.add(idx).cast::<__m512i>());
                let raw1: __m512i = _mm512_loadu_si512(in_ptr.add(idx + 64).cast::<__m512i>());
                let b2_idx0: __m512i = _mm512_and_si512(_mm512_srli_epi16::<6>(raw0), mask3);
                let b2_idx1: __m512i = _mm512_and_si512(_mm512_srli_epi16::<6>(raw1), mask3);
                let (b2_0, b2_1): (__m512i, __m512i) = if C2_CONTIG {
                    (
                        _mm512_add_epi8(b2_idx0, c0_512),
                        _mm512_add_epi8(b2_idx1, c0_512),
                    )
                } else {
                    (
                        _mm512_permutexvar_epi8(b2_idx0, tbl),
                        _mm512_permutexvar_epi8(b2_idx1, tbl),
                    )
                };
                let b3_0: __m512i = _mm512_permutexvar_epi8(_mm512_and_si512(raw0, mask63), tbl);
                let b3_1: __m512i = _mm512_permutexvar_epi8(_mm512_and_si512(raw1, mask63), tbl);
                let p0_lo: __m512i = _mm512_permutex2var_epi8(b2_0, pair_lo_idx, b3_0);
                let p0_hi: __m512i = _mm512_permutex2var_epi8(b2_0, pair_hi_idx, b3_0);
                let p1_lo: __m512i = _mm512_permutex2var_epi8(b2_1, pair_lo_idx, b3_1);
                let p1_hi: __m512i = _mm512_permutex2var_epi8(b2_1, pair_hi_idx, b3_1);
                let dst: *mut __m512i = out_ptr.add(idx * 4).cast::<__m512i>();
                _mm512_storeu_si512(dst, _mm512_permutex2var_epi8(c0_512, quad_lo_idx, p0_lo));
                _mm512_storeu_si512(
                    dst.add(1),
                    _mm512_permutex2var_epi8(c0_512, quad_hi_idx, p0_lo),
                );
                _mm512_storeu_si512(
                    dst.add(2),
                    _mm512_permutex2var_epi8(c0_512, quad_lo_idx, p0_hi),
                );
                _mm512_storeu_si512(
                    dst.add(3),
                    _mm512_permutex2var_epi8(c0_512, quad_hi_idx, p0_hi),
                );
                _mm512_storeu_si512(
                    dst.add(4),
                    _mm512_permutex2var_epi8(c0_512, quad_lo_idx, p1_lo),
                );
                _mm512_storeu_si512(
                    dst.add(5),
                    _mm512_permutex2var_epi8(c0_512, quad_hi_idx, p1_lo),
                );
                _mm512_storeu_si512(
                    dst.add(6),
                    _mm512_permutex2var_epi8(c0_512, quad_lo_idx, p1_hi),
                );
                _mm512_storeu_si512(
                    dst.add(7),
                    _mm512_permutex2var_epi8(c0_512, quad_hi_idx, p1_hi),
                );
                idx += 128;
            }
            while idx < len {
                let off: usize = if idx + 64 <= len { idx } else { len - 64 };
                let raw: __m512i = _mm512_loadu_si512(in_ptr.add(off).cast::<__m512i>());
                let b2_idx: __m512i = _mm512_and_si512(_mm512_srli_epi16::<6>(raw), mask3);
                let b2: __m512i = if C2_CONTIG {
                    _mm512_add_epi8(b2_idx, c0_512)
                } else {
                    _mm512_permutexvar_epi8(b2_idx, tbl)
                };
                let b3: __m512i = _mm512_permutexvar_epi8(_mm512_and_si512(raw, mask63), tbl);
                let p_lo: __m512i = _mm512_permutex2var_epi8(b2, pair_lo_idx, b3);
                let p_hi: __m512i = _mm512_permutex2var_epi8(b2, pair_hi_idx, b3);
                let dst: *mut __m512i = out_ptr.add(off * 4).cast::<__m512i>();
                _mm512_storeu_si512(dst, _mm512_permutex2var_epi8(c0_512, quad_lo_idx, p_lo));
                _mm512_storeu_si512(
                    dst.add(1),
                    _mm512_permutex2var_epi8(c0_512, quad_hi_idx, p_lo),
                );
                _mm512_storeu_si512(
                    dst.add(2),
                    _mm512_permutex2var_epi8(c0_512, quad_lo_idx, p_hi),
                );
                _mm512_storeu_si512(
                    dst.add(3),
                    _mm512_permutex2var_epi8(c0_512, quad_hi_idx, p_hi),
                );
                if off + 64 >= len {
                    break;
                }
                idx += 64;
            }
        }
    }

    /// Dispatches x86_64 AVX-512 VBMI 128B/iter encoding between contiguous-`c2` and general charsets.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache.
    /// - `*const u8` - Input byte slice pointer.
    /// - `usize` - Input byte length (`>= 64`).
    /// - `*mut u8` - Output buffer pointer with capacity `>= len * 4`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx512vbmi", not(debug_assertions)))]
    #[target_feature(enable = "avx512vbmi,avx512bw,avx512f")]
    unsafe fn encode_avx512vbmi(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) {
        if cache.c2_contiguous {
            unsafe {
                Self::encode_avx512vbmi_impl::<true>(cache.charset.as_ptr(), in_ptr, len, out_ptr);
            }
        } else {
            unsafe {
                Self::encode_avx512vbmi_impl::<false>(cache.charset.as_ptr(), in_ptr, len, out_ptr);
            }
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

    /// Vectorized 64-bytes-in -> 256-bytes-out encoder using x86_64 AVX2 `vpshufb`.
    ///
    /// Processes two 32-byte input streams per iteration with contiguous `c2` additive fast path.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - 64-byte ASCII charset pointer.
    /// - `*const u8` - Input byte slice pointer.
    /// - `usize` - Input byte length (`>= 32`).
    /// - `*mut u8` - Output buffer pointer with capacity `>= len * 4`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn encode_avx2_impl<const C2_CONTIG: bool>(
        tbl_ptr: *const u8,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) {
        unsafe {
            let t0: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(tbl_ptr.cast::<__m128i>()));
            let t1: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(tbl_ptr.add(16).cast::<__m128i>()));
            let t2: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(tbl_ptr.add(32).cast::<__m128i>()));
            let t3: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(tbl_ptr.add(48).cast::<__m128i>()));
            let c0_vec: __m256i = _mm256_set1_epi8(*tbl_ptr as i8);
            let mask3: __m256i = _mm256_set1_epi8(3);
            let mask63: __m256i = _mm256_set1_epi8(SIX_BIT_MASK as i8);
            let v15: __m256i = _mm256_set1_epi8(15);
            let v16: __m256i = _mm256_set1_epi8(16);
            let v32: __m256i = _mm256_set1_epi8(32);
            let v48: __m256i = _mm256_set1_epi8(48);
            let mut idx: usize = 0;
            while idx + 64 <= len {
                let raw0: __m256i = _mm256_loadu_si256(in_ptr.add(idx).cast::<__m256i>());
                let raw1: __m256i = _mm256_loadu_si256(in_ptr.add(idx + 32).cast::<__m256i>());
                let b2_idx0: __m256i = _mm256_and_si256(_mm256_srli_epi16(raw0, 6), mask3);
                let b2_idx1: __m256i = _mm256_and_si256(_mm256_srli_epi16(raw1, 6), mask3);
                let b3_idx0: __m256i = _mm256_and_si256(raw0, mask63);
                let b3_idx1: __m256i = _mm256_and_si256(raw1, mask63);
                let (b2_0, b2_1): (__m256i, __m256i) = if C2_CONTIG {
                    (
                        _mm256_add_epi8(b2_idx0, c0_vec),
                        _mm256_add_epi8(b2_idx1, c0_vec),
                    )
                } else {
                    (
                        _mm256_shuffle_epi8(t0, b2_idx0),
                        _mm256_shuffle_epi8(t0, b2_idx1),
                    )
                };
                let q0_0: __m256i = _mm256_shuffle_epi8(
                    t0,
                    _mm256_or_si256(b3_idx0, _mm256_cmpgt_epi8(b3_idx0, v15)),
                );
                let i1_0: __m256i = _mm256_sub_epi8(b3_idx0, v16);
                let q1_0: __m256i =
                    _mm256_shuffle_epi8(t1, _mm256_or_si256(i1_0, _mm256_cmpgt_epi8(i1_0, v15)));
                let i2_0: __m256i = _mm256_sub_epi8(b3_idx0, v32);
                let q2_0: __m256i =
                    _mm256_shuffle_epi8(t2, _mm256_or_si256(i2_0, _mm256_cmpgt_epi8(i2_0, v15)));
                let q3_0: __m256i = _mm256_shuffle_epi8(t3, _mm256_sub_epi8(b3_idx0, v48));
                let b3_0: __m256i =
                    _mm256_or_si256(_mm256_or_si256(q0_0, q1_0), _mm256_or_si256(q2_0, q3_0));
                let q0_1: __m256i = _mm256_shuffle_epi8(
                    t0,
                    _mm256_or_si256(b3_idx1, _mm256_cmpgt_epi8(b3_idx1, v15)),
                );
                let i1_1: __m256i = _mm256_sub_epi8(b3_idx1, v16);
                let q1_1: __m256i =
                    _mm256_shuffle_epi8(t1, _mm256_or_si256(i1_1, _mm256_cmpgt_epi8(i1_1, v15)));
                let i2_1: __m256i = _mm256_sub_epi8(b3_idx1, v32);
                let q2_1: __m256i =
                    _mm256_shuffle_epi8(t2, _mm256_or_si256(i2_1, _mm256_cmpgt_epi8(i2_1, v15)));
                let q3_1: __m256i = _mm256_shuffle_epi8(t3, _mm256_sub_epi8(b3_idx1, v48));
                let b3_1: __m256i =
                    _mm256_or_si256(_mm256_or_si256(q0_1, q1_1), _mm256_or_si256(q2_1, q3_1));
                let dst: *mut __m256i = out_ptr.add(idx * 4).cast::<__m256i>();
                let b23_lo0: __m256i = _mm256_unpacklo_epi8(b2_0, b3_0);
                let b23_hi0: __m256i = _mm256_unpackhi_epi8(b2_0, b3_0);
                let p0: __m256i = _mm256_unpacklo_epi16(c0_vec, b23_lo0);
                let p1: __m256i = _mm256_unpackhi_epi16(c0_vec, b23_lo0);
                let p2: __m256i = _mm256_unpacklo_epi16(c0_vec, b23_hi0);
                let p3: __m256i = _mm256_unpackhi_epi16(c0_vec, b23_hi0);
                _mm256_storeu_si256(dst, _mm256_permute2x128_si256::<0x20>(p0, p1));
                _mm256_storeu_si256(dst.add(1), _mm256_permute2x128_si256::<0x20>(p2, p3));
                _mm256_storeu_si256(dst.add(2), _mm256_permute2x128_si256::<0x31>(p0, p1));
                _mm256_storeu_si256(dst.add(3), _mm256_permute2x128_si256::<0x31>(p2, p3));
                let b23_lo1: __m256i = _mm256_unpacklo_epi8(b2_1, b3_1);
                let b23_hi1: __m256i = _mm256_unpackhi_epi8(b2_1, b3_1);
                let r0: __m256i = _mm256_unpacklo_epi16(c0_vec, b23_lo1);
                let r1: __m256i = _mm256_unpackhi_epi16(c0_vec, b23_lo1);
                let r2: __m256i = _mm256_unpacklo_epi16(c0_vec, b23_hi1);
                let r3: __m256i = _mm256_unpackhi_epi16(c0_vec, b23_hi1);
                _mm256_storeu_si256(dst.add(4), _mm256_permute2x128_si256::<0x20>(r0, r1));
                _mm256_storeu_si256(dst.add(5), _mm256_permute2x128_si256::<0x20>(r2, r3));
                _mm256_storeu_si256(dst.add(6), _mm256_permute2x128_si256::<0x31>(r0, r1));
                _mm256_storeu_si256(dst.add(7), _mm256_permute2x128_si256::<0x31>(r2, r3));
                idx += 64;
            }
            while idx < len {
                let off: usize = if idx + 32 <= len { idx } else { len - 32 };
                let raw: __m256i = _mm256_loadu_si256(in_ptr.add(off).cast::<__m256i>());
                let b2_idx: __m256i = _mm256_and_si256(_mm256_srli_epi16(raw, 6), mask3);
                let b3_idx: __m256i = _mm256_and_si256(raw, mask63);
                let b2: __m256i = if C2_CONTIG {
                    _mm256_add_epi8(b2_idx, c0_vec)
                } else {
                    _mm256_shuffle_epi8(t0, b2_idx)
                };
                let q0: __m256i = _mm256_shuffle_epi8(
                    t0,
                    _mm256_or_si256(b3_idx, _mm256_cmpgt_epi8(b3_idx, v15)),
                );
                let i1: __m256i = _mm256_sub_epi8(b3_idx, v16);
                let q1: __m256i =
                    _mm256_shuffle_epi8(t1, _mm256_or_si256(i1, _mm256_cmpgt_epi8(i1, v15)));
                let i2: __m256i = _mm256_sub_epi8(b3_idx, v32);
                let q2: __m256i =
                    _mm256_shuffle_epi8(t2, _mm256_or_si256(i2, _mm256_cmpgt_epi8(i2, v15)));
                let i3: __m256i = _mm256_sub_epi8(b3_idx, v48);
                let q3: __m256i = _mm256_shuffle_epi8(t3, i3);
                let b3: __m256i = _mm256_or_si256(_mm256_or_si256(q0, q1), _mm256_or_si256(q2, q3));
                let b23_lo: __m256i = _mm256_unpacklo_epi8(b2, b3);
                let b23_hi: __m256i = _mm256_unpackhi_epi8(b2, b3);
                let p0: __m256i = _mm256_unpacklo_epi16(c0_vec, b23_lo);
                let p1: __m256i = _mm256_unpackhi_epi16(c0_vec, b23_lo);
                let p2: __m256i = _mm256_unpacklo_epi16(c0_vec, b23_hi);
                let p3: __m256i = _mm256_unpackhi_epi16(c0_vec, b23_hi);
                let dst: *mut __m256i = out_ptr.add(off * 4).cast::<__m256i>();
                _mm256_storeu_si256(dst, _mm256_permute2x128_si256::<0x20>(p0, p1));
                _mm256_storeu_si256(dst.add(1), _mm256_permute2x128_si256::<0x20>(p2, p3));
                _mm256_storeu_si256(dst.add(2), _mm256_permute2x128_si256::<0x31>(p0, p1));
                _mm256_storeu_si256(dst.add(3), _mm256_permute2x128_si256::<0x31>(p2, p3));
                if off + 32 >= len {
                    break;
                }
                idx += 32;
            }
        }
    }

    /// Dispatches x86_64 AVX2 64B/iter encoding between contiguous-`c2` and general charsets.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache.
    /// - `*const u8` - Input byte slice pointer.
    /// - `usize` - Input byte length (`>= 32`).
    /// - `*mut u8` - Output buffer pointer with capacity `>= len * 4`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn encode_avx2(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
    ) {
        if cache.c2_contiguous {
            unsafe {
                Self::encode_avx2_impl::<true>(cache.charset.as_ptr(), in_ptr, len, out_ptr);
            }
        } else {
            unsafe {
                Self::encode_avx2_impl::<false>(cache.charset.as_ptr(), in_ptr, len, out_ptr);
            }
        }
    }

    /// Returns whether runtime CPU detection confirms x86_64 SSSE3 support.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when SSSE3 is available.
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "ssse3"))]
    #[cfg(not(debug_assertions))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn has_x86_ssse3() -> bool {
        is_x86_feature_detected!("ssse3")
    }

    /// Vectorized 16-bytes-in -> 64-bytes-out encoder using x86_64 SSSE3 `pshufb`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - 64-byte ASCII charset pointer.
    /// - `*const u8` - Input byte slice pointer.
    /// - `usize` - Input byte length (`>= 16`).
    /// - `*mut u8` - Output buffer pointer with capacity `>= len * 4`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "ssse3", not(debug_assertions)))]
    #[target_feature(enable = "ssse3")]
    unsafe fn encode_ssse3(tbl_ptr: *const u8, in_ptr: *const u8, len: usize, out_ptr: *mut u8) {
        unsafe {
            let t0: __m128i = _mm_loadu_si128(tbl_ptr.cast::<__m128i>());
            let t1: __m128i = _mm_loadu_si128(tbl_ptr.add(16).cast::<__m128i>());
            let t2: __m128i = _mm_loadu_si128(tbl_ptr.add(32).cast::<__m128i>());
            let t3: __m128i = _mm_loadu_si128(tbl_ptr.add(48).cast::<__m128i>());
            let c0_vec: __m128i = _mm_set1_epi8(*tbl_ptr as i8);
            let mask3: __m128i = _mm_set1_epi8(3);
            let mask63: __m128i = _mm_set1_epi8(SIX_BIT_MASK as i8);
            let v15: __m128i = _mm_set1_epi8(15);
            let v16: __m128i = _mm_set1_epi8(16);
            let v32: __m128i = _mm_set1_epi8(32);
            let v48: __m128i = _mm_set1_epi8(48);
            let mut idx: usize = 0;
            loop {
                let off: usize = if idx + 16 <= len { idx } else { len - 16 };
                let raw: __m128i = _mm_loadu_si128(in_ptr.add(off).cast::<__m128i>());
                let b2_idx: __m128i = _mm_and_si128(_mm_srli_epi16(raw, 6), mask3);
                let b3_idx: __m128i = _mm_and_si128(raw, mask63);
                let b2: __m128i = _mm_shuffle_epi8(t0, b2_idx);
                let q0: __m128i =
                    _mm_shuffle_epi8(t0, _mm_or_si128(b3_idx, _mm_cmpgt_epi8(b3_idx, v15)));
                let i1: __m128i = _mm_sub_epi8(b3_idx, v16);
                let q1: __m128i = _mm_shuffle_epi8(t1, _mm_or_si128(i1, _mm_cmpgt_epi8(i1, v15)));
                let i2: __m128i = _mm_sub_epi8(b3_idx, v32);
                let q2: __m128i = _mm_shuffle_epi8(t2, _mm_or_si128(i2, _mm_cmpgt_epi8(i2, v15)));
                let i3: __m128i = _mm_sub_epi8(b3_idx, v48);
                let q3: __m128i = _mm_shuffle_epi8(t3, i3);
                let b3: __m128i = _mm_or_si128(_mm_or_si128(q0, q1), _mm_or_si128(q2, q3));
                let b23_lo: __m128i = _mm_unpacklo_epi8(b2, b3);
                let b23_hi: __m128i = _mm_unpackhi_epi8(b2, b3);
                let dst: *mut __m128i = out_ptr.add(off * 4).cast::<__m128i>();
                _mm_storeu_si128(dst, _mm_unpacklo_epi16(c0_vec, b23_lo));
                _mm_storeu_si128(dst.add(1), _mm_unpackhi_epi16(c0_vec, b23_lo));
                _mm_storeu_si128(dst.add(2), _mm_unpacklo_epi16(c0_vec, b23_hi));
                _mm_storeu_si128(dst.add(3), _mm_unpackhi_epi16(c0_vec, b23_hi));
                if off + 16 >= len {
                    break;
                }
                idx += 16;
            }
        }
    }

    /// Ensures the thread-local 64-byte ASCII charset cache matches `table`.
    ///
    /// # Arguments
    ///
    /// - `&mut AsciiCharsetCache` - Thread-local cache slot.
    /// - `&str` - Candidate 64-byte charset string.
    /// - `&[u8]` - Raw byte view of `charset` (length `CHARSET_LEN`).
    ///
    /// # Returns
    ///
    /// - `Option<Result<(), EncodeError>>` - `None` if `charset` is non-ASCII, `Some(Err)` if invalid, `Some(Ok(()))` when cached.
    #[inline(always)]
    fn ensure_ascii_cache(
        cache: &mut AsciiCharsetCache,
        charset: &str,
        table: &[u8],
    ) -> Option<Result<(), EncodeError>> {
        #[cfg(target_arch = "aarch64")]
        let cache_hit: bool = cache.valid
            && unsafe {
                let a: *const u8 = cache.charset.as_ptr();
                let b: *const u8 = table.as_ptr();
                let d0: uint8x16_t = veorq_u8(vld1q_u8(a), vld1q_u8(b));
                let d1: uint8x16_t = veorq_u8(vld1q_u8(a.add(16)), vld1q_u8(b.add(16)));
                let d2: uint8x16_t = veorq_u8(vld1q_u8(a.add(32)), vld1q_u8(b.add(32)));
                let d3: uint8x16_t = veorq_u8(vld1q_u8(a.add(48)), vld1q_u8(b.add(48)));
                vmaxvq_u8(vorrq_u8(vorrq_u8(d0, d1), vorrq_u8(d2, d3))) == 0
            };
        #[cfg(target_arch = "x86_64")]
        let cache_hit: bool =
            cache.valid && unsafe { Self::eq_64_sse2(cache.charset.as_ptr(), table.as_ptr()) };
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let cache_hit: bool = cache.valid && cache.charset.as_slice() == table;
        if !cache_hit {
            if !charset.is_ascii() {
                return None;
            }
            let Some(lut) = Charset::build_ascii_decode_lut_exact(table) else {
                return Some(Err(EncodeError::CharsetError));
            };
            Charset::populate_ascii_cache(cache, table, lut);
        }
        Some(Ok(()))
    }

    /// Baseline SSE2 encoder for contiguous 64-byte ASCII charsets (`charset[i] == c0 + i`) with zero table lookups.
    ///
    /// # Arguments
    ///
    /// - `u8` - Base ASCII byte `charset[0]`.
    /// - `*const u8` - Input byte pointer.
    /// - `usize` - Input byte length (`>= 16`).
    /// - `*mut u8` - Output byte pointer with capacity `>= len * 4`.
    #[cfg(target_arch = "x86_64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn encode_sse2_contiguous(c0: u8, in_ptr: *const u8, len: usize, out_ptr: *mut u8) {
        unsafe {
            let c0_vec: __m128i = _mm_set1_epi8(c0 as i8);
            let mask63: __m128i = _mm_set1_epi8(SIX_BIT_MASK as i8);
            let mask3: __m128i = _mm_set1_epi8(3);
            let mut idx: usize = 0;
            while idx + 16 <= len {
                let raw: __m128i = _mm_loadu_si128(in_ptr.add(idx).cast::<__m128i>());
                let b2: __m128i =
                    _mm_add_epi8(_mm_and_si128(_mm_srli_epi16::<6>(raw), mask3), c0_vec);
                let b3: __m128i = _mm_add_epi8(_mm_and_si128(raw, mask63), c0_vec);
                let b23_lo: __m128i = _mm_unpacklo_epi8(b2, b3);
                let b23_hi: __m128i = _mm_unpackhi_epi8(b2, b3);
                let dst: *mut __m128i = out_ptr.add(idx * 4).cast::<__m128i>();
                _mm_storeu_si128(dst, _mm_unpacklo_epi16(c0_vec, b23_lo));
                _mm_storeu_si128(dst.add(1), _mm_unpackhi_epi16(c0_vec, b23_lo));
                _mm_storeu_si128(dst.add(2), _mm_unpacklo_epi16(c0_vec, b23_hi));
                _mm_storeu_si128(dst.add(3), _mm_unpackhi_epi16(c0_vec, b23_hi));
                idx += 16;
            }
            if idx < len {
                let tail: usize = len - 16;
                let raw: __m128i = _mm_loadu_si128(in_ptr.add(tail).cast::<__m128i>());
                let b2: __m128i =
                    _mm_add_epi8(_mm_and_si128(_mm_srli_epi16::<6>(raw), mask3), c0_vec);
                let b3: __m128i = _mm_add_epi8(_mm_and_si128(raw, mask63), c0_vec);
                let b23_lo: __m128i = _mm_unpacklo_epi8(b2, b3);
                let b23_hi: __m128i = _mm_unpackhi_epi8(b2, b3);
                let dst: *mut __m128i = out_ptr.add(tail * 4).cast::<__m128i>();
                _mm_storeu_si128(dst, _mm_unpacklo_epi16(c0_vec, b23_lo));
                _mm_storeu_si128(dst.add(1), _mm_unpackhi_epi16(c0_vec, b23_lo));
                _mm_storeu_si128(dst.add(2), _mm_unpacklo_epi16(c0_vec, b23_hi));
                _mm_storeu_si128(dst.add(3), _mm_unpackhi_epi16(c0_vec, b23_hi));
            }
        }
    }

    /// Vectorized NEON encoder for contiguous 64-byte ASCII charsets (`charset[i] == c0 + i`) with zero table lookups.
    ///
    /// # Arguments
    ///
    /// - `u8` - Base ASCII byte `charset[0]`.
    /// - `*const u8` - Input byte pointer.
    /// - `usize` - Input byte length (`>= 16`).
    /// - `*mut u8` - Output byte pointer with capacity `>= len * 4`.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn encode_neon_contiguous(c0: u8, in_ptr: *const u8, len: usize, out_ptr: *mut u8) {
        unsafe {
            let c0_vec: uint8x16_t = vdupq_n_u8(c0);
            let mask63: uint8x16_t = vdupq_n_u8(SIX_BIT_MASK);
            let mut idx: usize = 0;
            while idx + 64 <= len {
                let raw0: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                let raw1: uint8x16_t = vld1q_u8(in_ptr.add(idx + 16));
                let raw2: uint8x16_t = vld1q_u8(in_ptr.add(idx + 32));
                let raw3: uint8x16_t = vld1q_u8(in_ptr.add(idx + 48));
                let b2_0: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw0), c0_vec);
                let b3_0: uint8x16_t = vaddq_u8(vandq_u8(raw0, mask63), c0_vec);
                let b2_1: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw1), c0_vec);
                let b3_1: uint8x16_t = vaddq_u8(vandq_u8(raw1, mask63), c0_vec);
                let b2_2: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw2), c0_vec);
                let b3_2: uint8x16_t = vaddq_u8(vandq_u8(raw2, mask63), c0_vec);
                let b2_3: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw3), c0_vec);
                let b3_3: uint8x16_t = vaddq_u8(vandq_u8(raw3, mask63), c0_vec);
                let dst0: *mut u8 = out_ptr.add(idx * 4);
                vst4q_u8(dst0, uint8x16x4_t(c0_vec, c0_vec, b2_0, b3_0));
                vst4q_u8(dst0.add(64), uint8x16x4_t(c0_vec, c0_vec, b2_1, b3_1));
                vst4q_u8(dst0.add(128), uint8x16x4_t(c0_vec, c0_vec, b2_2, b3_2));
                vst4q_u8(dst0.add(192), uint8x16x4_t(c0_vec, c0_vec, b2_3, b3_3));
                idx += 64;
            }
            while idx + 16 <= len {
                let raw: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                let b2: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw), c0_vec);
                let b3: uint8x16_t = vaddq_u8(vandq_u8(raw, mask63), c0_vec);
                vst4q_u8(out_ptr.add(idx * 4), uint8x16x4_t(c0_vec, c0_vec, b2, b3));
                idx += 16;
            }
            if idx < len {
                let tail: usize = len - 16;
                let raw: uint8x16_t = vld1q_u8(in_ptr.add(tail));
                let b2: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw), c0_vec);
                let b3: uint8x16_t = vaddq_u8(vandq_u8(raw, mask63), c0_vec);
                vst4q_u8(out_ptr.add(tail * 4), uint8x16x4_t(c0_vec, c0_vec, b2, b3));
            }
        }
    }

    /// Vectorized NEON encoder parameterized by a zero-cost `b2` mapper using zero-permute `vst4q_u8` stores.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache.
    /// - `*const u8` - Input byte pointer.
    /// - `usize` - Input byte length (`>= 16`).
    /// - `*mut u8` - Output byte pointer with capacity `>= len * 4`.
    /// - `F` - Inlined mapper converting a 16-byte raw vector into its `b2` encoded vector.
    #[cfg(target_arch = "aarch64")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn encode_neon_with<F>(
        cache: &AsciiCharsetCache,
        in_ptr: *const u8,
        len: usize,
        out_ptr: *mut u8,
        map_b2: F,
    ) where
        F: Fn(uint8x16_t, uint8x16_t, uint8x16_t) -> uint8x16_t,
    {
        unsafe {
            let tbl_ptr: *const u8 = cache.charset.as_ptr();
            let tbl: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(tbl_ptr),
                vld1q_u8(tbl_ptr.add(16)),
                vld1q_u8(tbl_ptr.add(32)),
                vld1q_u8(tbl_ptr.add(48)),
            );
            let c0_vec: uint8x16_t = vdupq_n_u8(cache.charset[0]);
            let mask63: uint8x16_t = vdupq_n_u8(SIX_BIT_MASK);
            let mut idx: usize = 0;
            while idx + 64 <= len {
                let raw0: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                let raw1: uint8x16_t = vld1q_u8(in_ptr.add(idx + 16));
                let raw2: uint8x16_t = vld1q_u8(in_ptr.add(idx + 32));
                let raw3: uint8x16_t = vld1q_u8(in_ptr.add(idx + 48));
                let b3_0: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw0, mask63));
                let b3_1: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw1, mask63));
                let b3_2: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw2, mask63));
                let b3_3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw3, mask63));
                let b2_0: uint8x16_t = map_b2(raw0, tbl.0, c0_vec);
                let b2_1: uint8x16_t = map_b2(raw1, tbl.0, c0_vec);
                let b2_2: uint8x16_t = map_b2(raw2, tbl.0, c0_vec);
                let b2_3: uint8x16_t = map_b2(raw3, tbl.0, c0_vec);
                let dst0: *mut u8 = out_ptr.add(idx * 4);
                vst4q_u8(dst0, uint8x16x4_t(c0_vec, c0_vec, b2_0, b3_0));
                vst4q_u8(dst0.add(64), uint8x16x4_t(c0_vec, c0_vec, b2_1, b3_1));
                vst4q_u8(dst0.add(128), uint8x16x4_t(c0_vec, c0_vec, b2_2, b3_2));
                vst4q_u8(dst0.add(192), uint8x16x4_t(c0_vec, c0_vec, b2_3, b3_3));
                idx += 64;
            }
            while idx + 16 <= len {
                let raw: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                let b2: uint8x16_t = map_b2(raw, tbl.0, c0_vec);
                let b3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw, mask63));
                vst4q_u8(out_ptr.add(idx * 4), uint8x16x4_t(c0_vec, c0_vec, b2, b3));
                idx += 16;
            }
            if idx < len {
                let tail: usize = len - 16;
                let raw: uint8x16_t = vld1q_u8(in_ptr.add(tail));
                let b2: uint8x16_t = map_b2(raw, tbl.0, c0_vec);
                let b3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw, mask63));
                vst4q_u8(out_ptr.add(tail * 4), uint8x16x4_t(c0_vec, c0_vec, b2, b3));
            }
        }
    }

    /// Encodes `input` into `out` (which must have capacity `>= input.len() * 4` and len `0`) using a cached 64-byte ASCII charset.
    ///
    /// # Arguments
    ///
    /// - `&AsciiCharsetCache` - Populated ASCII charset cache.
    /// - `&[u8]` - Raw input bytes to encode.
    /// - `&mut Vec<u8>` - Empty output byte buffer with capacity `>= input.len() * 4`.
    #[inline(always)]
    fn encode_ascii_cached(cache: &AsciiCharsetCache, input: &[u8], out: &mut Vec<u8>) {
        let out_len: usize = input.len() * 4;
        let enc_lut_ptr: *const u32 = cache.encode_lut.as_ptr();
        let out_u32: *mut u32 = out.as_mut_ptr().cast::<u32>();
        let mut idx: usize = 0;
        let len: usize = input.len();
        let in_ptr: *const u8 = input.as_ptr();
        #[cfg(target_arch = "aarch64")]
        if len >= 16 {
            if cache.all_contiguous {
                unsafe {
                    Self::encode_neon_contiguous(cache.charset[0], in_ptr, len, out.as_mut_ptr());
                }
            } else if cache.c2_contiguous {
                unsafe {
                    Self::encode_neon_with(
                        cache,
                        in_ptr,
                        len,
                        out.as_mut_ptr(),
                        |raw: uint8x16_t, _tbl0: uint8x16_t, c0: uint8x16_t| -> uint8x16_t {
                            vaddq_u8(vshrq_n_u8::<6>(raw), c0)
                        },
                    );
                }
            } else {
                unsafe {
                    Self::encode_neon_with(
                        cache,
                        in_ptr,
                        len,
                        out.as_mut_ptr(),
                        |raw: uint8x16_t, tbl0: uint8x16_t, _c0: uint8x16_t| -> uint8x16_t {
                            vqtbl1q_u8(tbl0, vshrq_n_u8::<6>(raw))
                        },
                    );
                }
            }
            idx = len;
        } else if len >= 8 {
            unsafe {
                let tbl_ptr: *const u8 = cache.charset.as_ptr();
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(tbl_ptr),
                    vld1q_u8(tbl_ptr.add(16)),
                    vld1q_u8(tbl_ptr.add(32)),
                    vld1q_u8(tbl_ptr.add(48)),
                );
                let c0_vec: uint8x8_t = vdup_n_u8(cache.charset[0]);
                let mask63: uint8x8_t = vdup_n_u8(SIX_BIT_MASK);
                let out_ptr: *mut u8 = out.as_mut_ptr();
                let raw0: uint8x8_t = vld1_u8(in_ptr);
                let b2_0: uint8x8_t = vqtbl1_u8(tbl.0, vshr_n_u8(raw0, 6));
                let b3_0: uint8x8_t = vqtbl4_u8(tbl, vand_u8(raw0, mask63));
                vst4_u8(out_ptr, uint8x8x4_t(c0_vec, c0_vec, b2_0, b3_0));
                if len > 8 {
                    let tail: usize = len - 8;
                    let raw1: uint8x8_t = vld1_u8(in_ptr.add(tail));
                    let b2_1: uint8x8_t = vqtbl1_u8(tbl.0, vshr_n_u8(raw1, 6));
                    let b3_1: uint8x8_t = vqtbl4_u8(tbl, vand_u8(raw1, mask63));
                    vst4_u8(
                        out_ptr.add(tail * 4),
                        uint8x8x4_t(c0_vec, c0_vec, b2_1, b3_1),
                    );
                }
                idx = len;
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "avx512vbmi", not(debug_assertions)))]
        if len >= 64 {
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
                unsafe {
                    Self::encode_avx512vbmi(cache, in_ptr, len, out.as_mut_ptr());
                }
                idx = len;
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
        if idx == 0 && len >= 32 {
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
                unsafe {
                    Self::encode_avx2(cache, in_ptr, len, out.as_mut_ptr());
                }
                idx = len;
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(not(debug_assertions))]
        if idx == 0 && len >= 16 && cache.all_contiguous {
            unsafe {
                Self::encode_sse2_contiguous(cache.charset[0], in_ptr, len, out.as_mut_ptr());
            }
            idx = len;
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(debug_assertions)]
        #[cfg(any(target_feature = "avx512vbmi", target_feature = "avx2"))]
        if idx == 0 && len >= 16 && cache.all_contiguous {
            unsafe {
                Self::encode_sse2_contiguous(cache.charset[0], in_ptr, len, out.as_mut_ptr());
            }
            idx = len;
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(debug_assertions)]
        #[cfg(not(target_feature = "avx512vbmi"))]
        #[cfg(not(target_feature = "avx2"))]
        if len >= 16 && cache.all_contiguous {
            unsafe {
                Self::encode_sse2_contiguous(cache.charset[0], in_ptr, len, out.as_mut_ptr());
            }
            idx = len;
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(target_feature = "ssse3")]
        if idx == 0 && len >= 16 {
            unsafe {
                Self::encode_ssse3(cache.charset.as_ptr(), in_ptr, len, out.as_mut_ptr());
            }
            idx = len;
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(not(target_feature = "ssse3"))]
        #[cfg(not(debug_assertions))]
        if idx == 0 && len >= 16 && Self::has_x86_ssse3() {
            unsafe {
                Self::encode_ssse3(cache.charset.as_ptr(), in_ptr, len, out.as_mut_ptr());
            }
            idx = len;
        }
        while idx + 4 <= len {
            unsafe {
                let x0: usize = *in_ptr.add(idx) as usize;
                let x1: usize = *in_ptr.add(idx + 1) as usize;
                let x2: usize = *in_ptr.add(idx + 2) as usize;
                let x3: usize = *in_ptr.add(idx + 3) as usize;
                out_u32.add(idx).write_unaligned(*enc_lut_ptr.add(x0));
                out_u32.add(idx + 1).write_unaligned(*enc_lut_ptr.add(x1));
                out_u32.add(idx + 2).write_unaligned(*enc_lut_ptr.add(x2));
                out_u32.add(idx + 3).write_unaligned(*enc_lut_ptr.add(x3));
            }
            idx += 4;
        }
        while idx < len {
            unsafe {
                let x: usize = *in_ptr.add(idx) as usize;
                out_u32.add(idx).write_unaligned(*enc_lut_ptr.add(x));
            }
            idx += 1;
        }
        unsafe {
            out.set_len(out_len);
        }
    }

    /// Vectorized 16-bytes-in NEON encoder for uniform single-prefix and dual-prefix Unicode charsets.
    ///
    /// Emits 64 UTF-8 characters (`128`, `192`, or `256` bytes) per iteration using `vqtbl4q_u8` and
    /// `vst2q_u8`/`vst3q_u8`/`vst4q_u8`, returning `(consumed_in_bytes, written_out_bytes)`.
    ///
    /// # Arguments
    ///
    /// - `&UnicodeCharsetCache` - Populated single- or dual-prefix uniform Unicode charset cache.
    /// - `*const u8` - Input byte pointer.
    /// - `usize` - Total input byte length.
    /// - `*mut u8` - Output byte pointer with sufficient capacity.
    /// - `usize` - Uniform UTF-8 width (`2`, `3`, or `4`).
    ///
    /// # Returns
    ///
    /// - `(usize, usize)` - `(consumed_input_bytes, written_output_bytes)`.
    #[cfg(target_arch = "aarch64")]
    #[inline]
    unsafe fn encode_unicode_prefix_neon(
        cache: &UnicodeCharsetCache,
        in_ptr: *const u8,
        in_len: usize,
        dst: *mut u8,
        w: usize,
    ) -> (usize, usize) {
        unsafe {
            let tail_ptr: *const u8 = cache.single_prefix_enc_tail.as_ptr();
            let tail_tbl: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(tail_ptr),
                vld1q_u8(tail_ptr.add(16)),
                vld1q_u8(tail_ptr.add(32)),
                vld1q_u8(tail_ptr.add(48)),
            );
            let c0: [u8; 4] = cache.utf8_bufs[0];
            let t0_u16: uint16x8_t = vreinterpretq_u16_u8(vdupq_n_u8(c0[w - 1]));
            let mask63: uint8x16_t = vdupq_n_u8(SIX_BIT_MASK);
            let va0: uint8x16_t = vdupq_n_u8(c0[0]);
            let va1: uint8x16_t = vdupq_n_u8(c0[1]);
            let va2: uint8x16_t = vdupq_n_u8(c0[2]);
            let mut i: usize = 0;
            let mut out_len: usize = 0;
            if cache.uniform_single_prefix {
                while i + 16 <= in_len {
                    let raw: uint8x16_t = vld1q_u8(in_ptr.add(i));
                    let t2: uint8x16_t = vqtbl1q_u8(tail_tbl.0, vshrq_n_u8::<6>(raw));
                    let t3: uint8x16_t = vqtbl4q_u8(tail_tbl, vandq_u8(raw, mask63));
                    let tb0: uint16x8_t = vreinterpretq_u16_u8(vzip1q_u8(t2, t3));
                    let tb1: uint16x8_t = vreinterpretq_u16_u8(vzip2q_u8(t2, t3));
                    let s0: uint8x16_t = vreinterpretq_u8_u16(vzip1q_u16(t0_u16, tb0));
                    let s1: uint8x16_t = vreinterpretq_u8_u16(vzip2q_u16(t0_u16, tb0));
                    let s2: uint8x16_t = vreinterpretq_u8_u16(vzip1q_u16(t0_u16, tb1));
                    let s3: uint8x16_t = vreinterpretq_u8_u16(vzip2q_u16(t0_u16, tb1));
                    let d: *mut u8 = dst.add(out_len);
                    if w == 3 {
                        vst3q_u8(d, uint8x16x3_t(va0, va1, s0));
                        vst3q_u8(d.add(48), uint8x16x3_t(va0, va1, s1));
                        vst3q_u8(d.add(96), uint8x16x3_t(va0, va1, s2));
                        vst3q_u8(d.add(144), uint8x16x3_t(va0, va1, s3));
                        out_len += 192;
                    } else if w == 2 {
                        vst2q_u8(d, uint8x16x2_t(va0, s0));
                        vst2q_u8(d.add(32), uint8x16x2_t(va0, s1));
                        vst2q_u8(d.add(64), uint8x16x2_t(va0, s2));
                        vst2q_u8(d.add(96), uint8x16x2_t(va0, s3));
                        out_len += 128;
                    } else {
                        vst4q_u8(d, uint8x16x4_t(va0, va1, va2, s0));
                        vst4q_u8(d.add(64), uint8x16x4_t(va0, va1, va2, s1));
                        vst4q_u8(d.add(128), uint8x16x4_t(va0, va1, va2, s2));
                        vst4q_u8(d.add(192), uint8x16x4_t(va0, va1, va2, s3));
                        out_len += 256;
                    }
                    i += 16;
                }
            } else {
                let is_b_ptr: *const u8 = cache.dual_prefix_enc_is_b.as_ptr();
                let is_b_tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(is_b_ptr),
                    vld1q_u8(is_b_ptr.add(16)),
                    vld1q_u8(is_b_ptr.add(32)),
                    vld1q_u8(is_b_ptr.add(48)),
                );
                let pb: [u8; 4] = cache.dual_prefix_b;
                let vb0: uint8x16_t = vdupq_n_u8(pb[0]);
                let vb1: uint8x16_t = vdupq_n_u8(pb[1]);
                let vb2: uint8x16_t = vdupq_n_u8(pb[2]);
                let z_u16: uint16x8_t = vreinterpretq_u16_u8(vdupq_n_u8(0));
                while i + 16 <= in_len {
                    let raw: uint8x16_t = vld1q_u8(in_ptr.add(i));
                    let hi2: uint8x16_t = vshrq_n_u8::<6>(raw);
                    let lo6: uint8x16_t = vandq_u8(raw, mask63);
                    let t2: uint8x16_t = vqtbl1q_u8(tail_tbl.0, hi2);
                    let t3: uint8x16_t = vqtbl4q_u8(tail_tbl, lo6);
                    let b2: uint8x16_t = vqtbl1q_u8(is_b_tbl.0, hi2);
                    let b3: uint8x16_t = vqtbl4q_u8(is_b_tbl, lo6);
                    let tb0: uint16x8_t = vreinterpretq_u16_u8(vzip1q_u8(t2, t3));
                    let tb1: uint16x8_t = vreinterpretq_u16_u8(vzip2q_u8(t2, t3));
                    let s0: uint8x16_t = vreinterpretq_u8_u16(vzip1q_u16(t0_u16, tb0));
                    let s1: uint8x16_t = vreinterpretq_u8_u16(vzip2q_u16(t0_u16, tb0));
                    let s2: uint8x16_t = vreinterpretq_u8_u16(vzip1q_u16(t0_u16, tb1));
                    let s3: uint8x16_t = vreinterpretq_u8_u16(vzip2q_u16(t0_u16, tb1));
                    let mb0: uint16x8_t = vreinterpretq_u16_u8(vzip1q_u8(b2, b3));
                    let mb1: uint16x8_t = vreinterpretq_u16_u8(vzip2q_u8(b2, b3));
                    let m0: uint8x16_t = vreinterpretq_u8_u16(vzip1q_u16(z_u16, mb0));
                    let m1: uint8x16_t = vreinterpretq_u8_u16(vzip2q_u16(z_u16, mb0));
                    let m2: uint8x16_t = vreinterpretq_u8_u16(vzip1q_u16(z_u16, mb1));
                    let m3: uint8x16_t = vreinterpretq_u8_u16(vzip2q_u16(z_u16, mb1));
                    let d: *mut u8 = dst.add(out_len);
                    if w == 3 {
                        vst3q_u8(
                            d,
                            uint8x16x3_t(vbslq_u8(m0, vb0, va0), vbslq_u8(m0, vb1, va1), s0),
                        );
                        vst3q_u8(
                            d.add(48),
                            uint8x16x3_t(vbslq_u8(m1, vb0, va0), vbslq_u8(m1, vb1, va1), s1),
                        );
                        vst3q_u8(
                            d.add(96),
                            uint8x16x3_t(vbslq_u8(m2, vb0, va0), vbslq_u8(m2, vb1, va1), s2),
                        );
                        vst3q_u8(
                            d.add(144),
                            uint8x16x3_t(vbslq_u8(m3, vb0, va0), vbslq_u8(m3, vb1, va1), s3),
                        );
                        out_len += 192;
                    } else if w == 2 {
                        vst2q_u8(d, uint8x16x2_t(vbslq_u8(m0, vb0, va0), s0));
                        vst2q_u8(d.add(32), uint8x16x2_t(vbslq_u8(m1, vb0, va0), s1));
                        vst2q_u8(d.add(64), uint8x16x2_t(vbslq_u8(m2, vb0, va0), s2));
                        vst2q_u8(d.add(96), uint8x16x2_t(vbslq_u8(m3, vb0, va0), s3));
                        out_len += 128;
                    } else {
                        vst4q_u8(
                            d,
                            uint8x16x4_t(
                                vbslq_u8(m0, vb0, va0),
                                vbslq_u8(m0, vb1, va1),
                                vbslq_u8(m0, vb2, va2),
                                s0,
                            ),
                        );
                        vst4q_u8(
                            d.add(64),
                            uint8x16x4_t(
                                vbslq_u8(m1, vb0, va0),
                                vbslq_u8(m1, vb1, va1),
                                vbslq_u8(m1, vb2, va2),
                                s1,
                            ),
                        );
                        vst4q_u8(
                            d.add(128),
                            uint8x16x4_t(
                                vbslq_u8(m2, vb0, va0),
                                vbslq_u8(m2, vb1, va1),
                                vbslq_u8(m2, vb2, va2),
                                s2,
                            ),
                        );
                        vst4q_u8(
                            d.add(192),
                            uint8x16x4_t(
                                vbslq_u8(m3, vb0, va0),
                                vbslq_u8(m3, vb1, va1),
                                vbslq_u8(m3, vb2, va2),
                                s3,
                            ),
                        );
                        out_len += 256;
                    }
                    i += 16;
                }
            }
            (i, out_len)
        }
    }

    /// Encodes input string using specified character set directly into a reusable output buffer.
    ///
    /// Clears `out` and reuses its capacity to avoid per-call heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - The character set used for encoding.
    /// - `&str` - String to encode.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    ///
    /// # Returns
    ///
    /// - `Result<(), EncodeError>` - `Ok(())` on success or charset validation error.
    pub fn execute_into(
        charset: &str,
        encode_str: &str,
        out_str: &mut String,
    ) -> Result<(), EncodeError> {
        out_str.clear();
        let table: &[u8] = charset.as_bytes();
        let input: &[u8] = encode_str.as_bytes();
        if table.len() == CHARSET_LEN {
            let cached_res: Option<Result<(), EncodeError>> = ASCII_CHARSET_CACHE.with(
                |cell: &UnsafeCell<AsciiCharsetCache>| -> Option<Result<(), EncodeError>> {
                    let cache: &mut AsciiCharsetCache = unsafe { &mut *cell.get() };
                    match Self::ensure_ascii_cache(cache, charset, table) {
                        None => return None,
                        Some(Err(err)) => return Some(Err(err)),
                        Some(Ok(())) => {}
                    }
                    let out_len: usize = input.len() * 4;
                    let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
                    if out.capacity() < out_len {
                        out.reserve_exact(out_len);
                    }
                    Self::encode_ascii_cached(cache, input, out);
                    Some(Ok(()))
                },
            );
            if let Some(res) = cached_res {
                return res;
            }
        } else if charset.is_ascii() {
            if table.len() <= 255 {
                let res: Result<(), EncodeError> = NON64_ASCII_CACHE.with(
                    |cell: &UnsafeCell<Non64AsciiCache>| -> Result<(), EncodeError> {
                        let cache: &mut Non64AsciiCache = unsafe { &mut *cell.get() };
                        if cache.raw.as_slice() != table
                            && !Charset::populate_non64_ascii_cache(cache, table)
                        {
                            return Err(EncodeError::CharsetError);
                        }
                        let out_len: usize = input.len() * 4;
                        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
                        if out.capacity() < out_len {
                            out.reserve_exact(out_len);
                        }
                        Self::encode_non64_ascii_cached(cache, input, out);
                        Ok(())
                    },
                );
                return res;
            }
            if !Charset::validate_ascii_charset(table) {
                return Err(EncodeError::CharsetError);
            }
            let out_len: usize = input.len() * 4;
            let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
            if out.capacity() < out_len {
                out.reserve_exact(out_len);
            }
            let table_ptr: *const u8 = table.as_ptr();
            let c0: u8 = unsafe { *table_ptr };
            let in_len: usize = input.len();
            let in_ptr: *const u8 = input.as_ptr();
            let out_ptr: *mut u8 = out.as_mut_ptr();
            let mut idx: usize = 0;
            #[cfg(target_arch = "aarch64")]
            if in_len >= 16 {
                unsafe {
                    let tbl: uint8x16x4_t = uint8x16x4_t(
                        vld1q_u8(table_ptr),
                        vld1q_u8(table_ptr.add(16)),
                        vld1q_u8(table_ptr.add(32)),
                        vld1q_u8(table_ptr.add(48)),
                    );
                    let vc0: uint8x16_t = vdupq_n_u8(c0);
                    let vmask: uint8x16_t = vdupq_n_u8(SIX_BIT_MASK);
                    while idx + 32 <= in_len {
                        let raw0: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                        let raw1: uint8x16_t = vld1q_u8(in_ptr.add(idx + 16));
                        let b2_0: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw0));
                        let b3_0: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw0, vmask));
                        let b2_1: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw1));
                        let b3_1: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw1, vmask));
                        vst4q_u8(out_ptr.add(idx * 4), uint8x16x4_t(vc0, vc0, b2_0, b3_0));
                        vst4q_u8(
                            out_ptr.add((idx + 16) * 4),
                            uint8x16x4_t(vc0, vc0, b2_1, b3_1),
                        );
                        idx += 32;
                    }
                    while idx + 16 <= in_len {
                        let raw: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                        let b2: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw));
                        let b3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw, vmask));
                        vst4q_u8(out_ptr.add(idx * 4), uint8x16x4_t(vc0, vc0, b2, b3));
                        idx += 16;
                    }
                }
            }
            let out_u32: *mut u32 = out_ptr.cast::<u32>();
            while idx + 4 <= in_len {
                unsafe {
                    let x0: u8 = *in_ptr.add(idx);
                    let x1: u8 = *in_ptr.add(idx + 1);
                    let x2: u8 = *in_ptr.add(idx + 2);
                    let x3: u8 = *in_ptr.add(idx + 3);
                    let w0: u32 = u32::from_ne_bytes([
                        c0,
                        c0,
                        *table_ptr.add((x0 >> 6) as usize),
                        *table_ptr.add((x0 & SIX_BIT_MASK) as usize),
                    ]);
                    let w1: u32 = u32::from_ne_bytes([
                        c0,
                        c0,
                        *table_ptr.add((x1 >> 6) as usize),
                        *table_ptr.add((x1 & SIX_BIT_MASK) as usize),
                    ]);
                    let w2: u32 = u32::from_ne_bytes([
                        c0,
                        c0,
                        *table_ptr.add((x2 >> 6) as usize),
                        *table_ptr.add((x2 & SIX_BIT_MASK) as usize),
                    ]);
                    let w3: u32 = u32::from_ne_bytes([
                        c0,
                        c0,
                        *table_ptr.add((x3 >> 6) as usize),
                        *table_ptr.add((x3 & SIX_BIT_MASK) as usize),
                    ]);
                    out_u32.add(idx).write_unaligned(w0);
                    out_u32.add(idx + 1).write_unaligned(w1);
                    out_u32.add(idx + 2).write_unaligned(w2);
                    out_u32.add(idx + 3).write_unaligned(w3);
                }
                idx += 4;
            }
            while idx < in_len {
                unsafe {
                    let byte: u8 = *in_ptr.add(idx);
                    let w: u32 = u32::from_ne_bytes([
                        c0,
                        c0,
                        *table_ptr.add((byte >> 6) as usize),
                        *table_ptr.add((byte & SIX_BIT_MASK) as usize),
                    ]);
                    out_u32.add(idx).write_unaligned(w);
                }
                idx += 1;
            }
            unsafe {
                out.set_len(out_len);
            }
            return Ok(());
        }
        UNICODE_CHARSET_CACHE.with(
            |cell: &UnsafeCell<UnicodeCharsetCache>| -> Result<(), EncodeError> {
                let cache: &mut UnicodeCharsetCache = unsafe { &mut *cell.get() };
                if cache.raw.as_slice() != table {
                    Charset::populate_unicode_cache(cache, charset, table)
                        .ok_or(EncodeError::CharsetError)?;
                }
                let need: usize = input.len() * cache.max_bytes_per_in + 16;
                let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
                if out.capacity() < need {
                    out.reserve(need);
                }
                let dst: *mut u8 = out.as_mut_ptr();
                let mut out_len: usize = 0;
                let in_len: usize = input.len();
                let in_ptr: *const u8 = input.as_ptr();
                let ulen: usize = cache.uniform_char_len as usize;
                if ulen != 0 {
                    let enc_lut: &[[u8; 16]; DECODE_LUT_LEN] = &cache.uniform_enc_lut;
                    let mut i: usize = 0;
                    #[cfg(target_arch = "aarch64")]
                    if in_len >= 16 && (cache.uniform_single_prefix || cache.uniform_dual_prefix) {
                        let (done_in, done_out): (usize, usize) = unsafe {
                            Self::encode_unicode_prefix_neon(cache, in_ptr, in_len, dst, ulen)
                        };
                        i = done_in;
                        out_len = done_out;
                    }
                    if ulen == 2 {
                        while i + 4 <= in_len {
                            unsafe {
                                let d: *mut u64 = dst.add(out_len).cast::<u64>();
                                let w0: u64 = enc_lut
                                    .get_unchecked(*in_ptr.add(i) as usize)
                                    .as_ptr()
                                    .cast::<u64>()
                                    .read_unaligned();
                                let w1: u64 = enc_lut
                                    .get_unchecked(*in_ptr.add(i + 1) as usize)
                                    .as_ptr()
                                    .cast::<u64>()
                                    .read_unaligned();
                                let w2: u64 = enc_lut
                                    .get_unchecked(*in_ptr.add(i + 2) as usize)
                                    .as_ptr()
                                    .cast::<u64>()
                                    .read_unaligned();
                                let w3: u64 = enc_lut
                                    .get_unchecked(*in_ptr.add(i + 3) as usize)
                                    .as_ptr()
                                    .cast::<u64>()
                                    .read_unaligned();
                                d.write_unaligned(w0);
                                d.add(1).write_unaligned(w1);
                                d.add(2).write_unaligned(w2);
                                d.add(3).write_unaligned(w3);
                            }
                            out_len += 32;
                            i += 4;
                        }
                        while i < in_len {
                            unsafe {
                                let w: u64 = enc_lut
                                    .get_unchecked(*in_ptr.add(i) as usize)
                                    .as_ptr()
                                    .cast::<u64>()
                                    .read_unaligned();
                                dst.add(out_len).cast::<u64>().write_unaligned(w);
                            }
                            out_len += 8;
                            i += 1;
                        }
                    } else {
                        let stride: usize = ulen * 4;
                        while i + 4 <= in_len {
                            unsafe {
                                let d0: *mut u8 = dst.add(out_len);
                                let d1: *mut u8 = d0.add(stride);
                                let d2: *mut u8 = d1.add(stride);
                                let d3: *mut u8 = d2.add(stride);
                                let s0: *const u8 =
                                    enc_lut.get_unchecked(*in_ptr.add(i) as usize).as_ptr();
                                let s1: *const u8 =
                                    enc_lut.get_unchecked(*in_ptr.add(i + 1) as usize).as_ptr();
                                let s2: *const u8 =
                                    enc_lut.get_unchecked(*in_ptr.add(i + 2) as usize).as_ptr();
                                let s3: *const u8 =
                                    enc_lut.get_unchecked(*in_ptr.add(i + 3) as usize).as_ptr();
                                #[cfg(target_arch = "aarch64")]
                                {
                                    let v0: uint8x16_t = vld1q_u8(s0);
                                    let v1: uint8x16_t = vld1q_u8(s1);
                                    let v2: uint8x16_t = vld1q_u8(s2);
                                    let v3: uint8x16_t = vld1q_u8(s3);
                                    vst1q_u8(d0, v0);
                                    vst1q_u8(d1, v1);
                                    vst1q_u8(d2, v2);
                                    vst1q_u8(d3, v3);
                                }
                                #[cfg(target_arch = "x86_64")]
                                {
                                    let v0: __m128i = _mm_loadu_si128(s0.cast::<__m128i>());
                                    let v1: __m128i = _mm_loadu_si128(s1.cast::<__m128i>());
                                    let v2: __m128i = _mm_loadu_si128(s2.cast::<__m128i>());
                                    let v3: __m128i = _mm_loadu_si128(s3.cast::<__m128i>());
                                    _mm_storeu_si128(d0.cast::<__m128i>(), v0);
                                    _mm_storeu_si128(d1.cast::<__m128i>(), v1);
                                    _mm_storeu_si128(d2.cast::<__m128i>(), v2);
                                    _mm_storeu_si128(d3.cast::<__m128i>(), v3);
                                }
                                #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
                                {
                                    copy_nonoverlapping(s0, d0, 16);
                                    copy_nonoverlapping(s1, d1, 16);
                                    copy_nonoverlapping(s2, d2, 16);
                                    copy_nonoverlapping(s3, d3, 16);
                                }
                            }
                            out_len += stride * 4;
                            i += 4;
                        }
                        while i < in_len {
                            unsafe {
                                copy_nonoverlapping(
                                    enc_lut.get_unchecked(*in_ptr.add(i) as usize).as_ptr(),
                                    dst.add(out_len),
                                    16,
                                );
                            }
                            out_len += stride;
                            i += 1;
                        }
                    }
                } else {
                    let enc_lut: &[[u8; 16]; DECODE_LUT_LEN] = &cache.uniform_enc_lut;
                    let lens: &[u8; DECODE_LUT_LEN] = &cache.mixed_enc_lens;
                    let mut i: usize = 0;
                    while i + 4 <= in_len {
                        unsafe {
                            let b0: usize = *in_ptr.add(i) as usize;
                            let b1: usize = *in_ptr.add(i + 1) as usize;
                            let b2: usize = *in_ptr.add(i + 2) as usize;
                            let b3: usize = *in_ptr.add(i + 3) as usize;
                            let l0: usize = *lens.get_unchecked(b0) as usize;
                            let l1: usize = *lens.get_unchecked(b1) as usize;
                            let l2: usize = *lens.get_unchecked(b2) as usize;
                            let l3: usize = *lens.get_unchecked(b3) as usize;
                            let o0: usize = out_len;
                            let o1: usize = o0 + l0;
                            let o2: usize = o1 + l1;
                            let o3: usize = o2 + l2;
                            out_len = o3 + l3;
                            let s0: *const u8 = enc_lut.get_unchecked(b0).as_ptr();
                            let s1: *const u8 = enc_lut.get_unchecked(b1).as_ptr();
                            let s2: *const u8 = enc_lut.get_unchecked(b2).as_ptr();
                            let s3: *const u8 = enc_lut.get_unchecked(b3).as_ptr();
                            #[cfg(target_arch = "aarch64")]
                            {
                                let v0: uint8x16_t = vld1q_u8(s0);
                                let v1: uint8x16_t = vld1q_u8(s1);
                                let v2: uint8x16_t = vld1q_u8(s2);
                                let v3: uint8x16_t = vld1q_u8(s3);
                                vst1q_u8(dst.add(o0), v0);
                                vst1q_u8(dst.add(o1), v1);
                                vst1q_u8(dst.add(o2), v2);
                                vst1q_u8(dst.add(o3), v3);
                            }
                            #[cfg(target_arch = "x86_64")]
                            {
                                let v0: __m128i = _mm_loadu_si128(s0.cast::<__m128i>());
                                let v1: __m128i = _mm_loadu_si128(s1.cast::<__m128i>());
                                let v2: __m128i = _mm_loadu_si128(s2.cast::<__m128i>());
                                let v3: __m128i = _mm_loadu_si128(s3.cast::<__m128i>());
                                _mm_storeu_si128(dst.add(o0).cast::<__m128i>(), v0);
                                _mm_storeu_si128(dst.add(o1).cast::<__m128i>(), v1);
                                _mm_storeu_si128(dst.add(o2).cast::<__m128i>(), v2);
                                _mm_storeu_si128(dst.add(o3).cast::<__m128i>(), v3);
                            }
                            #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
                            {
                                copy_nonoverlapping(s0, dst.add(o0), 16);
                                copy_nonoverlapping(s1, dst.add(o1), 16);
                                copy_nonoverlapping(s2, dst.add(o2), 16);
                                copy_nonoverlapping(s3, dst.add(o3), 16);
                            }
                        }
                        i += 4;
                    }
                    while i < in_len {
                        unsafe {
                            let b: usize = *in_ptr.add(i) as usize;
                            copy_nonoverlapping(
                                enc_lut.get_unchecked(b).as_ptr(),
                                dst.add(out_len),
                                16,
                            );
                            out_len += *lens.get_unchecked(b) as usize;
                        }
                        i += 1;
                    }
                }
                unsafe {
                    out.set_len(out_len);
                }
                Ok(())
            },
        )
    }

    /// Encodes `input` into `out` using a populated [`Non64AsciiCache`] with 4x NEON/SSE2 fast paths and `encode_lut`.
    ///
    /// # Arguments
    ///
    /// - `&Non64AsciiCache` - Populated non-64 ASCII charset cache (`raw.len() >= 64`).
    /// - `&[u8]` - Raw input bytes to encode.
    /// - `&mut Vec<u8>` - Destination byte vector with capacity `>= input.len() * 4`.
    #[inline(always)]
    fn encode_non64_ascii_cached(cache: &Non64AsciiCache, input: &[u8], out: &mut Vec<u8>) {
        let len: usize = input.len();
        let out_len: usize = len * 4;
        let in_ptr: *const u8 = input.as_ptr();
        let out_ptr: *mut u8 = out.as_mut_ptr();
        let table_ptr: *const u8 = cache.raw.as_ptr();
        let c0: u8 = cache.c0;
        #[cfg(target_arch = "aarch64")]
        if len >= 16 {
            if cache.all_contiguous {
                unsafe {
                    Self::encode_neon_contiguous(c0, in_ptr, len, out_ptr);
                    out.set_len(out_len);
                }
                return;
            }
            unsafe {
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(table_ptr),
                    vld1q_u8(table_ptr.add(16)),
                    vld1q_u8(table_ptr.add(32)),
                    vld1q_u8(table_ptr.add(48)),
                );
                let vc0: uint8x16_t = vdupq_n_u8(c0);
                let vmask: uint8x16_t = vdupq_n_u8(SIX_BIT_MASK);
                let mut idx: usize = 0;
                if cache.c2_contiguous {
                    while idx + 64 <= len {
                        let raw0: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                        let raw1: uint8x16_t = vld1q_u8(in_ptr.add(idx + 16));
                        let raw2: uint8x16_t = vld1q_u8(in_ptr.add(idx + 32));
                        let raw3: uint8x16_t = vld1q_u8(in_ptr.add(idx + 48));
                        let b3_0: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw0, vmask));
                        let b3_1: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw1, vmask));
                        let b3_2: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw2, vmask));
                        let b3_3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw3, vmask));
                        let b2_0: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw0), vc0);
                        let b2_1: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw1), vc0);
                        let b2_2: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw2), vc0);
                        let b2_3: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw3), vc0);
                        let dst0: *mut u8 = out_ptr.add(idx * 4);
                        vst4q_u8(dst0, uint8x16x4_t(vc0, vc0, b2_0, b3_0));
                        vst4q_u8(dst0.add(64), uint8x16x4_t(vc0, vc0, b2_1, b3_1));
                        vst4q_u8(dst0.add(128), uint8x16x4_t(vc0, vc0, b2_2, b3_2));
                        vst4q_u8(dst0.add(192), uint8x16x4_t(vc0, vc0, b2_3, b3_3));
                        idx += 64;
                    }
                    while idx + 16 <= len {
                        let raw: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                        let b2: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw), vc0);
                        let b3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw, vmask));
                        vst4q_u8(out_ptr.add(idx * 4), uint8x16x4_t(vc0, vc0, b2, b3));
                        idx += 16;
                    }
                    if idx < len {
                        let tail: usize = len - 16;
                        let raw: uint8x16_t = vld1q_u8(in_ptr.add(tail));
                        let b2: uint8x16_t = vaddq_u8(vshrq_n_u8::<6>(raw), vc0);
                        let b3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw, vmask));
                        vst4q_u8(out_ptr.add(tail * 4), uint8x16x4_t(vc0, vc0, b2, b3));
                    }
                } else {
                    while idx + 64 <= len {
                        let raw0: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                        let raw1: uint8x16_t = vld1q_u8(in_ptr.add(idx + 16));
                        let raw2: uint8x16_t = vld1q_u8(in_ptr.add(idx + 32));
                        let raw3: uint8x16_t = vld1q_u8(in_ptr.add(idx + 48));
                        let b3_0: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw0, vmask));
                        let b3_1: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw1, vmask));
                        let b3_2: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw2, vmask));
                        let b3_3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw3, vmask));
                        let b2_0: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw0));
                        let b2_1: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw1));
                        let b2_2: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw2));
                        let b2_3: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw3));
                        let dst0: *mut u8 = out_ptr.add(idx * 4);
                        vst4q_u8(dst0, uint8x16x4_t(vc0, vc0, b2_0, b3_0));
                        vst4q_u8(dst0.add(64), uint8x16x4_t(vc0, vc0, b2_1, b3_1));
                        vst4q_u8(dst0.add(128), uint8x16x4_t(vc0, vc0, b2_2, b3_2));
                        vst4q_u8(dst0.add(192), uint8x16x4_t(vc0, vc0, b2_3, b3_3));
                        idx += 64;
                    }
                    while idx + 16 <= len {
                        let raw: uint8x16_t = vld1q_u8(in_ptr.add(idx));
                        let b2: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw));
                        let b3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw, vmask));
                        vst4q_u8(out_ptr.add(idx * 4), uint8x16x4_t(vc0, vc0, b2, b3));
                        idx += 16;
                    }
                    if idx < len {
                        let tail: usize = len - 16;
                        let raw: uint8x16_t = vld1q_u8(in_ptr.add(tail));
                        let b2: uint8x16_t = vqtbl1q_u8(tbl.0, vshrq_n_u8::<6>(raw));
                        let b3: uint8x16_t = vqtbl4q_u8(tbl, vandq_u8(raw, vmask));
                        vst4q_u8(out_ptr.add(tail * 4), uint8x16x4_t(vc0, vc0, b2, b3));
                    }
                }
                out.set_len(out_len);
            }
            return;
        } else if len >= 8 {
            unsafe {
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(table_ptr),
                    vld1q_u8(table_ptr.add(16)),
                    vld1q_u8(table_ptr.add(32)),
                    vld1q_u8(table_ptr.add(48)),
                );
                let c0_vec: uint8x8_t = vdup_n_u8(c0);
                let mask63: uint8x8_t = vdup_n_u8(SIX_BIT_MASK);
                let raw0: uint8x8_t = vld1_u8(in_ptr);
                let b2_0: uint8x8_t = vqtbl1_u8(tbl.0, vshr_n_u8::<6>(raw0));
                let b3_0: uint8x8_t = vqtbl4_u8(tbl, vand_u8(raw0, mask63));
                vst4_u8(out_ptr, uint8x8x4_t(c0_vec, c0_vec, b2_0, b3_0));
                if len > 8 {
                    let tail: usize = len - 8;
                    let raw1: uint8x8_t = vld1_u8(in_ptr.add(tail));
                    let b2_1: uint8x8_t = vqtbl1_u8(tbl.0, vshr_n_u8::<6>(raw1));
                    let b3_1: uint8x8_t = vqtbl4_u8(tbl, vand_u8(raw1, mask63));
                    vst4_u8(
                        out_ptr.add(tail * 4),
                        uint8x8x4_t(c0_vec, c0_vec, b2_1, b3_1),
                    );
                }
                out.set_len(out_len);
            }
            return;
        }
        #[cfg(target_arch = "x86_64")]
        if len >= 16 && cache.all_contiguous {
            unsafe {
                Self::encode_sse2_contiguous(c0, in_ptr, len, out_ptr);
                out.set_len(out_len);
            }
            return;
        }
        let _: *const u8 = table_ptr;
        let _: u8 = c0;
        let enc_lut_ptr: *const u32 = cache.encode_lut.as_ptr();
        let out_u32: *mut u32 = out_ptr.cast::<u32>();
        let mut idx: usize = 0;
        while idx + 4 <= len {
            unsafe {
                let x0: usize = *in_ptr.add(idx) as usize;
                let x1: usize = *in_ptr.add(idx + 1) as usize;
                let x2: usize = *in_ptr.add(idx + 2) as usize;
                let x3: usize = *in_ptr.add(idx + 3) as usize;
                out_u32.add(idx).write_unaligned(*enc_lut_ptr.add(x0));
                out_u32.add(idx + 1).write_unaligned(*enc_lut_ptr.add(x1));
                out_u32.add(idx + 2).write_unaligned(*enc_lut_ptr.add(x2));
                out_u32.add(idx + 3).write_unaligned(*enc_lut_ptr.add(x3));
            }
            idx += 4;
        }
        while idx < len {
            unsafe {
                let x: usize = *in_ptr.add(idx) as usize;
                out_u32.add(idx).write_unaligned(*enc_lut_ptr.add(x));
            }
            idx += 1;
        }
        unsafe {
            out.set_len(out_len);
        }
    }

    /// Encodes input string using specified character set.
    ///
    /// Processes 3-byte chunks to produce 4-character encoded segments.
    ///
    /// # Arguments
    ///
    /// - `&str` - The character set used for encoding.
    /// - `&str` - String to encode.
    ///
    /// # Returns
    ///
    /// - `Result<String, EncodeError>` - Encoded string or error.
    #[inline]
    pub fn execute(charset: &str, encode_str: &str) -> Result<String, EncodeError> {
        let table: &[u8] = charset.as_bytes();
        let input: &[u8] = encode_str.as_bytes();
        if table.len() == CHARSET_LEN {
            let cached_res: Option<Result<String, EncodeError>> = ASCII_CHARSET_CACHE.with(
                |cell: &UnsafeCell<AsciiCharsetCache>| -> Option<Result<String, EncodeError>> {
                    let cache: &mut AsciiCharsetCache = unsafe { &mut *cell.get() };
                    match Self::ensure_ascii_cache(cache, charset, table) {
                        None => return None,
                        Some(Err(err)) => return Some(Err(err)),
                        Some(Ok(())) => {}
                    }
                    let mut out: Vec<u8> = Vec::with_capacity(input.len() * 4);
                    Self::encode_ascii_cached(cache, input, &mut out);
                    Some(Ok(unsafe { String::from_utf8_unchecked(out) }))
                },
            );
            if let Some(res) = cached_res {
                return res;
            }
        } else if charset.is_ascii() && table.len() <= 255 {
            return NON64_ASCII_CACHE.with(
                |cell: &UnsafeCell<Non64AsciiCache>| -> Result<String, EncodeError> {
                    let cache: &mut Non64AsciiCache = unsafe { &mut *cell.get() };
                    if cache.raw.as_slice() != table
                        && !Charset::populate_non64_ascii_cache(cache, table)
                    {
                        return Err(EncodeError::CharsetError);
                    }
                    let mut out: Vec<u8> = Vec::with_capacity(input.len() * 4);
                    Self::encode_non64_ascii_cached(cache, input, &mut out);
                    Ok(unsafe { String::from_utf8_unchecked(out) })
                },
            );
        }
        let mut out: String = String::new();
        Self::execute_into(charset, encode_str, &mut out)?;
        Ok(out)
    }
}
