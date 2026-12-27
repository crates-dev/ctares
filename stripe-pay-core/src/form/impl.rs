use super::*;

/// Inherent implementation of [`FormField`].
impl FormField {
    /// Build one bracketed parameter.
    ///
    /// # Arguments
    ///
    /// - `String` - the bracketed parameter name.
    /// - `String` - the field's value.
    ///
    /// # Returns
    ///
    /// - `Self` - the field.
    #[inline]
    pub const fn new(key: String, value: String) -> Self {
        Self { key, value }
    }

    /// Percent-encode a form key or value for Stripe's request body.
    ///
    /// # Arguments
    ///
    /// - `&str` - the raw key or value to escape.
    ///
    /// # Returns
    ///
    /// - `String` - the percent-encoded text.
    #[inline]
    pub fn percent_encode(raw: &str) -> String {
        let bytes: &[u8] = raw.as_bytes();
        let len: usize = bytes.len();
        if len == 0 {
            return String::new();
        }
        if len <= STACK_PERCENT_ENCODE_LIMIT {
            let mut direct: Vec<u8> = Vec::with_capacity(len);
            if unsafe { Self::copy_form_1to1_raw(bytes, direct.as_mut_ptr()) } {
                unsafe {
                    direct.set_len(len);
                    return String::from_utf8_unchecked(direct);
                }
            }
            let mut stack: [MaybeUninit<u8>; STACK_PERCENT_ENCODE_BUF] =
                [MaybeUninit::uninit(); STACK_PERCENT_ENCODE_BUF];
            let stack_ptr: *mut u8 = stack.as_mut_ptr().cast::<u8>();
            // SAFETY: `bytes.len() <= 170` produces at most 510 bytes (`<= STACK_PERCENT_ENCODE_BUF`).
            let written: usize = unsafe { Self::percent_encode_raw(bytes, stack_ptr) };
            direct.reserve_exact(written);
            // SAFETY: `direct` has capacity `>= written` and `stack_ptr[..written]` is pure ASCII.
            unsafe {
                copy_nonoverlapping(stack_ptr, direct.as_mut_ptr(), written);
                direct.set_len(written);
                return String::from_utf8_unchecked(direct);
            }
        }
        Self::percent_encode_long(raw)
    }

    /// Cold fallback percent-encoding inputs longer than `STACK_PERCENT_ENCODE_LIMIT` bytes.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw key or value to escape.
    ///
    /// # Returns
    ///
    /// - `String` - Percent-encoded string.
    #[cold]
    #[inline(never)]
    fn percent_encode_long(raw: &str) -> String {
        let bytes: &[u8] = raw.as_bytes();
        let (extra, has_space): (usize, bool) = Self::encoded_extra_len_and_space(bytes);
        if extra == 0 && !has_space {
            return String::from(raw);
        }
        let total: usize = bytes.len() + extra;
        let mut out: Vec<u8> = Vec::with_capacity(total);
        // SAFETY: `out` has exact capacity `total` and `percent_encode_raw` writes pure ASCII.
        unsafe {
            let written: usize = Self::percent_encode_raw(bytes, out.as_mut_ptr());
            out.set_len(written);
            String::from_utf8_unchecked(out)
        }
    }

    /// Writes one already-classified byte (`mapped != 0` or `%XX`) at `p` and returns updated pointer.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with at least 3 writable bytes.
    /// - `u8` - Original input byte.
    /// - `u8` - Pre-looked-up `FORM_ENCODE_LUT[byte]` entry (`0` when `%XX` escaping is required).
    ///
    /// # Returns
    ///
    /// - `*mut u8` - Pointer advanced by 1 or 3 bytes.
    #[inline(always)]
    unsafe fn write_encoded_byte_raw(p: *mut u8, byte: u8, mapped: u8) -> *mut u8 {
        // SAFETY: Caller guarantees at least 3 writable bytes at `p`.
        unsafe {
            if mapped != 0 {
                *p = mapped;
                p.add(1)
            } else {
                let hex: [u8; 2] = *HEX_UPPER_PAIRS.get_unchecked(byte as usize);
                *p = PERCENT_BYTE;
                *p.add(1) = hex[0];
                *p.add(2) = hex[1];
                p.add(3)
            }
        }
    }

    /// Copies `1..=15` bytes inline without invoking libc `memcpy` so SIMD registers stay live.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Source pointer with at least `len` readable bytes.
    /// - `*mut u8` - Destination pointer with at least `len` writable bytes.
    /// - `usize` - Byte count in `1..=15`.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[inline(always)]
    unsafe fn copy_short_le16(src: *const u8, dst: *mut u8, len: usize) {
        // SAFETY: Caller guarantees `1 <= len <= 15`, `src` readable, and `dst` writable for `len`.
        unsafe {
            if len >= 8 {
                write_unaligned(dst.cast::<u64>(), read_unaligned(src.cast::<u64>()));
                write_unaligned(
                    dst.add(len - 8).cast::<u64>(),
                    read_unaligned(src.add(len - 8).cast::<u64>()),
                );
            } else if len >= 4 {
                write_unaligned(dst.cast::<u32>(), read_unaligned(src.cast::<u32>()));
                write_unaligned(
                    dst.add(len - 4).cast::<u32>(),
                    read_unaligned(src.add(len - 4).cast::<u32>()),
                );
            } else {
                *dst = *src;
                *dst.add(len >> 1) = *src.add(len >> 1);
                *dst.add(len - 1) = *src.add(len - 1);
            }
        }
    }

