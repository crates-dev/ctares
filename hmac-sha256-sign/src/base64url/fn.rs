use super::*;

/// Computes the exact unpadded Base64URL byte length for `input_len` raw bytes.
///
/// # Arguments
///
/// - `usize` - Raw byte length.
///
/// # Returns
///
/// - `usize` - Exact unpadded Base64URL length.
#[inline(always)]
pub(crate) fn base64url_encoded_len(input_len: usize) -> usize {
    let full: usize = input_len / 3;
    let rem: usize = input_len % 3;
    full * 4 + if rem == 0 { 0 } else { rem + 1 }
}

/// Returns whether runtime CPU detection confirms x86_64 SSSE3 support.
///
/// # Returns
///
/// - `bool` - `true` when SSSE3 instructions are supported.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "ssse3"))]
#[cfg(not(debug_assertions))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn has_x86_ssse3() -> bool {
    (__cpuid(X86_CPUID_FEATURE_LEAF).ecx & X86_CPUID_ECX_SSSE3_BIT) != 0
}

/// Encodes 12-byte blocks to 16 Base64URL ASCII bytes using x86_64 SSSE3 instructions.
///
/// # Arguments
///
/// - `&[u8]` - Raw input bytes (at least 16 bytes long).
/// - `*mut u8` - Destination pointer with sufficient writable capacity.
///
/// # Returns
///
/// - `usize` - Number of input bytes consumed (multiple of 12).
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "ssse3", not(debug_assertions)))]
#[target_feature(enable = "ssse3")]
unsafe fn base64url_encode_ssse3(input: &[u8], mut dst: *mut u8) -> usize {
    let len: usize = input.len();
    let src_base: *const u8 = input.as_ptr();
    let mut src_off: usize = 0;
    unsafe {
        let shuf: __m128i = _mm_set_epi8(10, 11, 9, 10, 7, 8, 6, 7, 4, 5, 3, 4, 1, 2, 0, 1);
        let mask_t0: __m128i = _mm_set1_epi32(0x0fc0_fc00u32 as i32);
        let mul_t1: __m128i = _mm_set1_epi32(0x0400_0040i32);
        let mask_t2: __m128i = _mm_set1_epi32(0x003f_03f0i32);
        let mul_t3: __m128i = _mm_set1_epi32(0x0100_0010i32);
        let v51: __m128i = _mm_set1_epi8(51);
        let v26: __m128i = _mm_set1_epi8(26);
        let v13: __m128i = _mm_set1_epi8(13);
        let lut: __m128i = _mm_set_epi8(
            0, 0, 65, 32, -17, -4, -4, -4, -4, -4, -4, -4, -4, -4, -4, 71,
        );
        while src_off + 16 <= len {
            let v: __m128i = _mm_shuffle_epi8(
                _mm_loadu_si128(src_base.add(src_off).cast::<__m128i>()),
                shuf,
            );
            let t0: __m128i = _mm_and_si128(v, mask_t0);
            let t1: __m128i = _mm_mulhi_epu16(t0, mul_t1);
            let t2: __m128i = _mm_and_si128(v, mask_t2);
            let t3: __m128i = _mm_mullo_epi16(t2, mul_t3);
            let indices: __m128i = _mm_or_si128(t1, t3);
            let reduced: __m128i = _mm_subs_epu8(indices, v51);
            let less: __m128i = _mm_cmpgt_epi8(v26, indices);
            let lut_idx: __m128i = _mm_or_si128(reduced, _mm_and_si128(less, v13));
            let ascii: __m128i = _mm_add_epi8(indices, _mm_shuffle_epi8(lut, lut_idx));
            _mm_storeu_si128(dst.cast::<__m128i>(), ascii);
            src_off += 12;
            dst = dst.add(16);
        }
    }
    src_off
}

