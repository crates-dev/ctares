use super::*;

/// Compresses one 64-byte message block in NEON registers using ARMv8 SHA-2 instructions.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `uint32x4_t` - Message schedule words `W[0..4]`.
/// - `uint32x4_t` - Message schedule words `W[4..8]`.
/// - `uint32x4_t` - Message schedule words `W[8..12]`.
/// - `uint32x4_t` - Message schedule words `W[12..16]`.
/// - `*const u32` - Pointer to the 64-word `SHA256_K` constant table.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Updated `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_regs_aarch64(
    abcd_init: uint32x4_t,
    efgh_init: uint32x4_t,
    mut m0: uint32x4_t,
    mut m1: uint32x4_t,
    mut m2: uint32x4_t,
    mut m3: uint32x4_t,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let mut abcd: uint32x4_t = abcd_init;
        let mut efgh: uint32x4_t = efgh_init;
        let mut round_group: usize = 0;
        while round_group < 48 {
            let wk0: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(round_group)));
            let t0: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk0);
            efgh = vsha256h2q_u32(efgh, t0, wk0);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let wk1: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(round_group + 4)));
            let t1: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk1);
            efgh = vsha256h2q_u32(efgh, t1, wk1);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let wk2: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(round_group + 8)));
            let t2: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk2);
            efgh = vsha256h2q_u32(efgh, t2, wk2);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let wk3: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(round_group + 12)));
            let t3: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, wk3);
            efgh = vsha256h2q_u32(efgh, t3, wk3);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            round_group += 16;
        }
        let wk12: uint32x4_t = vaddq_u32(m0, vld1q_u32(k_ptr.add(48)));
        let t12: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk12);
        efgh = vsha256h2q_u32(efgh, t12, wk12);
        let wk13: uint32x4_t = vaddq_u32(m1, vld1q_u32(k_ptr.add(52)));
        let t13: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk13);
        efgh = vsha256h2q_u32(efgh, t13, wk13);
        let wk14: uint32x4_t = vaddq_u32(m2, vld1q_u32(k_ptr.add(56)));
        let t14: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk14);
        efgh = vsha256h2q_u32(efgh, t14, wk14);
        let wk15: uint32x4_t = vaddq_u32(m3, vld1q_u32(k_ptr.add(60)));
        let t15: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, wk15);
        efgh = vsha256h2q_u32(efgh, t15, wk15);
        (vaddq_u32(abcd, abcd_init), vaddq_u32(efgh, efgh_init))
    }
}

/// Loads one 64-byte big-endian block into 4 NEON word vectors and compresses it into `(abcd, efgh)`.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `*const u8` - Pointer to 64 readable input bytes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Updated `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_block_ptr_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    ptr: *const u8,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and 64 readable bytes at `ptr`.
    unsafe {
        let m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
        let m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32))));
        let m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48))));
        sha256_block_regs_aarch64(abcd, efgh, m0, m1, m2, m3, k_ptr)
    }
}

/// Absorbs `data` and applies SHA-256 final padding directly in NEON registers.
///
/// # Arguments
///
/// - `uint32x4_t` - Starting `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Starting `[e, f, g, h]` state vector.
/// - `u64` - Bytes already absorbed into the state (multiple of 64).
/// - `&[u8]` - Input slice to absorb and finalize.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Finalized `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn sha256_absorb_final_aarch64(
    mut abcd: uint32x4_t,
    mut efgh: uint32x4_t,
    prefix_bytes: u64,
    data: &[u8],
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `k_ptr` points to 64 `u32` constants.
    unsafe {
        let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            data.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, block.as_ptr(), k_ptr);
        }
        if rem.is_empty() {
            let zero: uint32x4_t = vdupq_n_u32(0);
            let p0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
            let p3: uint32x4_t = vsetq_lane_u32(
                bit_len as u32,
                vsetq_lane_u32((bit_len >> 32) as u32, zero, 2),
                3,
            );
            return sha256_block_regs_aarch64(abcd, efgh, p0, zero, zero, p3, k_ptr);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        copy_nonoverlapping(rem.as_ptr(), buf.as_mut_ptr(), rem.len());
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr)
    }
}

