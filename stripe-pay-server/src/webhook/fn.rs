use super::*;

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
fn has_aarch64_sha2() -> bool {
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

/// Executes one scalar SHA-256 round updating the 8-word working state in place.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Working state `[a, b, c, d, e, f, g, h]`.
/// - `u32` - Pre-summed `K[i] + W[i]` term.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[inline(always)]
fn sha256_round_scalar(v: &mut [u32; 8], kw: u32) {
    let s1: u32 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
    let ch: u32 = (v[4] & v[5]) ^ ((!v[4]) & v[6]);
    let temp1: u32 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(kw);
    let s0: u32 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
    let maj: u32 = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
    let temp2: u32 = s0.wrapping_add(maj);
    v[7] = v[6];
    v[6] = v[5];
    v[5] = v[4];
    v[4] = v[3].wrapping_add(temp1);
    v[3] = v[2];
    v[2] = v[1];
    v[1] = v[0];
    v[0] = temp1.wrapping_add(temp2);
}

/// Compresses one 64-byte SHA-256 block using rolling-schedule scalar arithmetic.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[inline]
fn sha256_compress_scalar(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w: [u32; 16] = [0u32; 16];
    let mut i: usize = 0;
    while i < 16 {
        let o: usize = i * 4;
        w[i] = u32::from_be_bytes([block[o], block[o + 1], block[o + 2], block[o + 3]]);
        i += 1;
    }
    let mut v: [u32; 8] = *state;
    let mut round: usize = 0;
    while round < 16 {
        sha256_round_scalar(&mut v, SHA256_K[round].wrapping_add(w[round]));
        round += 1;
    }
    while round < 64 {
        let mut lane: usize = 0;
        while lane < 16 {
            let w15: u32 = w[(lane + 1) & 15];
            let w2: u32 = w[(lane + 14) & 15];
            let s0: u32 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
            let s1: u32 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
            w[lane] = w[lane]
                .wrapping_add(s0)
                .wrapping_add(w[(lane + 9) & 15])
                .wrapping_add(s1);
            sha256_round_scalar(&mut v, SHA256_K[round + lane].wrapping_add(w[lane]));
            lane += 1;
        }
        round += 16;
    }
    let mut j: usize = 0;
    while j < 8 {
        state[j] = state[j].wrapping_add(v[j]);
        j += 1;
    }
}

/// Loads an 8-word SHA-256 state into Intel SHA-NI `(abef, cdgh)` XMM register layout.
///
/// # Arguments
///
/// - `&[u32; 8]` - Source SHA-256 state vector.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - SHA-NI `(abef, cdgh)` register pair.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_load_state_x86_sha(state: &[u32; 8]) -> (__m128i, __m128i) {
    unsafe {
        let state_ptr: *const __m128i = state.as_ptr().cast::<__m128i>();
        let tmp_load: __m128i = _mm_loadu_si128(state_ptr);
        let st1_load: __m128i = _mm_loadu_si128(state_ptr.add(1));
        let tmp_shuf: __m128i = _mm_shuffle_epi32(tmp_load, 0xB1);
        let st1_shuf: __m128i = _mm_shuffle_epi32(st1_load, 0x1B);
        (
            _mm_alignr_epi8(tmp_shuf, st1_shuf, 8),
            _mm_blend_epi16(st1_shuf, tmp_shuf, 0xF0),
        )
    }
}

/// Stores Intel SHA-NI `(abef, cdgh)` XMM registers into an 8-word SHA-256 state array.
///
/// # Arguments
///
/// - `__m128i` - SHA-NI `abef` register.
/// - `__m128i` - SHA-NI `cdgh` register.
/// - `&mut [u32; 8]` - Destination SHA-256 state vector.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_store_state_x86_sha(st0: __m128i, st1: __m128i, state: &mut [u32; 8]) {
    unsafe {
        let out_tmp: __m128i = _mm_shuffle_epi32(st0, 0x1B);
        let out_st1: __m128i = _mm_shuffle_epi32(st1, 0xB1);
        let out_ptr: *mut __m128i = state.as_mut_ptr().cast::<__m128i>();
        _mm_storeu_si128(out_ptr, _mm_blend_epi16(out_tmp, out_st1, 0xF0));
        _mm_storeu_si128(out_ptr.add(1), _mm_alignr_epi8(out_st1, out_tmp, 8));
    }
}

/// Compresses one 64-byte block directly in Intel SHA-NI XMM registers without state memory roundtrips.
///
/// # Arguments
///
/// - `__m128i` - Current `abef` register.
/// - `__m128i` - Current `cdgh` register.
/// - `*const u8` - Pointer to 64 readable input bytes.
/// - `*const __m128i` - Pointer to `SHA256_K`.
/// - `__m128i` - Byte-swap shuffle mask for big-endian `u32` words.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - Updated `(abef, cdgh)` XMM register pair.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_block_regs_x86_sha(
    abef_save: __m128i,
    cdgh_save: __m128i,
    blk_raw: *const u8,
    k_ptr: *const __m128i,
    shuf_mask: __m128i,
) -> (__m128i, __m128i) {
    unsafe {
        let mut st0: __m128i = abef_save;
        let mut st1: __m128i = cdgh_save;
        let blk_ptr: *const __m128i = blk_raw.cast::<__m128i>();
        let mut m0: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr), shuf_mask);
        let mut m1: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(1)), shuf_mask);
        let mut m2: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(2)), shuf_mask);
        let mut m3: __m128i = _mm_shuffle_epi8(_mm_loadu_si128(blk_ptr.add(3)), shuf_mask);
        let mut round_group: usize = 0;
        while round_group < 12 {
            let mut msg0: __m128i = _mm_add_epi32(m0, _mm_loadu_si128(k_ptr.add(round_group)));
            st1 = _mm_sha256rnds2_epu32(st1, st0, msg0);
            msg0 = _mm_shuffle_epi32(msg0, 0x0E);
            st0 = _mm_sha256rnds2_epu32(st0, st1, msg0);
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
        (_mm_add_epi32(st0, abef_save), _mm_add_epi32(st1, cdgh_save))
    }
}

