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

    /// Encodes a slice of ULIDs contiguously on ARM64 NEON with 2x ILP unrolling and loop-hoisted LUT constants.
    ///
    /// # Arguments
    ///
    /// - `&[Ulid]` - Non-empty slice of ULIDs to format.
    /// - `*mut u8` - Destination pointer with at least `ids.len() * ULID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn encode_batch_neon(ids: &[Ulid], mut dst: *mut u8) {
        unsafe {
            let mask1f: uint16x8_t = vdupq_n_u16(0x001f);
            let lut: uint8x16x2_t = vld1q_u8_x2(CROCKFORD_ENCODE.as_ptr());
            let shuf0: uint8x16_t = vld1q_u8(ULID_ENC_SHUF0.as_ptr());
            let shuf1: uint8x16_t = vld1q_u8(ULID_ENC_SHUF1.as_ptr());
            let s0_e: int16x8_t = vld1q_s16(ULID_NEON_SHIFT0_EVEN.as_ptr());
            let s0_o: int16x8_t = vld1q_s16(ULID_NEON_SHIFT0_ODD.as_ptr());
            let s1_e: int16x8_t = vld1q_s16(ULID_NEON_SHIFT1_EVEN.as_ptr());
            let s1_o: int16x8_t = vld1q_s16(ULID_NEON_SHIFT1_ODD.as_ptr());
            let len: usize = ids.len();
            let mut idx: usize = 0;
            while idx + 1 < len {
                let raw_a: u128 = ids.get_unchecked(idx).as_u128();
                let raw_b: u128 = ids.get_unchecked(idx + 1).as_u128();
                let va: uint8x16_t = vreinterpretq_u8_u64(vcombine_u64(
                    vcreate_u64(((raw_a >> 64) as u64).swap_bytes()),
                    vcreate_u64((raw_a as u64).swap_bytes()),
                ));
                let vb: uint8x16_t = vreinterpretq_u8_u64(vcombine_u64(
                    vcreate_u64(((raw_b >> 64) as u64).swap_bytes()),
                    vcreate_u64((raw_b as u64).swap_bytes()),
                ));
                let pa0: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(va, shuf0));
                let pb0: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(vb, shuf0));
                let idx_a0: uint8x16_t = vreinterpretq_u8_u16(vsliq_n_u16::<8>(
                    vandq_u16(vshlq_u16(pa0, s0_e), mask1f),
                    vandq_u16(vshlq_u16(pa0, s0_o), mask1f),
                ));
                let idx_b0: uint8x16_t = vreinterpretq_u8_u16(vsliq_n_u16::<8>(
                    vandq_u16(vshlq_u16(pb0, s0_e), mask1f),
                    vandq_u16(vshlq_u16(pb0, s0_o), mask1f),
                ));
                let pa1: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(va, shuf1));
                let pb1: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(vb, shuf1));
                let idx_a1: uint8x16_t = vreinterpretq_u8_u16(vsliq_n_u16::<8>(
                    vandq_u16(vshlq_u16(pa1, s1_e), mask1f),
                    vandq_u16(vshlq_u16(pa1, s1_o), mask1f),
                ));
                let idx_b1: uint8x16_t = vreinterpretq_u8_u16(vsliq_n_u16::<8>(
                    vandq_u16(vshlq_u16(pb1, s1_e), mask1f),
                    vandq_u16(vshlq_u16(pb1, s1_o), mask1f),
                ));
                vst1q_u8(dst, vqtbl2q_u8(lut, idx_a0));
                vst1q_u8(dst.add(10), vqtbl2q_u8(lut, idx_a1));
                vst1q_u8(dst.add(ULID_STR_LEN), vqtbl2q_u8(lut, idx_b0));
                vst1q_u8(dst.add(ULID_STR_LEN + 10), vqtbl2q_u8(lut, idx_b1));
                dst = dst.add(ULID_STR_LEN * 2);
                idx += 2;
            }
            if idx < len {
                let raw: u128 = ids.get_unchecked(idx).as_u128();
                let hi_be: u64 = ((raw >> 64) as u64).swap_bytes();
                let lo_be: u64 = (raw as u64).swap_bytes();
                let v: uint8x16_t =
                    vreinterpretq_u8_u64(vcombine_u64(vcreate_u64(hi_be), vcreate_u64(lo_be)));
                let p0: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(v, shuf0));
                let e0: uint16x8_t = vandq_u16(vshlq_u16(p0, s0_e), mask1f);
                let o0: uint16x8_t = vandq_u16(vshlq_u16(p0, s0_o), mask1f);
                let idx0: uint8x16_t = vreinterpretq_u8_u16(vsliq_n_u16::<8>(e0, o0));
                let p1: uint16x8_t = vreinterpretq_u16_u8(vqtbl1q_u8(v, shuf1));
                let e1: uint16x8_t = vandq_u16(vshlq_u16(p1, s1_e), mask1f);
                let o1: uint16x8_t = vandq_u16(vshlq_u16(p1, s1_o), mask1f);
                let idx1: uint8x16_t = vreinterpretq_u8_u16(vsliq_n_u16::<8>(e1, o1));
                vst1q_u8(dst, vqtbl2q_u8(lut, idx0));
                vst1q_u8(dst.add(10), vqtbl2q_u8(lut, idx1));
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

    /// Encodes the ULID directly into a 26-byte ASCII pointer using 10-bit Crockford pair lookups packed into 64-bit stores.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least `ULID_STR_LEN` writable bytes.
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
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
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
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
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
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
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

    /// Packs 26 decoded 5-bit ULID symbols (`s0[0..16]` and `s1[6..16]`) into a [`Ulid`].
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - First 16 decoded 5-bit symbols.
    /// - `&[u8]` - Trailing 16 decoded 5-bit symbols overlapping at index 10.
    ///
    /// # Returns
    ///
    /// - `Ulid` - Packed 128-bit ULID value.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[inline(always)]
    fn pack_ulid_5bit_slices(s0: &[u8], s1: &[u8]) -> Ulid {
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
        let len: usize = inputs.len();
        let dst: *mut Ulid = out.as_mut_ptr();
        let mut idx: usize = 0;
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
            let mut s0: [u8; 32] = [0u8; 32];
            let mut s1: [u8; 32] = [0u8; 32];
            unsafe {
                _mm256_storeu_si256(
                    s0.as_mut_ptr().cast::<__m256i>(),
                    _mm256_and_si256(d0, mask5),
                );
                _mm256_storeu_si256(
                    s1.as_mut_ptr().cast::<__m256i>(),
                    _mm256_and_si256(d1, mask5),
                );
                dst.add(idx)
                    .write(Self::pack_ulid_5bit_slices(&s0[..16], &s1[..16]));
                dst.add(idx + 1)
                    .write(Self::pack_ulid_5bit_slices(&s0[16..], &s1[16..]));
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
                let va: uint8x16_t = vdupq_n_u8(b'a');
                let v30: uint8x16_t = vdupq_n_u8(b'0');
                let v50: uint8x16_t = vdupq_n_u8(b'0' + 0x20);
                let mask5: uint8x16_t = vdupq_n_u8(0x1f);
                let lane0_bias: uint8x16_t = vld1q_u8(ULID_LANE0_BIAS.as_ptr());
                let lut: uint8x16x3_t = vld1q_u8_x3(CROCKFORD_NEON_LUT.as_ptr());
                let mut idx: usize = 0;
                while idx + 1 < len {
                    let a_str: &str = inputs.get_unchecked(idx).as_ref();
                    let b_str: &str = inputs.get_unchecked(idx + 1).as_ref();
                    let (Ok(ba), Ok(bb)): (
                        Result<&[u8; ULID_STR_LEN], _>,
                        Result<&[u8; ULID_STR_LEN], _>,
                    ) = (a_str.as_bytes().try_into(), b_str.as_bytes().try_into()) else {
                        let _: Ulid = Self::parse(a_str)?;
                        return Err(IdError::InvalidUlidLength);
                    };
                    let pa: *const u8 = ba.as_ptr();
                    let pb: *const u8 = bb.as_ptr();
                    let v0a: uint8x16_t = vld1q_u8(pa);
                    let v1a: uint8x16_t = vld1q_u8(pa.add(10));
                    let v0b: uint8x16_t = vld1q_u8(pb);
                    let v1b: uint8x16_t = vld1q_u8(pb.add(10));
                    let idx0a: uint8x16_t = vsubq_u8(v0a, vbslq_u8(vcgeq_u8(v0a, va), v50, v30));
                    let idx1a: uint8x16_t = vsubq_u8(v1a, vbslq_u8(vcgeq_u8(v1a, va), v50, v30));
                    let idx0b: uint8x16_t = vsubq_u8(v0b, vbslq_u8(vcgeq_u8(v0b, va), v50, v30));
                    let idx1b: uint8x16_t = vsubq_u8(v1b, vbslq_u8(vcgeq_u8(v1b, va), v50, v30));
                    let d0a: uint8x16_t = vqtbl3q_u8(lut, idx0a);
                    let d1a: uint8x16_t = vqtbl3q_u8(lut, idx1a);
                    let d0b: uint8x16_t = vqtbl3q_u8(lut, idx0b);
                    let d1b: uint8x16_t = vqtbl3q_u8(lut, idx1b);
                    let chk_a: uint8x16_t = vandq_u8(vaddq_u8(d0a, lane0_bias), d1a);
                    let chk_b: uint8x16_t = vandq_u8(vaddq_u8(d0b, lane0_bias), d1b);
                    if vminvq_u8(vandq_u8(chk_a, chk_b)) < 0x80 {
                        let _: Ulid = Self::parse(a_str)?;
                        return Self::parse(b_str).map(|_: Ulid| ());
                    }
                    let s0a: uint8x16_t = vandq_u8(d0a, mask5);
                    let s1a: uint8x16_t = vandq_u8(d1a, mask5);
                    let s0b: uint8x16_t = vandq_u8(d0b, mask5);
                    let s1b: uint8x16_t = vandq_u8(d1b, mask5);
                    let e8a: uint8x16_t = vuzp1q_u8(s0a, s1a);
                    let o8a: uint8x16_t = vuzp2q_u8(s0a, s1a);
                    let e8b: uint8x16_t = vuzp1q_u8(s0b, s1b);
                    let o8b: uint8x16_t = vuzp2q_u8(s0b, s1b);
                    let p0a: uint16x8_t =
                        vaddw_u8(vshll_n_u8::<5>(vget_low_u8(e8a)), vget_low_u8(o8a));
                    let p1a: uint16x8_t = vaddw_high_u8(vshll_high_n_u8::<5>(e8a), o8a);
                    let p0b: uint16x8_t =
                        vaddw_u8(vshll_n_u8::<5>(vget_low_u8(e8b)), vget_low_u8(o8b));
                    let p1b: uint16x8_t = vaddw_high_u8(vshll_high_n_u8::<5>(e8b), o8b);
                    let e16a: uint16x8_t = vuzp1q_u16(p0a, p1a);
                    let o16a: uint16x8_t = vuzp2q_u16(p0a, p1a);
                    let e16b: uint16x8_t = vuzp1q_u16(p0b, p1b);
                    let o16b: uint16x8_t = vuzp2q_u16(p0b, p1b);
                    let q0a: uint32x4_t =
                        vaddw_u16(vshll_n_u16::<10>(vget_low_u16(e16a)), vget_low_u16(o16a));
                    let q1a: uint32x4_t = vaddw_high_u16(vshll_high_n_u16::<10>(e16a), o16a);
                    let q0b: uint32x4_t =
                        vaddw_u16(vshll_n_u16::<10>(vget_low_u16(e16b)), vget_low_u16(o16b));
                    let q1b: uint32x4_t = vaddw_high_u16(vshll_high_n_u16::<10>(e16b), o16b);
                    let e32a: uint32x4_t = vuzp1q_u32(q0a, q1a);
                    let o32a: uint32x4_t = vuzp2q_u32(q0a, q1a);
                    let e32b: uint32x4_t = vuzp1q_u32(q0b, q1b);
                    let o32b: uint32x4_t = vuzp2q_u32(q0b, q1b);
                    let o0a: uint64x2_t =
                        vaddw_u32(vshll_n_u32::<20>(vget_low_u32(e32a)), vget_low_u32(o32a));
                    let o1a: uint64x2_t = vaddw_high_u32(vshll_high_n_u32::<20>(e32a), o32a);
                    let o0b: uint64x2_t =
                        vaddw_u32(vshll_n_u32::<20>(vget_low_u32(e32b)), vget_low_u32(o32b));
                    let o1b: uint64x2_t = vaddw_high_u32(vshll_high_n_u32::<20>(e32b), o32b);
                    let w0a: u64 = vgetq_lane_u64::<0>(o0a);
                    let w1a: u64 = vgetq_lane_u64::<1>(o0a);
                    let mid10a: u64 = u64::from(vgetq_lane_u16::<3>(p1a));
                    let w2a: u64 = vgetq_lane_u64::<1>(o1a);
                    let w0b: u64 = vgetq_lane_u64::<0>(o0b);
                    let w1b: u64 = vgetq_lane_u64::<1>(o0b);
                    let mid10b: u64 = u64::from(vgetq_lane_u16::<3>(p1b));
                    let w2b: u64 = vgetq_lane_u64::<1>(o1b);
                    let hi_a: u64 = (w0a << 26) | (w1a >> 14);
                    let lo_a: u64 = (w1a << 50) | (mid10a << 40) | w2a;
                    let hi_b: u64 = (w0b << 26) | (w1b >> 14);
                    let lo_b: u64 = (w1b << 50) | (mid10b << 40) | w2b;
                    dst.add(idx).write(Self {
                        raw: (u128::from(hi_a) << 64) | u128::from(lo_a),
                    });
                    dst.add(idx + 1).write(Self {
                        raw: (u128::from(hi_b) << 64) | u128::from(lo_b),
                    });
                    idx += 2;
                }
                if idx < len {
                    let tail: Ulid = Self::parse(inputs.get_unchecked(idx).as_ref())?;
                    dst.add(idx).write(tail);
                }
                out.set_len(len);
            }
            Ok(())
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if len >= 2 && is_x86_feature_detected!("avx2") {
                return unsafe { Self::parse_batch_avx2(inputs, out) };
            }
            for item in inputs {
                out.push(Self::parse(item.as_ref())?);
            }
            Ok(())
        }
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
                let v0: uint8x16_t = vld1q_u8(ptr);
                let v1: uint8x16_t = vld1q_u8(ptr.add(10));
                let va: uint8x16_t = vdupq_n_u8(b'a');
                let v30: uint8x16_t = vdupq_n_u8(b'0');
                let v50: uint8x16_t = vdupq_n_u8(b'0' + 0x20);
                let idx0: uint8x16_t = vsubq_u8(v0, vbslq_u8(vcgeq_u8(v0, va), v50, v30));
                let idx1: uint8x16_t = vsubq_u8(v1, vbslq_u8(vcgeq_u8(v1, va), v50, v30));
                let lut: uint8x16x3_t = vld1q_u8_x3(CROCKFORD_NEON_LUT.as_ptr());
                let d0: uint8x16_t = vqtbl3q_u8(lut, idx0);
                let d1: uint8x16_t = vqtbl3q_u8(lut, idx1);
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
                let mask5: uint8x16_t = vdupq_n_u8(0x1f);
                let s0: uint8x16_t = vandq_u8(d0, mask5);
                let s1: uint8x16_t = vandq_u8(d1, mask5);
                let e8: uint8x16_t = vuzp1q_u8(s0, s1);
                let o8: uint8x16_t = vuzp2q_u8(s0, s1);
                let p0: uint16x8_t = vaddw_u8(vshll_n_u8::<5>(vget_low_u8(e8)), vget_low_u8(o8));
                let p1: uint16x8_t = vaddw_high_u8(vshll_high_n_u8::<5>(e8), o8);
                let e16: uint16x8_t = vuzp1q_u16(p0, p1);
                let o16: uint16x8_t = vuzp2q_u16(p0, p1);
                let q0: uint32x4_t =
                    vaddw_u16(vshll_n_u16::<10>(vget_low_u16(e16)), vget_low_u16(o16));
                let q1: uint32x4_t = vaddw_high_u16(vshll_high_n_u16::<10>(e16), o16);
                let e32: uint32x4_t = vuzp1q_u32(q0, q1);
                let o32: uint32x4_t = vuzp2q_u32(q0, q1);
                let o0: uint64x2_t =
                    vaddw_u32(vshll_n_u32::<20>(vget_low_u32(e32)), vget_low_u32(o32));
                let o1: uint64x2_t = vaddw_high_u32(vshll_high_n_u32::<20>(e32), o32);
                let w0: u64 = vgetq_lane_u64::<0>(o0);
                let w1: u64 = vgetq_lane_u64::<1>(o0);
                let mid10: u64 = u64::from(vgetq_lane_u16::<3>(p1));
                let w2: u64 = vgetq_lane_u64::<1>(o1);
                ((w0 << 26) | (w1 >> 14), (w1 << 50) | (mid10 << 40) | w2)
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

    /// Generates the next strictly monotonic [`Ulid`] using the current system clock.
    ///
    /// # Returns
    ///
    /// - `Ulid` - A unique, monotonically increasing ULID.
    #[inline(always)]
    pub fn next_ulid(&self) -> Ulid {
        self.next_ulid_at(current_unix_ms())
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
            THREAD_ULID_LEASE.with(|cell: &Cell<[(u64, u64, u64, u32); 2]>| {
                let mut slots: [(u64, u64, u64, u32); 2] = cell.get();
                if slots[0].0 == gen_id {
                    if count <= (slots[0].3 as usize) && ts_48 <= (slots[0].1 >> 16) {
                        let hi: u64 = slots[0].1;
                        let first_lo: u64 = slots[0].2;
                        slots[0].2 = first_lo + (count as u64);
                        slots[0].3 -= count as u32;
                        cell.set(slots);
                        return Some((hi, first_lo));
                    }
                    slots[0].3 = 0;
                    cell.set(slots);
                } else if slots[1].0 == gen_id {
                    slots[1].3 = 0;
                    cell.set(slots);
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
        let hit: Option<(u64, u64)> =
            THREAD_ULID_LEASE.with(|cell: &Cell<[(u64, u64, u64, u32); 2]>| {
                let mut slots: [(u64, u64, u64, u32); 2] = cell.get();
                if slots[0].0 == gen_id && slots[0].3 > 0 && ts_48 <= (slots[0].1 >> 16) {
                    let hi: u64 = slots[0].1;
                    let lo: u64 = slots[0].2;
                    slots[0].2 = lo + 1;
                    slots[0].3 -= 1;
                    cell.set(slots);
                    return Some((hi, lo));
                }
                if slots[1].0 == gen_id && slots[1].3 > 0 && ts_48 <= (slots[1].1 >> 16) {
                    let hi: u64 = slots[1].1;
                    let lo: u64 = slots[1].2;
                    slots[1].2 = lo + 1;
                    slots[1].3 -= 1;
                    cell.set([slots[1], slots[0]]);
                    return Some((hi, lo));
                }
                None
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
        THREAD_ULID_LEASE.with(|cell: &Cell<[(u64, u64, u64, u32); 2]>| {
            let slots: [(u64, u64, u64, u32); 2] = cell.get();
            let next_slot: (u64, u64, u64, u32) =
                (gen_id, packed_hi, base_lo + 1, ULID_LEASE_BATCH - 1);
            let backup: (u64, u64, u64, u32) = if slots[0].0 == gen_id {
                slots[1]
            } else {
                slots[0]
            };
            cell.set([next_slot, backup]);
        });
        Ulid::from_u128((u128::from(packed_hi) << 64) | u128::from(base_lo))
    }
}