/// Converts finalized NEON `(abcd, efgh)` state vectors to a 32-byte big-endian digest.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian digest.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
pub(crate) unsafe fn sha256_regs_to_bytes_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
) -> [u8; SHA256_DIGEST_LEN] {
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    // SAFETY: `out` is 32 writable bytes and NEON is baseline on aarch64.
    unsafe {
        vst1q_u8(out.as_mut_ptr(), vrev32q_u8(vreinterpretq_u8_u32(abcd)));
        vst1q_u8(
            out.as_mut_ptr().add(16),
            vrev32q_u8(vreinterpretq_u8_u32(efgh)),
        );
    }
    out
}

/// Compresses one 64-byte block using ARMv8 SHA-2 hardware instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
unsafe fn sha256_compress_aarch64(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `state` has 8 `u32` words and `block` has 64 bytes.
    unsafe {
        let abcd0: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh0: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            sha256_block_ptr_aarch64(abcd0, efgh0, block.as_ptr(), SHA256_K.as_ptr());
        vst1q_u32(state.as_mut_ptr(), abcd);
        vst1q_u32(state.as_mut_ptr().add(4), efgh);
    }
}

/// Computes one-shot SHA-256 from a block-aligned state using ARMv8 SHA-2 without state roundtrips.
///
/// # Arguments
///
/// - `[u32; 8]` - Initial or precomputed SHA-256 state vector.
/// - `u64` - Bytes already compressed into `state`.
/// - `&[u8]` - Input message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian SHA-256 digest.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_oneshot_aarch64(
    state: [u32; 8],
    prefix_bytes: u64,
    data: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `state` has 8 `u32` words.
    unsafe {
        let abcd0: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh0: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(abcd0, efgh0, prefix_bytes, data, SHA256_K.as_ptr());
        sha256_regs_to_bytes_aarch64(abcd, efgh)
    }
}

/// Returns whether runtime CPU detection confirms ARMv8 SHA-2 instruction support.
///
/// # Returns
///
/// - `bool` - `true` when ARMv8 `sha2` instructions are supported.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_aarch64_sha2() -> bool {
    is_aarch64_feature_detected!("sha2")
}

/// Returns whether runtime CPU detection confirms x86_64 SHA-NI and SSE4.1 support.
///
/// # Returns
///
/// - `bool` - `true` when `sha` and `sse4.1` instructions are supported.
#[cfg(target_arch = "x86_64")]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[cfg(not(debug_assertions))]
#[inline(always)]
fn has_x86_sha() -> bool {
    is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1")
}