/// Compresses one 64-byte block using x86_64 Intel SHA-NI and SSE4.1 instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn sha256_compress_x86_sha(state: &mut [u32; 8], block: &[u8; 64]) {
    // SAFETY: Caller confirmed `sha` and `sse4.1` CPU features; pointers cover valid arrays.
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (st0, st1): (__m128i, __m128i) = sha256_load_state_x86_sha(state);
        let (out0, out1): (__m128i, __m128i) =
            sha256_block_regs_x86_sha(st0, st1, block.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(out0, out1, state);
    }
}

/// Computes HMAC-SHA256 over `part1 || part2` keeping SHA-NI state resident in XMM registers.
///
/// # Arguments
///
/// - `[u32; 8]` - Precomputed inner pad midstate.
/// - `[u32; 8]` - Precomputed outer pad midstate.
/// - `&[u8]` - First message slice (`"{timestamp}."`).
/// - `&[u8]` - Second message slice (webhook payload).
///
/// # Returns
///
/// - `[u8; DIGEST_RAW_BYTES]` - Raw 32-byte HMAC-SHA256 digest.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_sha256_two_parts_x86_sha(
    mut inner: [u32; 8],
    mut outer: [u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> [u8; DIGEST_RAW_BYTES] {
    let len1: usize = part1.len();
    let len2: usize = part2.len();
    let total_msg: usize = len1 + len2;
    let mut buf: [u8; 64] = [0u8; 64];
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (mut st0, mut st1): (__m128i, __m128i) = sha256_load_state_x86_sha(&inner);
        let buf_len: usize = if total_msg >= 64 {
            let take: usize = 64 - len1;
            buf[..len1].copy_from_slice(part1);
            buf[len1..64].copy_from_slice(&part2[..take]);
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
            let (chunks, tail): (&[[u8; 64]], &[u8]) = part2[take..].as_chunks::<64>();
            for chunk in chunks {
                (st0, st1) = sha256_block_regs_x86_sha(st0, st1, chunk.as_ptr(), k_ptr, shuf_mask);
            }
            buf = [0u8; 64];
            buf[..tail.len()].copy_from_slice(tail);
            tail.len()
        } else {
            buf[..len1].copy_from_slice(part1);
            buf[len1..total_msg].copy_from_slice(part2);
            total_msg
        };
        buf[buf_len] = 0x80;
        if buf_len >= 56 {
            (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
            buf = [0u8; 64];
        }
        let total_bits: u64 = ((64 + total_msg) as u64) * 8;
        buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        (st0, st1) = sha256_block_regs_x86_sha(st0, st1, buf.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(st0, st1, &mut inner);
        let mut outer_block: [u8; 64] = [0u8; 64];
        let mut i: usize = 0;
        while i < 8 {
            outer_block[i * 4..i * 4 + 4].copy_from_slice(&inner[i].to_be_bytes());
            i += 1;
        }
        outer_block[32..64].copy_from_slice(&SHA256_OUTER_PAD_TAIL);
        let (ost0, ost1): (__m128i, __m128i) = sha256_load_state_x86_sha(&outer);
        let (fin0, fin1): (__m128i, __m128i) =
            sha256_block_regs_x86_sha(ost0, ost1, outer_block.as_ptr(), k_ptr, shuf_mask);
        sha256_store_state_x86_sha(fin0, fin1, &mut outer);
    }
    let mut digest: [u8; DIGEST_RAW_BYTES] = [0u8; DIGEST_RAW_BYTES];
    let mut j: usize = 0;
    while j < 8 {
        digest[j * 4..j * 4 + 4].copy_from_slice(&outer[j].to_be_bytes());
        j += 1;
    }
    digest
}

/// Compresses one 64-byte message block in NEON registers using ARMv8 SHA-2 instructions.
///
/// # Arguments
///
/// - `uint32x4_t` - Current `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Current `[e, f, g, h]` state vector.
/// - `uint32x4_t` - Message words `W[0..4]`.
/// - `uint32x4_t` - Message words `W[4..8]`.
/// - `uint32x4_t` - Message words `W[8..12]`.
/// - `uint32x4_t` - Message words `W[12..16]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Updated `(abcd, efgh)` state vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_regs_aarch64(
    abcd0: uint32x4_t,
    efgh0: uint32x4_t,
    mut m0: uint32x4_t,
    mut m1: uint32x4_t,
    mut m2: uint32x4_t,
    mut m3: uint32x4_t,
    kptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `kptr` points to 64 `u32` constants.
    unsafe {
        let mut abcd: uint32x4_t = abcd0;
        let mut efgh: uint32x4_t = efgh0;
        let mut round: usize = 0;
        while round < 48 {
            let t0: uint32x4_t = vaddq_u32(m0, vld1q_u32(kptr.add(round)));
            let tmp0: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, t0);
            efgh = vsha256h2q_u32(efgh, tmp0, t0);
            m0 = vsha256su1q_u32(vsha256su0q_u32(m0, m1), m2, m3);
            let t1: uint32x4_t = vaddq_u32(m1, vld1q_u32(kptr.add(round + 4)));
            let tmp1: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, t1);
            efgh = vsha256h2q_u32(efgh, tmp1, t1);
            m1 = vsha256su1q_u32(vsha256su0q_u32(m1, m2), m3, m0);
            let t2: uint32x4_t = vaddq_u32(m2, vld1q_u32(kptr.add(round + 8)));
            let tmp2: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, t2);
            efgh = vsha256h2q_u32(efgh, tmp2, t2);
            m2 = vsha256su1q_u32(vsha256su0q_u32(m2, m3), m0, m1);
            let t3: uint32x4_t = vaddq_u32(m3, vld1q_u32(kptr.add(round + 12)));
            let tmp3: uint32x4_t = abcd;
            abcd = vsha256hq_u32(abcd, efgh, t3);
            efgh = vsha256h2q_u32(efgh, tmp3, t3);
            m3 = vsha256su1q_u32(vsha256su0q_u32(m3, m0), m1, m2);
            round += 16;
        }
        let t12: uint32x4_t = vaddq_u32(m0, vld1q_u32(kptr.add(48)));
        let tmp12: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t12);
        efgh = vsha256h2q_u32(efgh, tmp12, t12);
        let t13: uint32x4_t = vaddq_u32(m1, vld1q_u32(kptr.add(52)));
        let tmp13: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t13);
        efgh = vsha256h2q_u32(efgh, tmp13, t13);
        let t14: uint32x4_t = vaddq_u32(m2, vld1q_u32(kptr.add(56)));
        let tmp14: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t14);
        efgh = vsha256h2q_u32(efgh, tmp14, t14);
        let t15: uint32x4_t = vaddq_u32(m3, vld1q_u32(kptr.add(60)));
        let tmp15: uint32x4_t = abcd;
        abcd = vsha256hq_u32(abcd, efgh, t15);
        efgh = vsha256h2q_u32(efgh, tmp15, t15);
        (vaddq_u32(abcd0, abcd), vaddq_u32(efgh0, efgh))
    }
}

