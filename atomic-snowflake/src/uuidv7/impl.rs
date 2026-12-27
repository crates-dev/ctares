use super::*;

/// Core accessors and zero-allocation hex codecs for [`UuidV7`].
impl UuidV7 {
    /// Wraps a raw 128-bit integer as a [`UuidV7`].
    ///
    /// # Arguments
    ///
    /// - `u128` - Raw 128-bit UUID value.
    ///
    /// # Returns
    ///
    /// - `Self` - Typed UUIDv7 wrapper.
    #[inline(always)]
    pub const fn from_u128(raw: u128) -> Self {
        Self { raw }
    }

    /// Returns the raw 128-bit integer value.
    ///
    /// # Returns
    ///
    /// - `u128` - Underlying 128-bit value.
    #[inline(always)]
    pub const fn as_u128(self) -> u128 {
        let Self { raw } = self;
        raw
    }

    /// Returns the 16-byte big-endian representation.
    ///
    /// # Returns
    ///
    /// - `[u8; 16]` - Big-endian UUID bytes.
    #[inline(always)]
    pub const fn to_bytes(self) -> [u8; 16] {
        self.as_u128().to_be_bytes()
    }

    /// Reconstructs a [`UuidV7`] from a 16-byte big-endian byte array.
    ///
    /// # Arguments
    ///
    /// - `[u8; 16]` - Big-endian UUID bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - Reconstructed UUIDv7.
    #[inline(always)]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self {
            raw: u128::from_be_bytes(bytes),
        }
    }

    /// Returns the embedded 48-bit Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Unix timestamp in milliseconds.
    #[inline(always)]
    pub const fn timestamp_ms(self) -> u64 {
        (self.as_u128() >> 80) as u64
    }

    /// Returns the 4-bit UUID version nibble (`7` for valid RFC 9562 UUIDv7).
    ///
    /// # Returns
    ///
    /// - `u8` - Version field (`0..=15`).
    #[inline(always)]
    pub const fn version(self) -> u8 {
        ((self.as_u128() >> 76) & 0x0f) as u8
    }

    /// Returns the 12-bit monotonic `rand_a` sequence counter.
    ///
    /// # Returns
    ///
    /// - `u16` - 12-bit sub-millisecond counter (`0..=4095`).
    #[inline(always)]
    pub const fn sequence(self) -> u16 {
        ((self.as_u128() >> 64) & 0x0fff) as u16
    }

    /// Encodes the UUIDv7 into a canonical 36-byte hyphenated lowercase ASCII stack buffer.
    ///
    /// # Returns
    ///
    /// - `[u8; UUID_STR_LEN]` - Canonical `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` bytes.
    #[inline(always)]
    pub const fn encode_stack(self) -> [u8; UUID_STR_LEN] {
        let b: [u8; 16] = self.to_bytes();
        let p0: [u8; 2] = HEX_LOWER_PAIRS[b[0] as usize];
        let p1: [u8; 2] = HEX_LOWER_PAIRS[b[1] as usize];
        let p2: [u8; 2] = HEX_LOWER_PAIRS[b[2] as usize];
        let p3: [u8; 2] = HEX_LOWER_PAIRS[b[3] as usize];
        let p4: [u8; 2] = HEX_LOWER_PAIRS[b[4] as usize];
        let p5: [u8; 2] = HEX_LOWER_PAIRS[b[5] as usize];
        let p6: [u8; 2] = HEX_LOWER_PAIRS[b[6] as usize];
        let p7: [u8; 2] = HEX_LOWER_PAIRS[b[7] as usize];
        let p8: [u8; 2] = HEX_LOWER_PAIRS[b[8] as usize];
        let p9: [u8; 2] = HEX_LOWER_PAIRS[b[9] as usize];
        let p10: [u8; 2] = HEX_LOWER_PAIRS[b[10] as usize];
        let p11: [u8; 2] = HEX_LOWER_PAIRS[b[11] as usize];
        let p12: [u8; 2] = HEX_LOWER_PAIRS[b[12] as usize];
        let p13: [u8; 2] = HEX_LOWER_PAIRS[b[13] as usize];
        let p14: [u8; 2] = HEX_LOWER_PAIRS[b[14] as usize];
        let p15: [u8; 2] = HEX_LOWER_PAIRS[b[15] as usize];
        [
            p0[0],
            p0[1],
            p1[0],
            p1[1],
            p2[0],
            p2[1],
            p3[0],
            p3[1],
            UUID_HYPHEN_BYTE,
            p4[0],
            p4[1],
            p5[0],
            p5[1],
            UUID_HYPHEN_BYTE,
            p6[0],
            p6[1],
            p7[0],
            p7[1],
            UUID_HYPHEN_BYTE,
            p8[0],
            p8[1],
            p9[0],
            p9[1],
            UUID_HYPHEN_BYTE,
            p10[0],
            p10[1],
            p11[0],
            p11[1],
            p12[0],
            p12[1],
            p13[0],
            p13[1],
            p14[0],
            p14[1],
            p15[0],
            p15[1],
        ]
    }

    /// Encodes the UUIDv7 into a 32-byte compact lowercase hexadecimal stack buffer without hyphens.
    ///
    /// # Returns
    ///
    /// - `[u8; 32]` - Compact 32-byte hexadecimal ASCII representation.
    #[inline(always)]
    pub const fn encode_compact_stack(self) -> [u8; 32] {
        let b: [u8; 16] = self.to_bytes();
        let p0: [u8; 2] = HEX_LOWER_PAIRS[b[0] as usize];
        let p1: [u8; 2] = HEX_LOWER_PAIRS[b[1] as usize];
        let p2: [u8; 2] = HEX_LOWER_PAIRS[b[2] as usize];
        let p3: [u8; 2] = HEX_LOWER_PAIRS[b[3] as usize];
        let p4: [u8; 2] = HEX_LOWER_PAIRS[b[4] as usize];
        let p5: [u8; 2] = HEX_LOWER_PAIRS[b[5] as usize];
        let p6: [u8; 2] = HEX_LOWER_PAIRS[b[6] as usize];
        let p7: [u8; 2] = HEX_LOWER_PAIRS[b[7] as usize];
        let p8: [u8; 2] = HEX_LOWER_PAIRS[b[8] as usize];
        let p9: [u8; 2] = HEX_LOWER_PAIRS[b[9] as usize];
        let p10: [u8; 2] = HEX_LOWER_PAIRS[b[10] as usize];
        let p11: [u8; 2] = HEX_LOWER_PAIRS[b[11] as usize];
        let p12: [u8; 2] = HEX_LOWER_PAIRS[b[12] as usize];
        let p13: [u8; 2] = HEX_LOWER_PAIRS[b[13] as usize];
        let p14: [u8; 2] = HEX_LOWER_PAIRS[b[14] as usize];
        let p15: [u8; 2] = HEX_LOWER_PAIRS[b[15] as usize];
        [
            p0[0], p0[1], p1[0], p1[1], p2[0], p2[1], p3[0], p3[1], p4[0], p4[1], p5[0], p5[1],
            p6[0], p6[1], p7[0], p7[1], p8[0], p8[1], p9[0], p9[1], p10[0], p10[1], p11[0], p11[1],
            p12[0], p12[1], p13[0], p13[1], p14[0], p14[1], p15[0], p15[1],
        ]
    }

    /// Encodes the UUIDv7 directly into a 36-byte pointer using ARM64 NEON 1-reg/2-reg table lookups and OR hyphen insertion.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least `UUID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn encode_into_ptr(self, dst: *mut u8) {
        let raw: u128 = self.as_u128();
        let hi_be: u64 = ((raw >> 64) as u64).swap_bytes();
        let lo_be: u64 = (raw as u64).swap_bytes();
        unsafe {
            let v: uint8x16_t =
                vreinterpretq_u8_u64(vcombine_u64(vcreate_u64(hi_be), vcreate_u64(lo_be)));
            let lut: uint8x16_t = vld1q_u8(HEX_LOWER_ALPHABET.as_ptr());
            let hi_n: uint8x16_t = vshrq_n_u8::<4>(v);
            let lo_n: uint8x16_t = vandq_u8(v, vdupq_n_u8(0x0f));
            let hi_ch: uint8x16_t = vqtbl1q_u8(lut, hi_n);
            let lo_ch: uint8x16_t = vqtbl1q_u8(lut, lo_n);
            let zipped: uint8x16x2_t = vzipq_u8(hi_ch, lo_ch);
            let out0: uint8x16_t = vorrq_u8(
                vqtbl1q_u8(zipped.0, vld1q_u8(UUID_ENC_SHUF0.as_ptr())),
                vld1q_u8(UUID_ENC_HYPHEN0.as_ptr()),
            );
            let out1: uint8x16_t = vorrq_u8(
                vqtbl2q_u8(zipped, vld1q_u8(UUID_ENC_SHUF1.as_ptr())),
                vld1q_u8(UUID_ENC_HYPHEN1.as_ptr()),
            );
            vst1q_u8(dst, out0);
            vst1q_u8(dst.add(16), out1);
            dst.add(32)
                .cast::<u32>()
                .write_unaligned(vgetq_lane_u32::<3>(vreinterpretq_u32_u8(zipped.1)));
        }
    }

    /// Encodes the UUIDv7 directly into a 36-byte pointer using x86_64 SSSE3 `pshufb` table lookups and OR hyphen insertion.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least `UUID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    #[inline(always)]
    unsafe fn encode_into_ptr(self, dst: *mut u8) {
        let b: [u8; 16] = self.to_bytes();
        unsafe {
            let v: __m128i = _mm_loadu_si128(b.as_ptr().cast::<__m128i>());
            let mask0f: __m128i = _mm_set1_epi8(0x0f);
            let lut: __m128i = _mm_loadu_si128(HEX_LOWER_ALPHABET.as_ptr().cast::<__m128i>());
            let hi_n: __m128i = _mm_and_si128(_mm_srli_epi16(v, 4), mask0f);
            let lo_n: __m128i = _mm_and_si128(v, mask0f);
            let hi_ch: __m128i = _mm_shuffle_epi8(lut, hi_n);
            let lo_ch: __m128i = _mm_shuffle_epi8(lut, lo_n);
            let hex0: __m128i = _mm_unpacklo_epi8(hi_ch, lo_ch);
            let hex1: __m128i = _mm_unpackhi_epi8(hi_ch, lo_ch);
            let out0: __m128i = _mm_or_si128(
                _mm_shuffle_epi8(hex0, _mm_loadu_si128(UUID_ENC_SHUF0.as_ptr().cast())),
                _mm_loadu_si128(UUID_ENC_HYPHEN0.as_ptr().cast()),
            );
            let part_a: __m128i =
                _mm_shuffle_epi8(hex0, _mm_loadu_si128(UUID_ENC_SHUF1_A_X86.as_ptr().cast()));
            let part_b: __m128i =
                _mm_shuffle_epi8(hex1, _mm_loadu_si128(UUID_ENC_SHUF1_B_X86.as_ptr().cast()));
            let out1: __m128i = _mm_or_si128(
                _mm_or_si128(part_a, part_b),
                _mm_loadu_si128(UUID_ENC_HYPHEN1.as_ptr().cast()),
            );
            _mm_storeu_si128(dst.cast::<__m128i>(), out0);
            _mm_storeu_si128(dst.add(16).cast::<__m128i>(), out1);
            let tail: u32 = _mm_cvtsi128_si32(_mm_srli_si128(hex1, 12)) as u32;
            dst.add(32).cast::<u32>().write_unaligned(tail);
        }
    }

    /// Encodes the UUIDv7 directly into a 36-byte pointer using scalar pair lookups on non-SIMD targets.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least `UUID_STR_LEN` writable bytes.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
    #[inline(always)]
    unsafe fn encode_into_ptr(self, dst: *mut u8) {
        let buf: [u8; UUID_STR_LEN] = self.encode_stack();
        unsafe {
            copy_nonoverlapping(buf.as_ptr(), dst, UUID_STR_LEN);
        }
    }

    /// Encodes two UUIDv7 values simultaneously in a single 256-bit x86_64 AVX2 pass (`72` contiguous ASCII bytes).
    ///
    /// # Arguments
    ///
    /// - `UuidV7` - First UUIDv7 to encode into `dst[0..36]`.
    /// - `UuidV7` - Second UUIDv7 to encode into `dst[36..72]`.
    /// - `*mut u8` - Destination pointer with at least `72` writable bytes.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2", debug_assertions))]
    #[inline(always)]
    unsafe fn encode_pair_avx2(first: UuidV7, second: UuidV7, dst: *mut u8) {
        let b0: [u8; 16] = first.to_bytes();
        let b1: [u8; 16] = second.to_bytes();
        unsafe {
            let v: __m256i = _mm256_set_m128i(
                _mm_loadu_si128(b1.as_ptr().cast::<__m128i>()),
                _mm_loadu_si128(b0.as_ptr().cast::<__m128i>()),
            );
            let mask0f: __m256i = _mm256_set1_epi8(0x0f);
            let lut: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(HEX_LOWER_ALPHABET.as_ptr().cast()));
            let hi_n: __m256i = _mm256_and_si256(_mm256_srli_epi16(v, 4), mask0f);
            let lo_n: __m256i = _mm256_and_si256(v, mask0f);
            let hi_ch: __m256i = _mm256_shuffle_epi8(lut, hi_n);
            let lo_ch: __m256i = _mm256_shuffle_epi8(lut, lo_n);
            let hex0: __m256i = _mm256_unpacklo_epi8(hi_ch, lo_ch);
            let hex1: __m256i = _mm256_unpackhi_epi8(hi_ch, lo_ch);
            let shuf0: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(UUID_ENC_SHUF0.as_ptr().cast()));
            let hyp0: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(UUID_ENC_HYPHEN0.as_ptr().cast()));
            let out0: __m256i = _mm256_or_si256(_mm256_shuffle_epi8(hex0, shuf0), hyp0);
            let shuf1a: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(UUID_ENC_SHUF1_A_X86.as_ptr().cast()));
            let shuf1b: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(UUID_ENC_SHUF1_B_X86.as_ptr().cast()));
            let hyp1: __m256i =
                _mm256_broadcastsi128_si256(_mm_loadu_si128(UUID_ENC_HYPHEN1.as_ptr().cast()));
            let out1: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(hex0, shuf1a),
                    _mm256_shuffle_epi8(hex1, shuf1b),
                ),
                hyp1,
            );
            _mm_storeu_si128(dst.cast::<__m128i>(), _mm256_castsi256_si128(out0));
            _mm_storeu_si128(dst.add(16).cast::<__m128i>(), _mm256_castsi256_si128(out1));
            let tail0: u32 =
                _mm_cvtsi128_si32(_mm_srli_si128(_mm256_castsi256_si128(hex1), 12)) as u32;
            dst.add(32).cast::<u32>().write_unaligned(tail0);
            _mm_storeu_si128(
                dst.add(36).cast::<__m128i>(),
                _mm256_extracti128_si256::<1>(out0),
            );
            _mm_storeu_si128(
                dst.add(52).cast::<__m128i>(),
                _mm256_extracti128_si256::<1>(out1),
            );
            let tail1: u32 =
                _mm_cvtsi128_si32(_mm_srli_si128(_mm256_extracti128_si256::<1>(hex1), 12)) as u32;
            dst.add(68).cast::<u32>().write_unaligned(tail1);
        }
    }

    /// Writes the canonical 36-byte lowercase hyphenated UUIDv7 into `dst` without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; UUID_STR_LEN]` - Destination fixed-size ASCII byte array.
    #[inline(always)]
    pub fn encode_into(self, dst: &mut [u8; UUID_STR_LEN]) {
        unsafe {
            self.encode_into_ptr(dst.as_mut_ptr());
        }
    }

    /// Encodes a slice of UUIDv7s contiguously on ARM64 NEON with 4x ILP unrolling and direct NEON `u128` loads.
    ///
    /// # Arguments
    ///
    /// - `&[UuidV7]` - Non-empty slice of UUIDv7s to format.
    /// - `*mut u8` - Destination pointer with at least `ids.len() * UUID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn encode_batch_neon(ids: &[UuidV7], mut dst: *mut u8) {
        unsafe {
            let mask0f: uint8x16_t = vdupq_n_u8(0x0f);
            let lut: uint8x16_t = vld1q_u8(HEX_LOWER_ALPHABET.as_ptr());
            let shuf0: uint8x16_t = vld1q_u8(UUID_ENC_SHUF0.as_ptr());
            let hyp0: uint8x16_t = vld1q_u8(UUID_ENC_HYPHEN0.as_ptr());
            let shuf1: uint8x16_t = vld1q_u8(UUID_ENC_SHUF1.as_ptr());
            let hyp1: uint8x16_t = vld1q_u8(UUID_ENC_HYPHEN1.as_ptr());
            let src_ptr: *const u8 = ids.as_ptr().cast::<u8>();
            let len: usize = ids.len();
            let mut idx: usize = 0;
            while idx + 3 < len {
                let ra: uint8x16_t = vrev64q_u8(vld1q_u8(src_ptr.add(idx * 16)));
                let rb: uint8x16_t = vrev64q_u8(vld1q_u8(src_ptr.add((idx + 1) * 16)));
                let rc: uint8x16_t = vrev64q_u8(vld1q_u8(src_ptr.add((idx + 2) * 16)));
                let rd: uint8x16_t = vrev64q_u8(vld1q_u8(src_ptr.add((idx + 3) * 16)));
                let va: uint8x16_t = vextq_u8::<8>(ra, ra);
                let vb: uint8x16_t = vextq_u8::<8>(rb, rb);
                let vc: uint8x16_t = vextq_u8::<8>(rc, rc);
                let vd: uint8x16_t = vextq_u8::<8>(rd, rd);
                let zip_a: uint8x16x2_t = vzipq_u8(
                    vqtbl1q_u8(lut, vshrq_n_u8::<4>(va)),
                    vqtbl1q_u8(lut, vandq_u8(va, mask0f)),
                );
                let zip_b: uint8x16x2_t = vzipq_u8(
                    vqtbl1q_u8(lut, vshrq_n_u8::<4>(vb)),
                    vqtbl1q_u8(lut, vandq_u8(vb, mask0f)),
                );
                let zip_c: uint8x16x2_t = vzipq_u8(
                    vqtbl1q_u8(lut, vshrq_n_u8::<4>(vc)),
                    vqtbl1q_u8(lut, vandq_u8(vc, mask0f)),
                );
                let zip_d: uint8x16x2_t = vzipq_u8(
                    vqtbl1q_u8(lut, vshrq_n_u8::<4>(vd)),
                    vqtbl1q_u8(lut, vandq_u8(vd, mask0f)),
                );
                vst1q_u8(dst, vorrq_u8(vqtbl1q_u8(zip_a.0, shuf0), hyp0));
                vst1q_u8(dst.add(16), vorrq_u8(vqtbl2q_u8(zip_a, shuf1), hyp1));
                dst.add(32)
                    .cast::<u32>()
                    .write_unaligned(vgetq_lane_u32::<3>(vreinterpretq_u32_u8(zip_a.1)));
                vst1q_u8(
                    dst.add(UUID_STR_LEN),
                    vorrq_u8(vqtbl1q_u8(zip_b.0, shuf0), hyp0),
                );
                vst1q_u8(
                    dst.add(UUID_STR_LEN + 16),
                    vorrq_u8(vqtbl2q_u8(zip_b, shuf1), hyp1),
                );
                dst.add(UUID_STR_LEN + 32)
                    .cast::<u32>()
                    .write_unaligned(vgetq_lane_u32::<3>(vreinterpretq_u32_u8(zip_b.1)));
                vst1q_u8(
                    dst.add(UUID_STR_LEN * 2),
                    vorrq_u8(vqtbl1q_u8(zip_c.0, shuf0), hyp0),
                );
                vst1q_u8(
                    dst.add(UUID_STR_LEN * 2 + 16),
                    vorrq_u8(vqtbl2q_u8(zip_c, shuf1), hyp1),
                );
                dst.add(UUID_STR_LEN * 2 + 32)
                    .cast::<u32>()
                    .write_unaligned(vgetq_lane_u32::<3>(vreinterpretq_u32_u8(zip_c.1)));
                vst1q_u8(
                    dst.add(UUID_STR_LEN * 3),
                    vorrq_u8(vqtbl1q_u8(zip_d.0, shuf0), hyp0),
                );
                vst1q_u8(
                    dst.add(UUID_STR_LEN * 3 + 16),
                    vorrq_u8(vqtbl2q_u8(zip_d, shuf1), hyp1),
                );
                dst.add(UUID_STR_LEN * 3 + 32)
                    .cast::<u32>()
                    .write_unaligned(vgetq_lane_u32::<3>(vreinterpretq_u32_u8(zip_d.1)));
                dst = dst.add(UUID_STR_LEN * 4);
                idx += 4;
            }
            while idx < len {
                let r: uint8x16_t = vrev64q_u8(vld1q_u8(src_ptr.add(idx * 16)));
                let v: uint8x16_t = vextq_u8::<8>(r, r);
                let zipped: uint8x16x2_t = vzipq_u8(
                    vqtbl1q_u8(lut, vshrq_n_u8::<4>(v)),
                    vqtbl1q_u8(lut, vandq_u8(v, mask0f)),
                );
                vst1q_u8(dst, vorrq_u8(vqtbl1q_u8(zipped.0, shuf0), hyp0));
                vst1q_u8(dst.add(16), vorrq_u8(vqtbl2q_u8(zipped, shuf1), hyp1));
                dst.add(32)
                    .cast::<u32>()
                    .write_unaligned(vgetq_lane_u32::<3>(vreinterpretq_u32_u8(zipped.1)));
                dst = dst.add(UUID_STR_LEN);
                idx += 1;
            }
        }
    }

    /// Encodes a slice of UUIDv7s contiguously on x86_64 AVX2 with hoisted constants and 4-ID ILP unrolling.
    ///
    /// # Arguments
    ///
    /// - `&[UuidV7]` - Non-empty slice of UUIDv7s to encode.
    /// - `*mut u8` - Destination pointer with at least `ids.len() * UUID_STR_LEN` writable bytes.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn encode_batch_avx2(ids: &[UuidV7], mut dst: *mut u8) {
        let mask0f: __m256i = _mm256_set1_epi8(0x0f);
        let lut: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(HEX_LOWER_ALPHABET.as_ptr().cast())
        });
        let shuf0: __m256i =
            _mm256_broadcastsi128_si256(unsafe { _mm_loadu_si128(UUID_ENC_SHUF0.as_ptr().cast()) });
        let hyp0: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_ENC_HYPHEN0.as_ptr().cast())
        });
        let shuf1a: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_ENC_SHUF1_A_X86.as_ptr().cast())
        });
        let shuf1b: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_ENC_SHUF1_B_X86.as_ptr().cast())
        });
        let hyp1: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_ENC_HYPHEN1.as_ptr().cast())
        });
        let len: usize = ids.len();
        let mut idx: usize = 0;
        while idx + 3 < len {
            let b0: [u8; 16] = unsafe { ids.get_unchecked(idx) }.to_bytes();
            let b1: [u8; 16] = unsafe { ids.get_unchecked(idx + 1) }.to_bytes();
            let b2: [u8; 16] = unsafe { ids.get_unchecked(idx + 2) }.to_bytes();
            let b3: [u8; 16] = unsafe { ids.get_unchecked(idx + 3) }.to_bytes();
            let va: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b1.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(b0.as_ptr().cast::<__m128i>()),
                )
            };
            let vb: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b3.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(b2.as_ptr().cast::<__m128i>()),
                )
            };
            let hi_a: __m256i =
                _mm256_shuffle_epi8(lut, _mm256_and_si256(_mm256_srli_epi16(va, 4), mask0f));
            let lo_a: __m256i = _mm256_shuffle_epi8(lut, _mm256_and_si256(va, mask0f));
            let hi_b: __m256i =
                _mm256_shuffle_epi8(lut, _mm256_and_si256(_mm256_srli_epi16(vb, 4), mask0f));
            let lo_b: __m256i = _mm256_shuffle_epi8(lut, _mm256_and_si256(vb, mask0f));
            let hex0_a: __m256i = _mm256_unpacklo_epi8(hi_a, lo_a);
            let hex1_a: __m256i = _mm256_unpackhi_epi8(hi_a, lo_a);
            let hex0_b: __m256i = _mm256_unpacklo_epi8(hi_b, lo_b);
            let hex1_b: __m256i = _mm256_unpackhi_epi8(hi_b, lo_b);
            let out0_a: __m256i = _mm256_or_si256(_mm256_shuffle_epi8(hex0_a, shuf0), hyp0);
            let out1_a: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(hex0_a, shuf1a),
                    _mm256_shuffle_epi8(hex1_a, shuf1b),
                ),
                hyp1,
            );
            let out0_b: __m256i = _mm256_or_si256(_mm256_shuffle_epi8(hex0_b, shuf0), hyp0);
            let out1_b: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(hex0_b, shuf1a),
                    _mm256_shuffle_epi8(hex1_b, shuf1b),
                ),
                hyp1,
            );
            unsafe {
                _mm_storeu_si128(dst.cast::<__m128i>(), _mm256_castsi256_si128(out0_a));
                _mm_storeu_si128(
                    dst.add(16).cast::<__m128i>(),
                    _mm256_castsi256_si128(out1_a),
                );
                let tail0: u32 =
                    _mm_cvtsi128_si32(_mm_srli_si128(_mm256_castsi256_si128(hex1_a), 12)) as u32;
                dst.add(32).cast::<u32>().write_unaligned(tail0);
                _mm_storeu_si128(
                    dst.add(UUID_STR_LEN).cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(out0_a),
                );
                _mm_storeu_si128(
                    dst.add(UUID_STR_LEN + 16).cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(out1_a),
                );
                let tail1: u32 =
                    _mm_cvtsi128_si32(_mm_srli_si128(_mm256_extracti128_si256::<1>(hex1_a), 12))
                        as u32;
                dst.add(UUID_STR_LEN + 32)
                    .cast::<u32>()
                    .write_unaligned(tail1);
                _mm_storeu_si128(
                    dst.add(UUID_STR_LEN * 2).cast::<__m128i>(),
                    _mm256_castsi256_si128(out0_b),
                );
                _mm_storeu_si128(
                    dst.add(UUID_STR_LEN * 2 + 16).cast::<__m128i>(),
                    _mm256_castsi256_si128(out1_b),
                );
                let tail2: u32 =
                    _mm_cvtsi128_si32(_mm_srli_si128(_mm256_castsi256_si128(hex1_b), 12)) as u32;
                dst.add(UUID_STR_LEN * 2 + 32)
                    .cast::<u32>()
                    .write_unaligned(tail2);
                _mm_storeu_si128(
                    dst.add(UUID_STR_LEN * 3).cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(out0_b),
                );
                _mm_storeu_si128(
                    dst.add(UUID_STR_LEN * 3 + 16).cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(out1_b),
                );
                let tail3: u32 =
                    _mm_cvtsi128_si32(_mm_srli_si128(_mm256_extracti128_si256::<1>(hex1_b), 12))
                        as u32;
                dst.add(UUID_STR_LEN * 3 + 32)
                    .cast::<u32>()
                    .write_unaligned(tail3);
                dst = dst.add(UUID_STR_LEN * 4);
            }
            idx += 4;
        }
        while idx + 1 < len {
            let b0: [u8; 16] = unsafe { ids.get_unchecked(idx) }.to_bytes();
            let b1: [u8; 16] = unsafe { ids.get_unchecked(idx + 1) }.to_bytes();
            let v: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b1.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(b0.as_ptr().cast::<__m128i>()),
                )
            };
            let hi_ch: __m256i =
                _mm256_shuffle_epi8(lut, _mm256_and_si256(_mm256_srli_epi16(v, 4), mask0f));
            let lo_ch: __m256i = _mm256_shuffle_epi8(lut, _mm256_and_si256(v, mask0f));
            let hex0: __m256i = _mm256_unpacklo_epi8(hi_ch, lo_ch);
            let hex1: __m256i = _mm256_unpackhi_epi8(hi_ch, lo_ch);
            let out0: __m256i = _mm256_or_si256(_mm256_shuffle_epi8(hex0, shuf0), hyp0);
            let out1: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(hex0, shuf1a),
                    _mm256_shuffle_epi8(hex1, shuf1b),
                ),
                hyp1,
            );
            unsafe {
                _mm_storeu_si128(dst.cast::<__m128i>(), _mm256_castsi256_si128(out0));
                _mm_storeu_si128(dst.add(16).cast::<__m128i>(), _mm256_castsi256_si128(out1));
                let tail0: u32 =
                    _mm_cvtsi128_si32(_mm_srli_si128(_mm256_castsi256_si128(hex1), 12)) as u32;
                dst.add(32).cast::<u32>().write_unaligned(tail0);
                _mm_storeu_si128(
                    dst.add(UUID_STR_LEN).cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(out0),
                );
                _mm_storeu_si128(
                    dst.add(UUID_STR_LEN + 16).cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(out1),
                );
                let tail1: u32 =
                    _mm_cvtsi128_si32(_mm_srli_si128(_mm256_extracti128_si256::<1>(hex1), 12))
                        as u32;
                dst.add(UUID_STR_LEN + 32)
                    .cast::<u32>()
                    .write_unaligned(tail1);
                dst = dst.add(UUID_STR_LEN * 2);
            }
            idx += 2;
        }
        if idx < len {
            unsafe {
                ids.get_unchecked(idx).encode_into_ptr(dst);
            }
        }
    }

    /// Encodes a slice of UUIDv7s contiguously into `out` (`ids.len() * 36` ASCII bytes) with a single reserve.
    ///
    /// # Arguments
    ///
    /// - `&[UuidV7]` - Slice of UUIDv7s to format.
    /// - `&mut Vec<u8>` - Reusable byte buffer cleared and filled contiguously.
    #[inline]
    pub fn encode_batch_into(ids: &[UuidV7], out: &mut Vec<u8>) {
        out.clear();
        let total: usize = ids.len() * UUID_STR_LEN;
        if total == 0 {
            return;
        }
        out.reserve(total);
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            Self::encode_batch_neon(ids, out.as_mut_ptr());
        }
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        {
            if ids.len() >= 2 && Self::has_avx2() {
                unsafe {
                    Self::encode_batch_avx2(ids, out.as_mut_ptr());
                }
            } else {
                let mut dst: *mut u8 = out.as_mut_ptr();
                for &id in ids {
                    unsafe {
                        id.encode_into_ptr(dst);
                        dst = dst.add(UUID_STR_LEN);
                    }
                }
            }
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
                    dst = dst.add(UUID_STR_LEN * 2);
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
        #[cfg(not(all(target_arch = "x86_64", not(debug_assertions))))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2", debug_assertions)))]
        {
            let mut dst: *mut u8 = out.as_mut_ptr();
            for &id in ids {
                unsafe {
                    id.encode_into_ptr(dst);
                    dst = dst.add(UUID_STR_LEN);
                }
            }
        }
        unsafe {
            out.set_len(total);
        }
    }

    /// Parses a slice of UUIDv7 strings 2-at-a-time on x86_64 AVX2 into pre-reserved `out`.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Non-empty slice of string-like UUID inputs.
    /// - `&mut Vec<UuidV7>` - Cleared destination buffer with capacity `>= inputs.len()`.
    ///
    /// # Returns
    ///
    /// - `Result<(), IdError>` - `Ok(())` on success, or `IdError::InvalidUuidFormat`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn parse_batch_avx2<S>(inputs: &[S], out: &mut Vec<UuidV7>) -> Result<(), IdError>
    where
        S: AsRef<str>,
    {
        let hi_sh0: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_HI_SHUF0_X86.as_ptr().cast())
        });
        let hi_sh1: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_HI_SHUF1_X86.as_ptr().cast())
        });
        let hi_sh2: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_HI_SHUF2_X86.as_ptr().cast())
        });
        let lo_sh0: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_LO_SHUF0_X86.as_ptr().cast())
        });
        let lo_sh1: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_LO_SHUF1_X86.as_ptr().cast())
        });
        let lo_sh2: __m256i = _mm256_broadcastsi128_si256(unsafe {
            _mm_loadu_si128(UUID_LO_SHUF2_X86.as_ptr().cast())
        });
        let v_zero: __m256i = _mm256_set1_epi8(UUID_ASCII_ZERO_I8);
        let v_lower: __m256i = _mm256_set1_epi8(0x20);
        let v_m1_0: __m256i = _mm256_set1_epi8(UUID_ASCII_ZERO_M1_I8);
        let v_p1_9: __m256i = _mm256_set1_epi8(UUID_ASCII_NINE_P1_I8);
        let v_m1_a: __m256i = _mm256_set1_epi8(UUID_ASCII_A_M1_I8);
        let v_p1_f: __m256i = _mm256_set1_epi8(UUID_ASCII_F_P1_I8);
        let v_hex_bias: __m256i = _mm256_set1_epi8(UUID_ASCII_HEX_BIAS_I8);
        let len: usize = inputs.len();
        let dst: *mut UuidV7 = out.as_mut_ptr();
        let mut idx: usize = 0;
        while idx + 3 < len {
            let a: &[u8] = unsafe { inputs.get_unchecked(idx) }.as_ref().as_bytes();
            let b: &[u8] = unsafe { inputs.get_unchecked(idx + 1) }.as_ref().as_bytes();
            let c: &[u8] = unsafe { inputs.get_unchecked(idx + 2) }.as_ref().as_bytes();
            let d: &[u8] = unsafe { inputs.get_unchecked(idx + 3) }.as_ref().as_bytes();
            if ((a.len() ^ UUID_STR_LEN)
                | (b.len() ^ UUID_STR_LEN)
                | (c.len() ^ UUID_STR_LEN)
                | (d.len() ^ UUID_STR_LEN))
                != 0
            {
                break;
            }
            if ((a[8] ^ UUID_HYPHEN_BYTE)
                | (a[13] ^ UUID_HYPHEN_BYTE)
                | (a[18] ^ UUID_HYPHEN_BYTE)
                | (a[23] ^ UUID_HYPHEN_BYTE)
                | (b[8] ^ UUID_HYPHEN_BYTE)
                | (b[13] ^ UUID_HYPHEN_BYTE)
                | (b[18] ^ UUID_HYPHEN_BYTE)
                | (b[23] ^ UUID_HYPHEN_BYTE)
                | (c[8] ^ UUID_HYPHEN_BYTE)
                | (c[13] ^ UUID_HYPHEN_BYTE)
                | (c[18] ^ UUID_HYPHEN_BYTE)
                | (c[23] ^ UUID_HYPHEN_BYTE)
                | (d[8] ^ UUID_HYPHEN_BYTE)
                | (d[13] ^ UUID_HYPHEN_BYTE)
                | (d[18] ^ UUID_HYPHEN_BYTE)
                | (d[23] ^ UUID_HYPHEN_BYTE))
                != 0
            {
                return Err(IdError::InvalidUuidFormat);
            }
            let c0_ab: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().cast::<__m128i>()),
                )
            };
            let c1_ab: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().add(16).cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().add(16).cast::<__m128i>()),
                )
            };
            let c2_ab: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().add(20).cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().add(20).cast::<__m128i>()),
                )
            };
            let c0_cd: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(d.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(c.as_ptr().cast::<__m128i>()),
                )
            };
            let c1_cd: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(d.as_ptr().add(16).cast::<__m128i>()),
                    _mm_loadu_si128(c.as_ptr().add(16).cast::<__m128i>()),
                )
            };
            let c2_cd: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(d.as_ptr().add(20).cast::<__m128i>()),
                    _mm_loadu_si128(c.as_ptr().add(20).cast::<__m128i>()),
                )
            };
            let hi_ab: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(c0_ab, hi_sh0),
                    _mm256_shuffle_epi8(c1_ab, hi_sh1),
                ),
                _mm256_shuffle_epi8(c2_ab, hi_sh2),
            );
            let lo_ab: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(c0_ab, lo_sh0),
                    _mm256_shuffle_epi8(c1_ab, lo_sh1),
                ),
                _mm256_shuffle_epi8(c2_ab, lo_sh2),
            );
            let hi_cd: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(c0_cd, hi_sh0),
                    _mm256_shuffle_epi8(c1_cd, hi_sh1),
                ),
                _mm256_shuffle_epi8(c2_cd, hi_sh2),
            );
            let lo_cd: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(c0_cd, lo_sh0),
                    _mm256_shuffle_epi8(c1_cd, lo_sh1),
                ),
                _mm256_shuffle_epi8(c2_cd, lo_sh2),
            );
            let hi_ab_num: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(hi_ab, v_m1_0),
                _mm256_cmpgt_epi8(v_p1_9, hi_ab),
            );
            let hi_ab_low: __m256i = _mm256_or_si256(hi_ab, v_lower);
            let hi_ab_hex: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(hi_ab_low, v_m1_a),
                _mm256_cmpgt_epi8(v_p1_f, hi_ab_low),
            );
            let hi_ab_nib: __m256i = _mm256_or_si256(
                _mm256_and_si256(hi_ab_num, _mm256_sub_epi8(hi_ab, v_zero)),
                _mm256_and_si256(hi_ab_hex, _mm256_sub_epi8(hi_ab_low, v_hex_bias)),
            );
            let lo_ab_num: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(lo_ab, v_m1_0),
                _mm256_cmpgt_epi8(v_p1_9, lo_ab),
            );
            let lo_ab_low: __m256i = _mm256_or_si256(lo_ab, v_lower);
            let lo_ab_hex: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(lo_ab_low, v_m1_a),
                _mm256_cmpgt_epi8(v_p1_f, lo_ab_low),
            );
            let lo_ab_nib: __m256i = _mm256_or_si256(
                _mm256_and_si256(lo_ab_num, _mm256_sub_epi8(lo_ab, v_zero)),
                _mm256_and_si256(lo_ab_hex, _mm256_sub_epi8(lo_ab_low, v_hex_bias)),
            );
            let hi_cd_num: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(hi_cd, v_m1_0),
                _mm256_cmpgt_epi8(v_p1_9, hi_cd),
            );
            let hi_cd_low: __m256i = _mm256_or_si256(hi_cd, v_lower);
            let hi_cd_hex: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(hi_cd_low, v_m1_a),
                _mm256_cmpgt_epi8(v_p1_f, hi_cd_low),
            );
            let hi_cd_nib: __m256i = _mm256_or_si256(
                _mm256_and_si256(hi_cd_num, _mm256_sub_epi8(hi_cd, v_zero)),
                _mm256_and_si256(hi_cd_hex, _mm256_sub_epi8(hi_cd_low, v_hex_bias)),
            );
            let lo_cd_num: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(lo_cd, v_m1_0),
                _mm256_cmpgt_epi8(v_p1_9, lo_cd),
            );
            let lo_cd_low: __m256i = _mm256_or_si256(lo_cd, v_lower);
            let lo_cd_hex: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(lo_cd_low, v_m1_a),
                _mm256_cmpgt_epi8(v_p1_f, lo_cd_low),
            );
            let lo_cd_nib: __m256i = _mm256_or_si256(
                _mm256_and_si256(lo_cd_num, _mm256_sub_epi8(lo_cd, v_zero)),
                _mm256_and_si256(lo_cd_hex, _mm256_sub_epi8(lo_cd_low, v_hex_bias)),
            );
            let valid_ab: __m256i = _mm256_and_si256(
                _mm256_or_si256(hi_ab_num, hi_ab_hex),
                _mm256_or_si256(lo_ab_num, lo_ab_hex),
            );
            let valid_cd: __m256i = _mm256_and_si256(
                _mm256_or_si256(hi_cd_num, hi_cd_hex),
                _mm256_or_si256(lo_cd_num, lo_cd_hex),
            );
            if _mm256_movemask_epi8(_mm256_and_si256(valid_ab, valid_cd)) != -1i32 {
                return Err(IdError::InvalidUuidFormat);
            }
            let packed_ab: __m256i = _mm256_or_si256(_mm256_slli_epi16(hi_ab_nib, 4), lo_ab_nib);
            let packed_cd: __m256i = _mm256_or_si256(_mm256_slli_epi16(hi_cd_nib, 4), lo_cd_nib);
            let mut out_a: [u8; 16] = [0u8; 16];
            let mut out_b: [u8; 16] = [0u8; 16];
            let mut out_c: [u8; 16] = [0u8; 16];
            let mut out_d: [u8; 16] = [0u8; 16];
            unsafe {
                _mm_storeu_si128(
                    out_a.as_mut_ptr().cast::<__m128i>(),
                    _mm256_castsi256_si128(packed_ab),
                );
                _mm_storeu_si128(
                    out_b.as_mut_ptr().cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(packed_ab),
                );
                _mm_storeu_si128(
                    out_c.as_mut_ptr().cast::<__m128i>(),
                    _mm256_castsi256_si128(packed_cd),
                );
                _mm_storeu_si128(
                    out_d.as_mut_ptr().cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(packed_cd),
                );
                dst.add(idx).write(Self::from_bytes(out_a));
                dst.add(idx + 1).write(Self::from_bytes(out_b));
                dst.add(idx + 2).write(Self::from_bytes(out_c));
                dst.add(idx + 3).write(Self::from_bytes(out_d));
            }
            idx += 4;
        }
        while idx + 1 < len {
            let a_str: &str = unsafe { inputs.get_unchecked(idx) }.as_ref();
            let b_str: &str = unsafe { inputs.get_unchecked(idx + 1) }.as_ref();
            let (Ok(a), Ok(b)): (Result<&[u8; 36], _>, Result<&[u8; 36], _>) =
                (a_str.as_bytes().try_into(), b_str.as_bytes().try_into())
            else {
                let first: UuidV7 = Self::parse(a_str)?;
                unsafe {
                    dst.add(idx).write(first);
                }
                let second: UuidV7 = Self::parse(b_str)?;
                unsafe {
                    dst.add(idx + 1).write(second);
                }
                idx += 2;
                continue;
            };
            if ((a[8] ^ UUID_HYPHEN_BYTE)
                | (a[13] ^ UUID_HYPHEN_BYTE)
                | (a[18] ^ UUID_HYPHEN_BYTE)
                | (a[23] ^ UUID_HYPHEN_BYTE)
                | (b[8] ^ UUID_HYPHEN_BYTE)
                | (b[13] ^ UUID_HYPHEN_BYTE)
                | (b[18] ^ UUID_HYPHEN_BYTE)
                | (b[23] ^ UUID_HYPHEN_BYTE))
                != 0
            {
                return Err(IdError::InvalidUuidFormat);
            }
            let c0: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().cast::<__m128i>()),
                )
            };
            let c1: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().add(16).cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().add(16).cast::<__m128i>()),
                )
            };
            let c2: __m256i = unsafe {
                _mm256_set_m128i(
                    _mm_loadu_si128(b.as_ptr().add(20).cast::<__m128i>()),
                    _mm_loadu_si128(a.as_ptr().add(20).cast::<__m128i>()),
                )
            };
            let hi_ch: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(c0, hi_sh0),
                    _mm256_shuffle_epi8(c1, hi_sh1),
                ),
                _mm256_shuffle_epi8(c2, hi_sh2),
            );
            let lo_ch: __m256i = _mm256_or_si256(
                _mm256_or_si256(
                    _mm256_shuffle_epi8(c0, lo_sh0),
                    _mm256_shuffle_epi8(c1, lo_sh1),
                ),
                _mm256_shuffle_epi8(c2, lo_sh2),
            );
            let hi_is_num: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(hi_ch, v_m1_0),
                _mm256_cmpgt_epi8(v_p1_9, hi_ch),
            );
            let hi_low: __m256i = _mm256_or_si256(hi_ch, v_lower);
            let hi_is_hex: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(hi_low, v_m1_a),
                _mm256_cmpgt_epi8(v_p1_f, hi_low),
            );
            let hi_nib: __m256i = _mm256_or_si256(
                _mm256_and_si256(hi_is_num, _mm256_sub_epi8(hi_ch, v_zero)),
                _mm256_and_si256(hi_is_hex, _mm256_sub_epi8(hi_low, v_hex_bias)),
            );
            let lo_is_num: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(lo_ch, v_m1_0),
                _mm256_cmpgt_epi8(v_p1_9, lo_ch),
            );
            let lo_low: __m256i = _mm256_or_si256(lo_ch, v_lower);
            let lo_is_hex: __m256i = _mm256_and_si256(
                _mm256_cmpgt_epi8(lo_low, v_m1_a),
                _mm256_cmpgt_epi8(v_p1_f, lo_low),
            );
            let lo_nib: __m256i = _mm256_or_si256(
                _mm256_and_si256(lo_is_num, _mm256_sub_epi8(lo_ch, v_zero)),
                _mm256_and_si256(lo_is_hex, _mm256_sub_epi8(lo_low, v_hex_bias)),
            );
            let valid: __m256i = _mm256_and_si256(
                _mm256_or_si256(hi_is_num, hi_is_hex),
                _mm256_or_si256(lo_is_num, lo_is_hex),
            );
            if _mm256_movemask_epi8(valid) != -1i32 {
                return Err(IdError::InvalidUuidFormat);
            }
            let packed: __m256i = _mm256_or_si256(_mm256_slli_epi16(hi_nib, 4), lo_nib);
            let mut out_a: [u8; 16] = [0u8; 16];
            let mut out_b: [u8; 16] = [0u8; 16];
            unsafe {
                _mm_storeu_si128(
                    out_a.as_mut_ptr().cast::<__m128i>(),
                    _mm256_castsi256_si128(packed),
                );
                _mm_storeu_si128(
                    out_b.as_mut_ptr().cast::<__m128i>(),
                    _mm256_extracti128_si256::<1>(packed),
                );
                dst.add(idx).write(Self::from_bytes(out_a));
                dst.add(idx + 1).write(Self::from_bytes(out_b));
            }
            idx += 2;
        }
        if idx < len {
            let tail: UuidV7 = Self::parse(unsafe { inputs.get_unchecked(idx) }.as_ref())?;
            unsafe {
                dst.add(idx).write(tail);
            }
        }
        unsafe {
            out.set_len(len);
        }
        Ok(())
    }

    /// Parses a slice of hyphenated or compact UUID strings into `out` with hoisted SIMD LUTs and single reserve.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of string-like UUID inputs.
    /// - `&mut Vec<UuidV7>` - Reusable output buffer cleared and populated in input order.
    ///
    /// # Returns
    ///
    /// - `Result<(), IdError>` - `Ok(())` when every input parses cleanly, or the first parse error.
    #[inline]
    pub fn parse_batch_into<S>(inputs: &[S], out: &mut Vec<UuidV7>) -> Result<(), IdError>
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
            let dst: *mut UuidV7 = out.as_mut_ptr();
            unsafe {
                let va: uint8x16_t = vdupq_n_u8(b'a');
                let v30: uint8x16_t = vdupq_n_u8(b'0');
                let v50: uint8x16_t = vdupq_n_u8(b'0' + 0x20);
                let hex_lut: uint8x16x2_t = vld1q_u8_x2(HEX_NEON_LUT.as_ptr());
                let hi_shuf: uint8x16_t = vld1q_u8(UUID_HI_SHUF.as_ptr());
                let lo_shuf: uint8x16_t = vld1q_u8(UUID_LO_SHUF.as_ptr());
                let mut idx: usize = 0;
                while idx + 3 < len {
                    let ba: &[u8] = inputs.get_unchecked(idx).as_ref().as_bytes();
                    let bb: &[u8] = inputs.get_unchecked(idx + 1).as_ref().as_bytes();
                    let bc: &[u8] = inputs.get_unchecked(idx + 2).as_ref().as_bytes();
                    let bd: &[u8] = inputs.get_unchecked(idx + 3).as_ref().as_bytes();
                    if ((ba.len() ^ UUID_STR_LEN)
                        | (bb.len() ^ UUID_STR_LEN)
                        | (bc.len() ^ UUID_STR_LEN)
                        | (bd.len() ^ UUID_STR_LEN))
                        != 0
                    {
                        break;
                    }
                    let bad_hyphens: u8 = (ba[8] ^ UUID_HYPHEN_BYTE)
                        | (ba[13] ^ UUID_HYPHEN_BYTE)
                        | (ba[18] ^ UUID_HYPHEN_BYTE)
                        | (ba[23] ^ UUID_HYPHEN_BYTE)
                        | (bb[8] ^ UUID_HYPHEN_BYTE)
                        | (bb[13] ^ UUID_HYPHEN_BYTE)
                        | (bb[18] ^ UUID_HYPHEN_BYTE)
                        | (bb[23] ^ UUID_HYPHEN_BYTE)
                        | (bc[8] ^ UUID_HYPHEN_BYTE)
                        | (bc[13] ^ UUID_HYPHEN_BYTE)
                        | (bc[18] ^ UUID_HYPHEN_BYTE)
                        | (bc[23] ^ UUID_HYPHEN_BYTE)
                        | (bd[8] ^ UUID_HYPHEN_BYTE)
                        | (bd[13] ^ UUID_HYPHEN_BYTE)
                        | (bd[18] ^ UUID_HYPHEN_BYTE)
                        | (bd[23] ^ UUID_HYPHEN_BYTE);
                    if bad_hyphens != 0 {
                        return Err(IdError::InvalidUuidFormat);
                    }
                    let pa: *const u8 = ba.as_ptr();
                    let pb: *const u8 = bb.as_ptr();
                    let pc: *const u8 = bc.as_ptr();
                    let pd: *const u8 = bd.as_ptr();
                    let tbl_a: uint8x16x3_t =
                        uint8x16x3_t(vld1q_u8(pa), vld1q_u8(pa.add(16)), vld1q_u8(pa.add(20)));
                    let tbl_b: uint8x16x3_t =
                        uint8x16x3_t(vld1q_u8(pb), vld1q_u8(pb.add(16)), vld1q_u8(pb.add(20)));
                    let tbl_c: uint8x16x3_t =
                        uint8x16x3_t(vld1q_u8(pc), vld1q_u8(pc.add(16)), vld1q_u8(pc.add(20)));
                    let tbl_d: uint8x16x3_t =
                        uint8x16x3_t(vld1q_u8(pd), vld1q_u8(pd.add(16)), vld1q_u8(pd.add(20)));
                    let hi_a: uint8x16_t = vqtbl3q_u8(tbl_a, hi_shuf);
                    let lo_a: uint8x16_t = vqtbl3q_u8(tbl_a, lo_shuf);
                    let hi_b: uint8x16_t = vqtbl3q_u8(tbl_b, hi_shuf);
                    let lo_b: uint8x16_t = vqtbl3q_u8(tbl_b, lo_shuf);
                    let hi_c: uint8x16_t = vqtbl3q_u8(tbl_c, hi_shuf);
                    let lo_c: uint8x16_t = vqtbl3q_u8(tbl_c, lo_shuf);
                    let hi_d: uint8x16_t = vqtbl3q_u8(tbl_d, hi_shuf);
                    let lo_d: uint8x16_t = vqtbl3q_u8(tbl_d, lo_shuf);
                    let d_hi_a: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(hi_a, vbslq_u8(vcgeq_u8(hi_a, va), v50, v30)),
                    );
                    let d_lo_a: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(lo_a, vbslq_u8(vcgeq_u8(lo_a, va), v50, v30)),
                    );
                    let d_hi_b: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(hi_b, vbslq_u8(vcgeq_u8(hi_b, va), v50, v30)),
                    );
                    let d_lo_b: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(lo_b, vbslq_u8(vcgeq_u8(lo_b, va), v50, v30)),
                    );
                    let d_hi_c: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(hi_c, vbslq_u8(vcgeq_u8(hi_c, va), v50, v30)),
                    );
                    let d_lo_c: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(lo_c, vbslq_u8(vcgeq_u8(lo_c, va), v50, v30)),
                    );
                    let d_hi_d: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(hi_d, vbslq_u8(vcgeq_u8(hi_d, va), v50, v30)),
                    );
                    let d_lo_d: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(lo_d, vbslq_u8(vcgeq_u8(lo_d, va), v50, v30)),
                    );
                    let chk_ab: uint8x16_t =
                        vandq_u8(vandq_u8(d_hi_a, d_lo_a), vandq_u8(d_hi_b, d_lo_b));
                    let chk_cd: uint8x16_t =
                        vandq_u8(vandq_u8(d_hi_c, d_lo_c), vandq_u8(d_hi_d, d_lo_d));
                    if vminvq_u8(vandq_u8(chk_ab, chk_cd)) < 0x80 {
                        return Err(IdError::InvalidUuidFormat);
                    }
                    let rev_a: uint8x16_t = vrev64q_u8(vsliq_n_u8::<4>(d_lo_a, d_hi_a));
                    let rev_b: uint8x16_t = vrev64q_u8(vsliq_n_u8::<4>(d_lo_b, d_hi_b));
                    let rev_c: uint8x16_t = vrev64q_u8(vsliq_n_u8::<4>(d_lo_c, d_hi_c));
                    let rev_d: uint8x16_t = vrev64q_u8(vsliq_n_u8::<4>(d_lo_d, d_hi_d));
                    vst1q_u8(dst.add(idx).cast::<u8>(), vextq_u8::<8>(rev_a, rev_a));
                    vst1q_u8(dst.add(idx + 1).cast::<u8>(), vextq_u8::<8>(rev_b, rev_b));
                    vst1q_u8(dst.add(idx + 2).cast::<u8>(), vextq_u8::<8>(rev_c, rev_c));
                    vst1q_u8(dst.add(idx + 3).cast::<u8>(), vextq_u8::<8>(rev_d, rev_d));
                    idx += 4;
                }
                while idx + 1 < len {
                    let a_str: &str = inputs.get_unchecked(idx).as_ref();
                    let b_str: &str = inputs.get_unchecked(idx + 1).as_ref();
                    let a_bytes: &[u8] = a_str.as_bytes();
                    let b_bytes: &[u8] = b_str.as_bytes();
                    let (hi_a, lo_a, hi_b, lo_b): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
                        if let (Ok(ba), Ok(bb)) = (
                            <&[u8; 36]>::try_from(a_bytes),
                            <&[u8; 36]>::try_from(b_bytes),
                        ) {
                            let bad_hyphens: u8 = (ba[8] ^ UUID_HYPHEN_BYTE)
                                | (ba[13] ^ UUID_HYPHEN_BYTE)
                                | (ba[18] ^ UUID_HYPHEN_BYTE)
                                | (ba[23] ^ UUID_HYPHEN_BYTE)
                                | (bb[8] ^ UUID_HYPHEN_BYTE)
                                | (bb[13] ^ UUID_HYPHEN_BYTE)
                                | (bb[18] ^ UUID_HYPHEN_BYTE)
                                | (bb[23] ^ UUID_HYPHEN_BYTE);
                            if bad_hyphens != 0 {
                                return Err(IdError::InvalidUuidFormat);
                            }
                            let pa: *const u8 = ba.as_ptr();
                            let pb: *const u8 = bb.as_ptr();
                            let tbl_a: uint8x16x3_t = uint8x16x3_t(
                                vld1q_u8(pa),
                                vld1q_u8(pa.add(16)),
                                vld1q_u8(pa.add(20)),
                            );
                            let tbl_b: uint8x16x3_t = uint8x16x3_t(
                                vld1q_u8(pb),
                                vld1q_u8(pb.add(16)),
                                vld1q_u8(pb.add(20)),
                            );
                            (
                                vqtbl3q_u8(tbl_a, hi_shuf),
                                vqtbl3q_u8(tbl_a, lo_shuf),
                                vqtbl3q_u8(tbl_b, hi_shuf),
                                vqtbl3q_u8(tbl_b, lo_shuf),
                            )
                        } else if let (Ok(ba), Ok(bb)) = (
                            <&[u8; 32]>::try_from(a_bytes),
                            <&[u8; 32]>::try_from(b_bytes),
                        ) {
                            let pa: uint8x16x2_t = vld2q_u8(ba.as_ptr());
                            let pb: uint8x16x2_t = vld2q_u8(bb.as_ptr());
                            (pa.0, pa.1, pb.0, pb.1)
                        } else {
                            let first: UuidV7 = Self::parse(a_str)?;
                            dst.add(idx).write(first);
                            let second: UuidV7 = Self::parse(b_str)?;
                            dst.add(idx + 1).write(second);
                            idx += 2;
                            continue;
                        };
                    let d_hi_a: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(hi_a, vbslq_u8(vcgeq_u8(hi_a, va), v50, v30)),
                    );
                    let d_lo_a: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(lo_a, vbslq_u8(vcgeq_u8(lo_a, va), v50, v30)),
                    );
                    let d_hi_b: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(hi_b, vbslq_u8(vcgeq_u8(hi_b, va), v50, v30)),
                    );
                    let d_lo_b: uint8x16_t = vqtbl2q_u8(
                        hex_lut,
                        vsubq_u8(lo_b, vbslq_u8(vcgeq_u8(lo_b, va), v50, v30)),
                    );
                    if vminvq_u8(vandq_u8(vandq_u8(d_hi_a, d_lo_a), vandq_u8(d_hi_b, d_lo_b)))
                        < 0x80
                    {
                        return Err(IdError::InvalidUuidFormat);
                    }
                    let rev_a: uint8x16_t = vrev64q_u8(vsliq_n_u8::<4>(d_lo_a, d_hi_a));
                    let rev_b: uint8x16_t = vrev64q_u8(vsliq_n_u8::<4>(d_lo_b, d_hi_b));
                    let raw_a: u128 = transmute::<uint8x16_t, u128>(vextq_u8::<8>(rev_a, rev_a));
                    let raw_b: u128 = transmute::<uint8x16_t, u128>(vextq_u8::<8>(rev_b, rev_b));
                    dst.add(idx).write(Self::from_u128(raw_a));
                    dst.add(idx + 1).write(Self::from_u128(raw_b));
                    idx += 2;
                }
                if idx < len {
                    let tail: UuidV7 = Self::parse(inputs.get_unchecked(idx).as_ref())?;
                    dst.add(idx).write(tail);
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

    /// Detects runtime x86_64 AVX2 availability in release builds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the active x86_64 CPU supports AVX2 instructions.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[inline(always)]
    fn has_avx2() -> bool {
        is_x86_feature_detected!("avx2")
    }

    /// Decodes 16 high-nibble and 16 low-nibble ASCII hex characters in NEON registers into a [`UuidV7`].
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - 16 high-nibble ASCII hex characters.
    /// - `uint8x16_t` - 16 low-nibble ASCII hex characters.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - Decoded UUIDv7 or `IdError::InvalidUuidFormat`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn decode_hex_vecs_neon(hi_ch: uint8x16_t, lo_ch: uint8x16_t) -> Result<Self, IdError> {
        unsafe {
            let va: uint8x16_t = vdupq_n_u8(b'a');
            let v30: uint8x16_t = vdupq_n_u8(b'0');
            let v50: uint8x16_t = vdupq_n_u8(b'0' + 0x20);
            let hex_lut: uint8x16x2_t = vld1q_u8_x2(HEX_NEON_LUT.as_ptr());
            let d_hi: uint8x16_t = vqtbl2q_u8(
                hex_lut,
                vsubq_u8(hi_ch, vbslq_u8(vcgeq_u8(hi_ch, va), v50, v30)),
            );
            let d_lo: uint8x16_t = vqtbl2q_u8(
                hex_lut,
                vsubq_u8(lo_ch, vbslq_u8(vcgeq_u8(lo_ch, va), v50, v30)),
            );
            if vminvq_u8(vandq_u8(d_hi, d_lo)) < 0x80 {
                return Err(IdError::InvalidUuidFormat);
            }
            let rev: uint8x16_t = vrev64q_u8(vsliq_n_u8::<4>(d_lo, d_hi));
            let raw: u128 = transmute::<uint8x16_t, u128>(vextq_u8::<8>(rev, rev));
            Ok(Self::from_u128(raw))
        }
    }

    /// Decodes 16 high-nibble and 16 low-nibble ASCII hex characters in SSSE3 registers into a [`UuidV7`].
    ///
    /// # Arguments
    ///
    /// - `__m128i` - 16 high-nibble ASCII hex characters.
    /// - `__m128i` - 16 low-nibble ASCII hex characters.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - Decoded UUIDv7 or `IdError::InvalidUuidFormat`.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    #[inline(always)]
    unsafe fn decode_hex_vecs_ssse3(hi_ch: __m128i, lo_ch: __m128i) -> Result<Self, IdError> {
        unsafe {
            let v_zero: __m128i = _mm_set1_epi8(UUID_ASCII_ZERO_I8);
            let v_lower: __m128i = _mm_set1_epi8(0x20);
            let v_m1_0: __m128i = _mm_set1_epi8(UUID_ASCII_ZERO_M1_I8);
            let v_p1_9: __m128i = _mm_set1_epi8(UUID_ASCII_NINE_P1_I8);
            let v_m1_a: __m128i = _mm_set1_epi8(UUID_ASCII_A_M1_I8);
            let v_p1_f: __m128i = _mm_set1_epi8(UUID_ASCII_F_P1_I8);
            let v_hex_bias: __m128i = _mm_set1_epi8(UUID_ASCII_HEX_BIAS_I8);
            let hi_is_num: __m128i =
                _mm_and_si128(_mm_cmpgt_epi8(hi_ch, v_m1_0), _mm_cmplt_epi8(hi_ch, v_p1_9));
            let hi_low: __m128i = _mm_or_si128(hi_ch, v_lower);
            let hi_is_hex: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(hi_low, v_m1_a),
                _mm_cmplt_epi8(hi_low, v_p1_f),
            );
            let hi_nib: __m128i = _mm_or_si128(
                _mm_and_si128(hi_is_num, _mm_sub_epi8(hi_ch, v_zero)),
                _mm_and_si128(hi_is_hex, _mm_sub_epi8(hi_low, v_hex_bias)),
            );
            let lo_is_num: __m128i =
                _mm_and_si128(_mm_cmpgt_epi8(lo_ch, v_m1_0), _mm_cmplt_epi8(lo_ch, v_p1_9));
            let lo_low: __m128i = _mm_or_si128(lo_ch, v_lower);
            let lo_is_hex: __m128i = _mm_and_si128(
                _mm_cmpgt_epi8(lo_low, v_m1_a),
                _mm_cmplt_epi8(lo_low, v_p1_f),
            );
            let lo_nib: __m128i = _mm_or_si128(
                _mm_and_si128(lo_is_num, _mm_sub_epi8(lo_ch, v_zero)),
                _mm_and_si128(lo_is_hex, _mm_sub_epi8(lo_low, v_hex_bias)),
            );
            let valid: __m128i = _mm_and_si128(
                _mm_or_si128(hi_is_num, hi_is_hex),
                _mm_or_si128(lo_is_num, lo_is_hex),
            );
            if _mm_movemask_epi8(valid) != 0xffff {
                return Err(IdError::InvalidUuidFormat);
            }
            let packed: __m128i = _mm_or_si128(_mm_slli_epi16(hi_nib, 4), lo_nib);
            let mut out: [u8; 16] = [0u8; 16];
            _mm_storeu_si128(out.as_mut_ptr().cast::<__m128i>(), packed);
            Ok(Self::from_bytes(out))
        }
    }

    /// Decodes one pair of ASCII hex nibbles into `(byte, invalid_mask)`.
    ///
    /// # Arguments
    ///
    /// - `u8` - High nibble ASCII byte.
    /// - `u8` - Low nibble ASCII byte.
    ///
    /// # Returns
    ///
    /// - `(u8, u8)` - Decoded byte and bitwise-OR error accumulator.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
    #[inline(always)]
    fn decode_hex_pair(hi_ch: u8, lo_ch: u8) -> (u8, u8) {
        let nh: u8 = HEX_DECODE[hi_ch as usize];
        let nl: u8 = HEX_DECODE[lo_ch as usize];
        ((nh << 4) | (nl & 0x0f), nh | nl)
    }

    /// Parses either a 36-character hyphenated UUID or a 32-character compact hex UUID.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input UUID text.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - Parsed UUIDv7 or format error.
    #[inline]
    pub fn parse(input: &str) -> Result<Self, IdError> {
        let bytes: &[u8] = input.as_bytes();
        if let Ok(b) = <&[u8; 36]>::try_from(bytes) {
            if ((b[8] ^ UUID_HYPHEN_BYTE)
                | (b[13] ^ UUID_HYPHEN_BYTE)
                | (b[18] ^ UUID_HYPHEN_BYTE)
                | (b[23] ^ UUID_HYPHEN_BYTE))
                != 0
            {
                return Err(IdError::InvalidUuidFormat);
            }
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                let ptr: *const u8 = b.as_ptr();
                // SAFETY: `b` has 36 readable bytes and NEON is baseline on little-endian aarch64.
                return unsafe {
                    let tbl: uint8x16x3_t =
                        uint8x16x3_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)), vld1q_u8(ptr.add(20)));
                    let hi_ch: uint8x16_t = vqtbl3q_u8(tbl, vld1q_u8(UUID_HI_SHUF.as_ptr()));
                    let lo_ch: uint8x16_t = vqtbl3q_u8(tbl, vld1q_u8(UUID_LO_SHUF.as_ptr()));
                    Self::decode_hex_vecs_neon(hi_ch, lo_ch)
                };
            }
            #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
            {
                let ptr: *const u8 = b.as_ptr();
                return unsafe {
                    let c0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
                    let c1: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
                    let c2: __m128i = _mm_loadu_si128(ptr.add(20).cast::<__m128i>());
                    let hi_ch: __m128i = _mm_or_si128(
                        _mm_or_si128(
                            _mm_shuffle_epi8(
                                c0,
                                _mm_loadu_si128(UUID_HI_SHUF0_X86.as_ptr().cast()),
                            ),
                            _mm_shuffle_epi8(
                                c1,
                                _mm_loadu_si128(UUID_HI_SHUF1_X86.as_ptr().cast()),
                            ),
                        ),
                        _mm_shuffle_epi8(c2, _mm_loadu_si128(UUID_HI_SHUF2_X86.as_ptr().cast())),
                    );
                    let lo_ch: __m128i = _mm_or_si128(
                        _mm_or_si128(
                            _mm_shuffle_epi8(
                                c0,
                                _mm_loadu_si128(UUID_LO_SHUF0_X86.as_ptr().cast()),
                            ),
                            _mm_shuffle_epi8(
                                c1,
                                _mm_loadu_si128(UUID_LO_SHUF1_X86.as_ptr().cast()),
                            ),
                        ),
                        _mm_shuffle_epi8(c2, _mm_loadu_si128(UUID_LO_SHUF2_X86.as_ptr().cast())),
                    );
                    Self::decode_hex_vecs_ssse3(hi_ch, lo_ch)
                };
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
            {
                let (x0, e0): (u8, u8) = Self::decode_hex_pair(b[0], b[1]);
                let (x1, e1): (u8, u8) = Self::decode_hex_pair(b[2], b[3]);
                let (x2, e2): (u8, u8) = Self::decode_hex_pair(b[4], b[5]);
                let (x3, e3): (u8, u8) = Self::decode_hex_pair(b[6], b[7]);
                let (x4, e4): (u8, u8) = Self::decode_hex_pair(b[9], b[10]);
                let (x5, e5): (u8, u8) = Self::decode_hex_pair(b[11], b[12]);
                let (x6, e6): (u8, u8) = Self::decode_hex_pair(b[14], b[15]);
                let (x7, e7): (u8, u8) = Self::decode_hex_pair(b[16], b[17]);
                let (x8, e8): (u8, u8) = Self::decode_hex_pair(b[19], b[20]);
                let (x9, e9): (u8, u8) = Self::decode_hex_pair(b[21], b[22]);
                let (x10, e10): (u8, u8) = Self::decode_hex_pair(b[24], b[25]);
                let (x11, e11): (u8, u8) = Self::decode_hex_pair(b[26], b[27]);
                let (x12, e12): (u8, u8) = Self::decode_hex_pair(b[28], b[29]);
                let (x13, e13): (u8, u8) = Self::decode_hex_pair(b[30], b[31]);
                let (x14, e14): (u8, u8) = Self::decode_hex_pair(b[32], b[33]);
                let (x15, e15): (u8, u8) = Self::decode_hex_pair(b[34], b[35]);
                let mut bad: u8 = e0;
                bad |= e1;
                bad |= e2;
                bad |= e3;
                bad |= e4;
                bad |= e5;
                bad |= e6;
                bad |= e7;
                bad |= e8;
                bad |= e9;
                bad |= e10;
                bad |= e11;
                bad |= e12;
                bad |= e13;
                bad |= e14;
                bad |= e15;
                if (bad & 0x80) != 0 {
                    return Err(IdError::InvalidUuidFormat);
                }
                return Ok(Self::from_bytes([
                    x0, x1, x2, x3, x4, x5, x6, x7, x8, x9, x10, x11, x12, x13, x14, x15,
                ]));
            }
        }
        let Ok(b): Result<&[u8; 32], _> = bytes.try_into() else {
            return Err(IdError::InvalidUuidFormat);
        };
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            // SAFETY: `b` has 32 readable bytes and NEON is baseline on little-endian aarch64.
            unsafe {
                let pairs: uint8x16x2_t = vld2q_u8(b.as_ptr());
                Self::decode_hex_vecs_neon(pairs.0, pairs.1)
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
        {
            let ptr: *const u8 = b.as_ptr();
            unsafe {
                let c0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
                let c1: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
                let sh_even: __m128i = _mm_loadu_si128(UUID_COMPACT_EVEN_X86.as_ptr().cast());
                let sh_odd: __m128i = _mm_loadu_si128(UUID_COMPACT_ODD_X86.as_ptr().cast());
                let hi_ch: __m128i = _mm_unpacklo_epi64(
                    _mm_shuffle_epi8(c0, sh_even),
                    _mm_shuffle_epi8(c1, sh_even),
                );
                let lo_ch: __m128i =
                    _mm_unpacklo_epi64(_mm_shuffle_epi8(c0, sh_odd), _mm_shuffle_epi8(c1, sh_odd));
                Self::decode_hex_vecs_ssse3(hi_ch, lo_ch)
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
        {
            let mut out: [u8; 16] = [0u8; 16];
            let mut bad: u8 = 0;
            let mut i: usize = 0;
            while i < 16 {
                let (byte, err): (u8, u8) = Self::decode_hex_pair(b[i * 2], b[i * 2 + 1]);
                out[i] = byte;
                bad |= err;
                i += 1;
            }
            if (bad & 0x80) != 0 {
                return Err(IdError::InvalidUuidFormat);
            }
            Ok(Self::from_bytes(out))
        }
    }
}

/// Formats [`UuidV7`] as canonical lowercase hyphenated text.
impl fmt::Display for UuidV7 {
    /// Writes the 36-character hyphenated UUIDv7 into `f`.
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
        let mut buf: MaybeUninit<[u8; UUID_STR_LEN]> = MaybeUninit::uninit();
        let text: &str = unsafe {
            self.encode_into_ptr(buf.as_mut_ptr().cast::<u8>());
            from_utf8_unchecked(buf.assume_init_ref())
        };
        f.write_str(text)
    }
}