    /// Escapes a 16-byte NEON block with at least one non-unreserved byte using pre-mapped `mapped_v`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Source pointer at the start of the 16-byte block.
    /// - `*mut u8` - Destination pointer where `mapped_v` has already been speculatively stored.
    /// - `uint8x16_t` - Space-to-plus mapped 16-byte vector.
    /// - `uint8x16_t` - Nibble validity mask (`0xFF` clean, `0x00` needs `%XX`).
    ///
    /// # Returns
    ///
    /// - `*mut u8` - Updated destination pointer past the encoded 16-byte block.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn encode_dirty_block_16_neon(
        src_block: *const u8,
        mut p: *mut u8,
        mapped_v: uint8x16_t,
        ok: uint8x16_t,
    ) -> *mut u8 {
        unsafe {
            let mut bad_mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(vmvnq_u8(ok)),
            )));
            let mut mapped_buf: MaybeUninit<[u8; 16]> = MaybeUninit::uninit();
            let mapped_ptr: *mut u8 = mapped_buf.as_mut_ptr().cast::<u8>();
            vst1q_u8(mapped_ptr, mapped_v);
            let first_lane: usize = (bad_mask.trailing_zeros() as usize) >> 2;
            bad_mask &= !(0xFu64 << (first_lane * 4));
            p = p.add(first_lane);
            let first_byte: u8 = *src_block.add(first_lane);
            let first_hex: [u8; 2] = *HEX_UPPER_PAIRS.get_unchecked(first_byte as usize);
            *p = PERCENT_BYTE;
            *p.add(1) = first_hex[0];
            *p.add(2) = first_hex[1];
            p = p.add(3);
            let mut last: usize = first_lane + 1;
            while bad_mask != 0 {
                let lane: usize = (bad_mask.trailing_zeros() as usize) >> 2;
                bad_mask &= !(0xFu64 << (lane * 4));
                let clean_len: usize = lane - last;
                if clean_len > 0 {
                    Self::copy_short_le16(mapped_ptr.add(last), p, clean_len);
                    p = p.add(clean_len);
                }
                let byte: u8 = *src_block.add(lane);
                let hex: [u8; 2] = *HEX_UPPER_PAIRS.get_unchecked(byte as usize);
                *p = PERCENT_BYTE;
                *p.add(1) = hex[0];
                *p.add(2) = hex[1];
                p = p.add(3);
                last = lane + 1;
            }
            if last < 16 {
                let tail_len: usize = 16 - last;
                Self::copy_short_le16(mapped_ptr.add(last), p, tail_len);
                p = p.add(tail_len);
            }
            p
        }
    }

    /// Percent-encodes `bytes` to `dst` using hoisted NEON classification tables to eliminate per-field table reloads.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    /// - `*mut u8` - Destination pointer with capacity for at least `encoded_len` bytes.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(hi_tbl, lo_tbl, mask0f, vspace, vplus)` vectors.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII bytes written.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) unsafe fn percent_encode_raw_neon_hoisted(
        bytes: &[u8],
        dst: *mut u8,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
    ) -> usize {
        let (hi_tbl, lo_tbl, mask0f, vspace, vplus): (
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
        ) = consts;
        let mut p: *mut u8 = dst;
        let src: *const u8 = bytes.as_ptr();
        let len: usize = bytes.len();
        let mut idx: usize = 0;
        unsafe {
            while idx + 64 <= len {
                let v0: uint8x16_t = vld1q_u8(src.add(idx));
                let v1: uint8x16_t = vld1q_u8(src.add(idx + 16));
                let v2: uint8x16_t = vld1q_u8(src.add(idx + 32));
                let v3: uint8x16_t = vld1q_u8(src.add(idx + 48));
                let ok0: uint8x16_t = vtstq_u8(
                    vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v0)),
                    vqtbl1q_u8(lo_tbl, vandq_u8(v0, mask0f)),
                );
                let ok1: uint8x16_t = vtstq_u8(
                    vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v1)),
                    vqtbl1q_u8(lo_tbl, vandq_u8(v1, mask0f)),
                );
                let ok2: uint8x16_t = vtstq_u8(
                    vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v2)),
                    vqtbl1q_u8(lo_tbl, vandq_u8(v2, mask0f)),
                );
                let ok3: uint8x16_t = vtstq_u8(
                    vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v3)),
                    vqtbl1q_u8(lo_tbl, vandq_u8(v3, mask0f)),
                );
                let all_ok: uint8x16_t = vandq_u8(vandq_u8(ok0, ok1), vandq_u8(ok2, ok3));
                let m0: uint8x16_t = vbslq_u8(vceqq_u8(v0, vspace), vplus, v0);
                let m1: uint8x16_t = vbslq_u8(vceqq_u8(v1, vspace), vplus, v1);
                let m2: uint8x16_t = vbslq_u8(vceqq_u8(v2, vspace), vplus, v2);
                let m3: uint8x16_t = vbslq_u8(vceqq_u8(v3, vspace), vplus, v3);
                if vminvq_u8(all_ok) != 0 {
                    vst1q_u8(p, m0);
                    vst1q_u8(p.add(16), m1);
                    vst1q_u8(p.add(32), m2);
                    vst1q_u8(p.add(48), m3);
                    p = p.add(64);
                    idx += 64;
                    continue;
                }
                vst1q_u8(p, m0);
                p = if vminvq_u8(ok0) != 0 {
                    p.add(16)
                } else {
                    Self::encode_dirty_block_16_neon(src.add(idx), p, m0, ok0)
                };
                vst1q_u8(p, m1);
                p = if vminvq_u8(ok1) != 0 {
                    p.add(16)
                } else {
                    Self::encode_dirty_block_16_neon(src.add(idx + 16), p, m1, ok1)
                };
                vst1q_u8(p, m2);
                p = if vminvq_u8(ok2) != 0 {
                    p.add(16)
                } else {
                    Self::encode_dirty_block_16_neon(src.add(idx + 32), p, m2, ok2)
                };
                vst1q_u8(p, m3);
                p = if vminvq_u8(ok3) != 0 {
                    p.add(16)
                } else {
                    Self::encode_dirty_block_16_neon(src.add(idx + 48), p, m3, ok3)
                };
                idx += 64;
            }
            while idx + 16 <= len {
                let v: uint8x16_t = vld1q_u8(src.add(idx));
                let ok: uint8x16_t = vtstq_u8(
                    vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v)),
                    vqtbl1q_u8(lo_tbl, vandq_u8(v, mask0f)),
                );
                let mapped_v: uint8x16_t = vbslq_u8(vceqq_u8(v, vspace), vplus, v);
                vst1q_u8(p, mapped_v);
                if vminvq_u8(ok) != 0 {
                    p = p.add(16);
                } else {
                    p = Self::encode_dirty_block_16_neon(src.add(idx), p, mapped_v, ok);
                }
                idx += 16;
            }
            if idx + 8 <= len {
                let v8: uint8x8_t = vld1_u8(src.add(idx));
                let ok8: uint8x8_t = vtst_u8(
                    vqtbl1_u8(hi_tbl, vshr_n_u8::<4>(v8)),
                    vqtbl1_u8(lo_tbl, vand_u8(v8, vdup_n_u8(0x0F))),
                );
                if vminv_u8(ok8) != 0 {
                    let mapped8: uint8x8_t =
                        vbsl_u8(vceq_u8(v8, vdup_n_u8(SPACE)), vdup_n_u8(PLUS_BYTE), v8);
                    vst1_u8(p, mapped8);
                    p = p.add(8);
                    idx += 8;
                }
            }
            while idx + 4 <= len {
                let b0: u8 = *src.add(idx);
                let b1: u8 = *src.add(idx + 1);
                let b2: u8 = *src.add(idx + 2);
                let b3: u8 = *src.add(idx + 3);
                let m0: u8 = *FORM_ENCODE_LUT.get_unchecked(b0 as usize);
                let m1: u8 = *FORM_ENCODE_LUT.get_unchecked(b1 as usize);
                let m2: u8 = *FORM_ENCODE_LUT.get_unchecked(b2 as usize);
                let m3: u8 = *FORM_ENCODE_LUT.get_unchecked(b3 as usize);
                if (m0 != 0) & (m1 != 0) & (m2 != 0) & (m3 != 0) {
                    write_unaligned(p.cast::<u32>(), u32::from_ne_bytes([m0, m1, m2, m3]));
                    p = p.add(4);
                } else {
                    p = Self::write_encoded_byte_raw(p, b0, m0);
                    p = Self::write_encoded_byte_raw(p, b1, m1);
                    p = Self::write_encoded_byte_raw(p, b2, m2);
                    p = Self::write_encoded_byte_raw(p, b3, m3);
                }
                idx += 4;
            }
            while idx < len {
                let byte: u8 = *src.add(idx);
                let mapped: u8 = *FORM_ENCODE_LUT.get_unchecked(byte as usize);
                p = Self::write_encoded_byte_raw(p, byte, mapped);
                idx += 1;
            }
            p.offset_from(dst) as usize
        }
    }

    /// Percent-encodes `bytes` directly to `dst` using 64/16/8-byte SIMD and 4-byte fast chunks.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    /// - `*mut u8` - Destination pointer with capacity for at least `encoded_len` bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII bytes written.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) unsafe fn percent_encode_raw(bytes: &[u8], dst: *mut u8) -> usize {
        let mut p: *mut u8 = dst;
        let src: *const u8 = bytes.as_ptr();
        let len: usize = bytes.len();
        let mut idx: usize = 0;
        // SAFETY: Caller guarantees sufficient writable capacity at `dst`.
        unsafe {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            if len >= 8 {
                let hi_tbl: uint8x16_t = vld1q_u8(FORM_NIBBLE_HI.as_ptr());
                let lo_tbl: uint8x16_t = vld1q_u8(FORM_NIBBLE_LO.as_ptr());
                let mask0f: uint8x16_t = vdupq_n_u8(0x0F);
                let vspace: uint8x16_t = vdupq_n_u8(SPACE);
                let vplus: uint8x16_t = vdupq_n_u8(PLUS_BYTE);
                while idx + 64 <= len {
                    let v0: uint8x16_t = vld1q_u8(src.add(idx));
                    let v1: uint8x16_t = vld1q_u8(src.add(idx + 16));
                    let v2: uint8x16_t = vld1q_u8(src.add(idx + 32));
                    let v3: uint8x16_t = vld1q_u8(src.add(idx + 48));
                    let ok0: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v0)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v0, mask0f)),
                    );
                    let ok1: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v1)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v1, mask0f)),
                    );
                    let ok2: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v2)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v2, mask0f)),
                    );
                    let ok3: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v3)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v3, mask0f)),
                    );
                    let all_ok: uint8x16_t = vandq_u8(vandq_u8(ok0, ok1), vandq_u8(ok2, ok3));
                    let m0: uint8x16_t = vbslq_u8(vceqq_u8(v0, vspace), vplus, v0);
                    let m1: uint8x16_t = vbslq_u8(vceqq_u8(v1, vspace), vplus, v1);
                    let m2: uint8x16_t = vbslq_u8(vceqq_u8(v2, vspace), vplus, v2);
                    let m3: uint8x16_t = vbslq_u8(vceqq_u8(v3, vspace), vplus, v3);
                    if vminvq_u8(all_ok) != 0 {
                        vst1q_u8(p, m0);
                        vst1q_u8(p.add(16), m1);
                        vst1q_u8(p.add(32), m2);
                        vst1q_u8(p.add(48), m3);
                        p = p.add(64);
                        idx += 64;
                        continue;
                    }
                    vst1q_u8(p, m0);
                    p = if vminvq_u8(ok0) != 0 {
                        p.add(16)
                    } else {
                        Self::encode_dirty_block_16_neon(src.add(idx), p, m0, ok0)
                    };
                    vst1q_u8(p, m1);
                    p = if vminvq_u8(ok1) != 0 {
                        p.add(16)
                    } else {
                        Self::encode_dirty_block_16_neon(src.add(idx + 16), p, m1, ok1)
                    };
                    vst1q_u8(p, m2);
                    p = if vminvq_u8(ok2) != 0 {
                        p.add(16)
                    } else {
                        Self::encode_dirty_block_16_neon(src.add(idx + 32), p, m2, ok2)
                    };
                    vst1q_u8(p, m3);
                    p = if vminvq_u8(ok3) != 0 {
                        p.add(16)
                    } else {
                        Self::encode_dirty_block_16_neon(src.add(idx + 48), p, m3, ok3)
                    };
                    idx += 64;
                }
                while idx + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(src.add(idx));
                    let ok: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v, mask0f)),
                    );
                    let mapped_v: uint8x16_t = vbslq_u8(vceqq_u8(v, vspace), vplus, v);
                    vst1q_u8(p, mapped_v);
                    if vminvq_u8(ok) != 0 {
                        p = p.add(16);
                    } else {
                        p = Self::encode_dirty_block_16_neon(src.add(idx), p, mapped_v, ok);
                    }
                    idx += 16;
                }
                if idx + 8 <= len {
                    let v8: uint8x8_t = vld1_u8(src.add(idx));
                    let ok8: uint8x8_t = vtst_u8(
                        vqtbl1_u8(hi_tbl, vshr_n_u8::<4>(v8)),
                        vqtbl1_u8(lo_tbl, vand_u8(v8, vdup_n_u8(0x0F))),
                    );
                    if vminv_u8(ok8) != 0 {
                        let mapped8: uint8x8_t =
                            vbsl_u8(vceq_u8(v8, vdup_n_u8(SPACE)), vdup_n_u8(PLUS_BYTE), v8);
                        vst1_u8(p, mapped8);
                        p = p.add(8);
                        idx += 8;
                    }
                }
            }
            #[cfg(target_arch = "x86_64")]
            if len >= 16 {
                let v20: __m128i = _mm_set1_epi8(0x20);
                let va_bias: __m128i = _mm_set1_epi8(b'a'.wrapping_add(128) as i8);
                let va_lim: __m128i = _mm_set1_epi8(-102);
                let v0_bias: __m128i = _mm_set1_epi8(ASCII_ZERO_BYTE.wrapping_add(128) as i8);
                let v0_lim: __m128i = _mm_set1_epi8(-118);
                let vdash_bias: __m128i = _mm_set1_epi8(UNRESERVED_DASH.wrapping_add(128) as i8);
                let vdash_lim: __m128i = _mm_set1_epi8(-126);
                let vunder: __m128i = _mm_set1_epi8(UNRESERVED_UNDERSCORE as i8);
                let vtilde: __m128i = _mm_set1_epi8(UNRESERVED_TILDE as i8);
                let vspace: __m128i = _mm_set1_epi8(SPACE as i8);
                let vspace_delta: __m128i = _mm_set1_epi8((PLUS_BYTE - SPACE) as i8);
                let mut mapped_buf: MaybeUninit<[u8; 16]> = MaybeUninit::uninit();
                let mapped_ptr: *mut u8 = mapped_buf.as_mut_ptr().cast::<u8>();
                while idx + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(src.add(idx).cast::<__m128i>());
                    let is_alpha: __m128i =
                        _mm_cmpgt_epi8(va_lim, _mm_sub_epi8(_mm_or_si128(v, v20), va_bias));
                    let is_digit: __m128i = _mm_cmpgt_epi8(v0_lim, _mm_sub_epi8(v, v0_bias));
                    let is_dash_dot: __m128i =
                        _mm_cmpgt_epi8(vdash_lim, _mm_sub_epi8(v, vdash_bias));
                    let is_punct: __m128i =
                        _mm_or_si128(_mm_cmpeq_epi8(v, vunder), _mm_cmpeq_epi8(v, vtilde));
                    let is_space: __m128i = _mm_cmpeq_epi8(v, vspace);
                    let ok: __m128i = _mm_or_si128(
                        _mm_or_si128(is_alpha, is_digit),
                        _mm_or_si128(_mm_or_si128(is_dash_dot, is_punct), is_space),
                    );
                    let mapped: __m128i = _mm_add_epi8(v, _mm_and_si128(is_space, vspace_delta));
                    _mm_storeu_si128(p.cast::<__m128i>(), mapped);
                    let ok_mask: u32 = _mm_movemask_epi8(ok) as u32;
                    let mut bad_mask: u32 = (!ok_mask) & 0xFFFF;
                    if bad_mask == 0 {
                        p = p.add(16);
                        idx += 16;
                        continue;
                    }
                    _mm_storeu_si128(mapped_ptr.cast::<__m128i>(), mapped);
                    let first_lane: usize = bad_mask.trailing_zeros() as usize;
                    bad_mask &= bad_mask - 1;
                    p = p.add(first_lane);
                    let first_byte: u8 = *src.add(idx + first_lane);
                    let first_hex: [u8; 2] = *HEX_UPPER_PAIRS.get_unchecked(first_byte as usize);
                    *p = PERCENT_BYTE;
                    *p.add(1) = first_hex[0];
                    *p.add(2) = first_hex[1];
                    p = p.add(3);
                    let mut last: usize = first_lane + 1;
                    while bad_mask != 0 {
                        let lane: usize = bad_mask.trailing_zeros() as usize;
                        bad_mask &= bad_mask - 1;
                        let clean_len: usize = lane - last;
                        if clean_len > 0 {
                            Self::copy_short_le16(mapped_ptr.add(last), p, clean_len);
                            p = p.add(clean_len);
                        }
                        let byte: u8 = *src.add(idx + lane);
                        let hex: [u8; 2] = *HEX_UPPER_PAIRS.get_unchecked(byte as usize);
                        *p = PERCENT_BYTE;
                        *p.add(1) = hex[0];
                        *p.add(2) = hex[1];
                        p = p.add(3);
                        last = lane + 1;
                    }
                    if last < 16 {
                        let tail_len: usize = 16 - last;
                        Self::copy_short_le16(mapped_ptr.add(last), p, tail_len);
                        p = p.add(tail_len);
                    }
                    idx += 16;
                }
            }
            while idx + 4 <= len {
                let b0: u8 = *src.add(idx);
                let b1: u8 = *src.add(idx + 1);
                let b2: u8 = *src.add(idx + 2);
                let b3: u8 = *src.add(idx + 3);
                let m0: u8 = *FORM_ENCODE_LUT.get_unchecked(b0 as usize);
                let m1: u8 = *FORM_ENCODE_LUT.get_unchecked(b1 as usize);
                let m2: u8 = *FORM_ENCODE_LUT.get_unchecked(b2 as usize);
                let m3: u8 = *FORM_ENCODE_LUT.get_unchecked(b3 as usize);
                if (m0 != 0) & (m1 != 0) & (m2 != 0) & (m3 != 0) {
                    write_unaligned(p.cast::<u32>(), u32::from_ne_bytes([m0, m1, m2, m3]));
                    p = p.add(4);
                } else {
                    p = Self::write_encoded_byte_raw(p, b0, m0);
                    p = Self::write_encoded_byte_raw(p, b1, m1);
                    p = Self::write_encoded_byte_raw(p, b2, m2);
                    p = Self::write_encoded_byte_raw(p, b3, m3);
                }
                idx += 4;
            }
            while idx < len {
                let byte: u8 = *src.add(idx);
                let mapped: u8 = *FORM_ENCODE_LUT.get_unchecked(byte as usize);
                p = Self::write_encoded_byte_raw(p, byte, mapped);
                idx += 1;
            }
            p.offset_from(dst) as usize
        }
    }

    /// Computes additional bytes beyond `bytes.len()` required by `%XX` escapes and whether any space occurs.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    ///
    /// # Returns
    ///
    /// - `(usize, bool)` - `(extra_bytes_for_escapes, contains_space)`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn encoded_extra_len_and_space(bytes: &[u8]) -> (usize, bool) {
        let mut extra: usize = 0;
        let mut has_space: bool = false;
        let mut idx: usize = 0;
        let len: usize = bytes.len();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let src: *const u8 = bytes.as_ptr();
            unsafe {
                let hi_tbl: uint8x16_t = vld1q_u8(FORM_NIBBLE_HI.as_ptr());
                let lo_tbl: uint8x16_t = vld1q_u8(FORM_NIBBLE_LO.as_ptr());
                let mask0f: uint8x16_t = vdupq_n_u8(0x0F);
                let vspace: uint8x16_t = vdupq_n_u8(SPACE);
                let v_one: uint8x16_t = vdupq_n_u8(1);
                let v_zero: uint8x16_t = vdupq_n_u8(0);
                let mut sp_acc: uint8x16_t = v_zero;
                while idx + 64 <= len {
                    let batch_end: usize = (idx + 255 * 64).min(len - 63);
                    let mut a0: uint8x16_t = v_zero;
                    let mut a1: uint8x16_t = v_zero;
                    let mut a2: uint8x16_t = v_zero;
                    let mut a3: uint8x16_t = v_zero;
                    while idx < batch_end {
                        let v0: uint8x16_t = vld1q_u8(src.add(idx));
                        let v1: uint8x16_t = vld1q_u8(src.add(idx + 16));
                        let v2: uint8x16_t = vld1q_u8(src.add(idx + 32));
                        let v3: uint8x16_t = vld1q_u8(src.add(idx + 48));
                        let ok0: uint8x16_t = vtstq_u8(
                            vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v0)),
                            vqtbl1q_u8(lo_tbl, vandq_u8(v0, mask0f)),
                        );
                        let ok1: uint8x16_t = vtstq_u8(
                            vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v1)),
                            vqtbl1q_u8(lo_tbl, vandq_u8(v1, mask0f)),
                        );
                        let ok2: uint8x16_t = vtstq_u8(
                            vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v2)),
                            vqtbl1q_u8(lo_tbl, vandq_u8(v2, mask0f)),
                        );
                        let ok3: uint8x16_t = vtstq_u8(
                            vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v3)),
                            vqtbl1q_u8(lo_tbl, vandq_u8(v3, mask0f)),
                        );
                        a0 = vaddq_u8(a0, vbicq_u8(v_one, ok0));
                        a1 = vaddq_u8(a1, vbicq_u8(v_one, ok1));
                        a2 = vaddq_u8(a2, vbicq_u8(v_one, ok2));
                        a3 = vaddq_u8(a3, vbicq_u8(v_one, ok3));
                        let sp01: uint8x16_t = vorrq_u8(vceqq_u8(v0, vspace), vceqq_u8(v1, vspace));
                        let sp23: uint8x16_t = vorrq_u8(vceqq_u8(v2, vspace), vceqq_u8(v3, vspace));
                        sp_acc = vorrq_u8(sp_acc, vorrq_u8(sp01, sp23));
                        idx += 64;
                    }
                    let bad_cnt: usize = usize::from(vaddlvq_u8(a0))
                        + usize::from(vaddlvq_u8(a1))
                        + usize::from(vaddlvq_u8(a2))
                        + usize::from(vaddlvq_u8(a3));
                    extra += bad_cnt * 2;
                }
                let mut tail_acc: uint8x16_t = v_zero;
                while idx + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(src.add(idx));
                    let ok: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v, mask0f)),
                    );
                    tail_acc = vaddq_u8(tail_acc, vbicq_u8(v_one, ok));
                    sp_acc = vorrq_u8(sp_acc, vceqq_u8(v, vspace));
                    idx += 16;
                }
                extra += usize::from(vaddlvq_u8(tail_acc)) * 2;
                has_space |= vmaxvq_u8(sp_acc) != 0;
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            let src: *const u8 = bytes.as_ptr();
            unsafe {
                let v20: __m128i = _mm_set1_epi8(0x20);
                let va_bias: __m128i = _mm_set1_epi8(b'a'.wrapping_add(128) as i8);
                let va_lim: __m128i = _mm_set1_epi8(-102);
                let v0_bias: __m128i = _mm_set1_epi8(ASCII_ZERO_BYTE.wrapping_add(128) as i8);
                let v0_lim: __m128i = _mm_set1_epi8(-118);
                let vdash_bias: __m128i = _mm_set1_epi8(UNRESERVED_DASH.wrapping_add(128) as i8);
                let vdash_lim: __m128i = _mm_set1_epi8(-126);
                let vunder: __m128i = _mm_set1_epi8(UNRESERVED_UNDERSCORE as i8);
                let vtilde: __m128i = _mm_set1_epi8(UNRESERVED_TILDE as i8);
                let vspace: __m128i = _mm_set1_epi8(SPACE as i8);
                let mut sp_mask: i32 = 0;
                while idx + 16 <= len {
                    let v: __m128i = _mm_loadu_si128(src.add(idx).cast::<__m128i>());
                    let is_alpha: __m128i =
                        _mm_cmpgt_epi8(va_lim, _mm_sub_epi8(_mm_or_si128(v, v20), va_bias));
                    let is_digit: __m128i = _mm_cmpgt_epi8(v0_lim, _mm_sub_epi8(v, v0_bias));
                    let is_dash_dot: __m128i =
                        _mm_cmpgt_epi8(vdash_lim, _mm_sub_epi8(v, vdash_bias));
                    let is_punct: __m128i =
                        _mm_or_si128(_mm_cmpeq_epi8(v, vunder), _mm_cmpeq_epi8(v, vtilde));
                    let is_space: __m128i = _mm_cmpeq_epi8(v, vspace);
                    sp_mask |= _mm_movemask_epi8(is_space);
                    let ok: __m128i = _mm_or_si128(
                        _mm_or_si128(is_alpha, is_digit),
                        _mm_or_si128(_mm_or_si128(is_dash_dot, is_punct), is_space),
                    );
                    let bad_bits: u32 = (!(_mm_movemask_epi8(ok) as u32)) & 0xFFFF;
                    extra += (bad_bits.count_ones() as usize) * 2;
                    idx += 16;
                }
                has_space |= sp_mask != 0;
            }
        }
        while idx < len {
            let byte: u8 = bytes[idx];
            if FORM_ENCODE_LUT[byte as usize] == 0 {
                extra += 2;
            } else if byte == SPACE {
                has_space = true;
            }
            idx += 1;
        }
        (extra, has_space)
    }

    /// Copies `bytes` directly to `dst` mapping `' ' -> '+'` using hoisted NEON classification tables.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    /// - `*mut u8` - Destination pointer with at least `bytes.len()` writable bytes.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(hi_tbl, lo_tbl, mask0f, vspace, vplus)` vectors.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff every byte encoded 1-to-1 into `dst[..bytes.len()]`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) unsafe fn copy_form_1to1_raw_neon_hoisted(
        bytes: &[u8],
        dst: *mut u8,
        consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
    ) -> bool {
        let len: usize = bytes.len();
        let src: *const u8 = bytes.as_ptr();
        if len >= 16 {
            let (hi_tbl, lo_tbl, mask0f, vspace, vplus): (
                uint8x16_t,
                uint8x16_t,
                uint8x16_t,
                uint8x16_t,
                uint8x16_t,
            ) = consts;
            unsafe {
                let mut all_ok: uint8x16_t = vdupq_n_u8(0xFF);
                let mut idx: usize = 0;
                while idx + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(src.add(idx));
                    let ok: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v, mask0f)),
                    );
                    let mapped: uint8x16_t = vbslq_u8(vceqq_u8(v, vspace), vplus, v);
                    vst1q_u8(dst.add(idx), mapped);
                    all_ok = vandq_u8(all_ok, ok);
                    idx += 16;
                }
                if idx < len {
                    let tail: usize = len - 16;
                    let v: uint8x16_t = vld1q_u8(src.add(tail));
                    let ok: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v, mask0f)),
                    );
                    let mapped: uint8x16_t = vbslq_u8(vceqq_u8(v, vspace), vplus, v);
                    vst1q_u8(dst.add(tail), mapped);
                    all_ok = vandq_u8(all_ok, ok);
                }
                return vminvq_u8(all_ok) != 0;
            }
        }
        let mut idx: usize = 0;
        let mut ok_mask: u8 = 1;
        unsafe {
            while idx + 4 <= len {
                let m0: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx) as usize);
                let m1: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx + 1) as usize);
                let m2: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx + 2) as usize);
                let m3: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx + 3) as usize);
                ok_mask &= u8::from((m0 != 0) & (m1 != 0) & (m2 != 0) & (m3 != 0));
                write_unaligned(
                    dst.add(idx).cast::<u32>(),
                    u32::from_ne_bytes([m0, m1, m2, m3]),
                );
                idx += 4;
            }
            while idx < len {
                let m: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx) as usize);
                ok_mask &= u8::from(m != 0);
                *dst.add(idx) = m;
                idx += 1;
            }
        }
        ok_mask != 0
    }

    /// Copies `bytes` directly to `dst` mapping `' ' -> '+'` while verifying no byte requires `%XX` escaping.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw input bytes.
    /// - `*mut u8` - Destination pointer with at least `bytes.len()` writable bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff every byte encoded 1-to-1 into `dst[..bytes.len()]`.
    #[inline]
    pub(crate) unsafe fn copy_form_1to1_raw(bytes: &[u8], dst: *mut u8) -> bool {
        let len: usize = bytes.len();
        let src: *const u8 = bytes.as_ptr();
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        if len >= 16 {
            unsafe {
                let hi_tbl: uint8x16_t = vld1q_u8(FORM_NIBBLE_HI.as_ptr());
                let lo_tbl: uint8x16_t = vld1q_u8(FORM_NIBBLE_LO.as_ptr());
                let mask0f: uint8x16_t = vdupq_n_u8(0x0F);
                let vspace: uint8x16_t = vdupq_n_u8(SPACE);
                let vplus: uint8x16_t = vdupq_n_u8(PLUS_BYTE);
                let mut all_ok: uint8x16_t = vdupq_n_u8(0xFF);
                let mut idx: usize = 0;
                while idx + 16 <= len {
                    let v: uint8x16_t = vld1q_u8(src.add(idx));
                    let ok: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v, mask0f)),
                    );
                    let mapped: uint8x16_t = vbslq_u8(vceqq_u8(v, vspace), vplus, v);
                    vst1q_u8(dst.add(idx), mapped);
                    all_ok = vandq_u8(all_ok, ok);
                    idx += 16;
                }
                if idx < len {
                    let tail: usize = len - 16;
                    let v: uint8x16_t = vld1q_u8(src.add(tail));
                    let ok: uint8x16_t = vtstq_u8(
                        vqtbl1q_u8(hi_tbl, vshrq_n_u8::<4>(v)),
                        vqtbl1q_u8(lo_tbl, vandq_u8(v, mask0f)),
                    );
                    let mapped: uint8x16_t = vbslq_u8(vceqq_u8(v, vspace), vplus, v);
                    vst1q_u8(dst.add(tail), mapped);
                    all_ok = vandq_u8(all_ok, ok);
                }
                return vminvq_u8(all_ok) != 0;
            }
        }
        let mut idx: usize = 0;
        let mut ok_mask: u8 = 1;
        unsafe {
            while idx + 4 <= len {
                let m0: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx) as usize);
                let m1: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx + 1) as usize);
                let m2: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx + 2) as usize);
                let m3: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx + 3) as usize);
                ok_mask &= u8::from((m0 != 0) & (m1 != 0) & (m2 != 0) & (m3 != 0));
                write_unaligned(
                    dst.add(idx).cast::<u32>(),
                    u32::from_ne_bytes([m0, m1, m2, m3]),
                );
                idx += 4;
            }
            while idx < len {
                let m: u8 = *FORM_ENCODE_LUT.get_unchecked(*src.add(idx) as usize);
                ok_mask &= u8::from(m != 0);
                *dst.add(idx) = m;
                idx += 1;
            }
        }
        ok_mask != 0
    }

    /// Formats an `i64` in ASCII decimal into an uninitialized stack buffer and returns the formatted slice.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed integer to format.
    /// - `&mut [MaybeUninit<u8>; 20]` - Uninitialized stack scratch buffer.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Formatted ASCII slice inside `buf`.
    #[inline]
    pub(crate) fn format_i64_uninit(value: i64, buf: &mut [MaybeUninit<u8>; 20]) -> &[u8] {
        let negative: bool = value < 0;
        let mut abs: u64 = value.unsigned_abs();
        let base: *mut u8 = buf.as_mut_ptr().cast::<u8>();
        let pairs: *const u8 = DIGIT_PAIRS.as_ptr();
        let mut pos: usize = 20;
        unsafe {
            while abs >= 100 {
                let rem: usize = (abs % 100) as usize * 2;
                abs /= 100;
                pos -= 2;
                *base.add(pos) = *pairs.add(rem);
                *base.add(pos + 1) = *pairs.add(rem + 1);
            }
            if abs >= 10 {
                let rem: usize = (abs as usize) * 2;
                pos -= 2;
                *base.add(pos) = *pairs.add(rem);
                *base.add(pos + 1) = *pairs.add(rem + 1);
            } else {
                pos -= 1;
                *base.add(pos) = ASCII_ZERO_BYTE + abs as u8;
            }
            if negative {
                pos -= 1;
                *base.add(pos) = ASCII_MINUS_BYTE;
            }
            slice::from_raw_parts(base.add(pos).cast_const(), 20 - pos)
        }
    }

    /// Formats a `usize` in ASCII decimal into an uninitialized stack buffer.
    ///
    /// # Arguments
    ///
    /// - `usize` - Unsigned integer to format.
    /// - `&mut [MaybeUninit<u8>; 20]` - Uninitialized stack scratch buffer.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Formatted ASCII slice inside `buf`.
    #[inline]
    pub(crate) fn format_usize_uninit(mut value: usize, buf: &mut [MaybeUninit<u8>; 20]) -> &[u8] {
        let base: *mut u8 = buf.as_mut_ptr().cast::<u8>();
        let pairs: *const u8 = DIGIT_PAIRS.as_ptr();
        let mut pos: usize = 20;
        unsafe {
            while value >= 100 {
                let rem: usize = (value % 100) * 2;
                value /= 100;
                pos -= 2;
                write_unaligned(
                    base.add(pos).cast::<u16>(),
                    read_unaligned(pairs.add(rem).cast::<u16>()),
                );
            }
            if value >= 10 {
                let rem: usize = value * 2;
                pos -= 2;
                write_unaligned(
                    base.add(pos).cast::<u16>(),
                    read_unaligned(pairs.add(rem).cast::<u16>()),
                );
            } else {
                pos -= 1;
                *base.add(pos) = ASCII_ZERO_BYTE + value as u8;
            }
            slice::from_raw_parts(base.add(pos), 20 - pos)
        }
    }

    /// Return whether a byte may appear in a form body unescaped.
    ///
    /// # Arguments
    ///
    /// - `u8` - the byte to classify.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the byte needs no percent-escaping.
    #[inline]
    pub fn is_unreserved(byte: u8) -> bool {
        UNRESERVED_LUT[byte as usize]
    }

    /// Build the bracketed key Stripe uses for one metadata entry.
    ///
    /// # Arguments
    ///
    /// - `&str` - the bare metadata key such as `order_id`.
    ///
    /// # Returns
    ///
    /// - `String` - the full parameter name `metadata[order_id]`.
    #[inline]
    pub fn metadata_key(key: &str) -> String {
        let key_bytes: &[u8] = key.as_bytes();
        let prefix_len: usize = METADATA_PREFIX.len();
        let total: usize = prefix_len + 1 + key_bytes.len() + 1;
        let mut out: Vec<u8> = Vec::with_capacity(total);
        let dst: *mut u8 = out.as_mut_ptr();
        // SAFETY: `out` has capacity `total` and all written bytes form valid UTF-8.
        unsafe {
            copy_nonoverlapping(METADATA_PREFIX.as_ptr(), dst, prefix_len);
            *dst.add(prefix_len) = FORM_OPEN_BRACKET as u8;
            copy_nonoverlapping(key_bytes.as_ptr(), dst.add(prefix_len + 1), key_bytes.len());
            *dst.add(total - 1) = FORM_CLOSE_BRACKET as u8;
            out.set_len(total);
            String::from_utf8_unchecked(out)
        }
    }

    /// Wraps an owned metadata key into `metadata[<key>]`, reusing its heap buffer when possible.
    ///
    /// # Arguments
    ///
    /// - `String` - Bare owned metadata key.
    ///
    /// # Returns
    ///
    /// - `String` - Bracketed metadata parameter name.
    #[inline]
    pub(crate) fn metadata_key_owned(key: String) -> String {
        let mut buf: Vec<u8> = key.into_bytes();
        let old_len: usize = buf.len();
        let prefix_len: usize = METADATA_PREFIX.len();
        let total: usize = prefix_len + 1 + old_len + 1;
        buf.reserve_exact(prefix_len + 2);
        let ptr_buf: *mut u8 = buf.as_mut_ptr();
        // SAFETY: `buf` has capacity `>= total`, `ptr::copy` supports overlap, and result is valid UTF-8.
        unsafe {
            copy(ptr_buf, ptr_buf.add(prefix_len + 1), old_len);
            copy_nonoverlapping(METADATA_PREFIX.as_ptr(), ptr_buf, prefix_len);
            *ptr_buf.add(prefix_len) = FORM_OPEN_BRACKET as u8;
            *ptr_buf.add(total - 1) = FORM_CLOSE_BRACKET as u8;
            buf.set_len(total);
            String::from_utf8_unchecked(buf)
        }
    }

    /// Build the bracketed key Stripe uses for one `expand[]` entry.
    ///
    /// # Arguments
    ///
    /// - `usize` - the field's position in the expand list.
    ///
    /// # Returns
    ///
    /// - `String` - the full parameter name `expand[0]`.
    #[inline]
    pub fn expand_key(index: usize) -> String {
        let pairs: *const u8 = DIGIT_PAIRS.as_ptr();
        if index < 100 {
            let two_digits: bool = index >= 10;
            let total: usize = 9 + usize::from(two_digits);
            let mut out: Vec<u8> = Vec::with_capacity(total);
            let dst: *mut u8 = out.as_mut_ptr();
            // SAFETY: `out` has capacity `total` (9 or 10) and all written bytes are pure ASCII.
            unsafe {
                copy_nonoverlapping(EXPAND_PREFIX_OPEN.as_ptr(), dst, 7);
                if two_digits {
                    write_unaligned(
                        dst.add(7).cast::<u16>(),
                        read_unaligned(pairs.add(index * 2).cast::<u16>()),
                    );
                    *dst.add(9) = FORM_CLOSE_BRACKET as u8;
                } else {
                    *dst.add(7) = ASCII_ZERO_BYTE + index as u8;
                    *dst.add(8) = FORM_CLOSE_BRACKET as u8;
                }
                out.set_len(total);
                return String::from_utf8_unchecked(out);
            }
        }
        if index < 10_000 {
            let four_digits: bool = index >= 1_000;
            let total: usize = 11 + usize::from(four_digits);
            let hi: usize = index / 100;
            let lo: usize = (index % 100) * 2;
            let mut out: Vec<u8> = Vec::with_capacity(total);
            let dst: *mut u8 = out.as_mut_ptr();
            // SAFETY: `out` has capacity `total` (11 or 12) and all written bytes are pure ASCII.
            unsafe {
                copy_nonoverlapping(EXPAND_PREFIX_OPEN.as_ptr(), dst, 7);
                if four_digits {
                    write_unaligned(
                        dst.add(7).cast::<u16>(),
                        read_unaligned(pairs.add(hi * 2).cast::<u16>()),
                    );
                    write_unaligned(
                        dst.add(9).cast::<u16>(),
                        read_unaligned(pairs.add(lo).cast::<u16>()),
                    );
                    *dst.add(11) = FORM_CLOSE_BRACKET as u8;
                } else {
                    *dst.add(7) = ASCII_ZERO_BYTE + hi as u8;
                    write_unaligned(
                        dst.add(8).cast::<u16>(),
                        read_unaligned(pairs.add(lo).cast::<u16>()),
                    );
                    *dst.add(10) = FORM_CLOSE_BRACKET as u8;
                }
                out.set_len(total);
                return String::from_utf8_unchecked(out);
            }
        }
        let mut digit_buf: [MaybeUninit<u8>; 20] = [MaybeUninit::uninit(); 20];
        let digits: &[u8] = Self::format_usize_uninit(index, &mut digit_buf);
        let dlen: usize = digits.len();
        let total: usize = 8 + dlen;
        let mut out: Vec<u8> = Vec::with_capacity(total);
        let dst: *mut u8 = out.as_mut_ptr();
        // SAFETY: `out` has capacity `total` and all written bytes are pure ASCII.
        unsafe {
            copy_nonoverlapping(EXPAND_PREFIX_OPEN.as_ptr(), dst, 7);
            copy_nonoverlapping(digits.as_ptr(), dst.add(7), dlen);
            *dst.add(7 + dlen) = FORM_CLOSE_BRACKET as u8;
            out.set_len(total);
            String::from_utf8_unchecked(out)
        }
    }
}