/// Loads one 64-byte big-endian block and compresses it in NEON registers.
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
unsafe fn sha256_block_ptr_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    bptr: *const u8,
    kptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and 64 readable bytes at `bptr`.
    unsafe {
        let m0: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr)));
        let m1: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(16))));
        let m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(32))));
        let m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(bptr.add(48))));
        sha256_block_regs_aarch64(abcd, efgh, m0, m1, m2, m3, kptr)
    }
}

/// Compresses one 64-byte SHA-256 block using ARMv8 hardware SHA-2 crypto instructions.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn sha256_compress_aarch64(state: &mut [u32; 8], block: &[u8; 64]) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `state` has 8 words and `block` has 64 bytes.
    unsafe {
        let abcd0: uint32x4_t = vld1q_u32(state.as_ptr());
        let efgh0: uint32x4_t = vld1q_u32(state.as_ptr().add(4));
        let (abcd, efgh): (uint32x4_t, uint32x4_t) =
            sha256_block_ptr_aarch64(abcd0, efgh0, block.as_ptr(), SHA256_K.as_ptr());
        vst1q_u32(state.as_mut_ptr(), abcd);
        vst1q_u32(state.as_mut_ptr().add(4), efgh);
    }
}

/// Compresses one 64-byte SHA-256 block using hardware SHA-2 when available.
///
/// # Arguments
///
/// - `&mut [u32; 8]` - Running SHA-256 state.
/// - `&[u8; 64]` - 64-byte input block.
#[inline]
pub(crate) fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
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
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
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
        // SAFETY: Compile-time features guarantee `sha` and `sse4.1`.
        unsafe {
            sha256_compress_x86_sha(state, block);
        }
    }
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
    #[cfg(not(debug_assertions))]
    {
        if has_x86_sha() {
            // SAFETY: Runtime check confirmed `sha` and `sse4.1`.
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

/// Computes the raw 32-byte SHA-256 digest of a single byte slice.
///
/// # Arguments
///
/// - `&[u8]` - Input bytes to hash.
///
/// # Returns
///
/// - `[u8; DIGEST_RAW_BYTES]` - SHA-256 digest bytes.
fn sha256_digest_slice(data: &[u8]) -> [u8; DIGEST_RAW_BYTES] {
    let mut state: [u32; 8] = SHA256_IV;
    let (chunks, rem): (&[[u8; 64]], &[u8]) = data.as_chunks::<64>();
    for chunk in chunks {
        sha256_compress(&mut state, chunk);
    }
    let mut tail: [u8; 64] = [0u8; 64];
    let rem_len: usize = rem.len();
    tail[..rem_len].copy_from_slice(rem);
    tail[rem_len] = 0x80;
    if rem_len >= 56 {
        sha256_compress(&mut state, &tail);
        tail = [0u8; 64];
    }
    let bit_len: u64 = (data.len() as u64) * 8;
    tail[56..64].copy_from_slice(&bit_len.to_be_bytes());
    sha256_compress(&mut state, &tail);
    let mut out: [u8; DIGEST_RAW_BYTES] = [0u8; DIGEST_RAW_BYTES];
    let mut i: usize = 0;
    while i < 8 {
        out[i * 4..i * 4 + 4].copy_from_slice(&state[i].to_be_bytes());
        i += 1;
    }
    out
}

/// Precomputes the inner (`ipad`) and outer (`opad`) SHA-256 midstates for `key`.
///
/// # Arguments
///
/// - `&[u8]` - HMAC secret key bytes.
///
/// # Returns
///
/// - `([u32; 8], [u32; 8])` - `(inner_state, outer_state)` after compressing the 64-byte pad blocks.
pub(crate) fn hmac_sha256_key_states(key: &[u8]) -> ([u32; 8], [u32; 8]) {
    let mut key_block: [u8; 64] = [0u8; 64];
    if key.len() > 64 {
        let hashed: [u8; DIGEST_RAW_BYTES] = sha256_digest_slice(key);
        key_block[..DIGEST_RAW_BYTES].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad: [u8; 64] = [0u8; 64];
    let mut opad: [u8; 64] = [0u8; 64];
    let mut i: usize = 0;
    while i < 64 {
        ipad[i] = key_block[i] ^ 0x36;
        opad[i] = key_block[i] ^ 0x5c;
        i += 1;
    }
    let mut inner_state: [u32; 8] = SHA256_IV;
    let mut outer_state: [u32; 8] = SHA256_IV;
    sha256_compress(&mut inner_state, &ipad);
    sha256_compress(&mut outer_state, &opad);
    (inner_state, outer_state)
}

/// Copies `len <= 64` bytes inline without calling libc `memcpy` so NEON registers stay live.
///
/// # Arguments
///
/// - `*const u8` - Source byte pointer.
/// - `*mut u8` - Non-overlapping destination byte pointer.
/// - `usize` - Byte count in `0..=64`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn copy_short_le64(src: *const u8, dst: *mut u8, len: usize) {
    // SAFETY: Caller guarantees `len <= 64`, `src` is readable for `len`, and `dst` is writable for `len`.
    unsafe {
        if len >= 32 {
            vst1q_u8(dst, vld1q_u8(src));
            vst1q_u8(dst.add(16), vld1q_u8(src.add(16)));
            vst1q_u8(dst.add(len - 32), vld1q_u8(src.add(len - 32)));
            vst1q_u8(dst.add(len - 16), vld1q_u8(src.add(len - 16)));
        } else if len >= 16 {
            vst1q_u8(dst, vld1q_u8(src));
            vst1q_u8(dst.add(len - 16), vld1q_u8(src.add(len - 16)));
        } else if len >= 8 {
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
        } else if len > 0 {
            *dst = *src;
            *dst.add(len >> 1) = *src.add(len >> 1);
            *dst.add(len - 1) = *src.add(len - 1);
        }
    }
}

/// Computes HMAC-SHA256 over `part1 || part2` directly in NEON registers using ARMv8 SHA-2.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner pad midstate.
/// - `&[u32; 8]` - Precomputed outer pad midstate.
/// - `&[u8]` - Short prefix slice (`"{timestamp}."`, length `< 64`).
/// - `&[u8]` - Webhook payload bytes.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - Final HMAC-SHA256 `(abcd, efgh)` words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
unsafe fn hmac_sha256_two_parts_regs_aarch64(
    inner: &[u32; 8],
    outer: &[u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; `part1.len() <= 24 < 64`.
    unsafe {
        let kptr: *const u32 = black_box(SHA256_K.as_ptr());
        let mut abcd: uint32x4_t = vld1q_u32(inner.as_ptr());
        let mut efgh: uint32x4_t = vld1q_u32(inner.as_ptr().add(4));
        let len1: usize = part1.len();
        let len2: usize = part2.len();
        let total_msg: usize = len1 + len2;
        let total_bits: u64 = ((64 + total_msg) as u64) * 8;
        let mut buf_uninit: MaybeUninit<[u8; 64]> = MaybeUninit::uninit();
        let buf_ptr: *mut u8 = buf_uninit.as_mut_ptr().cast::<u8>();
        let tail_len: usize;
        if total_msg >= 64 {
            let take: usize = 64 - len1;
            copy_short_le64(part1.as_ptr(), buf_ptr, len1);
            copy_short_le64(part2.as_ptr(), buf_ptr.add(len1), take);
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf_ptr, kptr);
            let rest: &[u8] = &part2[take..];
            let (chunks, tail): (&[[u8; 64]], &[u8]) = rest.as_chunks::<64>();
            for chunk in chunks {
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, chunk.as_ptr(), kptr);
            }
            tail_len = tail.len();
            if tail_len == 0 {
                let zero: uint32x4_t = vdupq_n_u32(0);
                let p0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
                let p3: uint32x4_t = vsetq_lane_u32(
                    total_bits as u32,
                    vsetq_lane_u32((total_bits >> 32) as u32, zero, 2),
                    3,
                );
                (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, p0, zero, zero, p3, kptr);
                let out_abcd: uint32x4_t = vld1q_u32(outer.as_ptr());
                let out_efgh: uint32x4_t = vld1q_u32(outer.as_ptr().add(4));
                let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
                return sha256_block_regs_aarch64(out_abcd, out_efgh, abcd, efgh, p0, pad3, kptr);
            }
            let zero_b: uint8x16_t = vdupq_n_u8(0);
            vst1q_u8(buf_ptr, zero_b);
            vst1q_u8(buf_ptr.add(16), zero_b);
            vst1q_u8(buf_ptr.add(32), zero_b);
            vst1q_u8(buf_ptr.add(48), zero_b);
            copy_short_le64(tail.as_ptr(), buf_ptr, tail_len);
        } else {
            let zero_b: uint8x16_t = vdupq_n_u8(0);
            vst1q_u8(buf_ptr, zero_b);
            vst1q_u8(buf_ptr.add(16), zero_b);
            vst1q_u8(buf_ptr.add(32), zero_b);
            vst1q_u8(buf_ptr.add(48), zero_b);
            copy_short_le64(part1.as_ptr(), buf_ptr, len1);
            copy_short_le64(part2.as_ptr(), buf_ptr.add(len1), len2);
            tail_len = total_msg;
        }
        *buf_ptr.add(tail_len) = 0x80;
        if tail_len >= 56 {
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf_ptr, kptr);
            let zero: uint32x4_t = vdupq_n_u32(0);
            let p3: uint32x4_t = vsetq_lane_u32(
                total_bits as u32,
                vsetq_lane_u32((total_bits >> 32) as u32, zero, 2),
                3,
            );
            (abcd, efgh) = sha256_block_regs_aarch64(abcd, efgh, zero, zero, zero, p3, kptr);
        } else {
            write_unaligned(buf_ptr.add(56).cast::<u64>(), total_bits.to_be());
            (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf_ptr, kptr);
        }
        let out_abcd: uint32x4_t = vld1q_u32(outer.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer.as_ptr().add(4));
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        sha256_block_regs_aarch64(out_abcd, out_efgh, abcd, efgh, pad2, pad3, kptr)
    }
}