/// Parses a UUID string into [`UuidV7`].
impl FromStr for UuidV7 {
    type Err = IdError;

    /// Parses a hyphenated or compact hex UUID string.
    ///
    /// # Arguments
    ///
    /// - `&str` - UUID string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed UUIDv7 or error.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Default construction for [`UuidV7Generator`].
impl Default for UuidV7Generator {
    /// Creates a new [`UuidV7Generator`] seeded from wall-clock entropy.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready UUIDv7 generator.
    fn default() -> Self {
        Self::new()
    }
}

/// Lock-free monotonic RFC 9562 UUIDv7 generation methods.
impl UuidV7Generator {
    /// Creates a new [`UuidV7Generator`] seeded from wall-clock time and stack address.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready lock-free UUIDv7 generator.
    pub fn new() -> Self {
        let now_nanos: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let stack_addr: u64 = (&now_nanos as *const u64) as usize as u64;
        Self::with_seed(splitmix64(now_nanos ^ stack_addr.rotate_left(23)))
    }

    /// Creates a [`UuidV7Generator`] with an explicit initial 64-bit entropy seed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial entropy seed.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready UUIDv7 generator.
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

    /// Formats a packed `(ts_48 << 12) | seq_12` counter slot into a valid RFC 9562 [`UuidV7`].
    ///
    /// # Arguments
    ///
    /// - `u64` - Generator entropy salt.
    /// - `u64` - Packed `(ts_48 << 12) | seq_12` value.
    ///
    /// # Returns
    ///
    /// - `UuidV7` - Composed RFC 9562 UUIDv7.
    #[inline(always)]
    fn compose_uuid(seed: u64, packed: u64) -> UuidV7 {
        let final_ts: u64 = (packed >> 12) & ULID_TS_MASK_48;
        let seq: u64 = packed & UUID_V7_SEQ_MASK;
        let hi: u64 = ((final_ts << 16) | UUID_V7_VERSION_NIBBLE) | seq;
        let entropy: u64 = (seed ^ hi).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let lo: u64 = UUID_VARIANT_RFC4122_HI | (entropy.rotate_left(29) & ((1u64 << 62) - 1));
        UuidV7::from_u128((u128::from(hi) << 64) | u128::from(lo))
    }