/// Default empty construction for [`FormParams`].
impl Default for FormParams {
    /// Returns an empty `FormParams` instance with zero heap allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty parameter builder.
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

/// Clone implementation preserving inline vs heap representation for [`FormParams`].
impl Clone for FormParams {
    /// Clones all stored fields directly without redundant duplicate-key scans or inline-to-heap spills.
    ///
    /// # Returns
    ///
    /// - `Self` - Cloned parameter builder.
    fn clone(&self) -> Self {
        if !self.get_heap().is_empty() {
            return Self {
                inline_len: 0,
                inline: [const { MaybeUninit::uninit() }; FORM_INLINE_CAP],
                heap: self.get_heap().clone(),
            };
        }
        let count: usize = self.get_inline_len() as usize;
        let mut copy: Self = Self::new();
        let mut idx: usize = 0;
        while idx < count {
            let field: &FormField = unsafe { self.get_inline()[idx].assume_init_ref() };
            copy.get_mut_inline()[idx].write(FormField::new(
                field.get_key().clone(),
                field.get_value().clone(),
            ));
            idx += 1;
            copy.set_inline_len(idx as u8);
        }
        copy
    }
}

/// Debug formatting for [`FormParams`].
impl fmt::Debug for FormParams {
    /// Formats `FormParams` with its ordered `fields` slice.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("FormParams")
            .field("fields", &self.get_fields())
            .finish()
    }
}

