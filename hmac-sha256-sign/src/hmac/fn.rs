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
        let (in_abcd, in_efgh): (uint32x4_t, uint32x4_t) = sha256_block_regs_aarch64(
            iv_abcd,
            iv_efgh,
            veorq_u32(k0, ipad_word),
            veorq_u32(k1, ipad_word),
            veorq_u32(k2, ipad_word),
            veorq_u32(k3, ipad_word),
            k_ptr,
        );
        let (out_abcd, out_efgh): (uint32x4_t, uint32x4_t) = sha256_block_regs_aarch64(
            iv_abcd,
            iv_efgh,
            veorq_u32(k0, opad_word),
            veorq_u32(k1, opad_word),
            veorq_u32(k2, opad_word),
            veorq_u32(k3, opad_word),
            k_ptr,
        );
        ((in_abcd, in_efgh), (out_abcd, out_efgh))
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

/// Computes an HMAC-SHA256 tag from precomputed midstates in x86_64 Intel SHA-NI registers.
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
        let inner_digest: [u8; SHA256_DIGEST_LEN] =
            sha256_oneshot_x86_sha(*inner_state, SHA256_BLOCK_LEN as u64, message);
        let mut outer_block: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        outer_block[..SHA256_DIGEST_LEN].copy_from_slice(&inner_digest);
        outer_block[SHA256_DIGEST_LEN..SHA256_BLOCK_LEN].copy_from_slice(&SHA256_OUTER_PAD_TAIL);
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (st0, st1): (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let (out0, out1): (__m128i, __m128i) =
            sha256_block_regs_x86_sha(st0, st1, outer_block.as_ptr(), k_ptr, shuf_mask);
        let mut final_state: [u32; 8] = [0u32; 8];
        sha256_store_state_x86_sha(out0, out1, &mut final_state);
        sha256_state_to_bytes(&final_state)
    }
}