    /// Atomically reserves `count` consecutive `(ts_48 << 12) | seq_12` slots in one CAS.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Shared packed `(ts_48 << 12) | seq_12` state cell.
    /// - `u64` - Masked 48-bit Unix millisecond timestamp.
    /// - `u64` - Non-zero number of IDs to reserve.
    ///
    /// # Returns
    ///
    /// - `u64` - First reserved packed `(ts_48 << 12) | seq_12` slot.
    #[inline]
    fn reserve_batch_atomic(atomic: &AtomicU64, ts_48: u64, count: u64) -> u64 {
        let mut out_first: u64 = 0;
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |cur: u64| {
                let last_ts: u64 = cur >> 12;
                let last_seq: u64 = cur & UUID_V7_SEQ_MASK;
                let (next_ts, next_seq): (u64, u64) = if ts_48 > last_ts {
                    (ts_48, 0)
                } else if last_seq < UUID_V7_SEQ_MASK {
                    (last_ts, last_seq + 1)
                } else {
                    ((last_ts + 1) & ULID_TS_MASK_48, 0)
                };
                let first: u64 = (next_ts << 12) | next_seq;
                out_first = first;
                Some(first.wrapping_add(count - 1))
            });
        out_first
    }

    /// Generates the next strictly monotonic RFC 9562 [`UuidV7`] using wall-clock time.
    ///
    /// # Returns
    ///
    /// - `UuidV7` - A unique, time-ordered UUIDv7.
    #[inline(always)]
    pub fn next_uuid(&self) -> UuidV7 {
        self.next_uuid_at(current_unix_ms())
    }

