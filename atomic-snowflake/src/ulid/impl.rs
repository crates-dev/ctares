use super::*;

/// Core constructors and zero-allocation Crockford Base32 codecs for [`Ulid`].
impl Ulid {
    /// Wraps a raw 128-bit integer as a [`Ulid`].
    ///
    /// # Arguments
    ///
    /// - `u128` - Raw 128-bit ULID integer.
    ///
    /// # Returns
    ///
    /// - `Self` - The typed ULID wrapper.
    #[inline(always)]
    pub const fn from_u128(raw: u128) -> Self {
        Self { raw }
    }

    /// Returns the raw 128-bit integer representation.
    ///
    /// # Returns
    ///
    /// - `u128` - Underlying 128-bit ULID integer.
    #[inline(always)]
    pub const fn as_u128(self) -> u128 {
        let Self { raw } = self;
        raw
    }

    /// Constructs a [`Ulid`] from a 48-bit Unix millisecond timestamp and 80-bit random payload.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unix timestamp in milliseconds (masked to 48 bits).
    /// - `u128` - 80-bit randomness payload (masked to lower 80 bits).
    ///
    /// # Returns
    ///
    /// - `Self` - Composed ULID.
    #[inline(always)]
    pub const fn from_parts(timestamp_ms: u64, random_80: u128) -> Self {
        let ts: u128 = (timestamp_ms & ULID_TS_MASK_48) as u128;
        let rnd: u128 = random_80 & ((1u128 << 80) - 1);
        Self {
            raw: (ts << 80) | rnd,
        }
    }

    /// Returns the 48-bit Unix millisecond timestamp component.
    ///
    /// # Returns
    ///
    /// - `u64` - Unix timestamp in milliseconds.
    #[inline(always)]
    pub const fn timestamp_ms(self) -> u64 {
        (self.as_u128() >> 80) as u64
    }

    /// Returns the 80-bit random/monotonic payload component.
    ///
    /// # Returns
    ///
    /// - `u128` - Lower 80 bits of the ULID.
    #[inline(always)]
    pub const fn random(self) -> u128 {
        self.as_u128() & ((1u128 << 80) - 1)
    }

    /// Returns the 16-byte big-endian byte array of the ULID.
    ///
    /// # Returns
    ///
    /// - `[u8; 16]` - Big-endian ULID bytes.
    #[inline(always)]
    pub const fn to_bytes(self) -> [u8; 16] {
        self.as_u128().to_be_bytes()
    }