/// Decodes 16-byte Base64URL ASCII blocks to 12 raw bytes using x86_64 SSSE3 instructions.
///
/// # Arguments
///
/// - `&[u8]` - Base64URL ASCII bytes (at least 24 bytes long so 16-byte SIMD stores stay in bounds).
/// - `*mut u8` - Destination pointer with capacity for at least `(bytes.len() >> 2) * 3` bytes.
///
/// # Returns
///
/// - `(usize, bool)` - `(consumed_input_bytes, valid)` where `consumed_input_bytes` is a multiple of 16.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "ssse3", not(debug_assertions)))]
#[target_feature(enable = "ssse3")]
pub(crate) unsafe fn base64url_decode_ssse3(bytes: &[u8], mut dst: *mut u8) -> (usize, bool) {
    let aligned: usize = bytes.len() & !3;
    let src_base: *const u8 = bytes.as_ptr();
    let mut src_off: usize = 0;
    let mut err_mask: i32 = 0;
    unsafe {
        let mask_0f: __m128i = _mm_set1_epi8(0x0f);
        let zero: __m128i = _mm_setzero_si128();
        let hi_lut: __m128i = _mm_set_epi8(
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x20, 0x18, 0x04, 0x02, 0x01,
            0x00, 0x00,
        );
        let lo_lut: __m128i = _mm_set_epi8(
            0x34, 0x24, 0x25, 0x24, 0x24, 0x6c, 0x6e, 0x6e, 0x6e, 0x6e, 0x6e, 0x6e, 0x6e, 0x6e,
            0x6e, 0x4a,
        );
        let shift_lut: __m128i =
            _mm_set_epi8(0, 0, 0, 0, 0, 0, 0, 0, -71, -71, -65, -65, 4, 17, 0, 0);
        let v_under: __m128i = _mm_set1_epi8(b'_' as i8);
        let v_33: __m128i = _mm_set1_epi8(33);
        let mul_ab: __m128i = _mm_set1_epi32(0x0140_0140);
        let mul_cd: __m128i = _mm_set1_epi32(0x0001_1000);
        let pack_shuf: __m128i =
            _mm_set_epi8(-1, -1, -1, -1, 12, 13, 14, 8, 9, 10, 4, 5, 6, 0, 1, 2);
        while src_off + 24 <= aligned {
            let v: __m128i = _mm_loadu_si128(src_base.add(src_off).cast::<__m128i>());
            let lo: __m128i = _mm_and_si128(v, mask_0f);
            let hi: __m128i = _mm_and_si128(_mm_srli_epi16(v, 4), mask_0f);
            let valid_cls: __m128i =
                _mm_and_si128(_mm_shuffle_epi8(hi_lut, hi), _mm_shuffle_epi8(lo_lut, lo));
            let bad_vec: __m128i = _mm_or_si128(_mm_cmpeq_epi8(valid_cls, zero), v);
            err_mask |= _mm_movemask_epi8(bad_vec);
            let is_under: __m128i = _mm_cmpeq_epi8(v, v_under);
            let offset: __m128i = _mm_add_epi8(
                _mm_shuffle_epi8(shift_lut, hi),
                _mm_and_si128(is_under, v_33),
            );
            let vals: __m128i = _mm_add_epi8(v, offset);
            let merged_16: __m128i = _mm_maddubs_epi16(vals, mul_ab);
            let merged_32: __m128i = _mm_madd_epi16(merged_16, mul_cd);
            let packed: __m128i = _mm_shuffle_epi8(merged_32, pack_shuf);
            _mm_storeu_si128(dst.cast::<__m128i>(), packed);
            src_off += 16;
            dst = dst.add(12);
        }
    }
    (src_off, err_mask == 0)
}