    /// Generates `count` strictly monotonic RFC 9562 [`UuidV7`] values using the current wall clock.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of UUIDv7 identifiers to generate.
    ///
    /// # Returns
    ///
    /// - `Vec<UuidV7>` - Strictly increasing UUIDv7 identifiers.
    #[inline]
    pub fn next_batch(&self, count: usize) -> Vec<UuidV7> {
        let mut out: Vec<UuidV7> = Vec::with_capacity(count);
        self.next_batch_at_into(count, current_unix_ms(), &mut out);
        out
    }

    /// Generates `count` strictly monotonic RFC 9562 [`UuidV7`] values into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of UUIDv7 identifiers to generate.
    /// - `&mut Vec<UuidV7>` - Reusable destination buffer cleared and filled in order.
    #[inline]
    pub fn next_batch_into(&self, count: usize, out: &mut Vec<UuidV7>) {
        self.next_batch_at_into(count, current_unix_ms(), out);
    }

    /// Generates `count` strictly monotonic RFC 9562 [`UuidV7`] values at `now_unix_ms` into `out`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of UUIDv7 identifiers to generate.
    /// - `u64` - Unix timestamp in milliseconds.
    /// - `&mut Vec<UuidV7>` - Reusable destination buffer cleared and filled in order.
    pub fn next_batch_at_into(&self, count: usize, now_unix_ms: u64, out: &mut Vec<UuidV7>) {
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
        let tls_first: Option<u64> =
            THREAD_UUIDV7_LEASE.with(|cell: &Cell<[(u64, u64, u64); 2]>| {
                let mut slots: [(u64, u64, u64); 2] = cell.get();
                if slots[0].0 == gen_id {
                    let want_end: u64 = slots[0].1.saturating_add(count as u64);
                    if want_end <= slots[0].2 && ts_48 <= (slots[0].1 >> 12) {
                        let first: u64 = slots[0].1;
                        slots[0].1 = want_end;
                        cell.set(slots);
                        return Some(first);
                    }
                    slots[0].1 = slots[0].2;
                    cell.set(slots);
                } else if slots[1].0 == gen_id {
                    slots[1].1 = slots[1].2;
                    cell.set(slots);
                }
                None
            });
        let first: u64 = match tls_first {
            Some(v) => v,
            None => Self::reserve_batch_atomic(&state.inner, ts_48, count as u64),
        };
        out.reserve(count);
        let dst: *mut UuidV7 = out.as_mut_ptr();
        let salt: u64 = *seed;
        let mut idx: usize = 0;
        while idx < count {
            let packed: u64 = first.wrapping_add(idx as u64);
            unsafe {
                dst.add(idx).write(Self::compose_uuid(salt, packed));
            }
            idx += 1;
        }
        unsafe {
            out.set_len(count);
        }
    }

