use super::*;

/// Hashes an oversized HMAC key (`key.len() > 64`) into two NEON digest words on the cold path.
///
/// # Arguments
///
/// - `&[u8]` - Oversized secret key bytes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `(uint32x4_t, uint32x4_t)` - SHA-256 digest of `key` as `(abcd, efgh)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cold]
#[inline(never)]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
unsafe fn hmac_hash_long_key_aarch64(key: &[u8], k_ptr: *const u32) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support.
    unsafe {
        let iv_abcd: uint32x4_t = vld1q_u32(SHA256_INIT_STATE.as_ptr());
        let iv_efgh: uint32x4_t = vld1q_u32(SHA256_INIT_STATE.as_ptr().add(4));
        sha256_absorb_final_aarch64(iv_abcd, iv_efgh, 0, key, k_ptr)
    }
}

/// Prepares 64-byte key material as four big-endian `u32x4` vectors and compresses ipad/opad in parallel.
///
/// # Arguments
///
/// - `&[u8]` - Secret key bytes.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t))` - Precomputed `(inner, outer)` NEON state pairs.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_key_regs_aarch64(
    key: &[u8],
    k_ptr: *const u32,
) -> ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support.
    unsafe {
        let iv_abcd: uint32x4_t = vld1q_u32(SHA256_INIT_STATE.as_ptr());
        let iv_efgh: uint32x4_t = vld1q_u32(SHA256_INIT_STATE.as_ptr().add(4));
        let ipad_word: uint32x4_t = vdupq_n_u32(u32::from_ne_bytes([HMAC_IPAD_BYTE; 4]));
        let opad_word: uint32x4_t = vdupq_n_u32(u32::from_ne_bytes([HMAC_OPAD_BYTE; 4]));
        let (k0, k1, k2, k3): (uint32x4_t, uint32x4_t, uint32x4_t, uint32x4_t) = if key.len() == 32
        {
            let ptr: *const u8 = key.as_ptr();
            let zero: uint32x4_t = vdupq_n_u32(0);
            (
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16)))),
                zero,
                zero,
            )
        } else if key.len() > SHA256_BLOCK_LEN {
            let (h_abcd, h_efgh): (uint32x4_t, uint32x4_t) = hmac_hash_long_key_aarch64(key, k_ptr);
            let zero: uint32x4_t = vdupq_n_u32(0);
            (h_abcd, h_efgh, zero, zero)
        } else {
            let mut block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_nonoverlapping(key.as_ptr(), block.as_mut_ptr(), key.len());
            let ptr: *const u8 = block.as_ptr();
            (
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48)))),
            )
        };
        sha256_block_dual_regs_aarch64(
            (iv_abcd, iv_efgh),
            [
                veorq_u32(k0, ipad_word),
                veorq_u32(k1, ipad_word),
                veorq_u32(k2, ipad_word),
                veorq_u32(k3, ipad_word),
            ],
            [
                veorq_u32(k0, opad_word),
                veorq_u32(k1, opad_word),
                veorq_u32(k2, opad_word),
                veorq_u32(k3, opad_word),
            ],
            k_ptr,
        )
    }
}

/// Finishes outer HMAC-SHA256 compression directly from NEON inner digest registers.
///
/// # Arguments
///
/// - `uint32x4_t` - Precomputed outer `[a, b, c, d]` state vector.
/// - `uint32x4_t` - Precomputed outer `[e, f, g, h]` state vector.
/// - `uint32x4_t` - Inner digest `[a, b, c, d]` words.
/// - `uint32x4_t` - Inner digest `[e, f, g, h]` words.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte HMAC-SHA256 tag.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_finish_outer_regs_aarch64(
    outer_abcd: uint32x4_t,
    outer_efgh: uint32x4_t,
    inner_abcd: uint32x4_t,
    inner_efgh: uint32x4_t,
    k_ptr: *const u32,
) -> [u8; SHA256_DIGEST_LEN] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support.
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let (final_abcd, final_efgh): (uint32x4_t, uint32x4_t) = sha256_block_regs_aarch64(
            outer_abcd, outer_efgh, inner_abcd, inner_efgh, pad2, pad3, k_ptr,
        );
        sha256_regs_to_bytes_aarch64(final_abcd, final_efgh)
    }
}