/// Decodes 16 Base64URL ASCII bytes in 4 NEON instructions via `vqtbx4q_u8` + `vqtbx1q_u8` (bit 7 set iff invalid).
///
/// # Arguments
///
/// - `uint8x16_t` - Input Base64URL ASCII byte vector.
/// - `uint8x16x4_t` - [`B64URL_NEON_LO`] 64-byte table covering ASCII `45..=108`.
/// - `uint8x16_t` - [`B64URL_NEON_HI`] 16-byte table covering ASCII `109..=124`.
/// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - `(v45, v109, v80)` constants.
///
/// # Returns
///
/// - `uint8x16_t` - 6-bit decoded values (`0..=63`) with bit 7 set (`0x80`) on any invalid byte.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn neon_b64url_decode_tbx16(
    r: uint8x16_t,
    tbl_lo: uint8x16x4_t,
    tbl_hi: uint8x16_t,
    consts: (uint8x16_t, uint8x16_t, uint8x16_t),
) -> uint8x16_t {
    let (v45, v109, v80): (uint8x16_t, uint8x16_t, uint8x16_t) = consts;
    unsafe {
        let t: uint8x16_t = vqtbx4q_u8(v80, tbl_lo, vsubq_u8(r, v45));
        vqtbx1q_u8(t, tbl_hi, vsubq_u8(r, v109))
    }
}

/// Decodes 8 Base64URL ASCII bytes in 4 NEON instructions via `vqtbx4_u8` + `vqtbx1_u8` (bit 7 set iff invalid).
///
/// # Arguments
///
/// - `uint8x8_t` - Input Base64URL ASCII byte vector.
/// - `uint8x16x4_t` - [`B64URL_NEON_LO`] 64-byte table covering ASCII `45..=108`.
/// - `uint8x16_t` - [`B64URL_NEON_HI`] 16-byte table covering ASCII `109..=124`.
/// - `(uint8x8_t, uint8x8_t, uint8x8_t)` - `(v45, v109, v80)` constants.
///
/// # Returns
///
/// - `uint8x8_t` - 6-bit decoded values (`0..=63`) with bit 7 set (`0x80`) on any invalid byte.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn neon_b64url_decode_tbx8(
    r: uint8x8_t,
    tbl_lo: uint8x16x4_t,
    tbl_hi: uint8x16_t,
    consts: (uint8x8_t, uint8x8_t, uint8x8_t),
) -> uint8x8_t {
    let (v45, v109, v80): (uint8x8_t, uint8x8_t, uint8x8_t) = consts;
    unsafe {
        let t: uint8x8_t = vqtbx4_u8(v80, tbl_lo, vsub_u8(r, v45));
        vqtbx1_u8(t, tbl_hi, vsub_u8(r, v109))
    }
}

/// Encodes 12 raw bytes loaded into `raw` into 16 Base64URL ASCII bytes at `dst` using single-vector NEON.
///
/// # Arguments
///
/// - `uint8x16_t` - Input vector containing 12 raw bytes in lanes `0..12`.
/// - `uint8x16_t` - Preloaded [`B64URL_ENC12_SHUF`] shuffle mask.
/// - `uint8x16x4_t` - Preloaded [`B64URL_ENCODE`] 64-byte alphabet table.
/// - `*mut u8` - Destination pointer with at least 16 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn neon_b64url_encode_12_to_16(
    raw: uint8x16_t,
    shuf: uint8x16_t,
    tbl: uint8x16x4_t,
    dst: *mut u8,
) {
    unsafe {
        let w: uint32x4_t = vreinterpretq_u32_u8(vqtbl1q_u8(raw, shuf));
        let t0: uint32x4_t = vshrq_n_u32::<10>(vandq_u32(w, vdupq_n_u32(0x0000_FC00)));
        let t1: uint32x4_t = vshlq_n_u32::<4>(vandq_u32(w, vdupq_n_u32(0x0000_03F0)));
        let t2: uint32x4_t = vshrq_n_u32::<6>(vandq_u32(w, vdupq_n_u32(0x0FC0_0000)));
        let t3: uint32x4_t = vshlq_n_u32::<8>(vandq_u32(w, vdupq_n_u32(0x003F_0000)));
        let idx: uint8x16_t = vreinterpretq_u8_u32(vorrq_u32(vorrq_u32(t0, t1), vorrq_u32(t2, t3)));
        vst1q_u8(dst, vqtbl4q_u8(tbl, idx));
    }
}