/// Compresses one 64-byte block using x86_64 Intel SHA-NI and SSE4.1 instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input 64-byte message block.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_compress_x86_sha(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    // SAFETY: Caller verified `sha` and `sse4.1` CPU support; pointers cover valid `[u32; 8]` and `[u8; 64]`.
    unsafe {
        let state_ptr: *const __m128i = state.as_ptr().cast::<__m128i>();
        let tmp_load: __m128i = _mm_loadu_si128(state_ptr);
        let st1_load: __m128i = _mm_loadu_si128(state_ptr.add(1));
        let tmp_shuf: __m128i = _mm_shuffle_epi32(tmp_load, 0xB1);
        let st1_shuf: __m128i = _mm_shuffle_epi32(st1_load, 0x1B);
        let abef_save: __m128i = _mm_alignr_epi8(tmp_shuf, st1_shuf, 8);
        let cdgh_save: __m128i = _mm_blend_epi16(st1_shuf, tmp_shuf, 0xF0);
        let mut st0: __m128i = abef_save;
        let mut st1: __m128i = cdgh_save;
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let blk_ptr: *const __m128i = block.as_ptr().cast::<__m128i>();
        let mut m0: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr), shuf_mask);
        let mut m1: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(1)), shuf_mask);
        let mut m2: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(2)), shuf_mask);
        let mut m3: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(3)), shuf_mask);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let mut round_group: usize = 0;
        while round_group < 12 {
            let mut msg: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(round_group)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg);
            msg = _mm_shuffle_epi32(msg, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg);
            m0 = _mm_sha256msg1_epu32(m0, m1);
            m0 = _mm_sha256msg2_epu32(_mm_add_epi32(m0, _mm_alignr_epi8(m3, m2, 4)), m3);
            let mut msg1: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(round_group + 1)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg1);
            msg1 = _mm_shuffle_epi32(msg1, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg1);
            m1 = _mm_sha256msg1_epu32(m1, m2);
            m1 = _mm_sha256msg2_epu32(_mm_add_epi32(m1, _mm_alignr_epi8(m0, m3, 4)), m0);
            let mut msg2: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(round_group + 2)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg2);
            msg2 = _mm_shuffle_epi32(msg2, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg2);
            m2 = _mm_sha256msg1_epu32(m2, m3);
            m2 = _mm_sha256msg2_epu32(_mm_add_epi32(m2, _mm_alignr_epi8(m1, m0, 4)), m1);
            let mut msg3: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(round_group + 3)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg3);
            msg3 = _mm_shuffle_epi32(msg3, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg3);
            m3 = _mm_sha256msg1_epu32(m3, m0);
            m3 = _mm_sha256msg2_epu32(_mm_add_epi32(m3, _mm_alignr_epi8(m2, m1, 4)), m2);
            round_group += 4;
        }
        let mut msg12: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(12)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg12);
        msg12 = _mm_shuffle_epi32(msg12, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg12);
        let mut msg13: __m128i = _mm_add_epi32(m1, _mm_loadu_si128(k_ptr.add(13)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg13);
        msg13 = _mm_shuffle_epi32(msg13, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg13);
        let mut msg14: __m128i = _mm_add_epi32(m2, _mm_loadu_si128(k_ptr.add(14)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg14);
        msg14 = _mm_shuffle_epi32(msg14, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg14);
        let mut msg15: __m128i = _mm_add_epi32(m3, _mm_loadu_si128(k_ptr.add(15)));
        st1 = _mm_sha256rnds2_epu32(st1, st0, msg15);
        msg15 = _mm_shuffle_epi32(msg15, 0x0E);
        st0 = _mm_sha256rnds2_epu32(st0, st1, msg15);
        st0 = _mm_add_epi32(st0, abef_save);
        st1 = _mm_add_epi32(st1, cdgh_save);
        let out_tmp: __m128i = _mm_shuffle_epi32(st0, 0x1B);
        let out_st1: __m128i = _mm_shuffle_epi32(st1, 0xB1);
        let out_ptr: *mut __m128i = state.as_mut_ptr().cast::<__m128i>();
        _mm_storeu_si128(out_ptr, _mm_blend_epi16(out_tmp, out_st1, 0xF0));
        _mm_storeu_si128(out_ptr.add(1), _mm_alignr_epi8(out_st1, out_tmp, 8));
    }
}

/// Executes one scalar SHA-256 compression round rotating the 8 working state words in place.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Working variables `[a, b, c, d, e, f, g, h]`.
/// - `u32` - Sum `SHA256_K[i].wrapping_add(w[i])`.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[inline(always)]
fn sha256_round_scalar(v: &mut [u32; 8], kw: u32) {
    let s1: u32 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
    let ch: u32 = (v[4] & v[5]) ^ ((!v[4]) & v[6]);
    let t1: u32 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(kw);
    let s0: u32 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
    let maj: u32 = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
    let t2: u32 = s0.wrapping_add(maj);
    let next_e: u32 = v[3].wrapping_add(t1);
    let next_a: u32 = t1.wrapping_add(t2);
    v[7] = v[6];
    v[6] = v[5];
    v[5] = v[4];
    v[4] = next_e;
    v[3] = v[2];
    v[2] = v[1];
    v[1] = v[0];
    v[0] = next_a;
}