/// Equality comparison over active fields for [`FormParams`].
impl PartialEq for FormParams {
    /// Compares two `FormParams` builders by their ordered field slices.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other `FormParams` instance.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when both contain identical ordered fields.
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.get_fields() == other.get_fields()
    }
}

/// Total equality marker for [`FormParams`].
impl Eq for FormParams {}

/// Drop implementation releasing initialized inline `FormField` values.
impl Drop for FormParams {
    /// Drops any initialized inline `FormField` entries when `heap` was not used.
    #[inline]
    fn drop(&mut self) {
        let count: usize = self.get_inline_len() as usize;
        self.set_inline_len(0);
        let mut idx: usize = 0;
        while idx < count {
            unsafe {
                ptr::drop_in_place(self.get_mut_inline()[idx].as_mut_ptr());
            }
            idx += 1;
        }
    }
}

/// Inherent implementation of [`FormParams`].
impl FormParams {
    /// Build an empty parameter set with zero heap allocation.
    ///
    /// # Returns
    ///
    /// - `Self` - a builder with no fields.
    #[inline]
    pub const fn new() -> Self {
        Self {
            inline_len: 0,
            inline: [const { MaybeUninit::uninit() }; FORM_INLINE_CAP],
            heap: Vec::new(),
        }
    }