/// Encodes finalized NEON `(abcd, efgh)` words into 64 lowercase ASCII hex bytes using NEON.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
///
/// # Returns
///
/// - `[u8; DIGEST_HEX_CHARS]` - 64 lowercase hexadecimal ASCII bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn encode_hex_regs_aarch64(abcd: uint32x4_t, efgh: uint32x4_t) -> [u8; DIGEST_HEX_CHARS] {
    let mut out: [u8; DIGEST_HEX_CHARS] = [0u8; DIGEST_HEX_CHARS];
    // SAFETY: `out` has 64 writable bytes and NEON is baseline on aarch64.
    unsafe {
        let lut: uint8x16_t = vld1q_u8(HEX_LOWER_LUT.as_ptr());
        let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
        let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(abcd));
        let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(efgh));
        let hi0: uint8x16_t = vqtbl1q_u8(lut, vshrq_n_u8(b0, 4));
        let lo0: uint8x16_t = vqtbl1q_u8(lut, vandq_u8(b0, mask_0f));
        let hi1: uint8x16_t = vqtbl1q_u8(lut, vshrq_n_u8(b1, 4));
        let lo1: uint8x16_t = vqtbl1q_u8(lut, vandq_u8(b1, mask_0f));
        let dst: *mut u8 = out.as_mut_ptr();
        vst1q_u8(dst, vzip1q_u8(hi0, lo0));
        vst1q_u8(dst.add(16), vzip2q_u8(hi0, lo0));
        vst1q_u8(dst.add(32), vzip1q_u8(hi1, lo1));
        vst1q_u8(dst.add(48), vzip2q_u8(hi1, lo1));
    }
    out
}