    /// Reconstructs a [`Ulid`] from a 16-byte big-endian array.
    ///
    /// # Arguments
    ///
    /// - `[u8; 16]` - Big-endian ULID bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - Reconstructed ULID.
    #[inline(always)]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self {
            raw: u128::from_be_bytes(bytes),
        }
    }

    /// Encodes the ULID into a 26-byte ASCII Crockford Base32 stack array with zero heap allocation.
    ///
    /// # Returns
    ///
    /// - `[u8; ULID_STR_LEN]` - Canonical uppercase 26-byte Crockford Base32 array.
    #[inline(always)]
    pub const fn encode_stack(self) -> [u8; ULID_STR_LEN] {
        let raw: u128 = self.as_u128();
        let hi: u64 = (raw >> 64) as u64;
        let lo: u64 = raw as u64;
        let pairs: [u16; 13] = [
            CROCKFORD_PAIRS_U16[(hi >> 56) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 46) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 36) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 26) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 16) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((hi >> 6) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[(((hi & 0x3f) << 4) | (lo >> 60)) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 50) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 40) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 30) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 20) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[((lo >> 10) & 0x3ff) as usize],
            CROCKFORD_PAIRS_U16[(lo & 0x3ff) as usize],
        ];
        unsafe { transmute::<[u16; 13], [u8; ULID_STR_LEN]>(pairs) }
    }

    /// Encodes a slice of ULIDs contiguously on ARM64 NEON with 4x ILP unrolling and direct NEON `u128` loads.
    ///
    /// # Arguments
    ///
    /// - `&[Ulid]` - Non-empty slice of ULIDs to format.
    /// - `*mut u8` - Destination pointer with at least `ids.len() * ULID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn encode_batch_neon(ids: &[Ulid], mut dst: *mut u8) {
        unsafe {
            let mask_lo: uint16x8_t = vdupq_n_u16(0x001f);
            let mask_hi: uint16x8_t = vdupq_n_u16(0x1f00);
            let lut: uint8x16x2_t = vld1q_u8_x2(CROCKFORD_ENCODE.as_ptr());
            let shuf0: uint8x16_t = vld1q_u8(ULID_ENC_SHUF0_LE.as_ptr());
            let shuf1: uint8x16_t = vld1q_u8(ULID_ENC_SHUF1_LE.as_ptr());
            let s0_e: int16x8_t = vld1q_s16(ULID_NEON_SHIFT0_EVEN.as_ptr());
            let s0_o: int16x8_t = vld1q_s16(ULID_NEON_SHIFT0_ODD_HI.as_ptr());
            let s1_e: int16x8_t = vld1q_s16(ULID_NEON_SHIFT1_EVEN.as_ptr());
            let s1_o: int16x8_t = vld1q_s16(ULID_NEON_SHIFT1_ODD_HI.as_ptr());
            let src_ptr: *const u8 = ids.as_ptr().cast::<u8>();
            let len: usize = ids.len();
            let mut idx: usize = 0;
            while idx + 3 < len {
                let va: uint8x16_t = vld1q_u8(src_ptr.add(idx * 16));
                let vb: uint8x16_t = vld1q_u8(src_ptr.add((idx + 1) * 16));
                let vc: uint8x16_t = vld1q_u8(src_ptr.add((idx + 2) * 16));
                let vd: uint8x16_t = vld1q_u8(src_ptr.add((idx + 3) * 16));
                let pa0: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(va, shuf0));
                let pb0: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(vb, shuf0));
                let pc0: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(vc, shuf0));
                let pd0: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(vd, shuf0));
                let idx_a0: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(pa0, s0_e), mask_lo),
                    vandq_u16(vshlq_u16(pa0, s0_o), mask_hi),
                ));
                let idx_b0: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(pb0, s0_e), mask_lo),
                    vandq_u16(vshlq_u16(pb0, s0_o), mask_hi),
                ));
                let idx_c0: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(pc0, s0_e), mask_lo),
                    vandq_u16(vshlq_u16(pc0, s0_o), mask_hi),
                ));
                let idx_d0: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(pd0, s0_e), mask_lo),
                    vandq_u16(vshlq_u16(pd0, s0_o), mask_hi),
                ));
                let pa1: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(va, shuf1));
                let pb1: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(vb, shuf1));
                let pc1: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(vc, shuf1));
                let pd1: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(vd, shuf1));
                let idx_a1: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(pa1, s1_e), mask_lo),
                    vandq_u16(vshlq_u16(pa1, s1_o), mask_hi),
                ));
                let idx_b1: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(pb1, s1_e), mask_lo),
                    vandq_u16(vshlq_u16(pb1, s1_o), mask_hi),
                ));
                let idx_c1: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(pc1, s1_e), mask_lo),
                    vandq_u16(vshlq_u16(pc1, s1_o), mask_hi),
                ));
                let idx_d1: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(pd1, s1_e), mask_lo),
                    vandq_u16(vshlq_u16(pd1, s1_o), mask_hi),
                ));
                vst1q_u8(dst, vqtbl2q_u8(lut, idx_a0));
                vst1q_u8(dst.add(10), vqtbl2q_u8(lut, idx_a1));
                vst1q_u8(dst.add(ULID_STR_LEN), vqtbl2q_u8(lut, idx_b0));
                vst1q_u8(dst.add(ULID_STR_LEN + 10), vqtbl2q_u8(lut, idx_b1));
                vst1q_u8(dst.add(ULID_STR_LEN * 2), vqtbl2q_u8(lut, idx_c0));
                vst1q_u8(dst.add(ULID_STR_LEN * 2 + 10), vqtbl2q_u8(lut, idx_c1));
                vst1q_u8(dst.add(ULID_STR_LEN * 3), vqtbl2q_u8(lut, idx_d0));
                vst1q_u8(dst.add(ULID_STR_LEN * 3 + 10), vqtbl2q_u8(lut, idx_d1));
                dst = dst.add(ULID_STR_LEN * 4);
                idx += 4;
            }
            while idx < len {
                let v: uint8x16_t = vld1q_u8(src_ptr.add(idx * 16));
                let p0: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(v, shuf0));
                let idx0: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(p0, s0_e), mask_lo),
                    vandq_u16(vshlq_u16(p0, s0_o), mask_hi),
                ));
                let p1: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(v, shuf1));
                let idx1: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                    vandq_u16(vshlq_u16(p1, s1_e), mask_lo),
                    vandq_u16(vshlq_u16(p1, s1_o), mask_hi),
                ));
                vst1q_u8(dst, vqtbl2q_u8(lut, idx0));
                vst1q_u8(dst.add(10), vqtbl2q_u8(lut, idx1));
                dst = dst.add(ULID_STR_LEN);
                idx += 1;
            }
        }
    }

    /// Encodes the ULID directly into a 26-byte ASCII pointer using x86_64 SSSE3 `pmulhuw`/`pmullw` + `pshufb`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least `ULID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    #[inline(always)]
    unsafe fn encode_into_ptr(self, dst: *mut u8) {
        let b: [u8; 16] = self.to_bytes();
        unsafe {
            let v: __m128i = _mm_loadu_si128(b.as_ptr().cast::<__m128i>());
            let mask_lo: __m128i = _mm_set1_epi16(0x001f);
            let mask_hi: __m128i = _mm_set1_epi16(0x1f00);
            let v15: __m128i = _mm_set1_epi8(15);
            let lut_lo: __m128i = _mm_loadu_si128(CROCKFORD_ENCODE.as_ptr().cast::<__m128i>());
            let lut_hi: __m128i =
                _mm_loadu_si128(CROCKFORD_ENCODE.as_ptr().add(16).cast::<__m128i>());
            let p0: __m128i = _mm_shuffle_epi8(v, _mm_loadu_si128(ULID_ENC_SHUF0.as_ptr().cast()));
            let e0: __m128i = _mm_and_si128(
                _mm_mulhi_epu16(p0, _mm_loadu_si128(ULID_X86_MUL0_EVEN.as_ptr().cast())),
                mask_lo,
            );
            let o0: __m128i = _mm_and_si128(
                _mm_mullo_epi16(p0, _mm_loadu_si128(ULID_X86_MUL0_ODD.as_ptr().cast())),
                mask_hi,
            );
            let idx0: __m128i = _mm_or_si128(e0, o0);
            let is_hi0: __m128i = _mm_cmpgt_epi8(idx0, v15);
            let out0: __m128i = _mm_or_si128(
                _mm_andnot_si128(is_hi0, _mm_shuffle_epi8(lut_lo, idx0)),
                _mm_and_si128(is_hi0, _mm_shuffle_epi8(lut_hi, idx0)),
            );
            let p1: __m128i = _mm_shuffle_epi8(v, _mm_loadu_si128(ULID_ENC_SHUF1.as_ptr().cast()));
            let e1: __m128i = _mm_and_si128(
                _mm_mulhi_epu16(p1, _mm_loadu_si128(ULID_X86_MUL1_EVEN.as_ptr().cast())),
                mask_lo,
            );
            let o1: __m128i = _mm_and_si128(
                _mm_mullo_epi16(p1, _mm_loadu_si128(ULID_X86_MUL1_ODD.as_ptr().cast())),
                mask_hi,
            );
            let idx1: __m128i = _mm_or_si128(e1, o1);
            let is_hi1: __m128i = _mm_cmpgt_epi8(idx1, v15);
            let out1: __m128i = _mm_or_si128(
                _mm_andnot_si128(is_hi1, _mm_shuffle_epi8(lut_lo, idx1)),
                _mm_and_si128(is_hi1, _mm_shuffle_epi8(lut_hi, idx1)),
            );
            _mm_storeu_si128(dst.cast::<__m128i>(), out0);
            _mm_storeu_si128(dst.add(10).cast::<__m128i>(), out1);
        }
    }

    /// Encodes the ULID directly into a 26-byte ASCII pointer using ARM64 NEON vector shifts and 2-register `vqtbl2q_u8`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least `ULID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn encode_into_ptr(self, dst: *mut u8) {
        let raw: u128 = self.as_u128();
        unsafe {
            let v: uint8x16_t = vreinterpretq_u8_u64(vcombine_u64(
                vcreate_u64(raw as u64),
                vcreate_u64((raw >> 64) as u64),
            ));
            let mask_lo: uint16x8_t = vdupq_n_u16(0x001f);
            let mask_hi: uint16x8_t = vdupq_n_u16(0x1f00);
            let lut: uint8x16x2_t = vld1q_u8_x2(CROCKFORD_ENCODE.as_ptr());
            let p0: uint16x8_t =
                vreinterpretq_u16_u8(vqtbl1q_u8(v, vld1q_u8(ULID_ENC_SHUF0_LE.as_ptr())));
            let idx0: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                vandq_u16(
                    vshlq_u16(p0, vld1q_s16(ULID_NEON_SHIFT0_EVEN.as_ptr())),
                    mask_lo,
                ),
                vandq_u16(
                    vshlq_u16(p0, vld1q_s16(ULID_NEON_SHIFT0_ODD_HI.as_ptr())),
                    mask_hi,
                ),
            ));
            let p1: uint16x8_t =
                vreinterpretq_u16_u8(vqtbl1q_u8(v, vld1q_u8(ULID_ENC_SHUF1_LE.as_ptr())));
            let idx1: uint8x16_t = vreinterpretq_u8_u16(vorrq_u16(
                vandq_u16(
                    vshlq_u16(p1, vld1q_s16(ULID_NEON_SHIFT1_EVEN.as_ptr())),
                    mask_lo,
                ),
                vandq_u16(
                    vshlq_u16(p1, vld1q_s16(ULID_NEON_SHIFT1_ODD_HI.as_ptr())),
                    mask_hi,
                ),
            ));
            vst1q_u8(dst, vqtbl2q_u8(lut, idx0));
            vst1q_u8(dst.add(10), vqtbl2q_u8(lut, idx1));
        }
    }

    /// Encodes the ULID directly into a 26-byte ASCII pointer using 10-bit Crockford pair lookups packed into 64-bit stores.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least `ULID_STR_LEN` writable bytes.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
    #[inline(always)]
    unsafe fn encode_into_ptr(self, dst: *mut u8) {
        let raw: u128 = self.as_u128();
        let hi: u64 = (raw >> 64) as u64;
        let lo: u64 = raw as u64;
        let tbl: *const u16 = CROCKFORD_PAIRS_U16.as_ptr();
        unsafe {
            let p0: u64 = u64::from(*tbl.add((hi >> 56) as usize));
            let p1: u64 = u64::from(*tbl.add(((hi >> 46) & 0x3ff) as usize));
            let p2: u64 = u64::from(*tbl.add(((hi >> 36) & 0x3ff) as usize));
            let p3: u64 = u64::from(*tbl.add(((hi >> 26) & 0x3ff) as usize));
            let p4: u64 = u64::from(*tbl.add(((hi >> 16) & 0x3ff) as usize));
            let p5: u64 = u64::from(*tbl.add(((hi >> 6) & 0x3ff) as usize));
            let p6: u64 = u64::from(*tbl.add((((hi & 0x3f) << 4) | (lo >> 60)) as usize));
            let p7: u64 = u64::from(*tbl.add(((lo >> 50) & 0x3ff) as usize));
            let p8: u64 = u64::from(*tbl.add(((lo >> 40) & 0x3ff) as usize));
            let p9: u64 = u64::from(*tbl.add(((lo >> 30) & 0x3ff) as usize));
            let p10: u64 = u64::from(*tbl.add(((lo >> 20) & 0x3ff) as usize));
            let p11: u64 = u64::from(*tbl.add(((lo >> 10) & 0x3ff) as usize));
            let p12: u16 = *tbl.add((lo & 0x3ff) as usize);
            dst.cast::<u64>()
                .write_unaligned(p0 | (p1 << 16) | (p2 << 32) | (p3 << 48));
            dst.add(8)
                .cast::<u64>()
                .write_unaligned(p4 | (p5 << 16) | (p6 << 32) | (p7 << 48));
            dst.add(16)
                .cast::<u64>()
                .write_unaligned(p8 | (p9 << 16) | (p10 << 32) | (p11 << 48));
            dst.add(24).cast::<u16>().write_unaligned(p12);
        }
    }

    /// Encodes two ULIDs simultaneously in a single 256-bit x86_64 AVX2 pass (`52` contiguous ASCII bytes).
    ///
    /// # Arguments
    ///
    /// - `Ulid` - First ULID to encode into `dst[0..26]`.
    /// - `Ulid` - Second ULID to encode into `dst[26..52]`.
    /// - `*mut u8` - Destination pointer with at least `52` writable bytes.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2", debug_assertions))]
    #[inline(always)]
    unsafe fn encode_pair_avx2(first: Ulid, second: Ulid, dst: *mut u8) {
        let b0: [u8; 16] = first.to_bytes();
        let b1: [u8; 16] = second.to_bytes();
        unsafe {
            let v: __m256i = _mm256_set_m128i(
                _mm_loadu_si128(b1.as_ptr().cast::<__m128i>()),
                _mm_loadu_si128(b0.as_ptr().cast::<__m128i>()),
            );
            let mask_lo: __m256i = _mm256_set1_epi16(0x001f);
            let mask_hi: __m256i = _mm256_set1_epi16(0x1f00);
            let v15: __m256i = _mm256_set1_epi8(15);
            let lut_lo: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(CROCKFORD_ENCODE.as_ptr().cast()));
            let lut_hi: __m256i = _mm256_broadcastsi128_si256(_mm_loadu_si128(
                CROCKFORD_ENCODE.as_ptr().add(16).cast(),
            ));
            let shuf0: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_ENC_SHUF0.as_ptr().cast()));
            let mul0_e: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_X86_MUL0_EVEN.as_ptr().cast()));
            let mul0_o: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_X86_MUL0_ODD.as_ptr().cast()));
            let p0: __m256i = _mm256_shuffle_epi8(v, shuf0);
            let idx0: __m256i = _mm256_or_si256(
                _mm256_and_si256(_mm256_mulhi_epu16(p0, mul0_e), mask_lo),
                _mm256_and_si256(_mm256_mullo_epi16(p0, mul0_o), mask_hi),
            );
            let out0: __m256i = _mm256_blendv_epi8(
                _mm256_shuffle_epi8(lut_lo, idx0),
                _mm256_shuffle_epi8(lut_hi, idx0),
                _mm256_cmpgt_epi8(idx0, v15),
            );
            let shuf1: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_ENC_SHUF1.as_ptr().cast()));
            let mul1_e: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_X86_MUL1_EVEN.as_ptr().cast()));
            let mul1_o: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_X86_MUL1_ODD.as_ptr().cast()));
            let p1: __m256i = _mm256_shuffle_epi8(v, shuf1);
            let idx1: __m256i = _mm256_or_si256(
                _mm256_and_si256(_mm256_mulhi_epu16(p1, mul1_e), mask_lo),
                _mm256_and_si256(_mm256_mullo_epi16(p1, mul1_o), mask_hi),
            );
            let out1: __m256i = _mm256_blendv_epi8(
                _mm256_shuffle_epi8(lut_lo, idx1),
                _mm256_shuffle_epi8(lut_hi, idx1),
                _mm256_cmpgt_epi8(idx1, v15),
            );
            _mm_storeu_si128(dst.cast::<__m128i>(), _mm256_castsi256_si128(out0));
            _mm_storeu_si128(dst.add(10).cast::<__m128i>(), _mm256_castsi256_si128(out1));
            _mm_storeu_si128(
                dst.add(26).cast::<__m128i>(),
                _mm256_extracti128_si256::<1>(out0),
            );
            _mm_storeu_si128(
                dst.add(36).cast::<__m128i>(),
                _mm256_extracti128_si256::<1>(out1),
            );
        }
    }

    /// Encodes a slice of ULIDs into `dst` using runtime-dispatched x86_64 AVX2 `vpshufb` pairs.
    ///
    /// # Arguments
    ///
    /// - `&[Ulid]` - Non-empty slice of ULIDs to encode.
    /// - `*mut u8` - Destination pointer with at least `ids.len() * ULID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn encode_batch_avx2(ids: &[Ulid], mut dst: *mut u8) {
        unsafe {
            let mask_lo: __m256i = _mm256_set1_epi16(0x001f);
            let mask_hi: __m256i = _mm256_set1_epi16(0x1f00);
            let v15: __m256i = _mm256_set1_epi8(15);
            let lut_lo: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(CROCKFORD_ENCODE.as_ptr().cast()));
            let lut_hi: __m256i = _mm256_broadcastsi128_si256(_mm_loadu_si128(
                CROCKFORD_ENCODE.as_ptr().add(16).cast(),
            ));
            let shuf0: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_ENC_SHUF0.as_ptr().cast()));
            let shuf1: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_ENC_SHUF1.as_ptr().cast()));
            let mul0_e: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_X86_MUL0_EVEN.as_ptr().cast()));
            let mul0_o: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_X86_MUL0_ODD.as_ptr().cast()));
            let mul1_e: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_X86_MUL1_EVEN.as_ptr().cast()));
            let mul1_o: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(ULID_X86_MUL1_ODD.as_ptr().cast()));
            let len: usize = ids.len();
            let mut idx: usize = 0;
            while idx + 1 < len {
                let b0: [u8; 16] = ids.get_unchecked(idx).to_bytes();
                let b1: [u8; 16] = ids.get_unchecked(idx + 1).to_bytes();
                let v: __m256i = _mm256_set_m128i(
                    _mm_loadu_si128(b1.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(b0.as_ptr().cast::<__m128i>()),
                );
                let p0: __m256i = _mm256_shuffle_epi8(v, shuf0);
                let idx0: __m256i = _mm256_or_si256(
                    _mm256_and_si256(_mm256_mulhi_epu16(p0, mul0_e), mask_lo),
                    _mm256_and_si256(_mm256_mullo_epi16(p0, mul0_o), mask_hi),
                );
                let out0: __m256i = _mm256_blendv_epi8(
                    _mm256_shuffle_epi8(lut_lo, idx0),
                    _mm256_shuffle_epi8(lut_hi, idx0),
                    _mm256_cmpgt_epi8(idx0, v15),
                );
                let p1: __m256i = _mm256_shuffle_epi8(v, shuf1);
                let idx1: __m256i = _mm256_or_si256(
                    _mm256_and_si256(_mm256_mulhi_epu16(p1, mul1_e), mask_lo),
                    _mm256_and_si256(_mm256_mullo_epi16(p1, mul1_o), mask_hi),
                );
                let out1: __m256i = _mm256_blendv_epi8(
                    _mm256_shuffle_epi8(lut_lo, idx1),
                    _mm256_shuffle_epi8(lut_hi, idx1),
                    _mm256_cmpgt_epi8(idx1, v15),
                );
                _mm_storeu_si128(dst.cast::<__m128i>(), _mm256_castsi256_si128(out0));
                _mm_storeu_si128(dst.add(10).cast::<__m128i>(), _mm256_castsi256_si128(out1));
                _mm_storeu_si128(
                    dst.add(ULID_STR_LEN).cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(out0),
                );
                _mm_storeu_si128(
                    dst.add(ULID_STR_LEN + 10).cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(out1),
                );
                dst = dst.add(ULID_STR_LEN * 2);
                idx += 2;
            }
            if idx < len {
                ids.get_unchecked(idx).encode_into_ptr(dst);
            }
        }
    }

    /// Writes the canonical 26-byte uppercase Crockford Base32 ULID into `dst` without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; ULID_STR_LEN]` - Destination fixed-size ASCII byte array.
    #[inline(always)]
    pub fn encode_into(self, dst: &mut [u8; ULID_STR_LEN]) {
        unsafe {
            self.encode_into_ptr(dst.as_mut_ptr());
        }
    }

    /// Returns whether the running `x86_64` CPU supports AVX2 instructions in release builds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when runtime AVX2 execution is available.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[inline(always)]
    fn has_avx2() -> bool {
        is_x86_feature_detected!("avx2")
    }

    /// Encodes a slice of ULIDs contiguously into `out` (`ids.len() * 26` ASCII bytes) with a single reserve.
    ///
    /// # Arguments
    ///
    /// - `&[Ulid]` - Slice of ULIDs to format.
    /// - `&mut Vec<u8>` - Reusable byte buffer cleared and filled contiguously.
    #[inline]
    pub fn encode_batch_into(ids: &[Ulid], out: &mut Vec<u8>) {
        out.clear();
        let total: usize = ids.len() * ULID_STR_LEN;
        if total == 0 {
            return;
        }
        out.reserve(total);
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            Self::encode_batch_neon(ids, out.as_mut_ptr());
        }
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if Self::has_avx2() {
            unsafe {
                Self::encode_batch_avx2(ids, out.as_mut_ptr());
                out.set_len(total);
            }
            return;
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2", debug_assertions))]
        {
            let mut dst: *mut u8 = out.as_mut_ptr();
            let mut idx: usize = 0;
            while idx + 1 < ids.len() {
                unsafe {
                    Self::encode_pair_avx2(
                        *ids.get_unchecked(idx),
                        *ids.get_unchecked(idx + 1),
                        dst,
                    );
                    dst = dst.add(ULID_STR_LEN * 2);
                }
                idx += 2;
            }
            if idx < ids.len() {
                unsafe {
                    ids.get_unchecked(idx).encode_into_ptr(dst);
                }
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2", debug_assertions)))]
        {
            let mut dst: *mut u8 = out.as_mut_ptr();
            for &id in ids {
                unsafe {
                    id.encode_into_ptr(dst);
                    dst = dst.add(ULID_STR_LEN);
                }
            }
        }
        unsafe {
            out.set_len(total);
        }
    }

    /// Decodes 16 ASCII Crockford Base32 bytes on x86_64 SSSE3 into `0x80 | val_5bit` (`0` on invalid).
    ///
    /// # Arguments
    ///
    /// - `__m128i` - 16 ASCII input bytes.
    /// - `__m128i` - First 16-byte Crockford lookup table (`'0'..='?'`).
    /// - `__m128i` - Second 16-byte Crockford lookup table (`'@'..'O'`).
    /// - `__m128i` - Third 16-byte Crockford lookup table (`'P'..'_'`).
    ///
    /// # Returns
    ///
    /// - `__m128i` - Decoded bytes with bit 7 set for valid symbols and `0` for invalid bytes.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    #[inline(always)]
    unsafe fn decode_crockford_vec_ssse3(
        v: __m128i,
        lut0: __m128i,
        lut1: __m128i,
        lut2: __m128i,
    ) -> __m128i {
        unsafe {
            let is_lower: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(v, _mm_set1_epi8(ULID_LOWER_MIN_M1)),
                _mm_cmplt_epi8(v, _mm_set1_epi8(ULID_LOWER_MAX_P1)),
            );
            let upper: __m128i = _mm_sub_epi8(v, _mm_and_si128(is_lower, _mm_set1_epi8(0x20)));
            let idx: __m128i = _mm_sub_epi8(upper, _mm_set1_epi8(ULID_ASCII_ZERO_I8));
            let m0: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(idx, _mm_set1_epi8(-1)),
                _mm_cmplt_epi8(idx, _mm_set1_epi8(16)),
            );
            let idx1: __m128i = _mm_sub_epi8(idx, _mm_set1_epi8(16));
            let m1: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(idx, _mm_set1_epi8(15)),
                _mm_cmplt_epi8(idx, _mm_set1_epi8(32)),
            );
            let idx2: __m128i = _mm_sub_epi8(idx, _mm_set1_epi8(32));
            let m2: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(idx, _mm_set1_epi8(31)),
                _mm_cmplt_epi8(idx, _mm_set1_epi8(48)),
            );
            let d0: __m128i = _mm_and_si128(m0, _mm_shuffle_epi8(lut0, idx));
            let d1: __m128i = _mm_and_si128(m1, _mm_shuffle_epi8(lut1, idx1));
            let d2: __m128i = _mm_and_si128(m2, _mm_shuffle_epi8(lut2, idx2));
            _mm_or_si128(_mm_or_si128(d0, d1), d2)
        }
    }

    /// Decodes 32 ASCII Crockford Base32 bytes (two 16-byte halves) in AVX2 into `0x80 | val_5bit` (`0` on invalid).
    ///
    /// # Arguments
    ///
    /// - `__m256i` - Two 16-byte ASCII slices packed across 128-bit lanes.
    /// - `__m256i` - Broadcast first 16-byte Crockford lookup table (`'0'..='?'`).
    /// - `__m256i` - Broadcast second 16-byte Crockford lookup table (`'@'..'O'`).
    /// - `__m256i` - Broadcast third 16-byte Crockford lookup table (`'P'..'_'`).
    ///
    /// # Returns
    ///
    /// - `__m256i` - Decoded bytes with bit 7 set for valid symbols and `0` for invalid bytes.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    #[inline]
    unsafe fn decode_crockford_vec_avx2(
        v: __m256i,
        lut0: __m256i,
        lut1: __m256i,
        lut2: __m256i,
    ) -> __m256i {
        let is_lower: __m256i = _mm256_and_si256(
            _mm256_cmpgt_epi8(v, _mm256_set1_epi8(ULID_LOWER_MIN_M1)),
            _mm256_cmpgt_epi8(_mm256_set1_epi8(ULID_LOWER_MAX_P1), v),
        );
        let upper: __m256i = _mm256_sub_epi8(v, _mm256_and_si256(is_lower, _mm256_set1_epi8(0x20)));
        let idx: __m256i = _mm256_sub_epi8(upper, _mm256_set1_epi8(ULID_ASCII_ZERO_I8));
        let m0: __m256i = _mm256_and_si256(
            _mm256_cmpgt_epi8(idx, _mm256_set1_epi8(-1)),
            _mm256_cmpgt_epi8(_mm256_set1_epi8(16), idx),
        );
        let idx1: __m256i = _mm256_sub_epi8(idx, _mm256_set1_epi8(16));
        let m1: __m256i = _mm256_and_si256(
            _mm256_cmpgt_epi8(idx, _mm256_set1_epi8(15)),
            _mm256_cmpgt_epi8(_mm256_set1_epi8(32), idx),
        );
        let idx2: __m256i = _mm256_sub_epi8(idx, _mm256_set1_epi8(32));
        let m2: __m256i = _mm256_and_si256(
            _mm256_cmpgt_epi8(idx, _mm256_set1_epi8(31)),
            _mm256_cmpgt_epi8(_mm256_set1_epi8(48), idx),
        );
        let d0: __m256i = _mm256_and_si256(m0, _mm256_shuffle_epi8(lut0, idx));
        let d1: __m256i = _mm256_and_si256(m1, _mm256_shuffle_epi8(lut1, idx1));
        let d2: __m256i = _mm256_and_si256(m2, _mm256_shuffle_epi8(lut2, idx2));
        _mm256_or_si256(_mm256_or_si256(d0, d1), d2)
    }

    /// Packs 8 little-endian tagged 5-bit ULID bytes (`0x80 | val`) into a 40-bit big-endian integer using branchless SWAR.
    ///
    /// # Arguments
    ///
    /// - `u64` - Eight packed tagged 5-bit symbol bytes.
    ///
    /// # Returns
    ///
    /// - `u64` - 40-bit big-endian concatenated symbol bits.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn pack_8_symbols_swar(x: u64) -> u64 {
        let p: u64 = ((x & 0x001f_001f_001f_001f) << 5) | ((x >> 8) & 0x001f_001f_001f_001f);
        let q: u64 = ((p & 0x0000_03ff_0000_03ff) << 10) | ((p >> 16) & 0x0000_03ff_0000_03ff);
        ((q & 0x000f_ffff) << 20) | (q >> 32)
    }

    /// Packs two 16-byte NEON decoded tagged ULID halves (`d0[0..16]`, `d1[6..16]`) into `(hi, lo)` on 64-bit ALU pipes.
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Decoded tagged symbols `0..16` (`0x80 | val`).
    /// - `uint8x16_t` - Decoded tagged symbols `10..26` (`0x80 | val`).
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Packed `(hi, lo)` 64-bit halves of the 128-bit ULID.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn pack_ulid_neon_swar(d0: uint8x16_t, d1: uint8x16_t) -> (u64, u64) {
        unsafe {
            let x0: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(d0));
            let x1: u64 = vgetq_lane_u64::<1>(vreinterpretq_u64_u8(d0));
            let mid: u16 = vgetq_lane_u16::<3>(vreinterpretq_u16_u8(d1));
            let x2: u64 = vgetq_lane_u64::<1>(vreinterpretq_u64_u8(d1));
            let w0: u64 = Self::pack_8_symbols_swar(x0);
            let w1: u64 = Self::pack_8_symbols_swar(x1);
            let mid10: u64 = (u64::from(mid & 0x1f) << 5) | u64::from((mid >> 8) & 0x1f);
            let w2: u64 = Self::pack_8_symbols_swar(x2);
            ((w0 << 26) | (w1 >> 14), (w1 << 50) | (mid10 << 40) | w2)
        }
    }

    /// Packs two decoded tagged ULID pairs `(d0a, d1a)` and `(d0b, d1b)` simultaneously on NEON pipes.
    ///
    /// # Arguments
    ///
    /// - `(uint8x16_t, uint8x16_t)` - Decoded tagged symbols `0..16` and `10..26` for ULID `a`.
    /// - `(uint8x16_t, uint8x16_t)` - Decoded tagged symbols `0..16` and `10..26` for ULID `b`.
    /// - `uint8x16_t` - Broadcast `0x1f` 5-bit mask.
    ///
    /// # Returns
    ///
    /// - `((u64, u64), (u64, u64))` - Packed `((hi_a, lo_a), (hi_b, lo_b))` 128-bit halves.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn pack_ulid_pair_neon(
        a: (uint8x16_t, uint8x16_t),
        b: (uint8x16_t, uint8x16_t),
        m5: uint8x16_t,
    ) -> ((u64, u64), (u64, u64)) {
        let (d0a, d1a): (uint8x16_t, uint8x16_t) = a;
        let (d0b, d1b): (uint8x16_t, uint8x16_t) = b;
        unsafe {
            let v0a: uint8x16_t = vandq_u8(d0a, m5);
            let v0b: uint8x16_t = vandq_u8(d0b, m5);
            let ev0: uint8x16_t = vuzp1q_u8(v0a, v0b);
            let od0: uint8x16_t = vuzp2q_u8(v0a, v0b);
            let pa0: uint16x8_t = vaddw_u8(vshll_n_u8::<5>(vget_low_u8(ev0)), vget_low_u8(od0));
            let pb0: uint16x8_t = vaddw_high_u8(vshll_high_n_u8::<5>(ev0), od0);
            let pe0: uint16x8_t = vuzp1q_u16(pa0, pb0);
            let po0: uint16x8_t = vuzp2q_u16(pa0, pb0);
            let qa0: uint32x4_t =
                vaddw_u16(vshll_n_u16::<10>(vget_low_u16(pe0)), vget_low_u16(po0));
            let qb0: uint32x4_t = vaddw_high_u16(vshll_high_n_u16::<10>(pe0), po0);
            let qe0: uint32x4_t = vuzp1q_u32(qa0, qb0);
            let qo0: uint32x4_t = vuzp2q_u32(qa0, qb0);
            let wa01: uint64x2_t =
                vaddw_u32(vshll_n_u32::<20>(vget_low_u32(qe0)), vget_low_u32(qo0));
            let wb01: uint64x2_t = vaddw_high_u32(vshll_high_n_u32::<20>(qe0), qo0);
            let v1a: uint8x16_t = vandq_u8(d1a, m5);
            let v1b: uint8x16_t = vandq_u8(d1b, m5);
            let ev1: uint8x16_t = vuzp1q_u8(v1a, v1b);
            let od1: uint8x16_t = vuzp2q_u8(v1a, v1b);
            let pa1: uint16x8_t = vaddw_u8(vshll_n_u8::<5>(vget_low_u8(ev1)), vget_low_u8(od1));
            let pb1: uint16x8_t = vaddw_high_u8(vshll_high_n_u8::<5>(ev1), od1);
            let pe1: uint16x8_t = vuzp1q_u16(pa1, pb1);
            let po1: uint16x8_t = vuzp2q_u16(pa1, pb1);
            let qa1: uint32x4_t =
                vaddw_u16(vshll_n_u16::<10>(vget_low_u16(pe1)), vget_low_u16(po1));
            let qb1: uint32x4_t = vaddw_high_u16(vshll_high_n_u16::<10>(pe1), po1);
            let qa1_hi: uint32x2_t = vget_high_u32(qa1);
            let qb1_hi: uint32x2_t = vget_high_u32(qb1);
            let w2_ab: uint64x2_t = vaddw_u32(
                vshll_n_u32::<20>(vuzp1_u32(qa1_hi, qb1_hi)),
                vuzp2_u32(qa1_hi, qb1_hi),
            );
            let w0a: u64 = vgetq_lane_u64::<0>(wa01);
            let w1a: u64 = vgetq_lane_u64::<1>(wa01);
            let mid_a: u64 = u64::from(vgetq_lane_u16::<3>(pa1));
            let w2a: u64 = vgetq_lane_u64::<0>(w2_ab);
            let w0b: u64 = vgetq_lane_u64::<0>(wb01);
            let w1b: u64 = vgetq_lane_u64::<1>(wb01);
            let mid_b: u64 = u64::from(vgetq_lane_u16::<3>(pb1));
            let w2b: u64 = vgetq_lane_u64::<1>(w2_ab);
            (
                ((w0a << 26) | (w1a >> 14), (w1a << 50) | (mid_a << 40) | w2a),
                ((w0b << 26) | (w1b >> 14), (w1b << 50) | (mid_b << 40) | w2b),
            )
        }
    }

    /// Packs both 16-byte NEON decoded tagged ULID halves (`d0[0..16]`, `d1[6..16]`) simultaneously in a single NEON pass.
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Decoded tagged symbols `0..16` (`0x80 | val`).
    /// - `uint8x16_t` - Decoded tagged symbols `10..26` (`0x80 | val`).
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Packed `(hi, lo)` 64-bit halves of the 128-bit ULID.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn pack_ulid_single_neon(d0: uint8x16_t, d1: uint8x16_t) -> (u64, u64) {
        unsafe {
            let m5: uint8x16_t = vdupq_n_u8(0x1f);
            let v0: uint8x16_t = vandq_u8(d0, m5);
            let v1: uint8x16_t = vandq_u8(d1, m5);
            let ev: uint8x16_t = vuzp1q_u8(v0, v1);
            let od: uint8x16_t = vuzp2q_u8(v0, v1);
            let p0: uint16x8_t = vaddw_u8(vshll_n_u8::<5>(vget_low_u8(ev)), vget_low_u8(od));
            let p1: uint16x8_t = vaddw_high_u8(vshll_high_n_u8::<5>(ev), od);
            let pe: uint16x8_t = vuzp1q_u16(p0, p1);
            let po: uint16x8_t = vuzp2q_u16(p0, p1);
            let q0: uint32x4_t = vaddw_u16(vshll_n_u16::<10>(vget_low_u16(pe)), vget_low_u16(po));
            let q1: uint32x4_t = vaddw_high_u16(vshll_high_n_u16::<10>(pe), po);
            let qe: uint32x4_t = vuzp1q_u32(q0, q1);
            let qo: uint32x4_t = vuzp2q_u32(q0, q1);
            let w01: uint64x2_t = vaddw_u32(vshll_n_u32::<20>(vget_low_u32(qe)), vget_low_u32(qo));
            let w2_pair: uint64x2_t = vaddw_high_u32(vshll_high_n_u32::<20>(qe), qo);
            let w0: u64 = vgetq_lane_u64::<0>(w01);
            let w1: u64 = vgetq_lane_u64::<1>(w01);
            let mid10: u64 = u64::from(vgetq_lane_u16::<3>(p1));
            let w2: u64 = vgetq_lane_u64::<1>(w2_pair);
            ((w0 << 26) | (w1 >> 14), (w1 << 50) | (mid10 << 40) | w2)
        }
    }

    /// Packs 26 decoded 5-bit ULID symbols (`q0[0..4]` from `d0` and `q1[2..4]` + `p1[3]` from `d1`) into a [`Ulid`] on x86_64 AVX2.
    ///
    /// # Arguments
    ///
    /// - `&[u32]` - Four 20-bit packed quads for symbols `0..16`.
    /// - `&[u32]` - Four 20-bit packed quads for symbols `10..26`.
    /// - `u16` - 10-bit packed pair for symbols `16..18`.
    ///
    /// # Returns
    ///
    /// - `Ulid` - Packed 128-bit ULID value.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[inline(always)]
    fn pack_ulid_avx2_quads(q0: &[u32], q1: &[u32], mid10: u16) -> Ulid {
        let w0: u64 = (u64::from(q0[0]) << 20) | u64::from(q0[1]);
        let w1: u64 = (u64::from(q0[2]) << 20) | u64::from(q0[3]);
        let w2: u64 = (u64::from(q1[2]) << 20) | u64::from(q1[3]);
        let hi: u64 = (w0 << 26) | (w1 >> 14);
        let lo_hi: u64 = (w1 << 50) | (u64::from(mid10) << 40);
        let lo: u64 = lo_hi | w2;
        Self {
            raw: (u128::from(hi) << 64) | u128::from(lo),
        }
    }

    /// Parses a slice of ULID strings 2-at-a-time on x86_64 AVX2 into pre-reserved `out`.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Non-empty slice of string-like ULID inputs.
    /// - `&mut Vec<Ulid>` - Cleared destination buffer with capacity `>= inputs.len()`.
    ///
    /// # Returns
    ///
    /// - `Result<(), IdError>` - `Ok(())` on success, or the first parse error in input order.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn parse_batch_avx2<S>(inputs: &[S], out: &mut Vec<Ulid>) -> Result<(), IdError>
    where
        S: AsRef<str>,
    {
        let lut_ptr: *const u8 = CROCKFORD_NEON_LUT.as_ptr();
        let lut0: __m256i =
            _mm256_broadcastsi128_si256(unsafe { _mm_loadu_si128(lut_ptr.cast::<__m128i>()) });
        let lut1: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(lut_ptr.add(16).cast::<__m128i>())
        });
        let lut2: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(lut_ptr.add(32).cast::<__m128i>())
        });
        let mask5: __m256i = _mm256_set1_epi8(0x1f);
        let mul_pair: __m256i = _mm256_set1_epi16(0x0120);
        let mul_quad: __m256i = _mm256_set1_epi32(0x0001_0400);
        let len: usize = inputs.len();
        let dst: *mut Ulid = out.as_mut_ptr();
        let mut idx: usize = 0;
        while idx + 3 < len {
            let a_str: &str = unsafe { inputs.get_unchecked(idx) }.as_ref();
            let b_str: &str = unsafe { inputs.get_unchecked(idx + 1) }.as_ref();
            let c_str: &str = unsafe { inputs.get_unchecked(idx + 2) }.as_ref();
            let d_str: &str = unsafe { inputs.get_unchecked(idx + 3) }.as_ref();
            let a: &[u8] = a_str.as_bytes();
            let b: &[u8] = b_str.as_bytes();
            let c: &[u8] = c_str.as_bytes();
            let d: &[u8] = d_str.as_bytes();
            if ((a.len() ^ ULID_STR_LEN)
                | (b.len() ^ ULID_STR_LEN)
                | (c.len() ^ ULID_STR_LEN)
                | (d.len() ^ ULID_STR_LEN))
                != 0
            {
                break;
            }
            let v0_ab: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().cast::<__m128i>()),
                )
            };
            let v1_ab: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().add(10).cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().add(10).cast::<__m128i>()),
                )
            };
            let v0_cd: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(d.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(c.as_ptr().cast::<__m128i>()),
                )
            };
            let v1_cd: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(d.as_ptr().add(10).cast::<__m128i>()),
                    _mm_loadu_si128(c.as_ptr().add(10).cast::<__m128i>()),
                )
            };
            let d0_ab: __m256i =
                unsafe { Self::decode_crockford_vec_avx2(v0_ab, lut0, lut1, lut2) };
            let d1_ab: __m256i =
                unsafe { Self::decode_crockford_vec_avx2(v1_ab, lut0, lut1, lut2) };
            let d0_cd: __m256i =
                unsafe { Self::decode_crockford_vec_avx2(v0_cd, lut0, lut1, lut2) };
            let d1_cd: __m256i =
                unsafe { Self::decode_crockford_vec_avx2(v1_cd, lut0, lut1, lut2) };
            let valid_mask: i32 = _mm256_movemask_epi8(_mm256_and_si256(
                _mm256_and_si256(d0_ab, d1_ab),
                _mm256_and_si256(d0_cd, d1_cd),
            ));
            let first_a: u8 = (_mm_cvtsi128_si32(_mm256_castsi256_si128(d0_ab)) & 0xff) as u8;
            let first_b: u8 =
                (_mm_cvtsi128_si32(_mm256_extracti128_si256::<1>(d0_ab)) & 0xff) as u8;
            let first_c: u8 = (_mm_cvtsi128_si32(_mm256_castsi256_si128(d0_cd)) & 0xff) as u8;
            let first_d: u8 =
                (_mm_cvtsi128_si32(_mm256_extracti128_si256::<1>(d0_cd)) & 0xff) as u8;
            if (valid_mask != -1i32)
                | (first_a > 0x87)
                | (first_b > 0x87)
                | (first_c > 0x87)
                | (first_d > 0x87)
            {
                let _: Ulid = Self::parse(a_str)?;
                let _: Ulid = Self::parse(b_str)?;
                let _: Ulid = Self::parse(c_str)?;
                let _: Ulid = Self::parse(d_str)?;
                return Err(IdError::InvalidUlidCharacter);
            }
            let p0_ab: __m256i = _mm256_maddubs_epi16(_mm256_and_si256(d0_ab, mask5), mul_pair);
            let p1_ab: __m256i = _mm256_maddubs_epi16(_mm256_and_si256(d1_ab, mask5), mul_pair);
            let p0_cd: __m256i = _mm256_maddubs_epi16(_mm256_and_si256(d0_cd, mask5), mul_pair);
            let p1_cd: __m256i = _mm256_maddubs_epi16(_mm256_and_si256(d1_cd, mask5), mul_pair);
            let q0_ab_v: __m256i = _mm256_madd_epi16(p0_ab, mul_quad);
            let q1_ab_v: __m256i = _mm256_madd_epi16(p1_ab, mul_quad);
            let q0_cd_v: __m256i = _mm256_madd_epi16(p0_cd, mul_quad);
            let q1_cd_v: __m256i = _mm256_madd_epi16(p1_cd, mul_quad);
            let mut q0_ab: [u32; 8] = [0u32; 8];
            let mut q1_ab: [u32; 8] = [0u32; 8];
            let mut p1_ab_arr: [u16; 16] = [0u16; 16];
            let mut q0_cd: [u32; 8] = [0u32; 8];
            let mut q1_cd: [u32; 8] = [0u32; 8];
            let mut p1_cd_arr: [u16; 16] = [0u16; 16];
            unsafe {
                _mm256_storeu_si256(q0_ab.as_mut_ptr().cast::<__m256i>(), q0_ab_v);
                _mm256_storeu_si256(q1_ab.as_mut_ptr().cast::<__m256i>(), q1_ab_v);
                _mm256_storeu_si256(p1_ab_arr.as_mut_ptr().cast::<__m256i>(), p1_ab);
                _mm256_storeu_si256(q0_cd.as_mut_ptr().cast::<__m256i>(), q0_cd_v);
                _mm256_storeu_si256(q1_cd.as_mut_ptr().cast::<__m256i>(), q1_cd_v);
                _mm256_storeu_si256(p1_cd_arr.as_mut_ptr().cast::<__m256i>(), p1_cd);
                dst.add(idx).write(Self::pack_ulid_avx2_quads(
                    &q0_ab[..4],
                    &q1_ab[..4],
                    p1_ab_arr[3],
                ));
                dst.add(idx + 1).write(Self::pack_ulid_avx2_quads(
                    &q0_ab[4..],
                    &q1_ab[4..],
                    p1_ab_arr[11],
                ));
                dst.add(idx + 2).write(Self::pack_ulid_avx2_quads(
                    &q0_cd[..4],
                    &q1_cd[..4],
                    p1_cd_arr[3],
                ));
                dst.add(idx + 3).write(Self::pack_ulid_avx2_quads(
                    &q0_cd[4..],
                    &q1_cd[4..],
                    p1_cd_arr[11],
                ));
            }
            idx += 4;
        }
        while idx + 1 < len {
            let a_str: &str = unsafe { inputs.get_unchecked(idx) }.as_ref();
            let b_str: &str = unsafe { inputs.get_unchecked(idx + 1) }.as_ref();
            let (Ok(a), Ok(b)): (
                Result<&[u8; ULID_STR_LEN], _>,
                Result<&[u8; ULID_STR_LEN], _>,
            ) = (a_str.as_bytes().try_into(), b_str.as_bytes().try_into()) else {
                let first: Ulid = Self::parse(a_str)?;
                unsafe {
                    dst.add(idx).write(first);
                }
                let second: Ulid = Self::parse(b_str)?;
                unsafe {
                    dst.add(idx + 1).write(second);
                }
                idx += 2;
                continue;
            };
            let v0: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().cast::<__m128i>()),
                )
            };
            let v1: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().add(10).cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().add(10).cast::<__m128i>()),
                )
            };
            let d0: __m256i = unsafe { Self::decode_crockford_vec_avx2(v0, lut0, lut1, lut2) };
            let d1: __m256i = unsafe { Self::decode_crockford_vec_avx2(v1, lut0, lut1, lut2) };
            let valid_mask: i32 = _mm256_movemask_epi8(_mm256_and_si256(d0, d1));
            let first_a: u8 = (_mm_cvtsi128_si32(_mm256_castsi256_si128(d0)) & 0xff) as u8;
            let first_b: u8 = (_mm_cvtsi128_si32(_mm256_extracti128_si256::<1>(d0)) & 0xff) as u8;
            let invalid: bool = (valid_mask != -1i32) | (first_a > 0x87) | (first_b > 0x87);
            if invalid {
                let _: Ulid = Self::parse(a_str)?;
                let _: Ulid = Self::parse(b_str)?;
                return Err(IdError::InvalidUlidCharacter);
            }
            let p0: __m256i = _mm256_maddubs_epi16(_mm256_and_si256(d0, mask5), mul_pair);
            let p1: __m256i = _mm256_maddubs_epi16(_mm256_and_si256(d1, mask5), mul_pair);
            let q0_vec: __m256i = _mm256_madd_epi16(p0, mul_quad);
            let q1_vec: __m256i = _mm256_madd_epi16(p1, mul_quad);
            let mut q0: [u32; 8] = [0u32; 8];
            let mut q1: [u32; 8] = [0u32; 8];
            let mut p1_arr: [u16; 16] = [0u16; 16];
            unsafe {
                _mm256_storeu_si256(q0.as_mut_ptr().cast::<__m256i>(), q0_vec);
                _mm256_storeu_si256(q1.as_mut_ptr().cast::<__m256i>(), q1_vec);
                _mm256_storeu_si256(p1_arr.as_mut_ptr().cast::<__m256i>(), p1);
                dst.add(idx)
                    .write(Self::pack_ulid_avx2_quads(&q0[..4], &q1[..4], p1_arr[3]));
                dst.add(idx + 1)
                    .write(Self::pack_ulid_avx2_quads(&q0[4..], &q1[4..], p1_arr[11]));
            }
            idx += 2;
        }
        if idx < len {
            let tail: Ulid = Self::parse(unsafe { inputs.get_unchecked(idx) }.as_ref())?;
            unsafe {
                dst.add(idx).write(tail);
            }
        }
        unsafe {
            out.set_len(len);
        }
        Ok(())
    }

    /// Parses a slice of 26-character Crockford Base32 ULID strings into `out` with hoisted SIMD LUTs.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of string-like ULID inputs.
    /// - `&mut Vec<Ulid>` - Reusable output buffer cleared and populated in input order.
    ///
    /// # Returns
    ///
    /// - `Result<(), IdError>` - `Ok(())` when every input parses cleanly, or the first parse error.
    #[inline]
    pub fn parse_batch_into<S>(inputs: &[S], out: &mut Vec<Ulid>) -> Result<(), IdError>
    where
        S: AsRef<str>,
    {
        out.clear();
        let len: usize = inputs.len();
        if len == 0 {
            return Ok(());
        }
        out.reserve(len);
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let dst: *mut Ulid = out.as_mut_ptr();
            unsafe {
                let v30: uint8x16_t = vdupq_n_u8(b'0');
                let m5: uint8x16_t = vdupq_n_u8(0x1f);
                let lane0_bias: uint8x16_t = vld1q_u8(ULID_LANE0_BIAS.as_ptr());
                let lut3: uint8x16x3_t = vld1q_u8_x3(CROCKFORD_NEON_LUT48.as_ptr());
                let mut idx: usize = 0;
                while idx + 3 < len {
                    let ba: &[u8] = inputs.get_unchecked(idx).as_ref().as_bytes();
                    let bb: &[u8] = inputs.get_unchecked(idx + 1).as_ref().as_bytes();
                    let bc: &[u8] = inputs.get_unchecked(idx + 2).as_ref().as_bytes();
                    let bd: &[u8] = inputs.get_unchecked(idx + 3).as_ref().as_bytes();
                    if ((ba.len() ^ ULID_STR_LEN)
                        | (bb.len() ^ ULID_STR_LEN)
                        | (bc.len() ^ ULID_STR_LEN)
                        | (bd.len() ^ ULID_STR_LEN))
                        != 0
                    {
                        break;
                    }
                    let pa: *const u8 = ba.as_ptr();
                    let pb: *const u8 = bb.as_ptr();
                    let pc: *const u8 = bc.as_ptr();
                    let pd: *const u8 = bd.as_ptr();
                    let d0a: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(pa), v30));
                    let d1a: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(pa.add(10)), v30));
                    let d0b: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(pb), v30));
                    let d1b: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(pb.add(10)), v30));
                    let d0c: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(pc), v30));
                    let d1c: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(pc.add(10)), v30));
                    let d0d: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(pd), v30));
                    let d1d: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(pd.add(10)), v30));
                    let chk_ab: uint8x16_t = vandq_u8(
                        vandq_u8(vaddq_u8(d0a, lane0_bias), d1a),
                        vandq_u8(vaddq_u8(d0b, lane0_bias), d1b),
                    );
                    let chk_cd: uint8x16_t = vandq_u8(
                        vandq_u8(vaddq_u8(d0c, lane0_bias), d1c),
                        vandq_u8(vaddq_u8(d0d, lane0_bias), d1d),
                    );
                    if vminvq_u8(vandq_u8(chk_ab, chk_cd)) < 0x80 {
                        break;
                    }
                    let ((hi_a, lo_a), (hi_b, lo_b)): ((u64, u64), (u64, u64)) =
                        Self::pack_ulid_pair_neon((d0a, d1a), (d0b, d1b), m5);
                    let (hi_c, lo_c): (u64, u64) = Self::pack_ulid_neon_swar(d0c, d1c);
                    let (hi_d, lo_d): (u64, u64) = Self::pack_ulid_neon_swar(d0d, d1d);
                    dst.add(idx).write(Self {
                        raw: (u128::from(hi_a) << 64) | u128::from(lo_a),
                    });
                    dst.add(idx + 1).write(Self {
                        raw: (u128::from(hi_b) << 64) | u128::from(lo_b),
                    });
                    dst.add(idx + 2).write(Self {
                        raw: (u128::from(hi_c) << 64) | u128::from(lo_c),
                    });
                    dst.add(idx + 3).write(Self {
                        raw: (u128::from(hi_d) << 64) | u128::from(lo_d),
                    });
                    idx += 4;
                }
                while idx < len {
                    let tail: Ulid = Self::parse(inputs.get_unchecked(idx).as_ref())?;
                    dst.add(idx).write(tail);
                    idx += 1;
                }
                out.set_len(len);
            }
            Ok(())
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if len >= 2 && Self::has_avx2() {
                return unsafe { Self::parse_batch_avx2(inputs, out) };
            }
            for item in inputs {
                out.push(Self::parse(item.as_ref())?);
            }
            Ok(())
        }
    }

    /// Cold case-insensitive and error-classifying NEON parser invoked when uppercase fast decode rejects.
    ///
    /// # Arguments
    ///
    /// - `&[u8; ULID_STR_LEN]` - 26-byte ULID input array.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - Parsed ULID or exact `InvalidUlidCharacter`/`UlidOverflow` error.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cold]
    #[inline(never)]
    fn parse_neon_slow(b: &[u8; ULID_STR_LEN]) -> Result<Self, IdError> {
        let ptr: *const u8 = b.as_ptr();
        let (hi, lo): (u64, u64) = unsafe {
            let va: uint8x16_t = vdupq_n_u8(b'a');
            let v30: uint8x16_t = vdupq_n_u8(b'0');
            let v50: uint8x16_t = vdupq_n_u8(b'0' + 0x20);
            let lut3: uint8x16x3_t = vld1q_u8_x3(CROCKFORD_NEON_LUT48.as_ptr());
            let v0: uint8x16_t = vld1q_u8(ptr);
            let v1: uint8x16_t = vld1q_u8(ptr.add(10));
            let d0: uint8x16_t =
                vqtbl3q_u8(lut3, vsubq_u8(v0, vbslq_u8(vcgeq_u8(v0, va), v50, v30)));
            let d1: uint8x16_t =
                vqtbl3q_u8(lut3, vsubq_u8(v1, vbslq_u8(vcgeq_u8(v1, va), v50, v30)));
            let min_valid: u8 = vminvq_u8(vandq_u8(d0, d1));
            let first: u8 = vgetq_lane_u8::<0>(d0);
            if min_valid < 0x80 || first > 0x87 {
                if first < 0x80 {
                    return Err(IdError::InvalidUlidCharacter);
                }
                if first > 0x87 {
                    return Err(IdError::UlidOverflow);
                }
                return Err(IdError::InvalidUlidCharacter);
            }
            Self::pack_ulid_single_neon(d0, d1)
        };
        Ok(Self {
            raw: (u128::from(hi) << 64) | u128::from(lo),
        })
    }

    /// Parses a 26-character Crockford Base32 ULID string (case-insensitive, `I`/`L`/`O` tolerant).
    ///
    /// # Arguments
    ///
    /// - `&str` - The 26-character ULID string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The parsed ULID or an error on invalid length, character, or overflow.
    #[inline(always)]
    pub fn parse(input: &str) -> Result<Self, IdError> {
        let Ok(b): Result<&[u8; ULID_STR_LEN], _> = input.as_bytes().try_into() else {
            return Err(IdError::InvalidUlidLength);
        };
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let ptr: *const u8 = b.as_ptr();
            let (hi, lo): (u64, u64) = unsafe {
                let v30: uint8x16_t = vdupq_n_u8(b'0');
                let lane0_bias: uint8x16_t = vld1q_u8(ULID_LANE0_BIAS.as_ptr());
                let lut3: uint8x16x3_t = vld1q_u8_x3(CROCKFORD_NEON_LUT48.as_ptr());
                let d0: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(ptr), v30));
                let d1: uint8x16_t = vqtbl3q_u8(lut3, vsubq_u8(vld1q_u8(ptr.add(10)), v30));
                if vminvq_u8(vandq_u8(vaddq_u8(d0, lane0_bias), d1)) < 0x80 {
                    return Self::parse_neon_slow(b);
                }
                Self::pack_ulid_single_neon(d0, d1)
            };
            Ok(Self {
                raw: (u128::from(hi) << 64) | u128::from(lo),
            })
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
        {
            let ptr: *const u8 = b.as_ptr();
            let lut_ptr: *const u8 = CROCKFORD_NEON_LUT.as_ptr();
            let (hi, lo): (u64, u64) = unsafe {
                let lut0: __m128i = _mm_loadu_si128(lut_ptr.cast::<__m128i>());
                let lut1: __m128i = _mm_loadu_si128(lut_ptr.add(16).cast::<__m128i>());
                let lut2: __m128i = _mm_loadu_si128(lut_ptr.add(32).cast::<__m128i>());
                let v0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(ptr.add(10).cast::<__m128i>());
                let d0: __m128i = Self::decode_crockford_vec_ssse3(v0, lut0, lut1, lut2);
                let d1: __m128i = Self::decode_crockford_vec_ssse3(v1, lut0, lut1, lut2);
                let valid_mask: i32 = _mm_movemask_epi8(_mm_and_si128(d0, d1));
                let first: u8 = (_mm_cvtsi128_si32(d0) & 0xff) as u8;
                if valid_mask != 0xffff || first > 0x87 {
                    if first < 0x80 {
                        return Err(IdError::InvalidUlidCharacter);
                    }
                    if first > 0x87 {
                        return Err(IdError::UlidOverflow);
                    }
                    return Err(IdError::InvalidUlidCharacter);
                }
                let mask5: __m128i = _mm_set1_epi8(0x1f);
                let mut s0: [u8; 16] = [0u8; 16];
                let mut s1: [u8; 16] = [0u8; 16];
                _mm_storeu_si128(s0.as_mut_ptr().cast::<__m128i>(), _mm_and_si128(d0, mask5));
                _mm_storeu_si128(s1.as_mut_ptr().cast::<__m128i>(), _mm_and_si128(d1, mask5));
                let hi: u64 = (u64::from(s0[0]) << 61)
                    | (u64::from(s0[1]) << 56)
                    | (u64::from(s0[2]) << 51)
                    | (u64::from(s0[3]) << 46)
                    | (u64::from(s0[4]) << 41)
                    | (u64::from(s0[5]) << 36)
                    | (u64::from(s0[6]) << 31)
                    | (u64::from(s0[7]) << 26)
                    | (u64::from(s0[8]) << 21)
                    | (u64::from(s0[9]) << 16)
                    | (u64::from(s0[10]) << 11)
                    | (u64::from(s0[11]) << 6)
                    | (u64::from(s0[12]) << 1)
                    | u64::from(s0[13] >> 4);
                let lo: u64 = (u64::from(s0[13] & 0x0f) << 60)
                    | (u64::from(s0[14]) << 55)
                    | (u64::from(s0[15]) << 50)
                    | (u64::from(s1[6]) << 45)
                    | (u64::from(s1[7]) << 40)
                    | (u64::from(s1[8]) << 35)
                    | (u64::from(s1[9]) << 30)
                    | (u64::from(s1[10]) << 25)
                    | (u64::from(s1[11]) << 20)
                    | (u64::from(s1[12]) << 15)
                    | (u64::from(s1[13]) << 10)
                    | (u64::from(s1[14]) << 5)
                    | u64::from(s1[15]);
                (hi, lo)
            };
            Ok(Self {
                raw: (u128::from(hi) << 64) | u128::from(lo),
            })
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
        {
            let d0: u8 = CROCKFORD_DECODE[b[0] as usize];
            if d0 == 0xff {
                return Err(IdError::InvalidUlidCharacter);
            }
            if d0 > 7 {
                return Err(IdError::UlidOverflow);
            }
            let d1: u8 = CROCKFORD_DECODE[b[1] as usize];
            let d2: u8 = CROCKFORD_DECODE[b[2] as usize];
            let d3: u8 = CROCKFORD_DECODE[b[3] as usize];
            let d4: u8 = CROCKFORD_DECODE[b[4] as usize];
            let d5: u8 = CROCKFORD_DECODE[b[5] as usize];
            let d6: u8 = CROCKFORD_DECODE[b[6] as usize];
            let d7: u8 = CROCKFORD_DECODE[b[7] as usize];
            let d8: u8 = CROCKFORD_DECODE[b[8] as usize];
            let d9: u8 = CROCKFORD_DECODE[b[9] as usize];
            let d10: u8 = CROCKFORD_DECODE[b[10] as usize];
            let d11: u8 = CROCKFORD_DECODE[b[11] as usize];
            let d12: u8 = CROCKFORD_DECODE[b[12] as usize];
            let d13: u8 = CROCKFORD_DECODE[b[13] as usize];
            let d14: u8 = CROCKFORD_DECODE[b[14] as usize];
            let d15: u8 = CROCKFORD_DECODE[b[15] as usize];
            let d16: u8 = CROCKFORD_DECODE[b[16] as usize];
            let d17: u8 = CROCKFORD_DECODE[b[17] as usize];
            let d18: u8 = CROCKFORD_DECODE[b[18] as usize];
            let d19: u8 = CROCKFORD_DECODE[b[19] as usize];
            let d20: u8 = CROCKFORD_DECODE[b[20] as usize];
            let d21: u8 = CROCKFORD_DECODE[b[21] as usize];
            let d22: u8 = CROCKFORD_DECODE[b[22] as usize];
            let d23: u8 = CROCKFORD_DECODE[b[23] as usize];
            let d24: u8 = CROCKFORD_DECODE[b[24] as usize];
            let d25: u8 = CROCKFORD_DECODE[b[25] as usize];
            let bad: u8 = d1
                | d2
                | d3
                | d4
                | d5
                | d6
                | d7
                | d8
                | d9
                | d10
                | d11
                | d12
                | d13
                | d14
                | d15
                | d16
                | d17
                | d18
                | d19
                | d20
                | d21
                | d22
                | d23
                | d24
                | d25;
            if (bad & 0x80) != 0 {
                return Err(IdError::InvalidUlidCharacter);
            }
            let hi: u64 = (u64::from(d0) << 61)
                | (u64::from(d1) << 56)
                | (u64::from(d2) << 51)
                | (u64::from(d3) << 46)
                | (u64::from(d4) << 41)
                | (u64::from(d5) << 36)
                | (u64::from(d6) << 31)
                | (u64::from(d7) << 26)
                | (u64::from(d8) << 21)
                | (u64::from(d9) << 16)
                | (u64::from(d10) << 11)
                | (u64::from(d11) << 6)
                | (u64::from(d12) << 1)
                | u64::from(d13 >> 4);
            let lo: u64 = (u64::from(d13 & 0x0f) << 60)
                | (u64::from(d14) << 55)
                | (u64::from(d15) << 50)
                | (u64::from(d16) << 45)
                | (u64::from(d17) << 40)
                | (u64::from(d18) << 35)
                | (u64::from(d19) << 30)
                | (u64::from(d20) << 25)
                | (u64::from(d21) << 20)
                | (u64::from(d22) << 15)
                | (u64::from(d23) << 10)
                | (u64::from(d24) << 5)
                | u64::from(d25);
            Ok(Self {
                raw: (u128::from(hi) << 64) | u128::from(lo),
            })
        }
    }
}