    /// Returns the number of initialized inline slots.
    ///
    /// # Returns
    ///
    /// - `u8` - Inline element count (`0..=8`).
    #[inline(always)]
    fn get_inline_len(&self) -> u8 {
        self.inline_len
    }

    /// Sets the number of initialized inline slots.
    ///
    /// # Arguments
    ///
    /// - `u8` - Updated inline count.
    #[inline(always)]
    fn set_inline_len(&mut self, len: u8) {
        self.inline_len = len;
    }

    /// Returns a shared reference to the inline array.
    ///
    /// # Returns
    ///
    /// - `&[MaybeUninit<FormField>; FORM_INLINE_CAP]` - Inline buffer reference.
    #[inline(always)]
    fn get_inline(&self) -> &[MaybeUninit<FormField>; FORM_INLINE_CAP] {
        &self.inline
    }

    /// Returns a mutable reference to the inline array.
    ///
    /// # Returns
    ///
    /// - `&mut [MaybeUninit<FormField>; FORM_INLINE_CAP]` - Mutable inline buffer reference.
    #[inline(always)]
    fn get_mut_inline(&mut self) -> &mut [MaybeUninit<FormField>; FORM_INLINE_CAP] {
        &mut self.inline
    }

    /// Returns a shared reference to the spill vector.
    ///
    /// # Returns
    ///
    /// - `&Vec<FormField>` - Heap vector reference.
    #[inline(always)]
    fn get_heap(&self) -> &Vec<FormField> {
        &self.heap
    }

    /// Returns a mutable reference to the spill vector.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<FormField>` - Mutable heap vector reference.
    #[inline(always)]
    fn get_mut_heap(&mut self) -> &mut Vec<FormField> {
        &mut self.heap
    }

    /// Return the fields in insertion order.
    ///
    /// # Returns
    ///
    /// - `&[FormField]` - the fields, in insertion order.
    #[inline]
    pub fn get_fields(&self) -> &[FormField] {
        if !self.get_heap().is_empty() {
            return self.get_heap().as_slice();
        }
        unsafe {
            slice::from_raw_parts(
                self.get_inline().as_ptr().cast::<FormField>(),
                self.get_inline_len() as usize,
            )
        }
    }

    /// Return the number of fields in the builder.
    ///
    /// # Returns
    ///
    /// - `usize` - the field count.
    #[inline]
    pub fn len(&self) -> usize {
        self.get_fields().len()
    }

    /// Return whether the builder holds no fields.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when there is nothing to encode.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Add a field, replacing any existing field with the same key.
    ///
    /// # Arguments
    ///
    /// - `String` - the bracketed parameter name.
    /// - `String` - the field's value.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - the builder with the field added or replaced.
    #[inline]
    pub fn set(&mut self, key: String, value: String) -> &mut Self {
        if !self.get_heap().is_empty() {
            for field in self.get_mut_heap().iter_mut() {
                if *field.get_key() == key {
                    field.value = value;
                    return self;
                }
            }
            self.get_mut_heap().push(FormField::new(key, value));
            return self;
        }
        let inline_count: usize = self.get_inline_len() as usize;
        let mut idx: usize = 0;
        while idx < inline_count {
            let existing: &mut FormField = unsafe { self.get_mut_inline()[idx].assume_init_mut() };
            if *existing.get_key() == key {
                existing.value = value;
                return self;
            }
            idx += 1;
        }
        if inline_count < FORM_INLINE_CAP {
            self.get_mut_inline()[inline_count].write(FormField::new(key, value));
            self.set_inline_len((inline_count + 1) as u8);
            return self;
        }
        self.spill_to_heap_and_push(key, value);
        self
    }

    /// Moves all inline fields to heap storage and appends the next distinct field.
    ///
    /// # Arguments
    ///
    /// - `String` - Next parameter key.
    /// - `String` - Next parameter value.
    #[cold]
    #[inline(never)]
    fn spill_to_heap_and_push(&mut self, key: String, value: String) {
        self.set_inline_len(0);
        let mut spilled: Vec<FormField> = Vec::with_capacity(FORM_INLINE_CAP * 2);
        let mut idx: usize = 0;
        while idx < FORM_INLINE_CAP {
            // SAFETY: Caller only invokes spill when all `FORM_INLINE_CAP` slots are initialized.
            let item: FormField = unsafe { self.get_inline()[idx].assume_init_read() };
            spilled.push(item);
            idx += 1;
        }
        spilled.push(FormField::new(key, value));
        *self.get_mut_heap() = spilled;
    }

    /// Constructs the metadata key limit error on the cold path.
    ///
    /// # Returns
    ///
    /// - `StripeError` - Malformed metadata key error.
    #[cold]
    #[inline(never)]
    fn metadata_key_err() -> StripeError {
        StripeError::Malformed(String::from(METADATA_KEY_LIMIT_MESSAGE))
    }

    /// Constructs the metadata value limit error on the cold path.
    ///
    /// # Returns
    ///
    /// - `StripeError` - Malformed metadata value error.
    #[cold]
    #[inline(never)]
    fn metadata_value_err() -> StripeError {
        StripeError::Malformed(String::from(METADATA_VALUE_LIMIT_MESSAGE))
    }

    /// Add a field and return the builder by value.
    ///
    /// # Arguments
    ///
    /// - `String` - the bracketed parameter name.
    /// - `String` - the field's value.
    ///
    /// # Returns
    ///
    /// - `Self` - the builder with the field added or replaced.
    #[inline]
    pub fn with(mut self, key: String, value: String) -> Self {
        self.set(key, value);
        self
    }

    /// Add a nested metadata entry using Stripe's bracket notation.
    ///
    /// # Arguments
    ///
    /// - `String` - the metadata key.
    /// - `String` - the metadata value.
    ///
    /// # Returns
    ///
    /// - `Result<Self, StripeError>` - the builder, or the validation error.
    #[inline]
    pub fn with_metadata(mut self, key: String, value: String) -> Result<Self, StripeError> {
        if key.is_empty()
            || (key.len() > METADATA_KEY_MAX_CHARS && key.chars().count() > METADATA_KEY_MAX_CHARS)
        {
            return Err(Self::metadata_key_err());
        }
        if value.len() > METADATA_VALUE_MAX_CHARS
            && value.chars().count() > METADATA_VALUE_MAX_CHARS
        {
            return Err(Self::metadata_value_err());
        }
        let full_key: String = FormField::metadata_key_owned(key);
        self.set(full_key, value);
        Ok(self)
    }