/// Compares NEON `(abcd, efgh)` words directly against a 64-byte lowercase hex slice in constant time.
///
/// # Arguments
///
/// - `uint32x4_t` - Final `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Final `[e, f, g, h]` state vector.
/// - `&[u8; DIGEST_HEX_CHARS]` - 64-byte candidate lowercase hex signature slice.
///
/// # Returns
///
/// - `bool` - `true` iff all 64 hex ASCII bytes match in constant time.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn verify_regs_hex_eq_aarch64(
    abcd: uint32x4_t,
    efgh: uint32x4_t,
    sig_bytes: &[u8; DIGEST_HEX_CHARS],
) -> bool {
    // SAFETY: Caller verified `sig_bytes.len() == 64` and NEON is baseline on aarch64.
    unsafe {
        let lut: uint8x16_t = vld1q_u8(HEX_LOWER_LUT.as_ptr());
        let mask_0f: uint8x16_t = vdupq_n_u8(0x0f);
        let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(abcd));
        let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(efgh));
        let hi0: uint8x16_t = vqtbl1q_u8(lut, vshrq_n_u8(b0, 4));
        let lo0: uint8x16_t = vqtbl1q_u8(lut, vandq_u8(b0, mask_0f));
        let hi1: uint8x16_t = vqtbl1q_u8(lut, vshrq_n_u8(b1, 4));
        let lo1: uint8x16_t = vqtbl1q_u8(lut, vandq_u8(b1, mask_0f));
        let ptr: *const u8 = sig_bytes.as_ptr();
        let d0: uint8x16_t = veorq_u8(vzip1q_u8(hi0, lo0), vld1q_u8(ptr));
        let d1: uint8x16_t = veorq_u8(vzip2q_u8(hi0, lo0), vld1q_u8(ptr.add(16)));
        let d2: uint8x16_t = veorq_u8(vzip1q_u8(hi1, lo1), vld1q_u8(ptr.add(32)));
        let d3: uint8x16_t = veorq_u8(vzip2q_u8(hi1, lo1), vld1q_u8(ptr.add(48)));
        let diff: uint8x16_t = vorrq_u8(vorrq_u8(d0, d1), vorrq_u8(d2, d3));
        black_box(vmaxvq_u8(diff)) == 0
    }
}