/// Compresses one 64-byte block using a rolling 16-word schedule scalar fallback.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[inline(always)]
fn sha256_compress_scalar(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    let mut w: [u32; 16] = [0u32; 16];
    let mut i: usize = 0;
    while i < 16 {
        let j: usize = i * 4;
        w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        i += 1;
    }
    let mut v: [u32; 8] = *state;
    let mut base: usize = 0;
    while base < 64 {
        if base > 0 {
            let mut k: usize = 0;
            while k < 16 {
                let w15: u32 = w[(k + 1) & 15];
                let w2: u32 = w[(k + 14) & 15];
                let s0: u32 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
                let s1: u32 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
                w[k] = w[k]
                    .wrapping_add(s0)
                    .wrapping_add(w[(k + 9) & 15])
                    .wrapping_add(s1);
                k += 1;
            }
        }
        let mut r: usize = 0;
        while r < 16 {
            let idx: usize = base + r;
            sha256_round_scalar(&mut v, SHA256_K[idx].wrapping_add(w[r]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 1].wrapping_add(w[r + 1]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 2].wrapping_add(w[r + 2]));
            sha256_round_scalar(&mut v, SHA256_K[idx + 3].wrapping_add(w[r + 3]));
            r += 4;
        }
        base += 16;
    }
    let mut s: usize = 0;
    while s < 8 {
        state[s] = state[s].wrapping_add(v[s]);
        s += 1;
    }
}

/// Compresses one 64-byte block into the 8-word SHA-256 state.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Mutable SHA-256 state vector.
/// - `&[u8; SHA256_BLOCK_LEN]` - Input message block.
#[inline(always)]
pub(crate) fn sha256_compress(state: &mut [u32; 8], block: &[u8; SHA256_BLOCK_LEN]) {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed by `target_feature = "sha2"` or Apple Silicon macOS.
        unsafe {
            sha256_compress_aarch64(state, block);
        }
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
    #[cfg(not(debug_assertions))]
    {
        if has_aarch64_sha2() {
            // SAFETY: Runtime feature check confirmed ARMv8 `sha2` support.
            unsafe {
                sha256_compress_aarch64(state, block);
            }
            return;
        }
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
    #[cfg(debug_assertions)]
    {
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(target_feature = "sha")]
    #[cfg(target_feature = "sse4.1")]
    {
        // SAFETY: Compile-time target features guarantee `sha` and `sse4.1` support.
        unsafe {
            sha256_compress_x86_sha(state, block);
        }
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
    #[cfg(not(debug_assertions))]
    {
        if has_x86_sha() {
            // SAFETY: Runtime feature detection confirmed `sha` and `sse4.1` support.
            unsafe {
                sha256_compress_x86_sha(state, block);
            }
            return;
        }
        sha256_compress_scalar(state, block);
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
    #[cfg(debug_assertions)]
    {
        sha256_compress_scalar(state, block);
    }
    #[cfg(not(target_arch = "x86_64"))]
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        sha256_compress_scalar(state, block);
    }
}

/// Serializes an 8-word SHA-256 state vector into a 32-byte big-endian digest array.
///
/// # Arguments
///
/// - `&[u32; 8]` - Final SHA-256 state vector.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte big-endian digest.
#[inline(always)]
pub(crate) fn sha256_state_to_bytes(state: &[u32; 8]) -> [u8; SHA256_DIGEST_LEN] {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: `state` holds 8 `u32` words and NEON is baseline on aarch64.
        unsafe {
            let abcd: uint32x4_t = vld1q_u32(state.as_ptr());
            let efgh: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
            sha256_regs_to_bytes_aarch64(abcd, efgh)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
        let mut i: usize = 0;
        while i < 8 {
            let b: [u8; 4] = state[i].to_be_bytes();
            let off: usize = i * 4;
            out[off] = b[0];
            out[off + 1] = b[1];
            out[off + 2] = b[2];
            out[off + 3] = b[3];
            i += 1;
        }
        out
    }
}

/// Computes SHA-256 over `data` starting from `state` with `prefix_bytes` already hashed.
///
/// # Arguments
///
/// - `[u32; 8]` - Initial or precomputed SHA-256 state vector.
/// - `u64` - Number of bytes already compressed into `state` (multiple of 64).
/// - `&[u8]` - Input byte slice to absorb and finalize.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte SHA-256 digest.
#[inline]
pub(crate) fn sha256_oneshot_from_state(
    state: [u32; 8],
    prefix_bytes: u64,
    data: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe { sha256_oneshot_aarch64(state, prefix_bytes, data) }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime detection confirmed ARMv8 `sha2` support.
            return unsafe { sha256_oneshot_aarch64(state, prefix_bytes, data) };
        }
        let mut running: [u32; 8] = state;
        let total_bytes: u64 = prefix_bytes.wrapping_add(data.len() as u64);
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            data.as_chunks::<SHA256_BLOCK_LEN>();
        for block in chunks {
            sha256_compress(&mut running, block);
        }
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        buf[..rem.len()].copy_from_slice(rem);
        buf[rem.len()] = 0x80;
        if rem.len() >= 56 {
            sha256_compress(&mut running, &buf);
            buf = [0u8; SHA256_BLOCK_LEN];
        }
        let bit_len: u64 = total_bytes.wrapping_mul(8);
        buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        sha256_compress(&mut running, &buf);
        sha256_state_to_bytes(&running)
    }
}