/// Formats [`Ulid`] as a 26-character uppercase Crockford Base32 string.
impl fmt::Display for Ulid {
    /// Writes the canonical 26-character ULID string into `f`.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buf: MaybeUninit<[u8; ULID_STR_LEN]> = MaybeUninit::uninit();
        let text: &str = unsafe {
            self.encode_into_ptr(buf.as_mut_ptr().cast::<u8>());
            from_utf8_unchecked(buf.assume_init_ref())
        };
        f.write_str(text)
    }
}

/// Parses a Crockford Base32 string into a [`Ulid`].
impl FromStr for Ulid {
    type Err = IdError;

    /// Parses a 26-character ULID string.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input ULID text.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed ULID or error.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Default construction for [`UlidGenerator`].
impl Default for UlidGenerator {
    /// Creates a new [`UlidGenerator`] seeded from wall-clock entropy and stack address.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready lock-free ULID generator.
    fn default() -> Self {
        Self::new()
    }
}

/// Lock-free monotonic generation methods for [`UlidGenerator`].
impl UlidGenerator {
    /// Creates a new lock-free [`UlidGenerator`] seeded from system time and instance address.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready lock-free ULID generator.
    pub fn new() -> Self {
        let now_nanos: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let stack_addr: u64 = (&now_nanos as *const u64) as usize as u64;
        Self::with_seed(splitmix64(now_nanos ^ stack_addr.rotate_left(17)))
    }