/// Computes HMAC-SHA256 over `part1 || part2` from precomputed key midstates (portable fallback).
///
/// # Arguments
///
/// - `[u32; 8]` - Precomputed inner pad midstate.
/// - `[u32; 8]` - Precomputed outer pad midstate.
/// - `&[u8]` - First message slice (`"{timestamp}."`).
/// - `&[u8]` - Second message slice (webhook payload).
///
/// # Returns
///
/// - `[u8; DIGEST_RAW_BYTES]` - Raw 32-byte HMAC-SHA256 digest.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline]
fn hmac_sha256_two_parts_portable(
    inner: [u32; 8],
    outer: [u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> [u8; DIGEST_RAW_BYTES] {
    #[cfg(all(target_arch = "x86_64", target_feature = "sha"))]
    {
        unsafe { hmac_sha256_two_parts_x86_sha(inner, outer, part1, part2) }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
    {
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if has_x86_sha() {
            return unsafe { hmac_sha256_two_parts_x86_sha(inner, outer, part1, part2) };
        }
        let mut inner: [u32; 8] = inner;
        let mut outer: [u32; 8] = outer;
        let len1: usize = part1.len();
        let len2: usize = part2.len();
        let total_msg: usize = len1 + len2;
        let mut buf: [u8; 64] = [0u8; 64];
        let buf_len: usize = if total_msg >= 64 {
            let take: usize = 64 - len1;
            buf[..len1].copy_from_slice(part1);
            buf[len1..64].copy_from_slice(&part2[..take]);
            sha256_compress(&mut inner, &buf);
            let (chunks, tail): (&[[u8; 64]], &[u8]) = part2[take..].as_chunks::<64>();
            for chunk in chunks {
                sha256_compress(&mut inner, chunk);
            }
            buf = [0u8; 64];
            buf[..tail.len()].copy_from_slice(tail);
            tail.len()
        } else {
            buf[..len1].copy_from_slice(part1);
            buf[len1..total_msg].copy_from_slice(part2);
            total_msg
        };
        buf[buf_len] = 0x80;
        if buf_len >= 56 {
            sha256_compress(&mut inner, &buf);
            buf = [0u8; 64];
        }
        let total_bits: u64 = ((64 + total_msg) as u64) * 8;
        buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        sha256_compress(&mut inner, &buf);
        let mut outer_block: [u8; 64] = [0u8; 64];
        let mut i: usize = 0;
        while i < 8 {
            outer_block[i * 4..i * 4 + 4].copy_from_slice(&inner[i].to_be_bytes());
            i += 1;
        }
        outer_block[32..64].copy_from_slice(&SHA256_OUTER_PAD_TAIL);
        sha256_compress(&mut outer, &outer_block);
        let mut digest: [u8; DIGEST_RAW_BYTES] = [0u8; DIGEST_RAW_BYTES];
        let mut j: usize = 0;
        while j < 8 {
            digest[j * 4..j * 4 + 4].copy_from_slice(&outer[j].to_be_bytes());
            j += 1;
        }
        digest
    }
}

/// Encodes a 32-byte digest into 64 lowercase ASCII hex bytes using a 2-byte pair table.
///
/// # Arguments
///
/// - `&[u8; DIGEST_RAW_BYTES]` - Raw 32-byte digest.
///
/// # Returns
///
/// - `[u8; DIGEST_HEX_CHARS]` - Lowercase ASCII hexadecimal bytes.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline(always)]
fn encode_hex_32(digest: &[u8; DIGEST_RAW_BYTES]) -> [u8; DIGEST_HEX_CHARS] {
    let mut out: [u8; DIGEST_HEX_CHARS] = [0u8; DIGEST_HEX_CHARS];
    let mut i: usize = 0;
    while i < DIGEST_RAW_BYTES {
        let p: usize = (digest[i] as usize) * 2;
        out[i * 2] = HEX_LOWER_PAIRS[p];
        out[i * 2 + 1] = HEX_LOWER_PAIRS[p + 1];
        i += 1;
    }
    out
}

/// Computes the 64-byte lowercase hex HMAC-SHA256 of `part1 || part2` from cached midstates.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner pad midstate.
/// - `&[u32; 8]` - Precomputed outer pad midstate.
/// - `&[u8]` - First message slice (`"{timestamp}."`).
/// - `&[u8]` - Second message slice (webhook payload).
///
/// # Returns
///
/// - `[u8; DIGEST_HEX_CHARS]` - Lowercase ASCII hexadecimal digest bytes.
#[inline]
pub(crate) fn hmac_sha256_two_parts_hex(
    inner: &[u32; 8],
    outer: &[u32; 8],
    part1: &[u8],
    part2: &[u8],
) -> [u8; DIGEST_HEX_CHARS] {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        unsafe {
            let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                hmac_sha256_two_parts_regs_aarch64(inner, outer, part1, part2);
            encode_hex_regs_aarch64(abcd, efgh)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2` support.
            return unsafe {
                let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                    hmac_sha256_two_parts_regs_aarch64(inner, outer, part1, part2);
                encode_hex_regs_aarch64(abcd, efgh)
            };
        }
        let digest: [u8; DIGEST_RAW_BYTES] =
            hmac_sha256_two_parts_portable(*inner, *outer, part1, part2);
        encode_hex_32(&digest)
    }
}

/// Computes HMAC-SHA256 of `part1 || part2` and verifies it against `sig_bytes` in constant time.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner pad midstate.
/// - `&[u32; 8]` - Precomputed outer pad midstate.
/// - `&[u8]` - First message slice (`"{timestamp}."`).
/// - `&[u8]` - Second message slice (webhook payload).
/// - `&[u8; DIGEST_HEX_CHARS]` - 64-byte candidate lowercase hexadecimal signature.
///
/// # Returns
///
/// - `bool` - `true` iff the computed hex digest matches `sig_bytes` in constant time.
#[inline]
pub(crate) fn hmac_sha256_two_parts_verify(
    inner: &[u32; 8],
    outer: &[u32; 8],
    part1: &[u8],
    part2: &[u8],
    sig_bytes: &[u8; DIGEST_HEX_CHARS],
) -> bool {
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    {
        // SAFETY: ARMv8 `sha2` is guaranteed; `sig_bytes` has exact length `DIGEST_HEX_CHARS`.
        unsafe {
            let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                hmac_sha256_two_parts_regs_aarch64(inner, outer, part1, part2);
            verify_regs_hex_eq_aarch64(abcd, efgh, sig_bytes)
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            // SAFETY: Runtime check confirmed ARMv8 `sha2`; `sig_bytes` has exact length 64.
            return unsafe {
                let (abcd, efgh): (uint32x4_t, uint32x4_t) =
                    hmac_sha256_two_parts_regs_aarch64(inner, outer, part1, part2);
                verify_regs_hex_eq_aarch64(abcd, efgh, sig_bytes)
            };
        }
        let digest: [u8; DIGEST_RAW_BYTES] =
            hmac_sha256_two_parts_portable(*inner, *outer, part1, part2);
        let expected: [u8; DIGEST_HEX_CHARS] = encode_hex_32(&digest);
        constant_time_eq_64(&expected, sig_bytes)
    }
}

/// Compares two 64-byte slices in constant time without early exit.
///
/// # Arguments
///
/// - `&[u8; DIGEST_HEX_CHARS]` - Computed hex digest.
/// - `&[u8; DIGEST_HEX_CHARS]` - Candidate 64-byte slice.
///
/// # Returns
///
/// - `bool` - `true` iff all 64 bytes match.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline(always)]
fn constant_time_eq_64(left: &[u8; DIGEST_HEX_CHARS], right: &[u8; DIGEST_HEX_CHARS]) -> bool {
    let (l_chunks, _): (&[[u8; 8]], &[u8]) = left.as_chunks::<8>();
    let (r_chunks, _): (&[[u8; 8]], &[u8]) = right.as_chunks::<8>();
    let mut diff_word: u64 = 0;
    let mut idx: usize = 0;
    while idx < 8 {
        diff_word |= u64::from_ne_bytes(l_chunks[idx]) ^ u64::from_ne_bytes(r_chunks[idx]);
        idx += 1;
    }
    black_box(diff_word) == 0
}

/// Compares two equally-sized byte slices inline using NEON / 8-byte words without PLT `bcmp` calls.
///
/// # Arguments
///
/// - `&[u8]` - First byte slice.
/// - `&[u8]` - Second byte slice of equal length.
///
/// # Returns
///
/// - `bool` - `true` iff all bytes match.
#[inline(always)]
pub(crate) fn bytes_eq_inline(left: &[u8], right: &[u8]) -> bool {
    let len: usize = left.len();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len >= 16 {
        let lp: *const u8 = left.as_ptr();
        let rp: *const u8 = right.as_ptr();
        // SAFETY: `len >= 16` guarantees all 16-byte loads within `0..len` are in bounds.
        unsafe {
            let mut acc: uint8x16_t =
                veorq_u8(vld1q_u8(lp.add(len - 16)), vld1q_u8(rp.add(len - 16)));
            let mut off: usize = 0;
            while off + 16 < len {
                acc = vorrq_u8(acc, veorq_u8(vld1q_u8(lp.add(off)), vld1q_u8(rp.add(off))));
                off += 16;
            }
            return vmaxvq_u8(acc) == 0;
        }
    }
    let mut j: usize = 0;
    while j < len {
        if left[j] != right[j] {
            return false;
        }
        j += 1;
    }
    true
}

/// Returns `true` when none of the 64 bytes starting at `ptr` equal `,`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
///
/// # Returns
///
/// - `bool` - `true` iff no `,` byte appears in `ptr[0..64]`.
#[inline(always)]
pub(crate) unsafe fn has_no_comma_64(ptr: *const u8) -> bool {
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let comma_v: uint8x16_t = vdupq_n_u8(TIMESTAMP_SEPARATOR_BYTE);
        let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr), comma_v);
        let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(16)), comma_v);
        let e2: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(32)), comma_v);
        let e3: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(48)), comma_v);
        vmaxvq_u8(vorrq_u8(vorrq_u8(e0, e1), vorrq_u8(e2, e3))) == 0
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let comma_v: __m128i = _mm_set1_epi8(TIMESTAMP_SEPARATOR_BYTE as i8);
        let e0: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.cast::<__m128i>()), comma_v);
        let e1: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(16).cast::<__m128i>()), comma_v);
        let e2: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(32).cast::<__m128i>()), comma_v);
        let e3: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(48).cast::<__m128i>()), comma_v);
        _mm_movemask_epi8(_mm_or_si128(_mm_or_si128(e0, e1), _mm_or_si128(e2, e3))) == 0
    }
    #[cfg(not(target_arch = "x86_64"))]
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    {
        let mut i: usize = 0;
        while i < 64 {
            if unsafe { *ptr.add(i) } == TIMESTAMP_SEPARATOR_BYTE {
                return false;
            }
            i += 1;
        }
        true
    }
}

/// Locates the next `,` byte at or after `idx` using 16-byte NEON/SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Header byte slice.
/// - `usize` - Starting scan index.
///
/// # Returns
///
/// - `usize` - Index of the next `,` byte, or `bytes.len()` if none remains.
#[inline(always)]
pub(crate) fn find_comma(bytes: &[u8], mut idx: usize) -> usize {
    let len: usize = bytes.len();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len - idx >= 16 {
        let ptr: *const u8 = bytes.as_ptr();
        // SAFETY: Loop guard `idx + 16 <= len` ensures every 16-byte load is in bounds.
        unsafe {
            let comma_v: uint8x16_t = vdupq_n_u8(TIMESTAMP_SEPARATOR_BYTE);
            while idx + 16 <= len {
                let eq: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(idx)), comma_v);
                let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(eq),
                )));
                if mask != 0 {
                    return idx + ((mask.trailing_zeros() as usize) >> 2);
                }
                idx += 16;
            }
        }
    }
    #[cfg(target_arch = "x86_64")]
    if len - idx >= 16 {
        let ptr: *const u8 = bytes.as_ptr();
        // SAFETY: Loop guard `idx + 16 <= len` ensures every 16-byte load is in bounds.
        unsafe {
            let comma_v: __m128i = _mm_set1_epi8(TIMESTAMP_SEPARATOR_BYTE as i8);
            while idx + 16 <= len {
                let mask: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(ptr.add(idx).cast::<__m128i>()),
                    comma_v,
                ));
                if mask != 0 {
                    return idx + (mask.trailing_zeros() as usize);
                }
                idx += 16;
            }
        }
    }
    while idx < len && bytes[idx] != TIMESTAMP_SEPARATOR_BYTE {
        idx += 1;
    }
    idx
}

/// Parses 8 contiguous ASCII decimal digits at `ptr` using SWAR arithmetic.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 8 readable bytes.
///
/// # Returns
///
/// - `Option<u64>` - Parsed 8-digit value (`0..=99_999_999`), or `None` if any byte is not `'0'..='9'`.
#[inline(always)]
pub(crate) unsafe fn parse_8_digits_swar(ptr: *const u8) -> Option<u64> {
    // SAFETY: Caller guarantees at least 8 readable bytes at `ptr`.
    let raw: u64 = u64::from_le(unsafe { read_unaligned(ptr.cast::<u64>()) });
    let sub: u64 = raw.wrapping_sub(0x3030_3030_3030_3030);
    let hi: u64 = raw.wrapping_add(0x4646_4646_4646_4646);
    if ((sub | hi) & 0x8080_8080_8080_8080) != 0 {
        return None;
    }
    let t1: u64 =
        (sub & 0x00FF_00FF_00FF_00FF).wrapping_mul(10) + ((sub >> 8) & 0x00FF_00FF_00FF_00FF);
    let t2: u64 =
        (t1 & 0x0000_FFFF_0000_FFFF).wrapping_mul(100) + ((t1 >> 16) & 0x0000_FFFF_0000_FFFF);
    Some((t2 & 0xFFFF_FFFF).wrapping_mul(10_000) + (t2 >> 32))
}

/// Parses a signed base-10 `i64` from ASCII bytes without generic parser overhead.
///
/// # Arguments
///
/// - `&[u8]` - Non-empty signed decimal ASCII slice.
///
/// # Returns
///
/// - `Option<i64>` - Parsed signed integer or `None` on syntax/overflow error.
#[inline(always)]
pub(crate) fn parse_i64_ascii(bytes: &[u8]) -> Option<i64> {
    if bytes.is_empty() {
        return None;
    }
    let (negative, digits): (bool, &[u8]) = if bytes[0] == ASCII_MINUS {
        (true, &bytes[1..])
    } else if bytes[0] == ASCII_PLUS {
        (false, &bytes[1..])
    } else {
        (false, bytes)
    };
    if digits.is_empty() {
        return None;
    }
    let mut acc: u64 = 0;
    for &b in digits {
        let d: u8 = b.wrapping_sub(ASCII_ZERO);
        if d > 9 {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u64::from(d))?;
    }
    if negative {
        if acc == (i64::MAX as u64) + 1 {
            return Some(i64::MIN);
        }
        if acc > i64::MAX as u64 {
            return None;
        }
        Some(-(acc as i64))
    } else {
        i64::try_from(acc).ok()
    }
}