    /// Packs the first up to 8 bytes of `key` into a big-endian `u64` prefix for single-instruction comparison.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Field key bytes.
    ///
    /// # Returns
    ///
    /// - `u64` - Big-endian prefix word padded with trailing zeros.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn key_prefix_u64_be(key: &[u8]) -> u64 {
        let len: usize = key.len();
        if len >= 8 {
            return u64::from_be(unsafe { read_unaligned(key.as_ptr().cast::<u64>()) });
        }
        let mut buf: [u8; 8] = [0u8; 8];
        unsafe {
            copy_nonoverlapping(key.as_ptr(), buf.as_mut_ptr(), len);
        }
        u64::from_be_bytes(buf)
    }

    /// Computes sorted field index order in `order[..fields.len()]` using pre-extracted big-endian `u64` key prefixes.
    ///
    /// # Arguments
    ///
    /// - `&[FormField]` - Unsorted slice of at most `STACK_SORT_LIMIT` fields.
    /// - `&mut [u8; STACK_SORT_LIMIT]` - Output buffer receiving sorted field indices.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn sort_field_order_stack(fields: &[FormField], order: &mut [u8; STACK_SORT_LIMIT]) {
        let count: usize = fields.len();
        let mut entries: [(u64, u8); STACK_SORT_LIMIT] = [(0u64, 0u8); STACK_SORT_LIMIT];
        let mut k: usize = 0;
        while k < count {
            entries[k] = (
                Self::key_prefix_u64_be(unsafe { fields.get_unchecked(k) }.get_key().as_bytes()),
                k as u8,
            );
            k += 1;
        }
        let mut i: usize = 1;
        while i < count {
            let cur: (u64, u8) = entries[i];
            let cur_key: &[u8] = unsafe { fields.get_unchecked(cur.1 as usize) }
                .get_key()
                .as_bytes();
            let mut j: usize = i;
            while j > 0 {
                let prev: (u64, u8) = entries[j - 1];
                let gt: bool = if prev.0 != cur.0 {
                    prev.0 > cur.0
                } else {
                    unsafe { fields.get_unchecked(prev.1 as usize) }
                        .get_key()
                        .as_bytes()
                        > cur_key
                };
                if !gt {
                    break;
                }
                entries[j] = prev;
                j -= 1;
            }
            entries[j] = cur;
            i += 1;
        }
        let mut out_i: usize = 0;
        while out_i < count {
            order[out_i] = entries[out_i].1;
            out_i += 1;
        }
    }

    /// Encodes one `key=value` pair directly at `dst` and returns bytes written.
    ///
    /// # Arguments
    ///
    /// - `&FormField` - Field to encode.
    /// - `*mut u8` - Writable destination pointer with room for `(key.len() + value.len()) * 3 + 1` bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII bytes written.
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[inline]
    unsafe fn write_encoded_field_raw(field: &FormField, dst: *mut u8) -> usize {
        // SAFETY: Caller guarantees sufficient writable capacity at `dst`.
        unsafe {
            let k_len: usize = FormField::percent_encode_raw(field.get_key().as_bytes(), dst);
            *dst.add(k_len) = FORM_KEY_VALUE_BYTE;
            let v_len: usize =
                FormField::percent_encode_raw(field.get_value().as_bytes(), dst.add(k_len + 1));
            k_len + 1 + v_len
        }
    }

    /// Cold fallback appending large or many-field parameter lists into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[FormField]` - Non-empty field slice.
    /// - `usize` - Raw unescaped total length (including separators).
    /// - `&mut Vec<u8>` - Cleared ASCII byte destination buffer.
    #[cold]
    #[inline(never)]
    fn encode_slow_into(fields: &[FormField], raw_len: usize, out: &mut Vec<u8>) {
        let count: usize = fields.len();
        let max_len: usize = raw_len * 3;
        out.reserve(max_len);
        let mut already_sorted: bool = true;
        let mut check_i: usize = 1;
        while check_i < count {
            if fields[check_i - 1].get_key().as_bytes() > fields[check_i].get_key().as_bytes() {
                already_sorted = false;
                break;
            }
            check_i += 1;
        }
        let base: *mut u8 = out.as_mut_ptr();
        let mut pos: usize = 0;
        unsafe {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            let neon_consts: (
                uint8x16_t,
                uint8x16_t,
                uint8x16_t,
                uint8x16_t,
                uint8x16_t,
            ) = (
                vld1q_u8(FORM_NIBBLE_HI.as_ptr()),
                vld1q_u8(FORM_NIBBLE_LO.as_ptr()),
                vdupq_n_u8(0x0F),
                vdupq_n_u8(SPACE),
                vdupq_n_u8(PLUS_BYTE),
            );
            if already_sorted {
                let mut idx: usize = 0;
                while idx < count {
                    if idx > 0 {
                        *base.add(pos) = FORM_PAIR_BYTE;
                        pos += 1;
                    }
                    let f: &FormField = fields.get_unchecked(idx);
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    {
                        let k_len: usize = FormField::percent_encode_raw_neon_hoisted(
                            f.get_key().as_bytes(),
                            base.add(pos),
                            neon_consts,
                        );
                        *base.add(pos + k_len) = FORM_KEY_VALUE_BYTE;
                        let v_len: usize = FormField::percent_encode_raw_neon_hoisted(
                            f.get_value().as_bytes(),
                            base.add(pos + k_len + 1),
                            neon_consts,
                        );
                        pos += k_len + 1 + v_len;
                    }
                    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                    {
                        pos += Self::write_encoded_field_raw(f, base.add(pos));
                    }
                    idx += 1;
                }
            } else if count <= STACK_SORT_LIMIT {
                let mut order: [u8; STACK_SORT_LIMIT] = [0u8; STACK_SORT_LIMIT];
                Self::sort_field_order_stack(fields, &mut order);
                let mut idx: usize = 0;
                while idx < count {
                    if idx > 0 {
                        *base.add(pos) = FORM_PAIR_BYTE;
                        pos += 1;
                    }
                    let f: &FormField = fields.get_unchecked(order[idx] as usize);
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    {
                        let k_len: usize = FormField::percent_encode_raw_neon_hoisted(
                            f.get_key().as_bytes(),
                            base.add(pos),
                            neon_consts,
                        );
                        *base.add(pos + k_len) = FORM_KEY_VALUE_BYTE;
                        let v_len: usize = FormField::percent_encode_raw_neon_hoisted(
                            f.get_value().as_bytes(),
                            base.add(pos + k_len + 1),
                            neon_consts,
                        );
                        pos += k_len + 1 + v_len;
                    }
                    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                    {
                        pos += Self::write_encoded_field_raw(f, base.add(pos));
                    }
                    idx += 1;
                }
            } else {
                let mut sorted: Vec<&FormField> = fields.iter().collect();
                sorted.sort_unstable_by(|left: &&FormField, right: &&FormField| {
                    left.get_key().cmp(right.get_key())
                });
                let mut idx: usize = 0;
                while idx < count {
                    if idx > 0 {
                        *base.add(pos) = FORM_PAIR_BYTE;
                        pos += 1;
                    }
                    let f: &FormField = sorted.get_unchecked(idx);
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    {
                        let k_len: usize = FormField::percent_encode_raw_neon_hoisted(
                            f.get_key().as_bytes(),
                            base.add(pos),
                            neon_consts,
                        );
                        *base.add(pos + k_len) = FORM_KEY_VALUE_BYTE;
                        let v_len: usize = FormField::percent_encode_raw_neon_hoisted(
                            f.get_value().as_bytes(),
                            base.add(pos + k_len + 1),
                            neon_consts,
                        );
                        pos += k_len + 1 + v_len;
                    }
                    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                    {
                        pos += Self::write_encoded_field_raw(f, base.add(pos));
                    }
                    idx += 1;
                }
            }
            out.set_len(pos);
        }
    }

    /// Encodes all fields into `out`, clearing it first and reusing its existing capacity.
    ///
    /// # Arguments
    ///
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn encode_into(&self, out: &mut String) {
        out.clear();
        let fields: &[FormField] = self.get_fields();
        let count: usize = fields.len();
        if count == 0 {
            return;
        }
        let mut raw_kv_len: usize = 0;
        let mut idx: usize = 0;
        while idx < count {
            raw_kv_len += fields[idx].get_key().len() + fields[idx].get_value().len();
            idx += 1;
        }
        let sep_bytes: usize = count * 2 - 1;
        let max_len: usize = raw_kv_len * 3 + sep_bytes;
        // SAFETY: Only valid ASCII percent-encoded bytes are written into `buf`.
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        if count <= STACK_SORT_LIMIT {
            buf.reserve(max_len);
            let base: *mut u8 = buf.as_mut_ptr();
            let mut pos: usize = 0;
            let mut already_sorted: bool = true;
            let mut check_i: usize = 1;
            while check_i < count {
                if fields[check_i - 1].get_key().as_bytes() > fields[check_i].get_key().as_bytes() {
                    already_sorted = false;
                    break;
                }
                check_i += 1;
            }
            // SAFETY: `buf.capacity() >= max_len` bounds all writes within `buf`.
            unsafe {
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                let neon_consts: (
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                ) = (
                    vld1q_u8(FORM_NIBBLE_HI.as_ptr()),
                    vld1q_u8(FORM_NIBBLE_LO.as_ptr()),
                    vdupq_n_u8(0x0F),
                    vdupq_n_u8(SPACE),
                    vdupq_n_u8(PLUS_BYTE),
                );
                if already_sorted {
                    let mut out_idx: usize = 0;
                    while out_idx < count {
                        if out_idx > 0 {
                            *base.add(pos) = FORM_PAIR_BYTE;
                            pos += 1;
                        }
                        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                        {
                            let f: &FormField = &fields[out_idx];
                            let k_len: usize = FormField::percent_encode_raw_neon_hoisted(
                                f.get_key().as_bytes(),
                                base.add(pos),
                                neon_consts,
                            );
                            *base.add(pos + k_len) = FORM_KEY_VALUE_BYTE;
                            let v_len: usize = FormField::percent_encode_raw_neon_hoisted(
                                f.get_value().as_bytes(),
                                base.add(pos + k_len + 1),
                                neon_consts,
                            );
                            pos += k_len + 1 + v_len;
                        }
                        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                        {
                            pos += Self::write_encoded_field_raw(&fields[out_idx], base.add(pos));
                        }
                        out_idx += 1;
                    }
                } else {
                    let mut order: [u8; STACK_SORT_LIMIT] = [0u8; STACK_SORT_LIMIT];
                    Self::sort_field_order_stack(fields, &mut order);
                    let mut out_idx: usize = 0;
                    while out_idx < count {
                        if out_idx > 0 {
                            *base.add(pos) = FORM_PAIR_BYTE;
                            pos += 1;
                        }
                        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                        {
                            let f: &FormField = &fields[order[out_idx] as usize];
                            let k_len: usize = FormField::percent_encode_raw_neon_hoisted(
                                f.get_key().as_bytes(),
                                base.add(pos),
                                neon_consts,
                            );
                            *base.add(pos + k_len) = FORM_KEY_VALUE_BYTE;
                            let v_len: usize = FormField::percent_encode_raw_neon_hoisted(
                                f.get_value().as_bytes(),
                                base.add(pos + k_len + 1),
                                neon_consts,
                            );
                            pos += k_len + 1 + v_len;
                        }
                        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                        {
                            pos += Self::write_encoded_field_raw(
                                &fields[order[out_idx] as usize],
                                base.add(pos),
                            );
                        }
                        out_idx += 1;
                    }
                }
                buf.set_len(pos);
            }
            return;
        }
        Self::encode_slow_into(fields, raw_kv_len + sep_bytes, buf);
    }

    /// Cold fallback encoding large or many-field parameter lists on the heap.
    ///
    /// # Arguments
    ///
    /// - `&[FormField]` - Non-empty field slice.
    /// - `usize` - Raw unescaped total length.
    ///
    /// # Returns
    ///
    /// - `String` - Sorted percent-encoded form body.
    #[cold]
    #[inline(never)]
    fn encode_slow(fields: &[FormField], raw_len: usize) -> String {
        let mut out: Vec<u8> = Vec::new();
        Self::encode_slow_into(fields, raw_len, &mut out);
        // SAFETY: `encode_slow_into` emits pure ASCII bytes.
        unsafe { String::from_utf8_unchecked(out) }
    }

    /// Return the body as a percent-encoded `key=value` string.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded body.
    #[inline]
    pub fn encode(&self) -> String {
        let fields: &[FormField] = self.get_fields();
        let count: usize = fields.len();
        if count == 0 {
            return String::new();
        }
        let mut raw_kv_len: usize = 0;
        let mut idx: usize = 0;
        while idx < count {
            raw_kv_len += fields[idx].get_key().len() + fields[idx].get_value().len();
            idx += 1;
        }
        let sep_bytes: usize = count * 2 - 1;
        if count <= STACK_SORT_LIMIT {
            let exact_total: usize = raw_kv_len + sep_bytes;
            let mut out: Vec<u8> = Vec::with_capacity(exact_total);
            let base: *mut u8 = out.as_mut_ptr();
            let mut pos: usize = 0;
            let mut already_sorted: bool = true;
            let mut check_i: usize = 1;
            while check_i < count {
                if fields[check_i - 1].get_key().as_bytes() > fields[check_i].get_key().as_bytes() {
                    already_sorted = false;
                    break;
                }
                check_i += 1;
            }
            let all_clean: bool = unsafe {
                #[cfg(target_arch = "aarch64")]
                #[cfg(target_endian = "little")]
                let neon_consts: (
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                ) = (
                    vld1q_u8(FORM_NIBBLE_HI.as_ptr()),
                    vld1q_u8(FORM_NIBBLE_LO.as_ptr()),
                    vdupq_n_u8(0x0F),
                    vdupq_n_u8(SPACE),
                    vdupq_n_u8(PLUS_BYTE),
                );
                let mut clean: bool = true;
                if already_sorted {
                    let mut out_idx: usize = 0;
                    while out_idx < count {
                        if out_idx > 0 {
                            *base.add(pos) = FORM_PAIR_BYTE;
                            pos += 1;
                        }
                        let f: &FormField = fields.get_unchecked(out_idx);
                        let kb: &[u8] = f.get_key().as_bytes();
                        let vb: &[u8] = f.get_value().as_bytes();
                        #[cfg(target_arch = "aarch64")]
                        #[cfg(target_endian = "little")]
                        let k_ok: bool = FormField::copy_form_1to1_raw_neon_hoisted(
                            kb,
                            base.add(pos),
                            neon_consts,
                        );
                        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                        let k_ok: bool = FormField::copy_form_1to1_raw(kb, base.add(pos));
                        pos += kb.len();
                        *base.add(pos) = FORM_KEY_VALUE_BYTE;
                        pos += 1;
                        #[cfg(target_arch = "aarch64")]
                        #[cfg(target_endian = "little")]
                        let v_ok: bool = FormField::copy_form_1to1_raw_neon_hoisted(
                            vb,
                            base.add(pos),
                            neon_consts,
                        );
                        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                        let v_ok: bool = FormField::copy_form_1to1_raw(vb, base.add(pos));
                        pos += vb.len();
                        clean &= k_ok & v_ok;
                        out_idx += 1;
                    }
                } else {
                    let mut order: [u8; STACK_SORT_LIMIT] = [0u8; STACK_SORT_LIMIT];
                    Self::sort_field_order_stack(fields, &mut order);
                    let mut out_idx: usize = 0;
                    while out_idx < count {
                        if out_idx > 0 {
                            *base.add(pos) = FORM_PAIR_BYTE;
                            pos += 1;
                        }
                        let f: &FormField = fields.get_unchecked(order[out_idx] as usize);
                        let kb: &[u8] = f.get_key().as_bytes();
                        let vb: &[u8] = f.get_value().as_bytes();
                        #[cfg(target_arch = "aarch64")]
                        #[cfg(target_endian = "little")]
                        let k_ok: bool = FormField::copy_form_1to1_raw_neon_hoisted(
                            kb,
                            base.add(pos),
                            neon_consts,
                        );
                        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                        let k_ok: bool = FormField::copy_form_1to1_raw(kb, base.add(pos));
                        pos += kb.len();
                        *base.add(pos) = FORM_KEY_VALUE_BYTE;
                        pos += 1;
                        #[cfg(target_arch = "aarch64")]
                        #[cfg(target_endian = "little")]
                        let v_ok: bool = FormField::copy_form_1to1_raw_neon_hoisted(
                            vb,
                            base.add(pos),
                            neon_consts,
                        );
                        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                        let v_ok: bool = FormField::copy_form_1to1_raw(vb, base.add(pos));
                        pos += vb.len();
                        clean &= k_ok & v_ok;
                        out_idx += 1;
                    }
                }
                clean
            };
            if all_clean {
                unsafe {
                    out.set_len(exact_total);
                    return String::from_utf8_unchecked(out);
                }
            }
            let mut out_str: String = unsafe { String::from_utf8_unchecked(out) };
            self.encode_into(&mut out_str);
            return out_str;
        }
        Self::encode_slow(fields, raw_kv_len + sep_bytes)
    }

    /// Encodes the request body for creating a PaymentIntent directly into a reusable `String`.
    ///
    /// Clears `out` and reuses its heap capacity for zero per-call heap allocations.
    ///
    /// # Arguments
    ///
    /// - `Money` - the amount to capture.
    /// - `Option<&str>` - the customer to charge, or `None`.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn encode_create_payment_intent_into(
        amount: Money,
        customer: Option<&str>,
        out: &mut String,
    ) {
        out.clear();
        let mut amt_buf: [MaybeUninit<u8>; 20] = [MaybeUninit::uninit(); 20];
        let amt_bytes: &[u8] = FormField::format_i64_uninit(amount.get_amount(), &mut amt_buf);
        let cur_bytes: &[u8] = amount.currency_code().as_bytes();
        let cust_max: usize = match customer {
            Some(cust) => FORM_AMP_CUSTOMER_EQ.len() + cust.len() * 3,
            None => 0,
        };
        let max_total: usize = FORM_AMOUNT_EQ.len()
            + amt_bytes.len()
            + FORM_AMP_CURRENCY_EQ.len()
            + cur_bytes.len()
            + cust_max;
        // SAFETY: Only valid ASCII percent-encoded bytes are written into `buf`.
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        if buf.capacity() < max_total {
            buf.reserve(max_total);
        }
        let base: *mut u8 = buf.as_mut_ptr();
        let mut pos: usize = 0;
        // SAFETY: `buf.capacity() >= max_total` bounds all writes within `buf`.
        unsafe {
            copy_nonoverlapping(FORM_AMOUNT_EQ.as_ptr(), base, FORM_AMOUNT_EQ.len());
            pos += FORM_AMOUNT_EQ.len();
            copy_nonoverlapping(amt_bytes.as_ptr(), base.add(pos), amt_bytes.len());
            pos += amt_bytes.len();
            copy_nonoverlapping(
                FORM_AMP_CURRENCY_EQ.as_ptr(),
                base.add(pos),
                FORM_AMP_CURRENCY_EQ.len(),
            );
            pos += FORM_AMP_CURRENCY_EQ.len();
            copy_nonoverlapping(cur_bytes.as_ptr(), base.add(pos), cur_bytes.len());
            pos += cur_bytes.len();
            if let Some(cust) = customer {
                copy_nonoverlapping(
                    FORM_AMP_CUSTOMER_EQ.as_ptr(),
                    base.add(pos),
                    FORM_AMP_CUSTOMER_EQ.len(),
                );
                pos += FORM_AMP_CUSTOMER_EQ.len();
                pos += FormField::percent_encode_raw(cust.as_bytes(), base.add(pos));
            }
            buf.set_len(pos);
        }
    }

    /// Build the request body for creating a PaymentIntent.
    ///
    /// # Arguments
    ///
    /// - `Money` - the amount to capture.
    /// - `Option<String>` - the customer to charge, or `None`.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded request body.
    #[inline]
    pub fn encode_create_payment_intent(amount: Money, customer: Option<String>) -> String {
        let mut amt_buf: [MaybeUninit<u8>; 20] = [MaybeUninit::uninit(); 20];
        let amt_bytes: &[u8] = FormField::format_i64_uninit(amount.get_amount(), &mut amt_buf);
        let cur_bytes: &[u8] = amount.currency_code().as_bytes();
        let base_total: usize =
            FORM_AMOUNT_EQ.len() + amt_bytes.len() + FORM_AMP_CURRENCY_EQ.len() + cur_bytes.len();
        let Some(cust) = customer.as_deref() else {
            let mut out: Vec<u8> = Vec::with_capacity(base_total);
            let base: *mut u8 = out.as_mut_ptr();
            let mut pos: usize = 0;
            // SAFETY: `out` has exact capacity `base_total` and all written bytes are pure ASCII.
            unsafe {
                copy_nonoverlapping(FORM_AMOUNT_EQ.as_ptr(), base, FORM_AMOUNT_EQ.len());
                pos += FORM_AMOUNT_EQ.len();
                copy_nonoverlapping(amt_bytes.as_ptr(), base.add(pos), amt_bytes.len());
                pos += amt_bytes.len();
                copy_nonoverlapping(
                    FORM_AMP_CURRENCY_EQ.as_ptr(),
                    base.add(pos),
                    FORM_AMP_CURRENCY_EQ.len(),
                );
                pos += FORM_AMP_CURRENCY_EQ.len();
                copy_nonoverlapping(cur_bytes.as_ptr(), base.add(pos), cur_bytes.len());
                out.set_len(base_total);
                return String::from_utf8_unchecked(out);
            }
        };
        let cust_bytes: &[u8] = cust.as_bytes();
        let exact_total: usize = base_total + FORM_AMP_CUSTOMER_EQ.len() + cust_bytes.len();
        let mut out: Vec<u8> = Vec::with_capacity(exact_total);
        let base: *mut u8 = out.as_mut_ptr();
        let clean: bool = unsafe {
            let mut pos: usize = 0;
            copy_nonoverlapping(FORM_AMOUNT_EQ.as_ptr(), base, FORM_AMOUNT_EQ.len());
            pos += FORM_AMOUNT_EQ.len();
            copy_nonoverlapping(amt_bytes.as_ptr(), base.add(pos), amt_bytes.len());
            pos += amt_bytes.len();
            copy_nonoverlapping(
                FORM_AMP_CURRENCY_EQ.as_ptr(),
                base.add(pos),
                FORM_AMP_CURRENCY_EQ.len(),
            );
            pos += FORM_AMP_CURRENCY_EQ.len();
            copy_nonoverlapping(cur_bytes.as_ptr(), base.add(pos), cur_bytes.len());
            pos += cur_bytes.len();
            copy_nonoverlapping(
                FORM_AMP_CUSTOMER_EQ.as_ptr(),
                base.add(pos),
                FORM_AMP_CUSTOMER_EQ.len(),
            );
            pos += FORM_AMP_CUSTOMER_EQ.len();
            FormField::copy_form_1to1_raw(cust_bytes, base.add(pos))
        };
        if clean {
            unsafe {
                out.set_len(exact_total);
                return String::from_utf8_unchecked(out);
            }
        }
        let mut out_str: String = unsafe { String::from_utf8_unchecked(out) };
        Self::encode_create_payment_intent_into(amount, Some(cust), &mut out_str);
        out_str
    }

    /// Encodes the request body for refunding part or all of a charge directly into a reusable `String`.
    ///
    /// Clears `out` and reuses its heap capacity for zero per-call heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - the charge being refunded.
    /// - `Option<Money>` - the amount to return, or `None` for full balance.
    /// - `RefundReason` - why the money is being returned.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn encode_create_refund_into(
        charge: &str,
        amount: Option<Money>,
        reason: RefundReason,
        out: &mut String,
    ) {
        out.clear();
        let mut amt_buf: [MaybeUninit<u8>; 20] = [MaybeUninit::uninit(); 20];
        let amt_slice: Option<&[u8]> = amount.map(|refund_amount: Money| {
            FormField::format_i64_uninit(refund_amount.get_amount(), &mut amt_buf)
        });
        let charge_bytes: &[u8] = charge.as_bytes();
        let reason_bytes: &[u8] = reason.as_str().as_bytes();
        let amt_len: usize = match amt_slice {
            Some(bytes) => FORM_AMOUNT_EQ.len() + bytes.len() + 1,
            None => 0,
        };
        let max_total: usize = amt_len
            + FORM_CHARGE_EQ.len()
            + charge_bytes.len() * 3
            + FORM_AMP_REASON_EQ.len()
            + reason_bytes.len();
        // SAFETY: Only valid ASCII percent-encoded bytes are written into `buf`.
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        if buf.capacity() < max_total {
            buf.reserve(max_total);
        }
        let base: *mut u8 = buf.as_mut_ptr();
        let mut pos: usize = 0;
        // SAFETY: `buf.capacity() >= max_total` bounds all writes within `buf`.
        unsafe {
            if let Some(bytes) = amt_slice {
                copy_nonoverlapping(FORM_AMOUNT_EQ.as_ptr(), base, FORM_AMOUNT_EQ.len());
                pos += FORM_AMOUNT_EQ.len();
                copy_nonoverlapping(bytes.as_ptr(), base.add(pos), bytes.len());
                pos += bytes.len();
                *base.add(pos) = FORM_PAIR_BYTE;
                pos += 1;
            }
            copy_nonoverlapping(FORM_CHARGE_EQ.as_ptr(), base.add(pos), FORM_CHARGE_EQ.len());
            pos += FORM_CHARGE_EQ.len();
            pos += FormField::percent_encode_raw(charge_bytes, base.add(pos));
            copy_nonoverlapping(
                FORM_AMP_REASON_EQ.as_ptr(),
                base.add(pos),
                FORM_AMP_REASON_EQ.len(),
            );
            pos += FORM_AMP_REASON_EQ.len();
            copy_nonoverlapping(reason_bytes.as_ptr(), base.add(pos), reason_bytes.len());
            pos += reason_bytes.len();
            buf.set_len(pos);
        }
    }

    /// Build the request body for refunding part or all of a charge.
    ///
    /// # Arguments
    ///
    /// - `&str` - the charge being refunded.
    /// - `Option<Money>` - the amount to return, or `None` for full balance.
    /// - `RefundReason` - why the money is being returned.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded request body.
    #[inline]
    pub fn encode_create_refund(
        charge: &str,
        amount: Option<Money>,
        reason: RefundReason,
    ) -> String {
        let mut amt_buf: [MaybeUninit<u8>; 20] = [MaybeUninit::uninit(); 20];
        let amt_slice: Option<&[u8]> = amount.map(|refund_amount: Money| {
            FormField::format_i64_uninit(refund_amount.get_amount(), &mut amt_buf)
        });
        let charge_bytes: &[u8] = charge.as_bytes();
        let reason_bytes: &[u8] = reason.as_str().as_bytes();
        let amt_len: usize = match amt_slice {
            Some(bytes) => FORM_AMOUNT_EQ.len() + bytes.len() + 1,
            None => 0,
        };
        let exact_total: usize = amt_len
            + FORM_CHARGE_EQ.len()
            + charge_bytes.len()
            + FORM_AMP_REASON_EQ.len()
            + reason_bytes.len();
        let mut out: Vec<u8> = Vec::with_capacity(exact_total);
        let base: *mut u8 = out.as_mut_ptr();
        let clean: bool = unsafe {
            let mut pos: usize = 0;
            if let Some(bytes) = amt_slice {
                copy_nonoverlapping(FORM_AMOUNT_EQ.as_ptr(), base, FORM_AMOUNT_EQ.len());
                pos += FORM_AMOUNT_EQ.len();
                copy_nonoverlapping(bytes.as_ptr(), base.add(pos), bytes.len());
                pos += bytes.len();
                *base.add(pos) = FORM_PAIR_BYTE;
                pos += 1;
            }
            copy_nonoverlapping(FORM_CHARGE_EQ.as_ptr(), base.add(pos), FORM_CHARGE_EQ.len());
            pos += FORM_CHARGE_EQ.len();
            let charge_ok: bool = FormField::copy_form_1to1_raw(charge_bytes, base.add(pos));
            pos += charge_bytes.len();
            copy_nonoverlapping(
                FORM_AMP_REASON_EQ.as_ptr(),
                base.add(pos),
                FORM_AMP_REASON_EQ.len(),
            );
            pos += FORM_AMP_REASON_EQ.len();
            copy_nonoverlapping(reason_bytes.as_ptr(), base.add(pos), reason_bytes.len());
            charge_ok
        };
        if clean {
            unsafe {
                out.set_len(exact_total);
                return String::from_utf8_unchecked(out);
            }
        }
        let mut out_str: String = unsafe { String::from_utf8_unchecked(out) };
        Self::encode_create_refund_into(charge, amount, reason, &mut out_str);
        out_str
    }

    /// Encodes the request body for confirming a PaymentIntent directly into a reusable `String`.
    ///
    /// Clears `out` and reuses its heap capacity for zero per-call heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - the PaymentIntent to confirm.
    /// - `&str` - the payment method to charge.
    /// - `Option<&str>` - the browser return URL, or `None`.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn encode_confirm_payment_intent_into(
        payment_intent: &str,
        payment_method: &str,
        return_url: Option<&str>,
        out: &mut String,
    ) {
        out.clear();
        let pi_bytes: &[u8] = payment_intent.as_bytes();
        let pm_bytes: &[u8] = payment_method.as_bytes();
        let max_url_len: usize = match return_url {
            Some(url) => FORM_AMP_RETURN_URL_EQ.len() + url.len() * 3,
            None => 0,
        };
        let max_total: usize = FORM_CONFIRM_PI_PREFIX.len()
            + pi_bytes.len() * 3
            + FORM_AMP_PM_EQ.len()
            + pm_bytes.len() * 3
            + max_url_len;
        // SAFETY: Only valid ASCII percent-encoded bytes are written into `buf`.
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        if buf.capacity() < max_total {
            buf.reserve(max_total);
        }
        let base: *mut u8 = buf.as_mut_ptr();
        let mut pos: usize = 0;
        // SAFETY: `buf.capacity() >= max_total` bounds all writes within `buf`.
        unsafe {
            copy_nonoverlapping(
                FORM_CONFIRM_PI_PREFIX.as_ptr(),
                base,
                FORM_CONFIRM_PI_PREFIX.len(),
            );
            pos += FORM_CONFIRM_PI_PREFIX.len();
            pos += FormField::percent_encode_raw(pi_bytes, base.add(pos));
            copy_nonoverlapping(FORM_AMP_PM_EQ.as_ptr(), base.add(pos), FORM_AMP_PM_EQ.len());
            pos += FORM_AMP_PM_EQ.len();
            pos += FormField::percent_encode_raw(pm_bytes, base.add(pos));
            if let Some(url) = return_url {
                copy_nonoverlapping(
                    FORM_AMP_RETURN_URL_EQ.as_ptr(),
                    base.add(pos),
                    FORM_AMP_RETURN_URL_EQ.len(),
                );
                pos += FORM_AMP_RETURN_URL_EQ.len();
                pos += FormField::percent_encode_raw(url.as_bytes(), base.add(pos));
            }
            buf.set_len(pos);
        }
    }

    /// Build the request body for confirming a PaymentIntent.
    ///
    /// # Arguments
    ///
    /// - `&str` - the PaymentIntent to confirm.
    /// - `&str` - the payment method to charge.
    /// - `Option<&str>` - the browser return URL, or `None`.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded request body.
    #[inline]
    pub fn encode_confirm_payment_intent(
        payment_intent: &str,
        payment_method: &str,
        return_url: Option<&str>,
    ) -> String {
        let pi_bytes: &[u8] = payment_intent.as_bytes();
        let pm_bytes: &[u8] = payment_method.as_bytes();
        let Some(url) = return_url else {
            let exact_total: usize = FORM_CONFIRM_PI_PREFIX.len()
                + pi_bytes.len()
                + FORM_AMP_PM_EQ.len()
                + pm_bytes.len();
            let mut out: Vec<u8> = Vec::with_capacity(exact_total);
            let base: *mut u8 = out.as_mut_ptr();
            let clean: bool = unsafe {
                let mut pos: usize = 0;
                copy_nonoverlapping(
                    FORM_CONFIRM_PI_PREFIX.as_ptr(),
                    base,
                    FORM_CONFIRM_PI_PREFIX.len(),
                );
                pos += FORM_CONFIRM_PI_PREFIX.len();
                let pi_ok: bool = FormField::copy_form_1to1_raw(pi_bytes, base.add(pos));
                pos += pi_bytes.len();
                copy_nonoverlapping(FORM_AMP_PM_EQ.as_ptr(), base.add(pos), FORM_AMP_PM_EQ.len());
                pos += FORM_AMP_PM_EQ.len();
                let pm_ok: bool = FormField::copy_form_1to1_raw(pm_bytes, base.add(pos));
                pi_ok & pm_ok
            };
            if clean {
                unsafe {
                    out.set_len(exact_total);
                    return String::from_utf8_unchecked(out);
                }
            }
            let mut out_str: String = unsafe { String::from_utf8_unchecked(out) };
            Self::encode_confirm_payment_intent_into(
                payment_intent,
                payment_method,
                None,
                &mut out_str,
            );
            return out_str;
        };
        let max_total: usize = FORM_CONFIRM_PI_PREFIX.len()
            + pi_bytes.len() * 3
            + FORM_AMP_PM_EQ.len()
            + pm_bytes.len() * 3
            + FORM_AMP_RETURN_URL_EQ.len()
            + url.len() * 3;
        if max_total <= STACK_FORM_ENCODE_BUF {
            let mut stack: [MaybeUninit<u8>; STACK_FORM_ENCODE_BUF] =
                [MaybeUninit::uninit(); STACK_FORM_ENCODE_BUF];
            let base: *mut u8 = stack.as_mut_ptr().cast::<u8>();
            let mut pos: usize = 0;
            // SAFETY: `max_total <= STACK_FORM_ENCODE_BUF` bounds all writes within `stack`.
            unsafe {
                copy_nonoverlapping(
                    FORM_CONFIRM_PI_PREFIX.as_ptr(),
                    base,
                    FORM_CONFIRM_PI_PREFIX.len(),
                );
                pos += FORM_CONFIRM_PI_PREFIX.len();
                pos += FormField::percent_encode_raw(pi_bytes, base.add(pos));
                copy_nonoverlapping(FORM_AMP_PM_EQ.as_ptr(), base.add(pos), FORM_AMP_PM_EQ.len());
                pos += FORM_AMP_PM_EQ.len();
                pos += FormField::percent_encode_raw(pm_bytes, base.add(pos));
                copy_nonoverlapping(
                    FORM_AMP_RETURN_URL_EQ.as_ptr(),
                    base.add(pos),
                    FORM_AMP_RETURN_URL_EQ.len(),
                );
                pos += FORM_AMP_RETURN_URL_EQ.len();
                pos += FormField::percent_encode_raw(url.as_bytes(), base.add(pos));
                let mut out: Vec<u8> = Vec::with_capacity(pos);
                copy_nonoverlapping(base, out.as_mut_ptr(), pos);
                out.set_len(pos);
                return String::from_utf8_unchecked(out);
            }
        }
        let mut out: String = String::new();
        Self::encode_confirm_payment_intent_into(
            payment_intent,
            payment_method,
            return_url,
            &mut out,
        );
        out
    }

    /// Encodes the request body for creating a Customer directly into a reusable `String`.
    ///
    /// Clears `out` and reuses its heap capacity for zero per-call heap allocations.
    ///
    /// # Arguments
    ///
    /// - `Option<&str>` - the customer's email, or `None` to omit it.
    /// - `Option<&str>` - an internal description, or `None` to omit it.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn encode_create_customer_into(
        email: Option<&str>,
        description: Option<&str>,
        out: &mut String,
    ) {
        out.clear();
        if email.is_none() && description.is_none() {
            return;
        }
        let desc_max: usize = match description {
            Some(text) => FORM_DESCRIPTION_EQ.len() + text.len() * 3,
            None => 0,
        };
        let email_max: usize = match email {
            Some(addr) => FORM_AMP_EMAIL_EQ.len() + addr.len() * 3,
            None => 0,
        };
        // SAFETY: Only valid ASCII percent-encoded bytes are written into `buf`.
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        buf.reserve(desc_max + email_max);
        let base: *mut u8 = buf.as_mut_ptr();
        let mut pos: usize = 0;
        // SAFETY: `buf.capacity() >= desc_max + email_max` bounds all writes within `buf`.
        unsafe {
            if let Some(text) = description {
                copy_nonoverlapping(
                    FORM_DESCRIPTION_EQ.as_ptr(),
                    base,
                    FORM_DESCRIPTION_EQ.len(),
                );
                pos += FORM_DESCRIPTION_EQ.len();
                pos += FormField::percent_encode_raw(text.as_bytes(), base.add(pos));
            }
            if let Some(address) = email {
                if pos > 0 {
                    copy_nonoverlapping(
                        FORM_AMP_EMAIL_EQ.as_ptr(),
                        base.add(pos),
                        FORM_AMP_EMAIL_EQ.len(),
                    );
                    pos += FORM_AMP_EMAIL_EQ.len();
                } else {
                    copy_nonoverlapping(FORM_EMAIL_EQ.as_ptr(), base, FORM_EMAIL_EQ.len());
                    pos += FORM_EMAIL_EQ.len();
                }
                pos += FormField::percent_encode_raw(address.as_bytes(), base.add(pos));
            }
            buf.set_len(pos);
        }
    }

    /// Build the request body for creating a Customer.
    ///
    /// # Arguments
    ///
    /// - `Option<&str>` - the customer's email, or `None` to omit it.
    /// - `Option<&str>` - an internal description, or `None` to omit it.
    ///
    /// # Returns
    ///
    /// - `String` - the encoded request body.
    #[inline]
    pub fn encode_create_customer(email: Option<&str>, description: Option<&str>) -> String {
        match (email, description) {
            (None, None) => return String::new(),
            (None, Some(text)) => {
                let text_bytes: &[u8] = text.as_bytes();
                let exact_total: usize = FORM_DESCRIPTION_EQ.len() + text_bytes.len();
                let mut out: Vec<u8> = Vec::with_capacity(exact_total);
                let base: *mut u8 = out.as_mut_ptr();
                let clean: bool = unsafe {
                    copy_nonoverlapping(
                        FORM_DESCRIPTION_EQ.as_ptr(),
                        base,
                        FORM_DESCRIPTION_EQ.len(),
                    );
                    FormField::copy_form_1to1_raw(text_bytes, base.add(FORM_DESCRIPTION_EQ.len()))
                };
                if clean {
                    unsafe {
                        out.set_len(exact_total);
                        return String::from_utf8_unchecked(out);
                    }
                }
                let mut out_str: String = unsafe { String::from_utf8_unchecked(out) };
                Self::encode_create_customer_into(None, Some(text), &mut out_str);
                return out_str;
            }
            (Some(_), _) => {}
        }
        let desc_max: usize = match description {
            Some(text) => FORM_DESCRIPTION_EQ.len() + text.len() * 3,
            None => 0,
        };
        let email_max: usize = match email {
            Some(addr) => FORM_AMP_EMAIL_EQ.len() + addr.len() * 3,
            None => 0,
        };
        let max_total: usize = desc_max + email_max;
        if max_total <= STACK_FORM_ENCODE_BUF {
            let mut stack: [MaybeUninit<u8>; STACK_FORM_ENCODE_BUF] =
                [MaybeUninit::uninit(); STACK_FORM_ENCODE_BUF];
            let base: *mut u8 = stack.as_mut_ptr().cast::<u8>();
            let mut pos: usize = 0;
            // SAFETY: `max_total <= STACK_FORM_ENCODE_BUF` bounds all writes within `stack`.
            unsafe {
                if let Some(text) = description {
                    copy_nonoverlapping(
                        FORM_DESCRIPTION_EQ.as_ptr(),
                        base,
                        FORM_DESCRIPTION_EQ.len(),
                    );
                    pos += FORM_DESCRIPTION_EQ.len();
                    pos += FormField::percent_encode_raw(text.as_bytes(), base.add(pos));
                }
                if let Some(address) = email {
                    if pos > 0 {
                        copy_nonoverlapping(
                            FORM_AMP_EMAIL_EQ.as_ptr(),
                            base.add(pos),
                            FORM_AMP_EMAIL_EQ.len(),
                        );
                        pos += FORM_AMP_EMAIL_EQ.len();
                    } else {
                        copy_nonoverlapping(FORM_EMAIL_EQ.as_ptr(), base, FORM_EMAIL_EQ.len());
                        pos += FORM_EMAIL_EQ.len();
                    }
                    pos += FormField::percent_encode_raw(address.as_bytes(), base.add(pos));
                }
                let mut out: Vec<u8> = Vec::with_capacity(pos);
                copy_nonoverlapping(base, out.as_mut_ptr(), pos);
                out.set_len(pos);
                return String::from_utf8_unchecked(out);
            }
        }
        let mut out: String = String::new();
        Self::encode_create_customer_into(email, description, &mut out);
        out
    }
}