    /// Creates a deterministic [`UlidGenerator`] with an explicit 64-bit initial entropy seed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial 64-bit PRNG seed.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready ULID generator.
    pub fn with_seed(seed: u64) -> Self {
        let instance_id: u64 = NEXT_GENERATOR_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            seed,
            instance_id,
            state: PaddedAtomicU64 {
                inner: AtomicU64::new(0),
            },
        }
    }

    /// Atomically reserves a strictly increasing `(ts_48 << 16) | hi_seq_16` lane and its starting low 64-bit payload.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Shared packed `(ts_48 << 16) | hi_seq_16` atomic cell.
    /// - `u64` - Immutable generator entropy salt.
    /// - `u64` - Masked 48-bit Unix millisecond timestamp.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Reserved `(packed_hi, base_lo)` pair guaranteeing overflow-free monotonic increments.
    #[inline]
    fn reserve_hi_atomic(atomic: &AtomicU64, seed: u64, ts_48: u64) -> (u64, u64) {
        let mut out_hi: u64 = 0;
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |cur: u64| {
                let last_ts: u64 = cur >> 16;
                let last_hi16: u64 = cur & ULID_HI_SEQ_MASK;
                let (next_ts, next_hi16): (u64, u64) = if ts_48 > last_ts {
                    (
                        ts_48,
                        wymix64(seed ^ ts_48, ULID_MIX_SALT) & ULID_HI_INIT_MASK,
                    )
                } else if last_hi16 < ULID_HI_SEQ_MASK {
                    (last_ts, last_hi16 + 1)
                } else {
                    ((last_ts + 1) & ULID_TS_MASK_48, 0)
                };
                let packed: u64 = (next_ts << 16) | next_hi16;
                out_hi = packed;
                Some(packed)
            });
        let base_lo: u64 = wymix64(seed ^ out_hi, ULID_MIX_SALT) & ULID_LO_BASE_MASK;
        (out_hi, base_lo)
    }

    /// Attempts to consume one ULID sequence slot from the per-thread 2-slot lease cache.
    ///
    /// # Arguments
    ///
    /// - `&mut ThreadIdCache` - Unified thread-local clock and lease cache.
    /// - `u64` - Unique generator instance identity.
    /// - `u64` - Masked 48-bit Unix millisecond timestamp.
    ///
    /// # Returns
    ///
    /// - `Option<(u64, u64)>` - Reserved `(packed_hi, lo)` pair on hit, or `None` on miss.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn take_lease_slot(cache: &mut ThreadIdCache, gen_id: u64, ts_48: u64) -> Option<(u64, u64)> {
        if cache.ul_slot0.0 == gen_id && cache.ul_slot0.3 > 0 && ts_48 <= (cache.ul_slot0.1 >> 16) {
            let hi: u64 = cache.ul_slot0.1;
            let lo: u64 = cache.ul_slot0.2;
            cache.ul_slot0.2 = lo + 1;
            cache.ul_slot0.3 -= 1;
            return Some((hi, lo));
        }
        if cache.ul_slot1.0 == gen_id && cache.ul_slot1.3 > 0 && ts_48 <= (cache.ul_slot1.1 >> 16) {
            let hi: u64 = cache.ul_slot1.1;
            let lo: u64 = cache.ul_slot1.2;
            cache.ul_slot1.2 = lo + 1;
            cache.ul_slot1.3 -= 1;
            swap(&mut cache.ul_slot0, &mut cache.ul_slot1);
            return Some((hi, lo));
        }
        None
    }

    /// Generates the next strictly monotonic [`Ulid`] using the current system clock.
    ///
    /// # Returns
    ///
    /// - `Ulid` - A unique, monotonically increasing ULID.
    #[inline(always)]
    pub fn next_ulid(&self) -> Ulid {
        let Self { instance_id, .. } = self;
        let gen_id: u64 = *instance_id;
        let (hit, ts_48): (Option<(u64, u64)>, u64) =
            THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
                let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
                let ts_48: u64 = current_unix_ms_in_cache(cache) & ULID_TS_MASK_48;
                (Self::take_lease_slot(cache, gen_id, ts_48), ts_48)
            });
        if let Some((hi, lo)) = hit {
            return Ulid::from_u128((u128::from(hi) << 64) | u128::from(lo));
        }
        self.next_ulid_at_slow(ts_48, gen_id)
    }

    /// Generates `count` strictly monotonic [`Ulid`] values using the current system clock.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of ULID identifiers to generate.
    ///
    /// # Returns
    ///
    /// - `Vec<Ulid>` - Strictly increasing ULID identifiers.
    #[inline]
    pub fn next_batch(&self, count: usize) -> Vec<Ulid> {
        let mut out: Vec<Ulid> = Vec::with_capacity(count);
        self.next_batch_at_into(count, current_unix_ms(), &mut out);
        out
    }

    /// Generates `count` strictly monotonic [`Ulid`] values into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of ULID identifiers to generate.
    /// - `&mut Vec<Ulid>` - Reusable destination buffer cleared and filled in order.
    #[inline]
    pub fn next_batch_into(&self, count: usize, out: &mut Vec<Ulid>) {
        self.next_batch_at_into(count, current_unix_ms(), out);
    }

    /// Generates `count` strictly monotonic [`Ulid`] values at `now_unix_ms` into `out`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of ULID identifiers to generate.
    /// - `u64` - Unix timestamp in milliseconds.
    /// - `&mut Vec<Ulid>` - Reusable destination buffer cleared and filled in order.
    pub fn next_batch_at_into(&self, count: usize, now_unix_ms: u64, out: &mut Vec<Ulid>) {
        out.clear();
        if count == 0 {
            return;
        }
        let Self {
            seed,
            instance_id,
            state,
        } = self;
        let ts_48: u64 = now_unix_ms & ULID_TS_MASK_48;
        let gen_id: u64 = *instance_id;
        let tls_hit: Option<(u64, u64)> =
            THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
                let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
                if cache.ul_slot0.0 == gen_id {
                    if count <= (cache.ul_slot0.3 as usize) && ts_48 <= (cache.ul_slot0.1 >> 16) {
                        let hi: u64 = cache.ul_slot0.1;
                        let first_lo: u64 = cache.ul_slot0.2;
                        cache.ul_slot0.2 = first_lo + (count as u64);
                        cache.ul_slot0.3 -= count as u32;
                        return Some((hi, first_lo));
                    }
                    cache.ul_slot0.3 = 0;
                } else if cache.ul_slot1.0 == gen_id {
                    cache.ul_slot1.3 = 0;
                }
                None
            });
        let (packed_hi, base_lo): (u64, u64) = match tls_hit {
            Some(pair) => pair,
            None => Self::reserve_hi_atomic(&state.inner, *seed, ts_48),
        };
        out.reserve(count);
        let dst: *mut Ulid = out.as_mut_ptr();
        let hi_shifted: u128 = u128::from(packed_hi) << 64;
        let mut idx: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let mut v0: uint64x2_t = vcombine_u64(vcreate_u64(base_lo), vcreate_u64(packed_hi));
            let mut v1: uint64x2_t = vcombine_u64(vcreate_u64(base_lo + 1), vcreate_u64(packed_hi));
            let mut v2: uint64x2_t = vcombine_u64(vcreate_u64(base_lo + 2), vcreate_u64(packed_hi));
            let mut v3: uint64x2_t = vcombine_u64(vcreate_u64(base_lo + 3), vcreate_u64(packed_hi));
            let step4: uint64x2_t = vcombine_u64(vcreate_u64(4), vcreate_u64(0));
            let out_u64: *mut u64 = dst.cast::<u64>();
            while idx + 3 < count {
                vst1q_u64(out_u64.add(idx * 2), v0);
                vst1q_u64(out_u64.add(idx * 2 + 2), v1);
                vst1q_u64(out_u64.add(idx * 2 + 4), v2);
                vst1q_u64(out_u64.add(idx * 2 + 6), v3);
                v0 = vaddq_u64(v0, step4);
                v1 = vaddq_u64(v1, step4);
                v2 = vaddq_u64(v2, step4);
                v3 = vaddq_u64(v3, step4);
                idx += 4;
            }
        }
        while idx < count {
            let lo: u64 = base_lo + (idx as u64);
            unsafe {
                dst.add(idx)
                    .write(Ulid::from_u128(hi_shifted | u128::from(lo)));
            }
            idx += 1;
        }
        unsafe {
            out.set_len(count);
        }
    }

    /// Generates the next strictly monotonic [`Ulid`] at an explicit Unix millisecond timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `Ulid` - A unique, monotonically increasing ULID.
    #[inline(always)]
    pub fn next_ulid_at(&self, now_unix_ms: u64) -> Ulid {
        let Self { instance_id, .. } = self;
        let ts_48: u64 = now_unix_ms & ULID_TS_MASK_48;
        let gen_id: u64 = *instance_id;
        let hit: Option<(u64, u64)> = THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
            let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
            Self::take_lease_slot(cache, gen_id, ts_48)
        });
        if let Some((hi, lo)) = hit {
            return Ulid::from_u128((u128::from(hi) << 64) | u128::from(lo));
        }
        self.next_ulid_at_slow(ts_48, gen_id)
    }

    /// Cold CAS path refilling a per-thread ULID batch lease from the shared atomic state.
    ///
    /// # Arguments
    ///
    /// - `u64` - Masked 48-bit Unix millisecond timestamp.
    /// - `u64` - Unique generator instance identity.
    ///
    /// # Returns
    ///
    /// - `Ulid` - A unique, monotonically increasing ULID.
    #[cold]
    #[inline(never)]
    fn next_ulid_at_slow(&self, ts_48: u64, gen_id: u64) -> Ulid {
        let Self { seed, state, .. } = self;
        let (packed_hi, base_lo): (u64, u64) = Self::reserve_hi_atomic(&state.inner, *seed, ts_48);
        THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
            let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
            let next_slot: (u64, u64, u64, u32) =
                (gen_id, packed_hi, base_lo + 1, ULID_LEASE_BATCH - 1);
            if cache.ul_slot0.0 != gen_id {
                cache.ul_slot1 = cache.ul_slot0;
            }
            cache.ul_slot0 = next_slot;
        });
        Ulid::from_u128((u128::from(packed_hi) << 64) | u128::from(base_lo))
    }
}