/// Computes a one-shot HMAC-SHA256 tag using dual-stream ipad/opad and register-resident outer finish.
///
/// # Arguments
///
/// - `&[u8]` - Secret key bytes.
/// - `&[u8]` - Message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 authentication tag.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
pub(crate) unsafe fn hmac_sha256_oneshot_aarch64(
    key: &[u8],
    message: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let ((inner_abcd, inner_efgh), (outer_abcd, outer_efgh)): (
            (uint32x4_t, uint32x4_t),
            (uint32x4_t, uint32x4_t),
        ) = hmac_key_regs_aarch64(key, k_ptr);
        let (done_abcd, done_efgh): (uint32x4_t, uint32x4_t) = sha256_absorb_final_aarch64(
            inner_abcd,
            inner_efgh,
            SHA256_BLOCK_LEN as u64,
            message,
            k_ptr,
        );
        hmac_finish_outer_regs_aarch64(outer_abcd, outer_efgh, done_abcd, done_efgh, k_ptr)
    }
}

/// Computes an HMAC-SHA256 tag from precomputed midstates in NEON registers.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 authentication tag.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_sign_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; both midstates have 8 `u32` words.
    unsafe {
        let k_ptr: *const u32 = SHA256_K.as_ptr();
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let (done_abcd, done_efgh): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(in_abcd, in_efgh, SHA256_BLOCK_LEN as u64, message, k_ptr);
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        hmac_finish_outer_regs_aarch64(out_abcd, out_efgh, done_abcd, done_efgh, k_ptr)
    }
}