    /// Generates the next strictly monotonic RFC 9562 [`UuidV7`] at an explicit Unix timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `UuidV7` - A unique, time-ordered UUIDv7.
    #[inline(always)]
    pub fn next_uuid_at(&self, now_unix_ms: u64) -> UuidV7 {
        let Self {
            seed, instance_id, ..
        } = self;
        let ts_48: u64 = now_unix_ms & ULID_TS_MASK_48;
        let gen_id: u64 = *instance_id;
        let hit: Option<u64> = THREAD_UUIDV7_LEASE.with(|cell: &Cell<[(u64, u64, u64); 2]>| {
            let mut slots: [(u64, u64, u64); 2] = cell.get();
            if slots[0].0 == gen_id && slots[0].1 < slots[0].2 && ts_48 <= (slots[0].1 >> 12) {
                let cur: u64 = slots[0].1;
                slots[0].1 = cur + 1;
                cell.set(slots);
                return Some(cur);
            }
            if slots[1].0 == gen_id && slots[1].1 < slots[1].2 && ts_48 <= (slots[1].1 >> 12) {
                let cur: u64 = slots[1].1;
                slots[1].1 = cur + 1;
                cell.set([slots[1], slots[0]]);
                return Some(cur);
            }
            None
        });
        if let Some(packed) = hit {
            return Self::compose_uuid(*seed, packed);
        }
        self.next_uuid_at_slow(ts_48, gen_id)
    }