/// Decodes 16 Base64URL ASCII bytes at `src` into 12 raw bytes at `dst`, returning the raw 16-byte lookup vector for error accumulation.
///
/// # Arguments
///
/// - `*const u8` - Source pointer with at least 16 readable Base64URL bytes.
/// - `uint8x16x4_t` - Preloaded [`B64URL_NEON_LO`] 64-byte table.
/// - `uint8x16_t` - Preloaded [`B64URL_NEON_HI`] 16-byte table.
/// - `(uint8x16_t, uint8x16_t, uint8x16_t)` - `(v45, v109, v80)` constants.
/// - `uint8x16_t` - Preloaded [`B64URL_DEC16_PACK`] byte-compaction mask.
/// - `*mut u8` - Destination pointer with at least 12 writable bytes.
///
/// # Returns
///
/// - `uint8x16_t` - Decoded 6-bit values (bit 7 set on any invalid input byte).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn neon_b64url_decode_16_to_12(
    src: *const u8,
    tbl_lo: uint8x16x4_t,
    tbl_hi: uint8x16_t,
    consts: (uint8x16_t, uint8x16_t, uint8x16_t),
    pack: uint8x16_t,
    dst: *mut u8,
) -> uint8x16_t {
    unsafe {
        let d: uint8x16_t = neon_b64url_decode_tbx16(vld1q_u8(src), tbl_lo, tbl_hi, consts);
        let w: uint32x4_t = vreinterpretq_u32_u8(d);
        let p0: uint32x4_t = vshlq_n_u32::<18>(w);
        let p1: uint32x4_t = vshlq_n_u32::<4>(vandq_u32(w, vdupq_n_u32(0x0000_3F00)));
        let p2: uint32x4_t = vshrq_n_u32::<10>(vandq_u32(w, vdupq_n_u32(0x003F_0000)));
        let p3: uint32x4_t = vshrq_n_u32::<24>(w);
        let merged: uint8x16_t =
            vreinterpretq_u8_u32(vorrq_u32(vorrq_u32(p0, p1), vorrq_u32(p2, p3)));
        let packed: uint8x16_t = vqtbl1q_u8(merged, pack);
        write_unaligned(
            dst.cast::<u64>(),
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(packed)),
        );
        write_unaligned(
            dst.add(8).cast::<u32>(),
            vgetq_lane_u32::<2>(vreinterpretq_u32_u8(packed)),
        );
        d
    }
}

/// Encodes a fixed 32-byte digest directly into 43 unpadded Base64URL ASCII bytes at `dst`.
///
/// # Arguments
///
/// - `&[u8; SHA256_DIGEST_LEN]` - 32-byte raw digest.
/// - `*mut u8` - Destination pointer with at least 43 writable bytes.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn base64url_encode_32_raw(digest: &[u8; SHA256_DIGEST_LEN], dst: *mut u8) {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let tbl_ptr: *const u8 = B64URL_ENCODE.as_ptr();
        let tbl: uint8x16x4_t = uint8x16x4_t(
            vld1q_u8(tbl_ptr),
            vld1q_u8(tbl_ptr.add(16)),
            vld1q_u8(tbl_ptr.add(32)),
            vld1q_u8(tbl_ptr.add(48)),
        );
        let mask_3f: uint8x8_t = vdup_n_u8(0x3f);
        let src_ptr: *const u8 = digest.as_ptr();
        let raw0: uint8x8x3_t = vld3_u8(src_ptr);
        let raw1: uint8x8x3_t = vld3_u8(src_ptr.add(6));
        let i0: uint8x8_t = vshr_n_u8(raw0.0, 2);
        let i1: uint8x8_t = vand_u8(vsli_n_u8(vshr_n_u8(raw0.1, 4), raw0.0, 4), mask_3f);
        let i2: uint8x8_t = vand_u8(vsli_n_u8(vshr_n_u8(raw0.2, 6), raw0.1, 2), mask_3f);
        let i3: uint8x8_t = vand_u8(raw0.2, mask_3f);
        let j0: uint8x8_t = vshr_n_u8(raw1.0, 2);
        let j1: uint8x8_t = vand_u8(vsli_n_u8(vshr_n_u8(raw1.1, 4), raw1.0, 4), mask_3f);
        let j2: uint8x8_t = vand_u8(vsli_n_u8(vshr_n_u8(raw1.2, 6), raw1.1, 2), mask_3f);
        let j3: uint8x8_t = vand_u8(raw1.2, mask_3f);
        vst4_u8(
            dst,
            uint8x8x4_t(
                vqtbl4_u8(tbl, i0),
                vqtbl4_u8(tbl, i1),
                vqtbl4_u8(tbl, i2),
                vqtbl4_u8(tbl, i3),
            ),
        );
        vst4_u8(
            dst.add(8),
            uint8x8x4_t(
                vqtbl4_u8(tbl, j0),
                vqtbl4_u8(tbl, j1),
                vqtbl4_u8(tbl, j2),
                vqtbl4_u8(tbl, j3),
            ),
        );
        let n: usize = ((digest[30] as usize) << 4) | ((digest[31] as usize) >> 4);
        let p0: [u8; 2] = *B64URL_PAIRS.get_unchecked(n);
        *dst.add(40) = p0[0];
        *dst.add(41) = p0[1];
        *dst.add(42) = *B64URL_ENCODE.get_unchecked(((digest[31] as usize) & 0x0f) << 2);
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    unsafe {
        let _: usize = base64url_encode_raw(digest, dst);
    }
}