/// Computes two independent HMAC-SHA256 tags in parallel via interleaved ARMv8 SHA-2 pipelines.
///
/// Interleaves overlapping 64-byte inner message blocks across both messages and fuses both outer
/// compressions into a single dual-stream ARMv8 SHA-2 pass.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 2]` - Pair of independent message slices.
///
/// # Returns
///
/// - `[[u8; SHA256_DIGEST_LEN]; 2]` - Corresponding pair of 32-byte HMAC-SHA256 tags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_sign_batch_2_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 2],
) -> [[u8; SHA256_DIGEST_LEN]; 2] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; both midstates have 8 `u32` words.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let (chunks_a, rem_a): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[0].as_chunks::<SHA256_BLOCK_LEN>();
        let (chunks_b, rem_b): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[1].as_chunks::<SHA256_BLOCK_LEN>();
        let common: usize = chunks_a.len().min(chunks_b.len());
        let mut a_abcd: uint32x4_t = in_abcd;
        let mut a_efgh: uint32x4_t = in_efgh;
        let mut b_abcd: uint32x4_t = in_abcd;
        let mut b_efgh: uint32x4_t = in_efgh;
        let mut idx: usize = 0;
        while idx < common {
            let pa: *const u8 = chunks_a[idx].as_ptr();
            let pb: *const u8 = chunks_b[idx].as_ptr();
            let wa: [uint32x4_t; 4] = [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(48)))),
            ];
            let wb: [uint32x4_t; 4] = [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(48)))),
            ];
            ((a_abcd, a_efgh), (b_abcd, b_efgh)) = sha256_block_dual_distinct_regs_aarch64(
                (a_abcd, a_efgh),
                (b_abcd, b_efgh),
                wa,
                wb,
                k_ptr,
            );
            idx += 1;
        }
        let prefix_common: u64 = (SHA256_BLOCK_LEN as u64)
            .wrapping_add((common as u64).wrapping_mul(SHA256_BLOCK_LEN as u64));
        let (done_a_abcd, done_a_efgh): (uint32x4_t, uint32x4_t) = if chunks_a.len() == common
            && chunks_b.len() == common
            && rem_a.len() < 56
            && rem_b.len() < 56
        {
            let mut ba: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_nonoverlapping(rem_a.as_ptr(), ba.as_mut_ptr(), rem_a.len());
            ba[rem_a.len()] = 0x80;
            let bits_a: u64 = prefix_common
                .wrapping_add(rem_a.len() as u64)
                .wrapping_mul(8);
            ba[56..64].copy_from_slice(&bits_a.to_be_bytes());
            let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_nonoverlapping(rem_b.as_ptr(), bb.as_mut_ptr(), rem_b.len());
            bb[rem_b.len()] = 0x80;
            let bits_b: u64 = prefix_common
                .wrapping_add(rem_b.len() as u64)
                .wrapping_mul(8);
            bb[56..64].copy_from_slice(&bits_b.to_be_bytes());
            let pa: *const u8 = ba.as_ptr();
            let pb: *const u8 = bb.as_ptr();
            let wa: [uint32x4_t; 4] = [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pa.add(48)))),
            ];
            let wb: [uint32x4_t; 4] = [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(32)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(pb.add(48)))),
            ];
            let ((da_abcd, da_efgh), (db_abcd, db_efgh)): (
                (uint32x4_t, uint32x4_t),
                (uint32x4_t, uint32x4_t),
            ) = sha256_block_dual_distinct_regs_aarch64(
                (a_abcd, a_efgh),
                (b_abcd, b_efgh),
                wa,
                wb,
                k_ptr,
            );
            b_abcd = db_abcd;
            b_efgh = db_efgh;
            (da_abcd, da_efgh)
        } else {
            let tail_a: &[u8] = &messages[0][common * SHA256_BLOCK_LEN..];
            let tail_b: &[u8] = &messages[1][common * SHA256_BLOCK_LEN..];
            let da: (uint32x4_t, uint32x4_t) =
                sha256_absorb_final_aarch64(a_abcd, a_efgh, prefix_common, tail_a, k_ptr);
            (b_abcd, b_efgh) =
                sha256_absorb_final_aarch64(b_abcd, b_efgh, prefix_common, tail_b, k_ptr);
            da
        };
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let ((fa_abcd, fa_efgh), (fb_abcd, fb_efgh)): (
            (uint32x4_t, uint32x4_t),
            (uint32x4_t, uint32x4_t),
        ) = sha256_block_dual_regs_aarch64(
            (out_abcd, out_efgh),
            [done_a_abcd, done_a_efgh, pad2, pad3],
            [b_abcd, b_efgh, pad2, pad3],
            k_ptr,
        );
        [
            sha256_regs_to_bytes_aarch64(fa_abcd, fa_efgh),
            sha256_regs_to_bytes_aarch64(fb_abcd, fb_efgh),
        ]
    }
}

/// Computes an HMAC-SHA256 tag from precomputed midstates keeping inner digest resident in x86_64 Intel SHA-NI XMM registers.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 authentication tag.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn hmac_sha256_sign_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (in0, in1): (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        let (done0, done1): (__m128i, __m128i) = sha256_absorb_final_x86_sha(
            in0,
            in1,
            SHA256_BLOCK_LEN as u64,
            message,
            k_ptr,
            shuf_mask,
        );
        let out_tmp: __m128i = _mm_shuffle_epi32(done0, 0x1B);
        let out_st1: __m128i = _mm_shuffle_epi32(done1, 0xB1);
        let m0: __m128i = _mm_blend_epi16(out_tmp, out_st1, 0xF0);
        let m1: __m128i = _mm_alignr_epi8(out_st1, out_tmp, 8);
        let m2: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let m3: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let (st0, st1): (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let (out0, out1): (__m128i, __m128i) =
            sha256_block_words_x86_sha(st0, st1, [m0, m1, m2, m3], k_ptr);
        let mut final_state: [u32; 8] = [0u32; 8];
        sha256_store_state_x86_sha(out0, out1, &mut final_state);
        sha256_state_to_bytes(&final_state)
    }
}