    /// Cold CAS path refilling a per-thread UUIDv7 batch lease from the shared atomic state.
    ///
    /// # Arguments
    ///
    /// - `u64` - Masked 48-bit Unix millisecond timestamp.
    /// - `u64` - Unique generator instance identity.
    ///
    /// # Returns
    ///
    /// - `UuidV7` - Strictly increasing RFC 9562 UUIDv7.
    #[cold]
    #[inline(never)]
    fn next_uuid_at_slow(&self, ts_48: u64, gen_id: u64) -> UuidV7 {
        let Self { seed, state, .. } = self;
        let atomic: &AtomicU64 = &state.inner;
        let mut out_first: u64 = 0;
        let mut batch_len: u64 = 1;
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |cur: u64| {
                let last_ts: u64 = cur >> 12;
                let last_seq: u64 = cur & UUID_V7_SEQ_MASK;
                let (next_ts, next_seq): (u64, u64) = if ts_48 > last_ts {
                    (ts_48, 0)
                } else if last_seq < UUID_V7_SEQ_MASK {
                    (last_ts, last_seq + 1)
                } else {
                    ((last_ts + 1) & ULID_TS_MASK_48, 0)
                };
                let first: u64 = (next_ts << 12) | next_seq;
                let count: u64 = if next_ts < ULID_TS_MASK_48 - 65_536 {
                    UUID_V7_LEASE_BATCH
                } else {
                    1
                };
                out_first = first;
                batch_len = count;
                Some(first + count - 1)
            });
        THREAD_UUIDV7_LEASE.with(|cell: &Cell<[(u64, u64, u64); 2]>| {
            let slots: [(u64, u64, u64); 2] = cell.get();
            let next_slot: (u64, u64, u64) = (gen_id, out_first + 1, out_first + batch_len);
            let backup: (u64, u64, u64) = if slots[0].0 == gen_id {
                slots[1]
            } else {
                slots[0]
            };
            cell.set([next_slot, backup]);
        });
        Self::compose_uuid(*seed, out_first)
    }
}