/// Encodes `input` directly at `dst` and returns the number of written ASCII bytes.
///
/// # Arguments
///
/// - `&[u8]` - Raw input bytes.
/// - `*mut u8` - Destination pointer with at least `base64url_encoded_len(input.len())` writable bytes.
///
/// # Returns
///
/// - `usize` - Number of ASCII bytes written.
#[inline(always)]
pub(crate) unsafe fn base64url_encode_raw(input: &[u8], mut dst: *mut u8) -> usize {
    let add_len: usize = base64url_encoded_len(input.len());
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let rest: &[u8] = {
        let len: usize = input.len();
        if len >= 48 {
            let aligned: usize = len - (len % 3);
            let dst_base: *mut u8 = dst;
            let src_base: *const u8 = input.as_ptr();
            // SAFETY: Caller guarantees `dst` has `add_len` writable bytes and NEON is baseline on aarch64.
            unsafe {
                let tbl_ptr: *const u8 = B64URL_ENCODE.as_ptr();
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(tbl_ptr),
                    vld1q_u8(tbl_ptr.add(16)),
                    vld1q_u8(tbl_ptr.add(32)),
                    vld1q_u8(tbl_ptr.add(48)),
                );
                let mask_3f: uint8x16_t = vdupq_n_u8(0x3f);
                let mut src_off: usize = 0;
                while src_off + 96 <= aligned {
                    let r0: uint8x16x3_t = vld3q_u8(src_base.add(src_off));
                    let r1: uint8x16x3_t = vld3q_u8(src_base.add(src_off + 48));
                    let a0: uint8x16_t = vshrq_n_u8(r0.0, 2);
                    let a1: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(r0.1, 4), r0.0, 4), mask_3f);
                    let a2: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(r0.2, 6), r0.1, 2), mask_3f);
                    let a3: uint8x16_t = vandq_u8(r0.2, mask_3f);
                    let b0: uint8x16_t = vshrq_n_u8(r1.0, 2);
                    let b1: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(r1.1, 4), r1.0, 4), mask_3f);
                    let b2: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(r1.2, 6), r1.1, 2), mask_3f);
                    let b3: uint8x16_t = vandq_u8(r1.2, mask_3f);
                    vst4q_u8(
                        dst,
                        uint8x16x4_t(
                            vqtbl4q_u8(tbl, a0),
                            vqtbl4q_u8(tbl, a1),
                            vqtbl4q_u8(tbl, a2),
                            vqtbl4q_u8(tbl, a3),
                        ),
                    );
                    vst4q_u8(
                        dst.add(64),
                        uint8x16x4_t(
                            vqtbl4q_u8(tbl, b0),
                            vqtbl4q_u8(tbl, b1),
                            vqtbl4q_u8(tbl, b2),
                            vqtbl4q_u8(tbl, b3),
                        ),
                    );
                    src_off += 96;
                    dst = dst.add(128);
                }
                while src_off + 48 <= aligned {
                    let raw: uint8x16x3_t = vld3q_u8(src_base.add(src_off));
                    let i0: uint8x16_t = vshrq_n_u8(raw.0, 2);
                    let i1: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.1, 4), raw.0, 4), mask_3f);
                    let i2: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.2, 6), raw.1, 2), mask_3f);
                    let i3: uint8x16_t = vandq_u8(raw.2, mask_3f);
                    vst4q_u8(
                        dst,
                        uint8x16x4_t(
                            vqtbl4q_u8(tbl, i0),
                            vqtbl4q_u8(tbl, i1),
                            vqtbl4q_u8(tbl, i2),
                            vqtbl4q_u8(tbl, i3),
                        ),
                    );
                    src_off += 48;
                    dst = dst.add(64);
                }
                if src_off < aligned {
                    let tail_src: usize = aligned - 48;
                    let tail_dst: usize = (tail_src / 3) * 4;
                    let raw: uint8x16x3_t = vld3q_u8(src_base.add(tail_src));
                    let i0: uint8x16_t = vshrq_n_u8(raw.0, 2);
                    let i1: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.1, 4), raw.0, 4), mask_3f);
                    let i2: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.2, 6), raw.1, 2), mask_3f);
                    let i3: uint8x16_t = vandq_u8(raw.2, mask_3f);
                    vst4q_u8(
                        dst_base.add(tail_dst),
                        uint8x16x4_t(
                            vqtbl4q_u8(tbl, i0),
                            vqtbl4q_u8(tbl, i1),
                            vqtbl4q_u8(tbl, i2),
                            vqtbl4q_u8(tbl, i3),
                        ),
                    );
                    dst = dst_base.add((aligned / 3) * 4);
                }
            }
            &input[aligned..]
        } else if len >= 24 {
            let aligned: usize = len - (len % 3);
            let dst_base: *mut u8 = dst;
            let src_base: *const u8 = input.as_ptr();
            // SAFETY: `len >= 24` ensures both 24-byte overlapping loads lie inside `input`.
            unsafe {
                let tbl_ptr: *const u8 = B64URL_ENCODE.as_ptr();
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(tbl_ptr),
                    vld1q_u8(tbl_ptr.add(16)),
                    vld1q_u8(tbl_ptr.add(32)),
                    vld1q_u8(tbl_ptr.add(48)),
                );
                let mask_3f: uint8x8_t = vdup_n_u8(0x3f);
                let raw0: uint8x8x3_t = vld3_u8(src_base);
                let i0: uint8x8_t = vshr_n_u8(raw0.0, 2);
                let i1: uint8x8_t = vand_u8(vsli_n_u8(vshr_n_u8(raw0.1, 4), raw0.0, 4), mask_3f);
                let i2: uint8x8_t = vand_u8(vsli_n_u8(vshr_n_u8(raw0.2, 6), raw0.1, 2), mask_3f);
                let i3: uint8x8_t = vand_u8(raw0.2, mask_3f);
                vst4_u8(
                    dst_base,
                    uint8x8x4_t(
                        vqtbl4_u8(tbl, i0),
                        vqtbl4_u8(tbl, i1),
                        vqtbl4_u8(tbl, i2),
                        vqtbl4_u8(tbl, i3),
                    ),
                );
                if aligned > 24 {
                    let tail_src: usize = aligned - 24;
                    let tail_dst: usize = (tail_src / 3) * 4;
                    let raw1: uint8x8x3_t = vld3_u8(src_base.add(tail_src));
                    let j0: uint8x8_t = vshr_n_u8(raw1.0, 2);
                    let j1: uint8x8_t =
                        vand_u8(vsli_n_u8(vshr_n_u8(raw1.1, 4), raw1.0, 4), mask_3f);
                    let j2: uint8x8_t =
                        vand_u8(vsli_n_u8(vshr_n_u8(raw1.2, 6), raw1.1, 2), mask_3f);
                    let j3: uint8x8_t = vand_u8(raw1.2, mask_3f);
                    vst4_u8(
                        dst_base.add(tail_dst),
                        uint8x8x4_t(
                            vqtbl4_u8(tbl, j0),
                            vqtbl4_u8(tbl, j1),
                            vqtbl4_u8(tbl, j2),
                            vqtbl4_u8(tbl, j3),
                        ),
                    );
                }
                dst = dst_base.add((aligned / 3) * 4);
            }
            &input[aligned..]
        } else if len >= 12 {
            let aligned: usize = len - (len % 3);
            let dst_base: *mut u8 = dst;
            let src_base: *const u8 = input.as_ptr();
            unsafe {
                let tbl_ptr: *const u8 = B64URL_ENCODE.as_ptr();
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(tbl_ptr),
                    vld1q_u8(tbl_ptr.add(16)),
                    vld1q_u8(tbl_ptr.add(32)),
                    vld1q_u8(tbl_ptr.add(48)),
                );
                let shuf: uint8x16_t = vld1q_u8(B64URL_ENC12_SHUF.as_ptr());
                let raw0: uint8x16_t = if len >= 16 {
                    vld1q_u8(src_base)
                } else {
                    vcombine_u8(
                        vld1_u8(src_base),
                        vcreate_u8(u64::from(read_unaligned(src_base.add(8).cast::<u32>()))),
                    )
                };
                neon_b64url_encode_12_to_16(raw0, shuf, tbl, dst_base);
                if aligned > 12 {
                    let tail_src: usize = aligned - 12;
                    let tail_dst: usize = (tail_src / 3) * 4;
                    let raw1: uint8x16_t = vcombine_u8(
                        vld1_u8(src_base.add(tail_src)),
                        vcreate_u8(u64::from(read_unaligned(
                            src_base.add(tail_src + 8).cast::<u32>(),
                        ))),
                    );
                    neon_b64url_encode_12_to_16(raw1, shuf, tbl, dst_base.add(tail_dst));
                }
                dst = dst_base.add((aligned / 3) * 4);
            }
            &input[aligned..]
        } else {
            input
        }
    };
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    let rest: &[u8] = {
        #[cfg(target_arch = "x86_64")]
        #[cfg(target_feature = "ssse3")]
        {
            if input.len() >= 16 {
                let consumed: usize = unsafe { base64url_encode_ssse3(input, dst) };
                dst = unsafe { dst.add((consumed / 3) * 4) };
                &input[consumed..]
            } else {
                input
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(not(target_feature = "ssse3"))]
        #[cfg(not(debug_assertions))]
        {
            if input.len() >= 16 && has_x86_ssse3() {
                let consumed: usize = unsafe { base64url_encode_ssse3(input, dst) };
                dst = unsafe { dst.add((consumed / 3) * 4) };
                &input[consumed..]
            } else {
                input
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            input
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(not(target_feature = "ssse3"))]
        #[cfg(debug_assertions)]
        {
            input
        }
    };
    let (chunks, rem): (&[[u8; 3]], &[u8]) = rest.as_chunks::<3>();
    for chunk in chunks {
        let n: usize =
            ((chunk[0] as usize) << 16) | ((chunk[1] as usize) << 8) | (chunk[2] as usize);
        let p0: [u8; 2] = B64URL_PAIRS[n >> 12];
        let p1: [u8; 2] = B64URL_PAIRS[n & 0xfff];
        // SAFETY: Caller guarantees `dst` has sufficient remaining capacity.
        unsafe {
            *dst = p0[0];
            *dst.add(1) = p0[1];
            *dst.add(2) = p1[0];
            *dst.add(3) = p1[1];
            dst = dst.add(4);
        }
    }
    if rem.len() == 1 {
        let b0: usize = rem[0] as usize;
        // SAFETY: Caller guarantees 2 trailing bytes fit at `dst`.
        unsafe {
            *dst = B64URL_ENCODE[b0 >> 2];
            *dst.add(1) = B64URL_ENCODE[(b0 & 0x03) << 4];
        }
    } else if rem.len() == 2 {
        let n: usize = ((rem[0] as usize) << 4) | ((rem[1] as usize) >> 4);
        let p0: [u8; 2] = B64URL_PAIRS[n];
        // SAFETY: Caller guarantees 3 trailing bytes fit at `dst`.
        unsafe {
            *dst = p0[0];
            *dst.add(1) = p0[1];
            *dst.add(2) = B64URL_ENCODE[((rem[1] as usize) & 0x0f) << 2];
        }
    }
    add_len
}

/// Decodes a 32-byte Base64URL digest directly onto the stack without heap allocation.
///
/// # Arguments
///
/// - `&[u8]` - Base64URL-encoded bytes (43 unpadded chars, optionally `=`-padded).
///
/// # Returns
///
/// - `Option<[u8; SHA256_DIGEST_LEN]>` - Decoded 32-byte array or `None` if malformed.
#[inline(always)]
pub(crate) fn base64url_decode_32(mut bytes: &[u8]) -> Option<[u8; SHA256_DIGEST_LEN]> {
    while let Some((&b'=', rest)) = bytes.split_last() {
        bytes = rest;
    }
    if bytes.len() != 43 {
        return None;
    }
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let mut bad: u8 = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        unsafe {
            let lo_ptr: *const u8 = B64URL_NEON_LO.as_ptr();
            let tbl_lo: uint8x16x4_t = uint8x16x4_t(
                vld1q_u8(lo_ptr),
                vld1q_u8(lo_ptr.add(16)),
                vld1q_u8(lo_ptr.add(32)),
                vld1q_u8(lo_ptr.add(48)),
            );
            let tbl_hi: uint8x16_t = vld1q_u8(B64URL_NEON_HI.as_ptr());
            let consts: (uint8x16_t, uint8x16_t, uint8x16_t) =
                (vdupq_n_u8(45), vdupq_n_u8(109), vdupq_n_u8(0x80));
            let pack: uint8x16_t = vld1q_u8(B64URL_DEC16_PACK.as_ptr());
            let src_ptr: *const u8 = bytes.as_ptr();
            let dst_ptr: *mut u8 = out.as_mut_ptr();
            let e0: uint8x16_t =
                neon_b64url_decode_16_to_12(src_ptr, tbl_lo, tbl_hi, consts, pack, dst_ptr);
            let e1: uint8x16_t = neon_b64url_decode_16_to_12(
                src_ptr.add(16),
                tbl_lo,
                tbl_hi,
                consts,
                pack,
                dst_ptr.add(12),
            );
            let e2: uint8x16_t = neon_b64url_decode_16_to_12(
                src_ptr.add(24),
                tbl_lo,
                tbl_hi,
                consts,
                pack,
                dst_ptr.add(18),
            );
            bad |= vmaxvq_u8(vorrq_u8(vorrq_u8(e0, e1), e2));
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let mut src_idx: usize = 0;
        let mut dst_idx: usize = 0;
        while src_idx < 40 {
            let a: u8 = B64URL_DECODE[bytes[src_idx] as usize];
            let b: u8 = B64URL_DECODE[bytes[src_idx + 1] as usize];
            let c: u8 = B64URL_DECODE[bytes[src_idx + 2] as usize];
            let d: u8 = B64URL_DECODE[bytes[src_idx + 3] as usize];
            bad |= a | b;
            bad |= c | d;
            out[dst_idx] = (a << 2) | (b >> 4);
            out[dst_idx + 1] = (b << 4) | (c >> 2);
            out[dst_idx + 2] = (c << 6) | d;
            src_idx += 4;
            dst_idx += 3;
        }
    }
    let a: u8 = B64URL_DECODE[bytes[40] as usize];
    let b: u8 = B64URL_DECODE[bytes[41] as usize];
    let c: u8 = B64URL_DECODE[bytes[42] as usize];
    bad |= a | b;
    bad |= c;
    if ((bad & 0x80) | (c & 0x03)) != 0 {
        return None;
    }
    out[30] = (a << 2) | (b >> 4);
    out[31] = (b << 4) | (c >> 2);
    Some(out)
}