/// Computes the one-shot FIPS 180-4 SHA-256 digest of `data`.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte SHA-256 digest.
#[inline]
pub fn sha256(data: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
    sha256_oneshot_from_state(SHA256_INIT_STATE, 0, data)
}

/// Performs constant-time byte-slice equality comparison without early exit on mismatches.
///
/// # Arguments
///
/// - `&[u8]` - First slice.
/// - `&[u8]` - Second slice.
///
/// # Returns
///
/// - `bool` - `true` iff both slices have identical length and contents.
#[inline(never)]
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        let (a_chunks, a_rem): (&[[u8; 16]], &[u8]) = a.as_chunks::<16>();
        let (b_chunks, b_rem): (&[[u8; 16]], &[u8]) = b.as_chunks::<16>();
        let mut acc: uint8x16_t = unsafe { vdupq_n_u8(0) };
        for (ac, bc) in a_chunks.iter().zip(b_chunks.iter()) {
            // SAFETY: Both pointers reference valid 16-byte arrays and NEON is baseline on aarch64.
            unsafe {
                let va: uint8x16_t = vld1q_u8(ac.as_ptr());
                let vb: uint8x16_t = vld1q_u8(bc.as_ptr());
                acc = vorrq_u8(acc, veorq_u8(va, vb));
            }
        }
        let mut diff8: u8 = unsafe { vmaxvq_u8(acc) };
        for (&x, &y) in a_rem.iter().zip(b_rem.iter()) {
            diff8 |= x ^ y;
        }
        black_box(diff8) == 0
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let mut diff64: u64 = 0;
        let (a_chunks, a_rem): (&[[u8; 8]], &[u8]) = a.as_chunks::<8>();
        let (b_chunks, b_rem): (&[[u8; 8]], &[u8]) = b.as_chunks::<8>();
        for (ac, bc) in a_chunks.iter().zip(b_chunks.iter()) {
            diff64 |= u64::from_ne_bytes(*ac) ^ u64::from_ne_bytes(*bc);
        }
        let mut diff8: u8 = 0;
        for (&x, &y) in a_rem.iter().zip(b_rem.iter()) {
            diff8 |= x ^ y;
        }
        black_box(diff64 | u64::from(diff8)) == 0
    }
}

/// Encodes a byte slice as lowercase hexadecimal text.
///
/// # Arguments
///
/// - `&[u8]` - Raw input bytes.
///
/// # Returns
///
/// - `String` - Lowercase hex string of length `2 * bytes.len()`.
#[inline]
pub fn hex_encode(bytes: &[u8]) -> String {
    let out_len: usize = bytes.len() * 2;
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let mut dst: *mut u8 = out.as_mut_ptr();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let rem: &[u8] = {
        let (chunks, tail): (&[[u8; 16]], &[u8]) = bytes.as_chunks::<16>();
        if !chunks.is_empty() {
            // SAFETY: `out` has capacity `2 * bytes.len()` and NEON is baseline on aarch64.
            unsafe {
                let hex_tbl: uint8x16_t = vld1q_u8(HEX_LOWER_ALPHABET.as_ptr());
                let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
                for chunk in chunks {
                    let raw: uint8x16_t = vld1q_u8(chunk.as_ptr());
                    let hi: uint8x16_t = vqtbl1q_u8(hex_tbl, vshrq_n_u8(raw, 4));
                    let lo: uint8x16_t = vqtbl1q_u8(hex_tbl, vandq_u8(raw, mask_0f));
                    vst2q_u8(dst, uint8x16x2_t(hi, lo));
                    dst = dst.add(32);
                }
            }
        }
        tail
    };
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    let rem: &[u8] = bytes;
    for &b in rem {
        let pair: [u8; 2] = HEX_LOWER_PAIRS[b as usize];
        // SAFETY: `dst` has 2 remaining writable bytes per input byte.
        unsafe {
            *dst = pair[0];
            *dst.add(1) = pair[1];
            dst = dst.add(2);
        }
    }
    unsafe {
        out.set_len(out_len);
        String::from_utf8_unchecked(out)
    }
}

/// Decodes a hexadecimal string into bytes (case-insensitive).
///
/// # Arguments
///
/// - `&str` - Hex string with even length.
///
/// # Returns
///
/// - `Option<Vec<u8>>` - Decoded bytes or `None` on odd length or invalid hex digit.
#[inline]
pub fn hex_decode(input: &str) -> Option<Vec<u8>> {
    let bytes: &[u8] = input.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let out_len: usize = bytes.len() / 2;
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let mut dst: *mut u8 = out.as_mut_ptr();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let rem: &[u8] = {
        let (chunks, tail): (&[[u8; 32]], &[u8]) = bytes.as_chunks::<32>();
        if !chunks.is_empty() {
            // SAFETY: `out` has capacity `out_len >= chunks.len() * 16` and NEON is baseline on aarch64.
            unsafe {
                let v_zero: uint8x16_t = vdupq_n_u8(b'0');
                let v_lower: uint8x16_t = vdupq_n_u8(0x20);
                let v_a: uint8x16_t = vdupq_n_u8(b'a');
                let v_10: uint8x16_t = vdupq_n_u8(10);
                let v_6: uint8x16_t = vdupq_n_u8(6);
                let mut all_valid: uint8x16_t = vdupq_n_u8(0xff);
                for chunk in chunks {
                    let pairs: uint8x16x2_t = vld2q_u8(chunk.as_ptr());
                    let hi_num: uint8x16_t = vsubq_u8(pairs.0, v_zero);
                    let hi_is_num: uint8x16_t = vcltq_u8(hi_num, v_10);
                    let hi_hex: uint8x16_t = vsubq_u8(vorrq_u8(pairs.0, v_lower), v_a);
                    let hi_is_hex: uint8x16_t = vcltq_u8(hi_hex, v_6);
                    let hi_nib: uint8x16_t = vbslq_u8(hi_is_num, hi_num, vaddq_u8(hi_hex, v_10));
                    let lo_num: uint8x16_t = vsubq_u8(pairs.1, v_zero);
                    let lo_is_num: uint8x16_t = vcltq_u8(lo_num, v_10);
                    let lo_hex: uint8x16_t = vsubq_u8(vorrq_u8(pairs.1, v_lower), v_a);
                    let lo_is_hex: uint8x16_t = vcltq_u8(lo_hex, v_6);
                    let lo_nib: uint8x16_t = vbslq_u8(lo_is_num, lo_num, vaddq_u8(lo_hex, v_10));
                    all_valid = vandq_u8(
                        all_valid,
                        vandq_u8(
                            vorrq_u8(hi_is_num, hi_is_hex),
                            vorrq_u8(lo_is_num, lo_is_hex),
                        ),
                    );
                    vst1q_u8(dst, vsliq_n_u8(lo_nib, hi_nib, 4));
                    dst = dst.add(16);
                }
                if vminvq_u8(all_valid) == 0 {
                    return None;
                }
            }
        }
        tail
    };
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    let rem: &[u8] = bytes;
    let mut i: usize = 0;
    while i < rem.len() {
        let hi: u8 = HEX_DECODE[rem[i] as usize];
        let lo: u8 = HEX_DECODE[rem[i + 1] as usize];
        if (hi | lo) == 0xff {
            return None;
        }
        // SAFETY: `dst` has 1 writable byte per input pair.
        unsafe {
            *dst = (hi << 4) | lo;
            dst = dst.add(1);
        }
        i += 2;
    }
    unsafe {
        out.set_len(out_len);
    }
    Some(out)
}
