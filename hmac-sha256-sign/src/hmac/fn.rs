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

/// Completes the outer HMAC-SHA256 compression returning final digest words directly in NEON registers.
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
/// - `(uint32x4_t, uint32x4_t)` - Final big-endian-word `(abcd, efgh)` HMAC-SHA256 state.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_finish_outer_state_aarch64(
    outer_abcd: uint32x4_t,
    outer_efgh: uint32x4_t,
    inner_abcd: uint32x4_t,
    inner_efgh: uint32x4_t,
    k_ptr: *const u32,
) -> (uint32x4_t, uint32x4_t) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support.
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        sha256_block_regs_aarch64(
            outer_abcd, outer_efgh, inner_abcd, inner_efgh, pad2, pad3, k_ptr,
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
        let (final_abcd, final_efgh): (uint32x4_t, uint32x4_t) =
            hmac_finish_outer_state_aarch64(outer_abcd, outer_efgh, inner_abcd, inner_efgh, k_ptr);
        sha256_regs_to_bytes_aarch64(final_abcd, final_efgh)
    }
}

/// Finalizes a streaming HMAC-SHA256 inner state and outer block directly in ARMv8 NEON registers.
///
/// # Arguments
///
/// - `&[u32; 8]` - Current block-aligned inner SHA-256 state vector.
/// - `&[u32; 8]` - Precomputed outer HMAC SHA-256 midstate vector.
/// - `u64` - Total inner bytes already absorbed into `inner_state` (multiple of 64).
/// - `&[u8]` - Remaining buffered inner message bytes (`0..64`).
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte HMAC-SHA256 authentication tag.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
pub(crate) unsafe fn hmac_finalize_stream_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    prefix_bytes: u64,
    rem: &[u8],
) -> [u8; SHA256_DIGEST_LEN] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and valid 8-word state arrays.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let (ia, ie): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(in_abcd, in_efgh, prefix_bytes, rem, k_ptr);
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        hmac_finish_outer_regs_aarch64(out_abcd, out_efgh, ia, ie, k_ptr)
    }
}

/// Expands register-resident PRK words `(prk_a, prk_e)` and `info` directly into `out` via ARMv8 SHA-2.
///
/// # Arguments
///
/// - `uint32x4_t` - Big-endian PRK words `[0..4]`.
/// - `uint32x4_t` - Big-endian PRK words `[4..8]`.
/// - `&[u8]` - Application context `info` bytes.
/// - `&mut [u8]` - Non-empty destination output buffer (`<= 255 * 32` bytes).
/// - `*const u32` - Pointer to `SHA256_K`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn hmac_hkdf_expand_regs_aarch64(
    prk_a: uint32x4_t,
    prk_e: uint32x4_t,
    info: &[u8],
    out: &mut [u8],
    k_ptr: *const u32,
) {
    unsafe {
        let iv_abcd: uint32x4_t = vld1q_u32(SHA256_INIT_STATE.as_ptr());
        let iv_efgh: uint32x4_t = vld1q_u32(SHA256_INIT_STATE.as_ptr().add(4));
        let ipad_word: uint32x4_t = vdupq_n_u32(u32::from_ne_bytes([HMAC_IPAD_BYTE; 4]));
        let opad_word: uint32x4_t = vdupq_n_u32(u32::from_ne_bytes([HMAC_OPAD_BYTE; 4]));
        let ((in_a, in_e), (out_a, out_e)): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
            sha256_block_dual_regs_aarch64(
                (iv_abcd, iv_efgh),
                [
                    veorq_u32(prk_a, ipad_word),
                    veorq_u32(prk_e, ipad_word),
                    ipad_word,
                    ipad_word,
                ],
                [
                    veorq_u32(prk_a, opad_word),
                    veorq_u32(prk_e, opad_word),
                    opad_word,
                    opad_word,
                ],
                k_ptr,
            );
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let info_len: usize = info.len();
        let total_out: usize = out.len();
        let out_ptr: *mut u8 = out.as_mut_ptr();
        let (mut prev_a, mut prev_e): (uint32x4_t, uint32x4_t) = if info_len <= 54 {
            let mut blk: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_le64_aarch64(info.as_ptr(), blk.as_mut_ptr(), info_len);
            blk[info_len] = 1;
            blk[info_len + 1] = 0x80;
            let bits1: u64 = ((SHA256_BLOCK_LEN + info_len + 1) as u64) * 8;
            write_unaligned(blk.as_mut_ptr().add(56).cast::<u64>(), bits1.to_be());
            let (ia, ie): (uint32x4_t, uint32x4_t) =
                sha256_block_ptr_aarch64(in_a, in_e, blk.as_ptr(), k_ptr);
            sha256_block_regs_aarch64(out_a, out_e, ia, ie, pad2, pad3, k_ptr)
        } else {
            let mut st_a: uint32x4_t = in_a;
            let mut st_e: uint32x4_t = in_e;
            let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                info.as_chunks::<SHA256_BLOCK_LEN>();
            for ch in chunks {
                (st_a, st_e) = sha256_block_ptr_aarch64(st_a, st_e, ch.as_ptr(), k_ptr);
            }
            let mut tail: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_le64_aarch64(rem.as_ptr(), tail.as_mut_ptr(), rem.len());
            tail[rem.len()] = 1;
            let prefix_len: u64 = (SHA256_BLOCK_LEN + chunks.len() * SHA256_BLOCK_LEN) as u64;
            let (ia, ie): (uint32x4_t, uint32x4_t) =
                sha256_absorb_final_aarch64(st_a, st_e, prefix_len, &tail[..rem.len() + 1], k_ptr);
            sha256_block_regs_aarch64(out_a, out_e, ia, ie, pad2, pad3, k_ptr)
        };
        if total_out >= SHA256_DIGEST_LEN {
            vst1q_u8(out_ptr, vrev32q_u8(vreinterpretq_u8_u32(prev_a)));
            vst1q_u8(out_ptr.add(16), vrev32q_u8(vreinterpretq_u8_u32(prev_e)));
        } else {
            let first: [u8; SHA256_DIGEST_LEN] = sha256_regs_to_bytes_aarch64(prev_a, prev_e);
            copy_nonoverlapping(first.as_ptr(), out_ptr, total_out);
            return;
        }
        let mut offset: usize = SHA256_DIGEST_LEN;
        let mut counter: u8 = 2;
        if info_len <= 22 {
            let mut tail_tpl: [u8; 32] = [0u8; 32];
            copy_short_le64_aarch64(info.as_ptr(), tail_tpl.as_mut_ptr(), info_len);
            tail_tpl[info_len] = 2;
            tail_tpl[info_len + 1] = 0x80;
            let bits_n: u64 = ((SHA256_BLOCK_LEN + SHA256_DIGEST_LEN + info_len + 1) as u64) * 8;
            write_unaligned(tail_tpl.as_mut_ptr().add(24).cast::<u64>(), bits_n.to_be());
            let tpl_ptr: *const u8 = tail_tpl.as_ptr();
            let mut m2: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tpl_ptr)));
            let mut m3: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tpl_ptr.add(16))));
            let mut inc_words: [u32; 8] = [0u32; 8];
            inc_words[info_len >> 2] = 1u32 << (24 - ((info_len & 3) * 8));
            let inc_m2: uint32x4_t = vld1q_u32(inc_words.as_ptr());
            let inc_m3: uint32x4_t = vld1q_u32(inc_words.as_ptr().add(4));
            while offset < total_out {
                let (ia, ie): (uint32x4_t, uint32x4_t) =
                    sha256_block_regs_aarch64(in_a, in_e, prev_a, prev_e, m2, m3, k_ptr);
                (prev_a, prev_e) =
                    sha256_block_regs_aarch64(out_a, out_e, ia, ie, pad2, pad3, k_ptr);
                let rem_out: usize = total_out - offset;
                if rem_out >= SHA256_DIGEST_LEN {
                    vst1q_u8(
                        out_ptr.add(offset),
                        vrev32q_u8(vreinterpretq_u8_u32(prev_a)),
                    );
                    vst1q_u8(
                        out_ptr.add(offset + 16),
                        vrev32q_u8(vreinterpretq_u8_u32(prev_e)),
                    );
                    offset += SHA256_DIGEST_LEN;
                } else {
                    let blk_bytes: [u8; SHA256_DIGEST_LEN] =
                        sha256_regs_to_bytes_aarch64(prev_a, prev_e);
                    copy_nonoverlapping(blk_bytes.as_ptr(), out_ptr.add(offset), rem_out);
                    return;
                }
                m2 = vaddq_u32(m2, inc_m2);
                m3 = vaddq_u32(m3, inc_m3);
            }
            return;
        }
        while offset < total_out {
            let mut blk0: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            vst1q_u8(blk0.as_mut_ptr(), vrev32q_u8(vreinterpretq_u8_u32(prev_a)));
            vst1q_u8(
                blk0.as_mut_ptr().add(16),
                vrev32q_u8(vreinterpretq_u8_u32(prev_e)),
            );
            let (ia, ie): (uint32x4_t, uint32x4_t) = if info_len < 32 {
                copy_short_le64_aarch64(info.as_ptr(), blk0.as_mut_ptr().add(32), info_len);
                blk0[32 + info_len] = counter;
                sha256_absorb_final_aarch64(
                    in_a,
                    in_e,
                    SHA256_BLOCK_LEN as u64,
                    &blk0[..32 + info_len + 1],
                    k_ptr,
                )
            } else {
                copy_nonoverlapping(info.as_ptr(), blk0.as_mut_ptr().add(32), 32);
                let (mut st_a, mut st_e): (uint32x4_t, uint32x4_t) =
                    sha256_block_ptr_aarch64(in_a, in_e, blk0.as_ptr(), k_ptr);
                let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                    info[32..].as_chunks::<SHA256_BLOCK_LEN>();
                for ch in chunks {
                    (st_a, st_e) = sha256_block_ptr_aarch64(st_a, st_e, ch.as_ptr(), k_ptr);
                }
                let mut tail: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                copy_short_le64_aarch64(rem.as_ptr(), tail.as_mut_ptr(), rem.len());
                tail[rem.len()] = counter;
                let prefix_len: u64 =
                    (SHA256_BLOCK_LEN * 2 + chunks.len() * SHA256_BLOCK_LEN) as u64;
                sha256_absorb_final_aarch64(st_a, st_e, prefix_len, &tail[..rem.len() + 1], k_ptr)
            };
            (prev_a, prev_e) = sha256_block_regs_aarch64(out_a, out_e, ia, ie, pad2, pad3, k_ptr);
            let rem_out: usize = total_out - offset;
            if rem_out >= SHA256_DIGEST_LEN {
                vst1q_u8(
                    out_ptr.add(offset),
                    vrev32q_u8(vreinterpretq_u8_u32(prev_a)),
                );
                vst1q_u8(
                    out_ptr.add(offset + 16),
                    vrev32q_u8(vreinterpretq_u8_u32(prev_e)),
                );
                offset += SHA256_DIGEST_LEN;
            } else {
                let blk_bytes: [u8; SHA256_DIGEST_LEN] =
                    sha256_regs_to_bytes_aarch64(prev_a, prev_e);
                copy_nonoverlapping(blk_bytes.as_ptr(), out_ptr.add(offset), rem_out);
                return;
            }
            counter = counter.wrapping_add(1);
        }
    }
}

/// Expands `prk` and `info` directly into `out` via register-resident ARMv8 SHA-2 HKDF-Expand.
///
/// Hoists inner/outer HMAC midstates and outer padding vectors once in NEON registers, keeping
/// `T(i-1)` register-resident across blocks without stack zeroing or byte-swap round-trips.
///
/// # Arguments
///
/// - `&[u8; SHA256_DIGEST_LEN]` - Pseudorandom key (PRK).
/// - `&[u8]` - Application context `info` bytes.
/// - `&mut [u8]` - Non-empty destination output buffer (`<= 255 * 32` bytes).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
pub(crate) unsafe fn hmac_hkdf_expand_aarch64(
    prk: &[u8; SHA256_DIGEST_LEN],
    info: &[u8],
    out: &mut [u8],
) {
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let ptr: *const u8 = prk.as_ptr();
        let prk_a: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr)));
        let prk_e: uint32x4_t = vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16))));
        hmac_hkdf_expand_regs_aarch64(prk_a, prk_e, info, out, k_ptr);
    }
}

/// Fuses RFC 5869 HKDF-Extract and HKDF-Expand in ARMv8 SHA-2 registers without PRK stack round-trips.
///
/// Uses precomputed compile-time zero-salt midstates when `salt` is empty, eliminating two SHA-256 block compressions.
///
/// # Arguments
///
/// - `&[u8]` - Optional salt bytes (empty uses RFC 5869 §2.2 all-zero salt midstates).
/// - `&[u8]` - Input keying material (IKM).
/// - `&[u8]` - Application context `info` bytes.
/// - `&mut [u8]` - Non-empty destination output buffer (`<= 255 * 32` bytes).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
pub(crate) unsafe fn hmac_hkdf_derive_aarch64(
    salt: &[u8],
    ikm: &[u8],
    info: &[u8],
    out: &mut [u8],
) {
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let ((in_a, in_e), (out_a, out_e)): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
            if salt.is_empty() {
                (
                    (
                        vld1q_u32(HKDF_ZERO_SALT_INNER_STATE.as_ptr()),
                        vld1q_u32(HKDF_ZERO_SALT_INNER_STATE.as_ptr().add(4)),
                    ),
                    (
                        vld1q_u32(HKDF_ZERO_SALT_OUTER_STATE.as_ptr()),
                        vld1q_u32(HKDF_ZERO_SALT_OUTER_STATE.as_ptr().add(4)),
                    ),
                )
            } else {
                hmac_key_regs_aarch64(salt, k_ptr)
            };
        let (done_a, done_e): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(in_a, in_e, SHA256_BLOCK_LEN as u64, ikm, k_ptr);
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let (prk_a, prk_e): (uint32x4_t, uint32x4_t) =
            sha256_block_regs_aarch64(out_a, out_e, done_a, done_e, pad2, pad3, k_ptr);
        hmac_hkdf_expand_regs_aarch64(prk_a, prk_e, info, out, k_ptr);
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

/// Computes an HMAC-SHA256 tag and encodes its 64 lowercase hex bytes directly from NEON registers into `dst`.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Message payload bytes.
/// - `*mut u8` - Destination pointer with at least 64 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_sign_hex_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
    dst: *mut u8,
) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and at least 64 writable bytes at `dst`.
    unsafe {
        let k_ptr: *const u32 = SHA256_K.as_ptr();
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let (done_abcd, done_efgh): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(in_abcd, in_efgh, SHA256_BLOCK_LEN as u64, message, k_ptr);
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let (fa, fe): (uint32x4_t, uint32x4_t) =
            hmac_finish_outer_state_aarch64(out_abcd, out_efgh, done_abcd, done_efgh, k_ptr);
        let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(fa));
        let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(fe));
        let tbl: uint8x16_t = vld1q_u8(HEX_LOWER_ALPHABET.as_ptr());
        let mask_lo: uint8x16_t = vdupq_n_u8(0x0f);
        let hi0: uint8x16_t = vqtbl1q_u8(tbl, vshrq_n_u8::<4>(b0));
        let lo0: uint8x16_t = vqtbl1q_u8(tbl, vandq_u8(b0, mask_lo));
        let hi1: uint8x16_t = vqtbl1q_u8(tbl, vshrq_n_u8::<4>(b1));
        let lo1: uint8x16_t = vqtbl1q_u8(tbl, vandq_u8(b1, mask_lo));
        vst2q_u8(dst, uint8x16x2_t(hi0, lo0));
        vst2q_u8(dst.add(32), uint8x16x2_t(hi1, lo1));
    }
}

/// Computes an HMAC-SHA256 tag and encodes its 43 unpadded Base64URL bytes directly from NEON registers into `dst`.
///
/// Writes 64 bytes (`43` valid Base64URL chars followed by `21` slack bytes) in a single `vst4q_u8` store.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Message payload bytes.
/// - `*mut u8` - Destination pointer with at least 64 writable bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_sign_b64_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
    dst: *mut u8,
) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and at least 64 writable bytes at `dst`.
    unsafe {
        let k_ptr: *const u32 = SHA256_K.as_ptr();
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let (done_abcd, done_efgh): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(in_abcd, in_efgh, SHA256_BLOCK_LEN as u64, message, k_ptr);
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let (fa, fe): (uint32x4_t, uint32x4_t) =
            hmac_finish_outer_state_aarch64(out_abcd, out_efgh, done_abcd, done_efgh, k_ptr);
        let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(fa));
        let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(fe));
        let pair: uint8x16x2_t = uint8x16x2_t(b0, b1);
        let c0: uint8x16_t = vqtbl2q_u8(pair, vld1q_u8(B64URL_32_IDX_C0.as_ptr()));
        let c1: uint8x16_t = vqtbl2q_u8(pair, vld1q_u8(B64URL_32_IDX_C1.as_ptr()));
        let c2: uint8x16_t = vqtbl2q_u8(pair, vld1q_u8(B64URL_32_IDX_C2.as_ptr()));
        let mask_3f: uint8x16_t = vdupq_n_u8(0x3f);
        let i0: uint8x16_t = vshrq_n_u8::<2>(c0);
        let i1: uint8x16_t = vandq_u8(vsliq_n_u8::<4>(vshrq_n_u8::<4>(c1), c0), mask_3f);
        let i2: uint8x16_t = vandq_u8(vsliq_n_u8::<2>(vshrq_n_u8::<6>(c2), c1), mask_3f);
        let i3: uint8x16_t = vandq_u8(c2, mask_3f);
        let tbl_ptr: *const u8 = B64URL_ENCODE.as_ptr();
        let tbl: uint8x16x4_t = uint8x16x4_t(
            vld1q_u8(tbl_ptr),
            vld1q_u8(tbl_ptr.add(16)),
            vld1q_u8(tbl_ptr.add(32)),
            vld1q_u8(tbl_ptr.add(48)),
        );
        vst4q_u8(
            dst,
            uint8x16x4_t(
                vqtbl4q_u8(tbl, i0),
                vqtbl4q_u8(tbl, i1),
                vqtbl4q_u8(tbl, i2),
                vqtbl4q_u8(tbl, i3),
            ),
        );
    }
}

/// Computes an HMAC-SHA256 tag and compares it against `expected_tag` directly in NEON registers.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[u8]` - Message bytes.
/// - `&[u8; SHA256_DIGEST_LEN]` - Candidate 32-byte tag.
///
/// # Returns
///
/// - `bool` - `true` iff `expected_tag` equals the computed 32-byte HMAC in constant time.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline)]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn hmac_sha256_verify_32_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    message: &[u8],
    expected_tag: &[u8; SHA256_DIGEST_LEN],
) -> bool {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `expected_tag.len() == 32`.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let (done_abcd, done_efgh): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(in_abcd, in_efgh, SHA256_BLOCK_LEN as u64, message, k_ptr);
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        let (final_abcd, final_efgh): (uint32x4_t, uint32x4_t) =
            hmac_finish_outer_state_aarch64(out_abcd, out_efgh, done_abcd, done_efgh, k_ptr);
        let diff: uint8x16_t =
            hmac_regs_diff_aarch64(final_abcd, final_efgh, expected_tag.as_ptr());
        black_box(vmaxvq_u8(diff)) == 0
    }
}

/// Compresses one shared 64-byte SHA-256 block into two distinct key states simultaneously.
///
/// Computes the SHA-256 message schedule once and feeds identical round words into both states.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Stream A initial `(abcd, efgh)` state.
/// - `(uint32x4_t, uint32x4_t)` - Stream B initial `(abcd, efgh)` state.
/// - `[uint32x4_t; 4]` - Shared big-endian message words `[w0, w1, w2, w3]`.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t))` - Updated `(stream_a, stream_b)` state pairs.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn sha256_block_shared_msg_2_aarch64(
    a_init: (uint32x4_t, uint32x4_t),
    b_init: (uint32x4_t, uint32x4_t),
    words: [uint32x4_t; 4],
    k_ptr: *const u32,
) -> ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) {
    let [mut w0, mut w1, mut w2, mut w3]: [uint32x4_t; 4] = words;
    let (mut a_ab, mut a_ef): (uint32x4_t, uint32x4_t) = a_init;
    let (mut b_ab, mut b_ef): (uint32x4_t, uint32x4_t) = b_init;
    unsafe {
        let mut rg: usize = 0;
        while rg < 48 {
            let wk0: uint32x4_t = vaddq_u32(w0, vld1q_u32(k_ptr.add(rg)));
            let ta0: uint32x4_t = a_ab;
            let tb0: uint32x4_t = b_ab;
            a_ab = vsha256hq_u32(a_ab, a_ef, wk0);
            b_ab = vsha256hq_u32(b_ab, b_ef, wk0);
            a_ef = vsha256h2q_u32(a_ef, ta0, wk0);
            b_ef = vsha256h2q_u32(b_ef, tb0, wk0);
            w0 = vsha256su1q_u32(vsha256su0q_u32(w0, w1), w2, w3);
            let wk1: uint32x4_t = vaddq_u32(w1, vld1q_u32(k_ptr.add(rg + 4)));
            let ta1: uint32x4_t = a_ab;
            let tb1: uint32x4_t = b_ab;
            a_ab = vsha256hq_u32(a_ab, a_ef, wk1);
            b_ab = vsha256hq_u32(b_ab, b_ef, wk1);
            a_ef = vsha256h2q_u32(a_ef, ta1, wk1);
            b_ef = vsha256h2q_u32(b_ef, tb1, wk1);
            w1 = vsha256su1q_u32(vsha256su0q_u32(w1, w2), w3, w0);
            let wk2: uint32x4_t = vaddq_u32(w2, vld1q_u32(k_ptr.add(rg + 8)));
            let ta2: uint32x4_t = a_ab;
            let tb2: uint32x4_t = b_ab;
            a_ab = vsha256hq_u32(a_ab, a_ef, wk2);
            b_ab = vsha256hq_u32(b_ab, b_ef, wk2);
            a_ef = vsha256h2q_u32(a_ef, ta2, wk2);
            b_ef = vsha256h2q_u32(b_ef, tb2, wk2);
            w2 = vsha256su1q_u32(vsha256su0q_u32(w2, w3), w0, w1);
            let wk3: uint32x4_t = vaddq_u32(w3, vld1q_u32(k_ptr.add(rg + 12)));
            let ta3: uint32x4_t = a_ab;
            let tb3: uint32x4_t = b_ab;
            a_ab = vsha256hq_u32(a_ab, a_ef, wk3);
            b_ab = vsha256hq_u32(b_ab, b_ef, wk3);
            a_ef = vsha256h2q_u32(a_ef, ta3, wk3);
            b_ef = vsha256h2q_u32(b_ef, tb3, wk3);
            w3 = vsha256su1q_u32(vsha256su0q_u32(w3, w0), w1, w2);
            rg += 16;
        }
        let wk12: uint32x4_t = vaddq_u32(w0, vld1q_u32(k_ptr.add(48)));
        let ta12: uint32x4_t = a_ab;
        let tb12: uint32x4_t = b_ab;
        a_ab = vsha256hq_u32(a_ab, a_ef, wk12);
        b_ab = vsha256hq_u32(b_ab, b_ef, wk12);
        a_ef = vsha256h2q_u32(a_ef, ta12, wk12);
        b_ef = vsha256h2q_u32(b_ef, tb12, wk12);
        let wk13: uint32x4_t = vaddq_u32(w1, vld1q_u32(k_ptr.add(52)));
        let ta13: uint32x4_t = a_ab;
        let tb13: uint32x4_t = b_ab;
        a_ab = vsha256hq_u32(a_ab, a_ef, wk13);
        b_ab = vsha256hq_u32(b_ab, b_ef, wk13);
        a_ef = vsha256h2q_u32(a_ef, ta13, wk13);
        b_ef = vsha256h2q_u32(b_ef, tb13, wk13);
        let wk14: uint32x4_t = vaddq_u32(w2, vld1q_u32(k_ptr.add(56)));
        let ta14: uint32x4_t = a_ab;
        let tb14: uint32x4_t = b_ab;
        a_ab = vsha256hq_u32(a_ab, a_ef, wk14);
        b_ab = vsha256hq_u32(b_ab, b_ef, wk14);
        a_ef = vsha256h2q_u32(a_ef, ta14, wk14);
        b_ef = vsha256h2q_u32(b_ef, tb14, wk14);
        let wk15: uint32x4_t = vaddq_u32(w3, vld1q_u32(k_ptr.add(60)));
        let ta15: uint32x4_t = a_ab;
        let tb15: uint32x4_t = b_ab;
        a_ab = vsha256hq_u32(a_ab, a_ef, wk15);
        b_ab = vsha256hq_u32(b_ab, b_ef, wk15);
        a_ef = vsha256h2q_u32(a_ef, ta15, wk15);
        b_ef = vsha256h2q_u32(b_ef, tb15, wk15);
        (
            (vaddq_u32(a_ab, a_init.0), vaddq_u32(a_ef, a_init.1)),
            (vaddq_u32(b_ab, b_init.0), vaddq_u32(b_ef, b_init.1)),
        )
    }
}

/// Loads 64-byte big-endian SHA-256 block words `[w0, w1, w2, w3]` from `ptr`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 64 readable bytes.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Four big-endian 128-bit word vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn load_sha256_words_aarch64(ptr: *const u8) -> [uint32x4_t; 4] {
    unsafe {
        [
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48)))),
        ]
    }
}

/// Verifies `message` against `expected_tag` across `keys` using 2-way shared-schedule ARMv8 SHA-2.
///
/// Computes the inner SHA-256 message schedule once per 2-key pair (zero register spills) and
/// verifies final tags directly in NEON registers without stack spills.
///
/// # Arguments
///
/// - `&[HmacSha256Key]` - Candidate signing keys (e.g. key rotation set).
/// - `&[u8]` - Signed message bytes.
/// - `&[u8; SHA256_DIGEST_LEN]` - Expected 32-byte HMAC-SHA256 tag.
///
/// # Returns
///
/// - `bool` - `true` iff any key in `keys` authenticates `(message, expected_tag)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_verify_any_keys_aarch64(
    keys: &[HmacSha256Key],
    message: &[u8],
    expected_tag: &[u8; SHA256_DIGEST_LEN],
) -> bool {
    let n: usize = keys.len();
    if n == 1 {
        let HmacSha256Key {
            inner_state,
            outer_state,
        } = unsafe { keys.get_unchecked(0) };
        return unsafe {
            hmac_sha256_verify_32_aarch64(inner_state, outer_state, message, expected_tag)
        };
    }
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            message.as_chunks::<SHA256_BLOCK_LEN>();
        let total_bits: u64 = ((SHA256_BLOCK_LEN as u64) + (message.len() as u64)).wrapping_mul(8);
        let mut tail1: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        copy_short_le64_aarch64(rem.as_ptr(), tail1.as_mut_ptr(), rem.len());
        tail1[rem.len()] = 0x80;
        let has_tail2: bool = rem.len() >= 56;
        let w_tail2: [uint32x4_t; 4] = if has_tail2 {
            let mut tail2: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            tail2[56..64].copy_from_slice(&total_bits.to_be_bytes());
            load_sha256_words_aarch64(tail2.as_ptr())
        } else {
            tail1[56..64].copy_from_slice(&total_bits.to_be_bytes());
            [vdupq_n_u32(0); 4]
        };
        let w_tail1: [uint32x4_t; 4] = load_sha256_words_aarch64(tail1.as_ptr());
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
        let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
        let exp_ptr: *const u8 = expected_tag.as_ptr();
        let mut i: usize = 0;
        while i + 4 <= n {
            let k0: &HmacSha256Key = keys.get_unchecked(i);
            let k1: &HmacSha256Key = keys.get_unchecked(i + 1);
            let k2: &HmacSha256Key = keys.get_unchecked(i + 2);
            let k3: &HmacSha256Key = keys.get_unchecked(i + 3);
            let mut s: [(uint32x4_t, uint32x4_t); 4] = [
                (
                    vld1q_u32(k0.inner_state.as_ptr()),
                    vld1q_u32(k0.inner_state.as_ptr().add(4)),
                ),
                (
                    vld1q_u32(k1.inner_state.as_ptr()),
                    vld1q_u32(k1.inner_state.as_ptr().add(4)),
                ),
                (
                    vld1q_u32(k2.inner_state.as_ptr()),
                    vld1q_u32(k2.inner_state.as_ptr().add(4)),
                ),
                (
                    vld1q_u32(k3.inner_state.as_ptr()),
                    vld1q_u32(k3.inner_state.as_ptr().add(4)),
                ),
            ];
            for chunk in chunks {
                let w: [uint32x4_t; 4] = load_sha256_words_aarch64(chunk.as_ptr());
                sha256_block_quad_shared_msg_aarch64(&mut s, w, k_ptr);
            }
            sha256_block_quad_shared_msg_aarch64(&mut s, w_tail1, k_ptr);
            if has_tail2 {
                sha256_block_quad_shared_msg_aarch64(&mut s, w_tail2, k_ptr);
            }
            let mut f: [(uint32x4_t, uint32x4_t); 4] = [
                (
                    vld1q_u32(k0.outer_state.as_ptr()),
                    vld1q_u32(k0.outer_state.as_ptr().add(4)),
                ),
                (
                    vld1q_u32(k1.outer_state.as_ptr()),
                    vld1q_u32(k1.outer_state.as_ptr().add(4)),
                ),
                (
                    vld1q_u32(k2.outer_state.as_ptr()),
                    vld1q_u32(k2.outer_state.as_ptr().add(4)),
                ),
                (
                    vld1q_u32(k3.outer_state.as_ptr()),
                    vld1q_u32(k3.outer_state.as_ptr().add(4)),
                ),
            ];
            sha256_block_quad_distinct_regs_aarch64(
                &mut f,
                [
                    [s[0].0, s[0].1, pad2, pad3],
                    [s[1].0, s[1].1, pad2, pad3],
                    [s[2].0, s[2].1, pad2, pad3],
                    [s[3].0, s[3].1, pad2, pad3],
                ],
                k_ptr,
            );
            let d0: uint8x16_t = hmac_regs_diff_aarch64(f[0].0, f[0].1, exp_ptr);
            let d1: uint8x16_t = hmac_regs_diff_aarch64(f[1].0, f[1].1, exp_ptr);
            let d2: uint8x16_t = hmac_regs_diff_aarch64(f[2].0, f[2].1, exp_ptr);
            let d3: uint8x16_t = hmac_regs_diff_aarch64(f[3].0, f[3].1, exp_ptr);
            let p01: uint8x16_t = vpmaxq_u8(d0, d1);
            let p23: uint8x16_t = vpmaxq_u8(d2, d3);
            let q0: uint8x16_t = vpmaxq_u8(p01, p23);
            let q1: uint8x16_t = vpmaxq_u8(q0, q0);
            let q2: uint8x16_t = vpmaxq_u8(q1, q1);
            let packed: u32 = black_box(vgetq_lane_u32::<0>(vreinterpretq_u32_u8(q2)));
            let hit0: bool = (packed & 0xFF) == 0;
            let hit1: bool = (packed & 0xFF00) == 0;
            let hit2: bool = (packed & 0x00FF_0000) == 0;
            let hit3: bool = (packed & 0xFF00_0000) == 0;
            if (hit0 | hit1) | (hit2 | hit3) {
                return true;
            }
            i += 4;
        }
        while i + 2 <= n {
            let k0: &HmacSha256Key = keys.get_unchecked(i);
            let k1: &HmacSha256Key = keys.get_unchecked(i + 1);
            let mut s0: (uint32x4_t, uint32x4_t) = (
                vld1q_u32(k0.inner_state.as_ptr()),
                vld1q_u32(k0.inner_state.as_ptr().add(4)),
            );
            let mut s1: (uint32x4_t, uint32x4_t) = (
                vld1q_u32(k1.inner_state.as_ptr()),
                vld1q_u32(k1.inner_state.as_ptr().add(4)),
            );
            for chunk in chunks {
                let w: [uint32x4_t; 4] = load_sha256_words_aarch64(chunk.as_ptr());
                (s0, s1) = sha256_block_shared_msg_2_aarch64(s0, s1, w, k_ptr);
            }
            (s0, s1) = sha256_block_shared_msg_2_aarch64(s0, s1, w_tail1, k_ptr);
            if has_tail2 {
                (s0, s1) = sha256_block_shared_msg_2_aarch64(s0, s1, w_tail2, k_ptr);
            }
            let (f0, f1): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
                sha256_block_dual_distinct_regs_aarch64(
                    (
                        vld1q_u32(k0.outer_state.as_ptr()),
                        vld1q_u32(k0.outer_state.as_ptr().add(4)),
                    ),
                    (
                        vld1q_u32(k1.outer_state.as_ptr()),
                        vld1q_u32(k1.outer_state.as_ptr().add(4)),
                    ),
                    [s0.0, s0.1, pad2, pad3],
                    [s1.0, s1.1, pad2, pad3],
                    k_ptr,
                );
            let m0: bool = black_box(vmaxvq_u8(hmac_regs_diff_aarch64(f0.0, f0.1, exp_ptr))) == 0;
            let m1: bool = black_box(vmaxvq_u8(hmac_regs_diff_aarch64(f1.0, f1.1, exp_ptr))) == 0;
            if m0 | m1 {
                return true;
            }
            i += 2;
        }
        if i < n {
            let k0: &HmacSha256Key = keys.get_unchecked(i);
            return hmac_sha256_verify_32_aarch64(
                &k0.inner_state,
                &k0.outer_state,
                message,
                expected_tag,
            );
        }
        false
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
            copy_short_le64_aarch64(rem_a.as_ptr(), ba.as_mut_ptr(), rem_a.len());
            ba[rem_a.len()] = 0x80;
            let bits_a: u64 = prefix_common
                .wrapping_add(rem_a.len() as u64)
                .wrapping_mul(8);
            ba[56..64].copy_from_slice(&bits_a.to_be_bytes());
            let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_le64_aarch64(rem_b.as_ptr(), bb.as_mut_ptr(), rem_b.len());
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

/// Loads one 64-byte big-endian block into 4 NEON `u32x4` word vectors.
///
/// # Arguments
///
/// - `*const u8` - Pointer to 64 readable bytes.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Four big-endian 32-bit word vectors.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn hmac_load_words_aarch64(ptr: *const u8) -> [uint32x4_t; 4] {
    unsafe {
        [
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(16)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(32)))),
            vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(ptr.add(48)))),
        ]
    }
}

/// Builds a register-resident big-endian padded SHA-256 tail block (`rem < 56`) from `msg` (`msg.len() >= 16`) with zero stack staging.
///
/// # Arguments
///
/// - `&[u8]` - Full message slice (`len >= 16`).
/// - `usize` - Starting byte offset of the tail inside `msg`.
/// - `usize` - Tail byte length (`< 56`).
/// - `u64` - Total inner message bit length (`(64 + msg.len()) * 8`).
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Complete padded 16-word big-endian SHA-256 tail block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn hmac_load_tail_be_aarch64(
    msg: &[u8],
    tail_off: usize,
    rem: usize,
    bits: u64,
) -> [uint32x4_t; 4] {
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        let len_v: uint32x4_t =
            vreinterpretq_u32_u64(vsetq_lane_u64::<1>(bits.rotate_right(32), vdupq_n_u64(0)));
        let base_ptr: *const u8 = msg.as_ptr();
        let tail_ptr: *const u8 = base_ptr.add(tail_off);
        let k: usize = rem & 15;
        let last16: uint8x16_t = vld1q_u8(base_ptr.add(msg.len() - 16));
        let idx: uint8x16_t = vld1q_u8(SHA256_TAIL_BE_IDX.get_unchecked(k).as_ptr());
        let pad80: uint8x16_t = vld1q_u8(SHA256_TAIL_0X80_BE.get_unchecked(k).as_ptr());
        let partial: uint32x4_t = vreinterpretq_u32_u8(vorrq_u8(vqtbl1q_u8(last16, idx), pad80));
        match rem >> 4 {
            0 => [partial, zero, zero, len_v],
            1 => [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr))),
                partial,
                zero,
                len_v,
            ],
            2 => [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr.add(16)))),
                partial,
                len_v,
            ],
            _ => [
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr.add(16)))),
                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(tail_ptr.add(32)))),
                vorrq_u32(partial, len_v),
            ],
        }
    }
}

/// Computes four HMAC-SHA256 digests directly in NEON registers from hoisted key midstates.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Preloaded inner `(abcd, efgh)` midstate.
/// - `(uint32x4_t, uint32x4_t)` - Preloaded outer `(abcd, efgh)` midstate.
/// - `[&[u8]; 4]` - Four independent message slices.
/// - `*const u32` - Pointer to `SHA256_K`.
///
/// # Returns
///
/// - `[(uint32x4_t, uint32x4_t); 4]` - Finalized NEON `(abcd, efgh)` tag words for all four messages.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn hmac_sha256_sign_quad_regs_aarch64(
    inner: (uint32x4_t, uint32x4_t),
    outer: (uint32x4_t, uint32x4_t),
    messages: [&[u8]; 4],
    k_ptr: *const u32,
) -> [(uint32x4_t, uint32x4_t); 4] {
    unsafe {
        let l0: usize = messages[0].len();
        let l1: usize = messages[1].len();
        let l2: usize = messages[2].len();
        let l3: usize = messages[3].len();
        if (l0 == l1) & (l1 == l2) & (l2 == l3) {
            match l0 {
                32 => {
                    let p0: *const u8 = messages[0].as_ptr();
                    let p1: *const u8 = messages[1].as_ptr();
                    let p2: *const u8 = messages[2].as_ptr();
                    let p3: *const u8 = messages[3].as_ptr();
                    let inner_states: [(uint32x4_t, uint32x4_t); 4] =
                        sha256_block_quad_outer_aarch64(
                            inner,
                            [
                                (
                                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p0))),
                                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p0.add(16)))),
                                ),
                                (
                                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p1))),
                                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p1.add(16)))),
                                ),
                                (
                                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p2))),
                                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p2.add(16)))),
                                ),
                                (
                                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p3))),
                                    vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(p3.add(16)))),
                                ),
                            ],
                            k_ptr,
                        );
                    return sha256_block_quad_outer_aarch64(outer, inner_states, k_ptr);
                }
                16 => {
                    let zero: uint32x4_t = vdupq_n_u32(0);
                    let pad_m1: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
                    let pad_m3: uint32x4_t = vsetq_lane_u32(640, zero, 3);
                    let inner_states: [(uint32x4_t, uint32x4_t); 4] =
                        sha256_block_quad_short16_shared_aarch64(
                            inner,
                            [
                                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(messages[0].as_ptr()))),
                                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(messages[1].as_ptr()))),
                                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(messages[2].as_ptr()))),
                                vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(messages[3].as_ptr()))),
                            ],
                            pad_m1,
                            pad_m3,
                            k_ptr,
                        );
                    return sha256_block_quad_outer_aarch64(outer, inner_states, k_ptr);
                }
                8 => {
                    let zero: uint32x4_t = vdupq_n_u32(0);
                    let pad_m3: uint32x4_t = vsetq_lane_u32(576, zero, 3);
                    let mut m0s: [uint32x4_t; 4] = [zero; 4];
                    let mut lane: usize = 0;
                    while lane < 4 {
                        let ptr: *const u8 = messages[lane].as_ptr();
                        let w0: u32 = u32::from_be(read_unaligned(ptr.cast::<u32>()));
                        let w1: u32 = u32::from_be(read_unaligned(ptr.add(4).cast::<u32>()));
                        m0s[lane] = vsetq_lane_u32(
                            0x8000_0000,
                            vsetq_lane_u32(w1, vsetq_lane_u32(w0, zero, 0), 1),
                            2,
                        );
                        lane += 1;
                    }
                    let inner_states: [(uint32x4_t, uint32x4_t); 4] =
                        sha256_block_quad_short16_shared_aarch64(inner, m0s, zero, pad_m3, k_ptr);
                    return sha256_block_quad_outer_aarch64(outer, inner_states, k_ptr);
                }
                _ => {}
            }
        }
        let (c0, r0): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[0].as_chunks::<SHA256_BLOCK_LEN>();
        let (c1, r1): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[1].as_chunks::<SHA256_BLOCK_LEN>();
        let (c2, r2): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[2].as_chunks::<SHA256_BLOCK_LEN>();
        let (c3, r3): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[3].as_chunks::<SHA256_BLOCK_LEN>();
        let common: usize = c0.len().min(c1.len()).min(c2.len()).min(c3.len());
        let mut states: [(uint32x4_t, uint32x4_t); 4] = if common > 0 {
            sha256_block_quad_shared_regs_aarch64(
                inner,
                [
                    hmac_load_words_aarch64(c0[0].as_ptr()),
                    hmac_load_words_aarch64(c1[0].as_ptr()),
                    hmac_load_words_aarch64(c2[0].as_ptr()),
                    hmac_load_words_aarch64(c3[0].as_ptr()),
                ],
                k_ptr,
            )
        } else {
            [inner; 4]
        };
        let mut idx: usize = 1;
        while idx < common {
            sha256_block_quad_distinct_regs_aarch64(
                &mut states,
                [
                    hmac_load_words_aarch64(c0[idx].as_ptr()),
                    hmac_load_words_aarch64(c1[idx].as_ptr()),
                    hmac_load_words_aarch64(c2[idx].as_ptr()),
                    hmac_load_words_aarch64(c3[idx].as_ptr()),
                ],
                k_ptr,
            );
            idx += 1;
        }
        let prefix_common: u64 = (SHA256_BLOCK_LEN as u64)
            .wrapping_add((common as u64).wrapping_mul(SHA256_BLOCK_LEN as u64));
        if c0.len() == common
            && c1.len() == common
            && c2.len() == common
            && c3.len() == common
            && r0.len() < 56
            && r1.len() < 56
            && r2.len() < 56
            && r3.len() < 56
        {
            if common > 0 && (r0.len() | r1.len() | r2.len() | r3.len()) == 0 {
                let zero: uint32x4_t = vdupq_n_u32(0);
                let pad0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
                let bits: u64 = prefix_common.wrapping_mul(8);
                let len_v: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                    bits.rotate_right(32),
                    vdupq_n_u64(0),
                ));
                sha256_block_quad_shared_msg_aarch64(&mut states, [pad0, zero, zero, len_v], k_ptr);
            } else if l0.min(l1).min(l2.min(l3)) >= 16 {
                let tail_off: usize = common * SHA256_BLOCK_LEN;
                let tail_words: [[uint32x4_t; 4]; 4] = [
                    hmac_load_tail_be_aarch64(
                        messages[0],
                        tail_off,
                        r0.len(),
                        prefix_common.wrapping_add(r0.len() as u64).wrapping_mul(8),
                    ),
                    hmac_load_tail_be_aarch64(
                        messages[1],
                        tail_off,
                        r1.len(),
                        prefix_common.wrapping_add(r1.len() as u64).wrapping_mul(8),
                    ),
                    hmac_load_tail_be_aarch64(
                        messages[2],
                        tail_off,
                        r2.len(),
                        prefix_common.wrapping_add(r2.len() as u64).wrapping_mul(8),
                    ),
                    hmac_load_tail_be_aarch64(
                        messages[3],
                        tail_off,
                        r3.len(),
                        prefix_common.wrapping_add(r3.len() as u64).wrapping_mul(8),
                    ),
                ];
                if common == 0 {
                    states = sha256_block_quad_shared_regs_aarch64(inner, tail_words, k_ptr);
                } else {
                    sha256_block_quad_distinct_regs_aarch64(&mut states, tail_words, k_ptr);
                }
            } else {
                let mut bufs: [[u8; SHA256_BLOCK_LEN]; 4] = [[0u8; SHA256_BLOCK_LEN]; 4];
                let rems: [&[u8]; 4] = [r0, r1, r2, r3];
                let mut lane: usize = 0;
                while lane < 4 {
                    let rem_s: &[u8] = rems[lane];
                    copy_short_le64_aarch64(rem_s.as_ptr(), bufs[lane].as_mut_ptr(), rem_s.len());
                    bufs[lane][rem_s.len()] = 0x80;
                    let bits: u64 = prefix_common
                        .wrapping_add(rem_s.len() as u64)
                        .wrapping_mul(8);
                    write_unaligned(bufs[lane].as_mut_ptr().add(56).cast::<u64>(), bits.to_be());
                    lane += 1;
                }
                let tail_words: [[uint32x4_t; 4]; 4] = [
                    hmac_load_words_aarch64(bufs[0].as_ptr()),
                    hmac_load_words_aarch64(bufs[1].as_ptr()),
                    hmac_load_words_aarch64(bufs[2].as_ptr()),
                    hmac_load_words_aarch64(bufs[3].as_ptr()),
                ];
                states = sha256_block_quad_shared_regs_aarch64(inner, tail_words, k_ptr);
            }
        } else {
            let tail_off: usize = common * SHA256_BLOCK_LEN;
            let mut lane: usize = 0;
            while lane < 4 {
                states[lane] = sha256_absorb_final_aarch64(
                    states[lane].0,
                    states[lane].1,
                    prefix_common,
                    &messages[lane][tail_off..],
                    k_ptr,
                );
                lane += 1;
            }
        }
        sha256_block_quad_outer_aarch64(outer, states, k_ptr)
    }
}

/// Computes a 16-byte XOR-OR difference vector between finalized NEON tag registers and 32 candidate bytes.
///
/// # Arguments
///
/// - `uint32x4_t` - Finalized `[a, b, c, d]` tag register.
/// - `uint32x4_t` - Finalized `[e, f, g, h]` tag register.
/// - `*const u8` - Pointer to 32 readable candidate tag bytes.
///
/// # Returns
///
/// - `uint8x16_t` - Zero vector iff all 32 bytes match.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn hmac_regs_diff_aarch64(abcd: uint32x4_t, efgh: uint32x4_t, ptr: *const u8) -> uint8x16_t {
    unsafe {
        let b0: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(abcd));
        let b1: uint8x16_t = vrev32q_u8(vreinterpretq_u8_u32(efgh));
        let d0: uint8x16_t = veorq_u8(b0, vld1q_u8(ptr));
        let d1: uint8x16_t = veorq_u8(b1, vld1q_u8(ptr.add(16)));
        vorrq_u8(d0, d1)
    }
}

/// Compares a finalized NEON `(abcd, efgh)` tag directly against a candidate slice in constant time.
///
/// # Arguments
///
/// - `uint32x4_t` - Finalized `[a, b, c, d]` tag register.
/// - `uint32x4_t` - Finalized `[e, f, g, h]` tag register.
/// - `&[u8]` - Candidate tag slice.
///
/// # Returns
///
/// - `bool` - `true` iff `expected.len() == 32` and all 32 bytes match in constant time.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn hmac_regs_eq_tag_aarch64(abcd: uint32x4_t, efgh: uint32x4_t, expected: &[u8]) -> bool {
    if expected.len() != SHA256_DIGEST_LEN {
        return false;
    }
    // SAFETY: Length check guarantees 32 readable bytes at `expected.as_ptr()`.
    unsafe {
        black_box(vmaxvq_u8(hmac_regs_diff_aarch64(
            abcd,
            efgh,
            expected.as_ptr(),
        ))) == 0
    }
}

/// Computes four independent HMAC-SHA256 tags in parallel via 4-way interleaved ARMv8 SHA-2 pipelines.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 4]` - Four independent message slices.
///
/// # Returns
///
/// - `[[u8; SHA256_DIGEST_LEN]; 4]` - Corresponding four 32-byte HMAC-SHA256 tags.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_sign_batch_4_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 4],
) -> [[u8; SHA256_DIGEST_LEN]; 4] {
    // SAFETY: Caller guarantees ARMv8 `sha2` support; both midstates have 8 `u32` words.
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let inner: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(inner_state.as_ptr()),
            vld1q_u32(inner_state.as_ptr().add(4)),
        );
        let outer: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(outer_state.as_ptr()),
            vld1q_u32(outer_state.as_ptr().add(4)),
        );
        let finals: [(uint32x4_t, uint32x4_t); 4] =
            hmac_sha256_sign_quad_regs_aarch64(inner, outer, messages, k_ptr);
        [
            sha256_regs_to_bytes_aarch64(finals[0].0, finals[0].1),
            sha256_regs_to_bytes_aarch64(finals[1].0, finals[1].1),
            sha256_regs_to_bytes_aarch64(finals[2].0, finals[2].1),
            sha256_regs_to_bytes_aarch64(finals[3].0, finals[3].1),
        ]
    }
}

/// Streams arbitrary disjoint message slices through register-resident ARMv8 SHA-2 HMAC.
///
/// Keeps the running inner `(abcd, efgh)` state in NEON registers across all parts and completes
/// the outer block directly in registers without intermediate heap or midstate reloads.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[&[u8]]` - Disjoint message byte slices.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - Final 32-byte HMAC-SHA256 authentication tag.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_sign_parts_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    parts: &[&[u8]],
) -> [u8; SHA256_DIGEST_LEN] {
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let mut abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
        let mut efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
        let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
        let mut buf_len: usize = 0;
        let mut total_msg: u64 = 0;
        for &part in parts {
            let mut rest: &[u8] = part;
            total_msg = total_msg.wrapping_add(rest.len() as u64);
            if buf_len > 0 {
                let need: usize = SHA256_BLOCK_LEN - buf_len;
                if rest.len() < need {
                    copy_short_le64_aarch64(
                        rest.as_ptr(),
                        buf.as_mut_ptr().add(buf_len),
                        rest.len(),
                    );
                    buf_len += rest.len();
                    continue;
                }
                copy_short_le64_aarch64(rest.as_ptr(), buf.as_mut_ptr().add(buf_len), need);
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, buf.as_ptr(), k_ptr);
                buf_len = 0;
                rest = &rest[need..];
            }
            let (chunks, rem): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                rest.as_chunks::<SHA256_BLOCK_LEN>();
            for ch in chunks {
                (abcd, efgh) = sha256_block_ptr_aarch64(abcd, efgh, ch.as_ptr(), k_ptr);
            }
            if !rem.is_empty() {
                copy_short_le64_aarch64(rem.as_ptr(), buf.as_mut_ptr(), rem.len());
                buf_len = rem.len();
            }
        }
        let prefix_bytes: u64 =
            (SHA256_BLOCK_LEN as u64).wrapping_add(total_msg - (buf_len as u64));
        let (ia, ie): (uint32x4_t, uint32x4_t) =
            sha256_absorb_final_aarch64(abcd, efgh, prefix_bytes, &buf[..buf_len], k_ptr);
        let out_abcd: uint32x4_t = vld1q_u32(outer_state.as_ptr());
        let out_efgh: uint32x4_t = vld1q_u32(outer_state.as_ptr().add(4));
        hmac_finish_outer_regs_aarch64(out_abcd, out_efgh, ia, ie, k_ptr)
    }
}

/// Produces the next 64-byte big-endian SHA-256 block words for one active [`HmacSha256Slot`].
///
/// Advances `slot.stage` and `slot.blk_idx`, resetting `*state = out_st` on transition to outer HMAC.
///
/// # Arguments
///
/// - `&mut HmacSha256Slot` - Active slot descriptor updated in place.
/// - `&mut (uint32x4_t, uint32x4_t)` - Lane SHA-256 state `(abcd, efgh)`.
/// - `(uint32x4_t, uint32x4_t)` - Hoisted outer HMAC midstate.
///
/// # Returns
///
/// - `[uint32x4_t; 4]` - Next 16-word big-endian SHA-256 block for this lane.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn hmac_slot_next_words_aarch64(
    slot: &mut HmacSha256Slot,
    state: &mut (uint32x4_t, uint32x4_t),
    out_st: (uint32x4_t, uint32x4_t),
) -> [uint32x4_t; 4] {
    let HmacSha256Slot {
        msg_ptr,
        msg_len,
        blk_idx,
        full_blocks,
        stage,
        ..
    } = slot;
    unsafe {
        let zero: uint32x4_t = vdupq_n_u32(0);
        if *stage == 1 {
            let cur_blk: usize = *blk_idx;
            let full_b: usize = *full_blocks;
            if cur_blk < full_b {
                *blk_idx = cur_blk + 1;
                return hmac_load_words_aarch64((*msg_ptr).add(cur_blk * SHA256_BLOCK_LEN));
            }
            let rem: usize = *msg_len & 63;
            let bits: u64 = ((SHA256_BLOCK_LEN + *msg_len) as u64).wrapping_mul(8);
            if rem == 0 {
                *stage = 3;
                let pad0: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
                let len_v: uint32x4_t = vreinterpretq_u32_u64(vsetq_lane_u64::<1>(
                    bits.rotate_right(32),
                    vdupq_n_u64(0),
                ));
                return [pad0, zero, zero, len_v];
            }
            if *msg_len >= 16 && rem < 56 {
                *stage = 3;
                let msg_slice: &[u8] = slice::from_raw_parts(*msg_ptr, *msg_len);
                return hmac_load_tail_be_aarch64(msg_slice, full_b * SHA256_BLOCK_LEN, rem, bits);
            }
            let mut buf: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            copy_short_le64_aarch64(
                (*msg_ptr).add(full_b * SHA256_BLOCK_LEN),
                buf.as_mut_ptr(),
                rem,
            );
            buf[rem] = 0x80;
            if rem < 56 {
                write_unaligned(buf.as_mut_ptr().add(56).cast::<u64>(), bits.to_be());
                *stage = 3;
            } else {
                *stage = 2;
            }
            return hmac_load_words_aarch64(buf.as_ptr());
        }
        if *stage == 2 {
            *stage = 3;
            let bits: u64 = ((SHA256_BLOCK_LEN + *msg_len) as u64).wrapping_mul(8);
            let len_v: uint32x4_t =
                vreinterpretq_u32_u64(vsetq_lane_u64::<1>(bits.rotate_right(32), vdupq_n_u64(0)));
            return [zero, zero, zero, len_v];
        }
        if *stage == 3 {
            let inner_res: (uint32x4_t, uint32x4_t) = *state;
            *state = out_st;
            *stage = 4;
            let pad2: uint32x4_t = vsetq_lane_u32(0x8000_0000, zero, 0);
            let pad3: uint32x4_t = vsetq_lane_u32(768, zero, 3);
            return [inner_res.0, inner_res.1, pad2, pad3];
        }
        [zero; 4]
    }
}

/// Runs a 4-slot work-stealing multi-buffer ARMv8 SHA-2 signer over `messages` into `dst`.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Hoisted inner HMAC midstate.
/// - `(uint32x4_t, uint32x4_t)` - Hoisted outer HMAC midstate.
/// - `*const u32` - Hoisted pointer to `SHA256_K`.
/// - `&[&[u8]]` - Remaining message slices (`len >= 4`).
/// - `*mut u8` - Destination byte pointer with capacity `>= messages.len() * 32`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn hmac_sha256_sign_batch_scheduler_aarch64(
    inner: (uint32x4_t, uint32x4_t),
    outer: (uint32x4_t, uint32x4_t),
    k_ptr: *const u32,
    messages: &[&[u8]],
    dst: *mut u8,
) {
    let len: usize = messages.len();
    let empty_slot: HmacSha256Slot = HmacSha256Slot {
        item_idx: 0,
        msg_ptr: null(),
        msg_len: 0,
        blk_idx: 0,
        full_blocks: 0,
        stage: 0,
    };
    let mut slots: [HmacSha256Slot; 4] = [empty_slot; 4];
    let mut states: [(uint32x4_t, uint32x4_t); 4] = [inner; 4];
    let mut next_idx: usize = 0;
    let mut active: usize = 0;
    unsafe {
        while active < 4 {
            let m: &[u8] = messages.get_unchecked(next_idx);
            slots[active] = HmacSha256Slot {
                item_idx: next_idx,
                msg_ptr: m.as_ptr(),
                msg_len: m.len(),
                blk_idx: 0,
                full_blocks: m.len() >> 6,
                stage: 1,
            };
            next_idx += 1;
            active += 1;
        }
        while active >= 2 {
            let words: [[uint32x4_t; 4]; 4] = [
                hmac_slot_next_words_aarch64(&mut slots[0], &mut states[0], outer),
                hmac_slot_next_words_aarch64(&mut slots[1], &mut states[1], outer),
                hmac_slot_next_words_aarch64(&mut slots[2], &mut states[2], outer),
                hmac_slot_next_words_aarch64(&mut slots[3], &mut states[3], outer),
            ];
            sha256_block_quad_distinct_regs_aarch64(&mut states, words, k_ptr);
            let mut l: usize = 0;
            while l < 4 {
                if slots[l].stage == 4 {
                    let off: usize = slots[l].item_idx * SHA256_DIGEST_LEN;
                    vst1q_u8(dst.add(off), vrev32q_u8(vreinterpretq_u8_u32(states[l].0)));
                    vst1q_u8(
                        dst.add(off + 16),
                        vrev32q_u8(vreinterpretq_u8_u32(states[l].1)),
                    );
                    if next_idx < len {
                        let m: &[u8] = messages.get_unchecked(next_idx);
                        slots[l] = HmacSha256Slot {
                            item_idx: next_idx,
                            msg_ptr: m.as_ptr(),
                            msg_len: m.len(),
                            blk_idx: 0,
                            full_blocks: m.len() >> 6,
                            stage: 1,
                        };
                        states[l] = inner;
                        next_idx += 1;
                    } else {
                        slots[l].stage = 0;
                        active -= 1;
                    }
                }
                l += 1;
            }
        }
        if active == 1 {
            let mut rem_l: usize = 0;
            while slots[rem_l].stage == 0 {
                rem_l += 1;
            }
            while slots[rem_l].stage != 4 {
                let w: [uint32x4_t; 4] =
                    hmac_slot_next_words_aarch64(&mut slots[rem_l], &mut states[rem_l], outer);
                states[rem_l] = sha256_block_regs_aarch64(
                    states[rem_l].0,
                    states[rem_l].1,
                    w[0],
                    w[1],
                    w[2],
                    w[3],
                    k_ptr,
                );
            }
            let off: usize = slots[rem_l].item_idx * SHA256_DIGEST_LEN;
            vst1q_u8(
                dst.add(off),
                vrev32q_u8(vreinterpretq_u8_u32(states[rem_l].0)),
            );
            vst1q_u8(
                dst.add(off + 16),
                vrev32q_u8(vreinterpretq_u8_u32(states[rem_l].1)),
            );
        }
    }
}

/// Runs a 4-slot work-stealing multi-buffer ARMv8 SHA-2 verifier over `items` into `dst`.
///
/// # Arguments
///
/// - `(uint32x4_t, uint32x4_t)` - Hoisted inner HMAC midstate.
/// - `(uint32x4_t, uint32x4_t)` - Hoisted outer HMAC midstate.
/// - `*const u32` - Hoisted pointer to `SHA256_K`.
/// - `&[(&[u8], &[u8])]` - Remaining `(message, expected_tag)` pairs (`len >= 4`).
/// - `*mut bool` - Destination pointer with capacity `>= items.len()`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
unsafe fn hmac_sha256_verify_batch_scheduler_aarch64(
    inner: (uint32x4_t, uint32x4_t),
    outer: (uint32x4_t, uint32x4_t),
    k_ptr: *const u32,
    items: &[(&[u8], &[u8])],
    dst: *mut bool,
) {
    let len: usize = items.len();
    let empty_slot: HmacSha256Slot = HmacSha256Slot {
        item_idx: 0,
        msg_ptr: null(),
        msg_len: 0,
        blk_idx: 0,
        full_blocks: 0,
        stage: 0,
    };
    let mut slots: [HmacSha256Slot; 4] = [empty_slot; 4];
    let mut states: [(uint32x4_t, uint32x4_t); 4] = [inner; 4];
    let mut next_idx: usize = 0;
    let mut active: usize = 0;
    unsafe {
        while active < 4 {
            let m: &[u8] = items.get_unchecked(next_idx).0;
            slots[active] = HmacSha256Slot {
                item_idx: next_idx,
                msg_ptr: m.as_ptr(),
                msg_len: m.len(),
                blk_idx: 0,
                full_blocks: m.len() >> 6,
                stage: 1,
            };
            next_idx += 1;
            active += 1;
        }
        while active >= 2 {
            let words: [[uint32x4_t; 4]; 4] = [
                hmac_slot_next_words_aarch64(&mut slots[0], &mut states[0], outer),
                hmac_slot_next_words_aarch64(&mut slots[1], &mut states[1], outer),
                hmac_slot_next_words_aarch64(&mut slots[2], &mut states[2], outer),
                hmac_slot_next_words_aarch64(&mut slots[3], &mut states[3], outer),
            ];
            sha256_block_quad_distinct_regs_aarch64(&mut states, words, k_ptr);
            let mut l: usize = 0;
            while l < 4 {
                if slots[l].stage == 4 {
                    let idx: usize = slots[l].item_idx;
                    let exp: &[u8] = items.get_unchecked(idx).1;
                    dst.add(idx)
                        .write(hmac_regs_eq_tag_aarch64(states[l].0, states[l].1, exp));
                    if next_idx < len {
                        let m: &[u8] = items.get_unchecked(next_idx).0;
                        slots[l] = HmacSha256Slot {
                            item_idx: next_idx,
                            msg_ptr: m.as_ptr(),
                            msg_len: m.len(),
                            blk_idx: 0,
                            full_blocks: m.len() >> 6,
                            stage: 1,
                        };
                        states[l] = inner;
                        next_idx += 1;
                    } else {
                        slots[l].stage = 0;
                        active -= 1;
                    }
                }
                l += 1;
            }
        }
        if active == 1 {
            let mut rem_l: usize = 0;
            while slots[rem_l].stage == 0 {
                rem_l += 1;
            }
            while slots[rem_l].stage != 4 {
                let w: [uint32x4_t; 4] =
                    hmac_slot_next_words_aarch64(&mut slots[rem_l], &mut states[rem_l], outer);
                states[rem_l] = sha256_block_regs_aarch64(
                    states[rem_l].0,
                    states[rem_l].1,
                    w[0],
                    w[1],
                    w[2],
                    w[3],
                    k_ptr,
                );
            }
            let idx: usize = slots[rem_l].item_idx;
            let exp: &[u8] = items.get_unchecked(idx).1;
            dst.add(idx).write(hmac_regs_eq_tag_aarch64(
                states[rem_l].0,
                states[rem_l].1,
                exp,
            ));
        }
    }
}

/// Signs an arbitrary slice of messages directly into `out`'s spare capacity with hoisted ARMv8 SHA-2 midstates.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[&[u8]]` - Slice of message payload slices.
/// - `&mut Vec<[u8; SHA256_DIGEST_LEN]>` - Destination buffer with reserved capacity `>= messages.len()`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_sign_batch_into_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: &[&[u8]],
    out: &mut Vec<[u8; SHA256_DIGEST_LEN]>,
) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `out.capacity() >= messages.len()`.
    unsafe {
        let len: usize = messages.len();
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let inner: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(inner_state.as_ptr()),
            vld1q_u32(inner_state.as_ptr().add(4)),
        );
        let outer: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(outer_state.as_ptr()),
            vld1q_u32(outer_state.as_ptr().add(4)),
        );
        let dst: *mut u8 = out.as_mut_ptr().cast::<u8>();
        let mut i: usize = 0;
        while i + 4 <= len {
            let m0: &[u8] = messages.get_unchecked(i);
            let m1: &[u8] = messages.get_unchecked(i + 1);
            let m2: &[u8] = messages.get_unchecked(i + 2);
            let m3: &[u8] = messages.get_unchecked(i + 3);
            let b0: usize = m0.len() >> 6;
            let same_blk: bool =
                (b0 == (m1.len() >> 6)) & (b0 == (m2.len() >> 6)) & (b0 == (m3.len() >> 6));
            let max_rem: usize = (m0.len() & 63)
                .max(m1.len() & 63)
                .max((m2.len() & 63).max(m3.len() & 63));
            if !same_blk || max_rem >= 56 {
                hmac_sha256_sign_batch_scheduler_aarch64(
                    inner,
                    outer,
                    k_ptr,
                    messages.get_unchecked(i..),
                    dst.add(i * SHA256_DIGEST_LEN),
                );
                out.set_len(len);
                return;
            }
            let finals: [(uint32x4_t, uint32x4_t); 4] =
                hmac_sha256_sign_quad_regs_aarch64(inner, outer, [m0, m1, m2, m3], k_ptr);
            let mut lane: usize = 0;
            while lane < 4 {
                let off: usize = (i + lane) * SHA256_DIGEST_LEN;
                vst1q_u8(
                    dst.add(off),
                    vrev32q_u8(vreinterpretq_u8_u32(finals[lane].0)),
                );
                vst1q_u8(
                    dst.add(off + 16),
                    vrev32q_u8(vreinterpretq_u8_u32(finals[lane].1)),
                );
                lane += 1;
            }
            i += 4;
        }
        if i + 2 <= len {
            let pair: [[u8; SHA256_DIGEST_LEN]; 2] = hmac_sha256_sign_batch_2_aarch64(
                inner_state,
                outer_state,
                [*messages.get_unchecked(i), *messages.get_unchecked(i + 1)],
            );
            copy_nonoverlapping(
                pair.as_ptr().cast::<u8>(),
                dst.add(i * SHA256_DIGEST_LEN),
                SHA256_DIGEST_LEN * 2,
            );
            i += 2;
        }
        if i < len {
            let tag: [u8; SHA256_DIGEST_LEN] =
                hmac_sha256_sign_aarch64(inner_state, outer_state, messages.get_unchecked(i));
            copy_nonoverlapping(
                tag.as_ptr(),
                dst.add(i * SHA256_DIGEST_LEN),
                SHA256_DIGEST_LEN,
            );
        }
        out.set_len(len);
    }
}

/// Verifies a slice of `(message, expected_tag)` pairs in parallel using register-resident ARMv8 SHA-2 constant-time SIMD comparison.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[(&[u8], &[u8])]` - Slice of `(message, expected_tag)` pairs.
/// - `&mut Vec<bool>` - Destination buffer with reserved capacity `>= items.len()`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(target_feature = "sha2", inline(always))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"), inline)]
pub(crate) unsafe fn hmac_sha256_verify_batch_into_aarch64(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    items: &[(&[u8], &[u8])],
    out: &mut Vec<bool>,
) {
    // SAFETY: Caller guarantees ARMv8 `sha2` support and `out.capacity() >= items.len()`.
    unsafe {
        let len: usize = items.len();
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let inner: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(inner_state.as_ptr()),
            vld1q_u32(inner_state.as_ptr().add(4)),
        );
        let outer: (uint32x4_t, uint32x4_t) = (
            vld1q_u32(outer_state.as_ptr()),
            vld1q_u32(outer_state.as_ptr().add(4)),
        );
        let dst: *mut bool = out.as_mut_ptr();
        let zero_u8: uint8x16_t = vdupq_n_u8(0);
        let one_u8: uint8x16_t = vdupq_n_u8(1);
        let mut i: usize = 0;
        while i + 4 <= len {
            let it0: (&[u8], &[u8]) = *items.get_unchecked(i);
            let it1: (&[u8], &[u8]) = *items.get_unchecked(i + 1);
            let it2: (&[u8], &[u8]) = *items.get_unchecked(i + 2);
            let it3: (&[u8], &[u8]) = *items.get_unchecked(i + 3);
            let b0: usize = it0.0.len() >> 6;
            let same_blk: bool = (b0 == (it1.0.len() >> 6))
                & (b0 == (it2.0.len() >> 6))
                & (b0 == (it3.0.len() >> 6));
            let max_rem: usize = (it0.0.len() & 63)
                .max(it1.0.len() & 63)
                .max((it2.0.len() & 63).max(it3.0.len() & 63));
            if !same_blk || max_rem >= 56 {
                hmac_sha256_verify_batch_scheduler_aarch64(
                    inner,
                    outer,
                    k_ptr,
                    items.get_unchecked(i..),
                    dst.add(i),
                );
                out.set_len(len);
                return;
            }
            let finals: [(uint32x4_t, uint32x4_t); 4] = hmac_sha256_sign_quad_regs_aarch64(
                inner,
                outer,
                [it0.0, it1.0, it2.0, it3.0],
                k_ptr,
            );
            if (it0.1.len() == SHA256_DIGEST_LEN)
                & (it1.1.len() == SHA256_DIGEST_LEN)
                & (it2.1.len() == SHA256_DIGEST_LEN)
                & (it3.1.len() == SHA256_DIGEST_LEN)
            {
                let d0: uint8x16_t =
                    hmac_regs_diff_aarch64(finals[0].0, finals[0].1, it0.1.as_ptr());
                let d1: uint8x16_t =
                    hmac_regs_diff_aarch64(finals[1].0, finals[1].1, it1.1.as_ptr());
                let d2: uint8x16_t =
                    hmac_regs_diff_aarch64(finals[2].0, finals[2].1, it2.1.as_ptr());
                let d3: uint8x16_t =
                    hmac_regs_diff_aarch64(finals[3].0, finals[3].1, it3.1.as_ptr());
                let p01: uint8x16_t = vpmaxq_u8(d0, d1);
                let p23: uint8x16_t = vpmaxq_u8(d2, d3);
                let q0: uint8x16_t = vpmaxq_u8(p01, p23);
                let q1: uint8x16_t = vpmaxq_u8(q0, q0);
                let q2: uint8x16_t = vpmaxq_u8(q1, q1);
                let eq_bits: uint8x16_t = vandq_u8(vceqq_u8(q2, zero_u8), one_u8);
                let packed: u32 = black_box(vgetq_lane_u32::<0>(vreinterpretq_u32_u8(eq_bits)));
                write_unaligned(dst.add(i).cast::<u32>(), packed);
            } else {
                dst.add(i)
                    .write(hmac_regs_eq_tag_aarch64(finals[0].0, finals[0].1, it0.1));
                dst.add(i + 1)
                    .write(hmac_regs_eq_tag_aarch64(finals[1].0, finals[1].1, it1.1));
                dst.add(i + 2)
                    .write(hmac_regs_eq_tag_aarch64(finals[2].0, finals[2].1, it2.1));
                dst.add(i + 3)
                    .write(hmac_regs_eq_tag_aarch64(finals[3].0, finals[3].1, it3.1));
            }
            i += 4;
        }
        if i + 2 <= len {
            let it0: (&[u8], &[u8]) = *items.get_unchecked(i);
            let it1: (&[u8], &[u8]) = *items.get_unchecked(i + 1);
            let pair: [[u8; SHA256_DIGEST_LEN]; 2] =
                hmac_sha256_sign_batch_2_aarch64(inner_state, outer_state, [it0.0, it1.0]);
            dst.add(i).write(Sha256::constant_time_eq(&pair[0], it0.1));
            dst.add(i + 1)
                .write(Sha256::constant_time_eq(&pair[1], it1.1));
            i += 2;
        }
        if i < len {
            let it0: (&[u8], &[u8]) = *items.get_unchecked(i);
            let tag: [u8; SHA256_DIGEST_LEN] =
                hmac_sha256_sign_aarch64(inner_state, outer_state, it0.0);
            dst.add(i).write(Sha256::constant_time_eq(&tag, it0.1));
        }
        out.set_len(len);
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

/// Computes two independent HMAC-SHA256 tags in parallel using dual-stream x86_64 Intel SHA-NI.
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
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn hmac_sha256_sign_batch_2_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 2],
) -> [[u8; SHA256_DIGEST_LEN]; 2] {
    unsafe {
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let (in0, in1): (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        let (ca, ra): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[0].as_chunks::<SHA256_BLOCK_LEN>();
        let (cb, rb): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
            messages[1].as_chunks::<SHA256_BLOCK_LEN>();
        let common: usize = ca.len().min(cb.len());
        let mut sa: (__m128i, __m128i) = (in0, in1);
        let mut sb: (__m128i, __m128i) = (in0, in1);
        let mut idx: usize = 0;
        while idx < common {
            let pa: *const __m128i = ca[idx].as_ptr().cast::<__m128i>();
            let pb: *const __m128i = cb[idx].as_ptr().cast::<__m128i>();
            let wa: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
            ];
            let wb: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
            ];
            (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
            idx += 1;
        }
        let prefix_common: u64 = (SHA256_BLOCK_LEN as u64)
            .wrapping_add((common as u64).wrapping_mul(SHA256_BLOCK_LEN as u64));
        if ca.len() == common && cb.len() == common && ra.len() < 56 && rb.len() < 56 {
            let mut ba: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            ba[..ra.len()].copy_from_slice(ra);
            ba[ra.len()] = 0x80;
            let bits_a: u64 = prefix_common.wrapping_add(ra.len() as u64).wrapping_mul(8);
            ba[56..64].copy_from_slice(&bits_a.to_be_bytes());
            let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            bb[..rb.len()].copy_from_slice(rb);
            bb[rb.len()] = 0x80;
            let bits_b: u64 = prefix_common.wrapping_add(rb.len() as u64).wrapping_mul(8);
            bb[56..64].copy_from_slice(&bits_b.to_be_bytes());
            let pa: *const __m128i = ba.as_ptr().cast::<__m128i>();
            let pb: *const __m128i = bb.as_ptr().cast::<__m128i>();
            let wa: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
            ];
            let wb: [__m128i; 4] = [
                _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
            ];
            (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
        } else {
            let tail_off: usize = common * SHA256_BLOCK_LEN;
            sa = sha256_absorb_final_x86_sha(
                sa.0,
                sa.1,
                prefix_common,
                &messages[0][tail_off..],
                k_ptr,
                shuf_mask,
            );
            sb = sha256_absorb_final_x86_sha(
                sb.0,
                sb.1,
                prefix_common,
                &messages[1][tail_off..],
                k_ptr,
                shuf_mask,
            );
        }
        let m2: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let m3: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let ta_tmp: __m128i = _mm_shuffle_epi32(sa.0, 0x1B);
        let ta_st1: __m128i = _mm_shuffle_epi32(sa.1, 0xB1);
        let wa: [__m128i; 4] = [
            _mm_blend_epi16(ta_tmp, ta_st1, 0xF0),
            _mm_alignr_epi8(ta_st1, ta_tmp, 8),
            m2,
            m3,
        ];
        let tb_tmp: __m128i = _mm_shuffle_epi32(sb.0, 0x1B);
        let tb_st1: __m128i = _mm_shuffle_epi32(sb.1, 0xB1);
        let wb: [__m128i; 4] = [
            _mm_blend_epi16(tb_tmp, tb_st1, 0xF0),
            _mm_alignr_epi8(tb_st1, tb_tmp, 8),
            m2,
            m3,
        ];
        let outer: (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let ((fa0, fa1), (fb0, fb1)): ((__m128i, __m128i), (__m128i, __m128i)) =
            sha256_block_dual_words_x86_sha(outer, outer, wa, wb, k_ptr);
        let mut st_a: [u32; 8] = [0u32; 8];
        let mut st_b: [u32; 8] = [0u32; 8];
        sha256_store_state_x86_sha(fa0, fa1, &mut st_a);
        sha256_store_state_x86_sha(fb0, fb1, &mut st_b);
        [sha256_state_to_bytes(&st_a), sha256_state_to_bytes(&st_b)]
    }
}

/// Converts finalized SHA-NI `(abef, cdgh)` registers into two big-endian 16-byte tag halves.
///
/// # Arguments
///
/// - `__m128i` - Finalized SHA-NI `abef` register.
/// - `__m128i` - Finalized SHA-NI `cdgh` register.
/// - `__m128i` - Byte-swap shuffle mask for big-endian `u32` lanes.
///
/// # Returns
///
/// - `(__m128i, __m128i)` - Big-endian digest bytes `[0..16]` and `[16..32]`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_sha_regs_to_be_x86_sha(
    st0: __m128i,
    st1: __m128i,
    shuf_mask: __m128i,
) -> (__m128i, __m128i) {
    let out_tmp: __m128i = _mm_shuffle_epi32(st0, 0x1B);
    let out_st1: __m128i = _mm_shuffle_epi32(st1, 0xB1);
    let w0: __m128i = _mm_blend_epi16(out_tmp, out_st1, 0xF0);
    let w1: __m128i = _mm_alignr_epi8(out_st1, out_tmp, 8);
    (
        _mm_shuffle_epi8(w0, shuf_mask),
        _mm_shuffle_epi8(w1, shuf_mask),
    )
}

/// Signs an arbitrary slice of messages directly into `out`'s spare capacity with hoisted x86_64 SHA-NI midstates.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[&[u8]]` - Slice of message payload slices.
/// - `&mut Vec<[u8; SHA256_DIGEST_LEN]>` - Destination buffer with reserved capacity `>= messages.len()`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn hmac_sha256_sign_batch_into_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: &[&[u8]],
    out: &mut Vec<[u8; SHA256_DIGEST_LEN]>,
) {
    unsafe {
        let len: usize = messages.len();
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let inner: (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        let outer: (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let m2: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let m3: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let dst: *mut __m128i = out.as_mut_ptr().cast::<__m128i>();
        let mut i: usize = 0;
        while i + 2 <= len {
            let ma: &[u8] = *messages.get_unchecked(i);
            let mb: &[u8] = *messages.get_unchecked(i + 1);
            let (ca, ra): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = ma.as_chunks::<SHA256_BLOCK_LEN>();
            let (cb, rb): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) = mb.as_chunks::<SHA256_BLOCK_LEN>();
            let common: usize = ca.len().min(cb.len());
            let mut sa: (__m128i, __m128i) = inner;
            let mut sb: (__m128i, __m128i) = inner;
            let mut idx: usize = 0;
            while idx < common {
                let pa: *const __m128i = ca[idx].as_ptr().cast::<__m128i>();
                let pb: *const __m128i = cb[idx].as_ptr().cast::<__m128i>();
                let wa: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
                ];
                let wb: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
                ];
                (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
                idx += 1;
            }
            let prefix_common: u64 = (SHA256_BLOCK_LEN as u64)
                .wrapping_add((common as u64).wrapping_mul(SHA256_BLOCK_LEN as u64));
            if ca.len() == common && cb.len() == common && ra.len() < 56 && rb.len() < 56 {
                let mut ba: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                ba[..ra.len()].copy_from_slice(ra);
                ba[ra.len()] = 0x80;
                let bits_a: u64 = prefix_common.wrapping_add(ra.len() as u64).wrapping_mul(8);
                ba[56..64].copy_from_slice(&bits_a.to_be_bytes());
                let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                bb[..rb.len()].copy_from_slice(rb);
                bb[rb.len()] = 0x80;
                let bits_b: u64 = prefix_common.wrapping_add(rb.len() as u64).wrapping_mul(8);
                bb[56..64].copy_from_slice(&bits_b.to_be_bytes());
                let pa: *const __m128i = ba.as_ptr().cast::<__m128i>();
                let pb: *const __m128i = bb.as_ptr().cast::<__m128i>();
                let wa: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
                ];
                let wb: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
                ];
                (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
            } else {
                let tail_off: usize = common * SHA256_BLOCK_LEN;
                sa = sha256_absorb_final_x86_sha(
                    sa.0,
                    sa.1,
                    prefix_common,
                    &ma[tail_off..],
                    k_ptr,
                    shuf_mask,
                );
                sb = sha256_absorb_final_x86_sha(
                    sb.0,
                    sb.1,
                    prefix_common,
                    &mb[tail_off..],
                    k_ptr,
                    shuf_mask,
                );
            }
            let ta_tmp: __m128i = _mm_shuffle_epi32(sa.0, 0x1B);
            let ta_st1: __m128i = _mm_shuffle_epi32(sa.1, 0xB1);
            let wa: [__m128i; 4] = [
                _mm_blend_epi16(ta_tmp, ta_st1, 0xF0),
                _mm_alignr_epi8(ta_st1, ta_tmp, 8),
                m2,
                m3,
            ];
            let tb_tmp: __m128i = _mm_shuffle_epi32(sb.0, 0x1B);
            let tb_st1: __m128i = _mm_shuffle_epi32(sb.1, 0xB1);
            let wb: [__m128i; 4] = [
                _mm_blend_epi16(tb_tmp, tb_st1, 0xF0),
                _mm_alignr_epi8(tb_st1, tb_tmp, 8),
                m2,
                m3,
            ];
            let ((fa0, fa1), (fb0, fb1)): ((__m128i, __m128i), (__m128i, __m128i)) =
                sha256_block_dual_words_x86_sha(outer, outer, wa, wb, k_ptr);
            let (ba0, ba1): (__m128i, __m128i) = hmac_sha_regs_to_be_x86_sha(fa0, fa1, shuf_mask);
            let (bb0, bb1): (__m128i, __m128i) = hmac_sha_regs_to_be_x86_sha(fb0, fb1, shuf_mask);
            _mm_storeu_si128(dst.add(i * 2), ba0);
            _mm_storeu_si128(dst.add(i * 2 + 1), ba1);
            _mm_storeu_si128(dst.add((i + 1) * 2), bb0);
            _mm_storeu_si128(dst.add((i + 1) * 2 + 1), bb1);
            i += 2;
        }
        if i < len {
            let done: (__m128i, __m128i) = sha256_absorb_final_x86_sha(
                inner.0,
                inner.1,
                SHA256_BLOCK_LEN as u64,
                messages.get_unchecked(i),
                k_ptr,
                shuf_mask,
            );
            let out_tmp: __m128i = _mm_shuffle_epi32(done.0, 0x1B);
            let out_st1: __m128i = _mm_shuffle_epi32(done.1, 0xB1);
            let w0: __m128i = _mm_blend_epi16(out_tmp, out_st1, 0xF0);
            let w1: __m128i = _mm_alignr_epi8(out_st1, out_tmp, 8);
            let (fin0, fin1): (__m128i, __m128i) =
                sha256_block_words_x86_sha(outer.0, outer.1, [w0, w1, m2, m3], k_ptr);
            let (b0, b1): (__m128i, __m128i) = hmac_sha_regs_to_be_x86_sha(fin0, fin1, shuf_mask);
            _mm_storeu_si128(dst.add(i * 2), b0);
            _mm_storeu_si128(dst.add(i * 2 + 1), b1);
        }
        out.set_len(len);
    }
}

/// Compares finalized SHA-NI tag registers directly against `expected` in constant time via SSE2.
///
/// # Arguments
///
/// - `__m128i` - Finalized SHA-NI `abef` register.
/// - `__m128i` - Finalized SHA-NI `cdgh` register.
/// - `__m128i` - Byte-swap shuffle mask for big-endian `u32` lanes.
/// - `&[u8]` - Candidate tag slice.
///
/// # Returns
///
/// - `bool` - `true` iff `expected.len() == 32` and all 32 bytes match in constant time.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
unsafe fn hmac_regs_eq_tag_x86_sha(
    st0: __m128i,
    st1: __m128i,
    shuf_mask: __m128i,
    expected: &[u8],
) -> bool {
    if expected.len() != SHA256_DIGEST_LEN {
        return false;
    }
    unsafe {
        let (b0, b1): (__m128i, __m128i) = hmac_sha_regs_to_be_x86_sha(st0, st1, shuf_mask);
        let ptr: *const __m128i = expected.as_ptr().cast::<__m128i>();
        let d0: __m128i = _mm_xor_si128(b0, _mm_loadu_si128(ptr));
        let d1: __m128i = _mm_xor_si128(b1, _mm_loadu_si128(ptr.add(1)));
        let diff: __m128i = _mm_or_si128(d0, d1);
        let eq: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(diff, _mm_setzero_si128()));
        black_box(eq) == 0xFFFF
    }
}

/// Verifies a slice of `(message, expected_tag)` pairs in constant time using hoisted x86_64 SHA-NI.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `&[(&[u8], &[u8])]` - Slice of `(message, expected_tag)` pairs.
/// - `&mut Vec<bool>` - Destination buffer with reserved capacity `>= items.len()`.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
#[target_feature(enable = "sha,sse4.1")]
pub(crate) unsafe fn hmac_sha256_verify_batch_into_x86_sha(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    items: &[(&[u8], &[u8])],
    out: &mut Vec<bool>,
) {
    unsafe {
        let len: usize = items.len();
        let shuf_mask: __m128i = _mm_set_epi8(12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3);
        let k_ptr: *const __m128i = SHA256_K.as_ptr().cast::<__m128i>();
        let inner: (__m128i, __m128i) = sha256_load_state_x86_sha(inner_state);
        let outer: (__m128i, __m128i) = sha256_load_state_x86_sha(outer_state);
        let m2: __m128i = _mm_set_epi32(0, 0, 0, 0x8000_0000u32 as i32);
        let m3: __m128i = _mm_set_epi32(768, 0, 0, 0);
        let dst: *mut bool = out.as_mut_ptr();
        let mut i: usize = 0;
        while i + 2 <= len {
            let it0: (&[u8], &[u8]) = *items.get_unchecked(i);
            let it1: (&[u8], &[u8]) = *items.get_unchecked(i + 1);
            let (ca, ra): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                it0.0.as_chunks::<SHA256_BLOCK_LEN>();
            let (cb, rb): (&[[u8; SHA256_BLOCK_LEN]], &[u8]) =
                it1.0.as_chunks::<SHA256_BLOCK_LEN>();
            let common: usize = ca.len().min(cb.len());
            let mut sa: (__m128i, __m128i) = inner;
            let mut sb: (__m128i, __m128i) = inner;
            let mut idx: usize = 0;
            while idx < common {
                let pa: *const __m128i = ca[idx].as_ptr().cast::<__m128i>();
                let pb: *const __m128i = cb[idx].as_ptr().cast::<__m128i>();
                let wa: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
                ];
                let wb: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
                ];
                (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
                idx += 1;
            }
            let prefix_common: u64 = (SHA256_BLOCK_LEN as u64)
                .wrapping_add((common as u64).wrapping_mul(SHA256_BLOCK_LEN as u64));
            if ca.len() == common && cb.len() == common && ra.len() < 56 && rb.len() < 56 {
                let mut ba: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                ba[..ra.len()].copy_from_slice(ra);
                ba[ra.len()] = 0x80;
                let bits_a: u64 = prefix_common.wrapping_add(ra.len() as u64).wrapping_mul(8);
                ba[56..64].copy_from_slice(&bits_a.to_be_bytes());
                let mut bb: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
                bb[..rb.len()].copy_from_slice(rb);
                bb[rb.len()] = 0x80;
                let bits_b: u64 = prefix_common.wrapping_add(rb.len() as u64).wrapping_mul(8);
                bb[56..64].copy_from_slice(&bits_b.to_be_bytes());
                let pa: *const __m128i = ba.as_ptr().cast::<__m128i>();
                let pb: *const __m128i = bb.as_ptr().cast::<__m128i>();
                let wa: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pa), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pa.add(3)), shuf_mask),
                ];
                let wb: [__m128i; 4] = [
                    _mm_shuffle_epi8(_mm_loadu_si128(pb), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(1)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(2)), shuf_mask),
                    _mm_shuffle_epi8(_mm_loadu_si128(pb.add(3)), shuf_mask),
                ];
                (sa, sb) = sha256_block_dual_words_x86_sha(sa, sb, wa, wb, k_ptr);
            } else {
                let tail_off: usize = common * SHA256_BLOCK_LEN;
                sa = sha256_absorb_final_x86_sha(
                    sa.0,
                    sa.1,
                    prefix_common,
                    &it0.0[tail_off..],
                    k_ptr,
                    shuf_mask,
                );
                sb = sha256_absorb_final_x86_sha(
                    sb.0,
                    sb.1,
                    prefix_common,
                    &it1.0[tail_off..],
                    k_ptr,
                    shuf_mask,
                );
            }
            let ta_tmp: __m128i = _mm_shuffle_epi32(sa.0, 0x1B);
            let ta_st1: __m128i = _mm_shuffle_epi32(sa.1, 0xB1);
            let wa: [__m128i; 4] = [
                _mm_blend_epi16(ta_tmp, ta_st1, 0xF0),
                _mm_alignr_epi8(ta_st1, ta_tmp, 8),
                m2,
                m3,
            ];
            let tb_tmp: __m128i = _mm_shuffle_epi32(sb.0, 0x1B);
            let tb_st1: __m128i = _mm_shuffle_epi32(sb.1, 0xB1);
            let wb: [__m128i; 4] = [
                _mm_blend_epi16(tb_tmp, tb_st1, 0xF0),
                _mm_alignr_epi8(tb_st1, tb_tmp, 8),
                m2,
                m3,
            ];
            let ((fa0, fa1), (fb0, fb1)): ((__m128i, __m128i), (__m128i, __m128i)) =
                sha256_block_dual_words_x86_sha(outer, outer, wa, wb, k_ptr);
            dst.add(i)
                .write(hmac_regs_eq_tag_x86_sha(fa0, fa1, shuf_mask, it0.1));
            dst.add(i + 1)
                .write(hmac_regs_eq_tag_x86_sha(fb0, fb1, shuf_mask, it1.1));
            i += 2;
        }
        if i < len {
            let it0: (&[u8], &[u8]) = *items.get_unchecked(i);
            let done: (__m128i, __m128i) = sha256_absorb_final_x86_sha(
                inner.0,
                inner.1,
                SHA256_BLOCK_LEN as u64,
                it0.0,
                k_ptr,
                shuf_mask,
            );
            let out_tmp: __m128i = _mm_shuffle_epi32(done.0, 0x1B);
            let out_st1: __m128i = _mm_shuffle_epi32(done.1, 0xB1);
            let w0: __m128i = _mm_blend_epi16(out_tmp, out_st1, 0xF0);
            let w1: __m128i = _mm_alignr_epi8(out_st1, out_tmp, 8);
            let (fin0, fin1): (__m128i, __m128i) =
                sha256_block_words_x86_sha(outer.0, outer.1, [w0, w1, m2, m3], k_ptr);
            dst.add(i)
                .write(hmac_regs_eq_tag_x86_sha(fin0, fin1, shuf_mask, it0.1));
        }
        out.set_len(len);
    }
}

/// Transposes eight 64-byte blocks from raw pointers into sixteen 8-lane big-endian AVX2 word vectors.
///
/// # Arguments
///
/// - `[*const u8; 8]` - Eight pointers each referencing 64 readable bytes.
///
/// # Returns
///
/// - `[__m256i; 16]` - Transposed message schedule word vectors `W[0..16]`.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn load_8way_blocks_avx2(ptrs: [*const u8; 8]) -> [__m256i; 16] {
    let mut w: [__m256i; 16] = [_mm256_set1_epi32(0); 16];
    let mut word_idx: usize = 0;
    while word_idx < 16 {
        let off: usize = word_idx * 4;
        // SAFETY: Caller guarantees 64 readable bytes at each pointer in `ptrs`.
        unsafe {
            let v0: i32 = u32::from_be(ptrs[0].add(off).cast::<u32>().read_unaligned()) as i32;
            let v1: i32 = u32::from_be(ptrs[1].add(off).cast::<u32>().read_unaligned()) as i32;
            let v2: i32 = u32::from_be(ptrs[2].add(off).cast::<u32>().read_unaligned()) as i32;
            let v3: i32 = u32::from_be(ptrs[3].add(off).cast::<u32>().read_unaligned()) as i32;
            let v4: i32 = u32::from_be(ptrs[4].add(off).cast::<u32>().read_unaligned()) as i32;
            let v5: i32 = u32::from_be(ptrs[5].add(off).cast::<u32>().read_unaligned()) as i32;
            let v6: i32 = u32::from_be(ptrs[6].add(off).cast::<u32>().read_unaligned()) as i32;
            let v7: i32 = u32::from_be(ptrs[7].add(off).cast::<u32>().read_unaligned()) as i32;
            w[word_idx] = _mm256_setr_epi32(v0, v1, v2, v3, v4, v5, v6, v7);
        }
        word_idx += 1;
    }
    w
}

/// Computes eight independent HMAC-SHA256 tags in parallel using an 8-lane transposed x86_64 AVX2 kernel.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 8]` - Eight independent message slices.
///
/// # Returns
///
/// - `[[u8; SHA256_DIGEST_LEN]; 8]` - Eight finalized 32-byte HMAC-SHA256 tags.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
pub(crate) unsafe fn hmac_sha256_sign_batch_8_avx2(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 8],
) -> [[u8; SHA256_DIGEST_LEN]; 8] {
    let mut common_blocks: usize = usize::MAX;
    let mut all_same_blocks: bool = true;
    let mut all_short_tail: bool = true;
    let first_blocks: usize = messages[0].len() / SHA256_BLOCK_LEN;
    let mut lane: usize = 0;
    while lane < 8 {
        let blks: usize = messages[lane].len() / SHA256_BLOCK_LEN;
        let rem: usize = messages[lane].len() - blks * SHA256_BLOCK_LEN;
        if blks < common_blocks {
            common_blocks = blks;
        }
        if blks != first_blocks {
            all_same_blocks = false;
        }
        if rem >= 56 {
            all_short_tail = false;
        }
        lane += 1;
    }
    let mut st: [__m256i; 8] = [
        _mm256_set1_epi32(inner_state[0] as i32),
        _mm256_set1_epi32(inner_state[1] as i32),
        _mm256_set1_epi32(inner_state[2] as i32),
        _mm256_set1_epi32(inner_state[3] as i32),
        _mm256_set1_epi32(inner_state[4] as i32),
        _mm256_set1_epi32(inner_state[5] as i32),
        _mm256_set1_epi32(inner_state[6] as i32),
        _mm256_set1_epi32(inner_state[7] as i32),
    ];
    let mut blk_idx: usize = 0;
    while blk_idx < common_blocks {
        let off: usize = blk_idx * SHA256_BLOCK_LEN;
        let ptrs: [*const u8; 8] = unsafe {
            [
                messages[0].as_ptr().add(off),
                messages[1].as_ptr().add(off),
                messages[2].as_ptr().add(off),
                messages[3].as_ptr().add(off),
                messages[4].as_ptr().add(off),
                messages[5].as_ptr().add(off),
                messages[6].as_ptr().add(off),
                messages[7].as_ptr().add(off),
            ]
        };
        let mut w: [__m256i; 16] = unsafe { load_8way_blocks_avx2(ptrs) };
        unsafe {
            sha256_block_8way_avx2(&mut st, &mut w);
        }
        blk_idx += 1;
    }
    let prefix_common: u64 = (SHA256_BLOCK_LEN as u64)
        .wrapping_add((common_blocks as u64).wrapping_mul(SHA256_BLOCK_LEN as u64));
    let mut outer_w: [__m256i; 16] = [_mm256_set1_epi32(0); 16];
    if all_same_blocks && all_short_tail {
        let tail_off: usize = common_blocks * SHA256_BLOCK_LEN;
        let mut bufs: [[u8; SHA256_BLOCK_LEN]; 8] = [[0u8; SHA256_BLOCK_LEN]; 8];
        let mut l: usize = 0;
        while l < 8 {
            let rem: &[u8] = &messages[l][tail_off..];
            bufs[l][..rem.len()].copy_from_slice(rem);
            bufs[l][rem.len()] = 0x80;
            let bits: u64 = prefix_common.wrapping_add(rem.len() as u64).wrapping_mul(8);
            bufs[l][56..64].copy_from_slice(&bits.to_be_bytes());
            l += 1;
        }
        let ptrs: [*const u8; 8] = [
            bufs[0].as_ptr(),
            bufs[1].as_ptr(),
            bufs[2].as_ptr(),
            bufs[3].as_ptr(),
            bufs[4].as_ptr(),
            bufs[5].as_ptr(),
            bufs[6].as_ptr(),
            bufs[7].as_ptr(),
        ];
        let mut w: [__m256i; 16] = unsafe { load_8way_blocks_avx2(ptrs) };
        unsafe {
            sha256_block_8way_avx2(&mut st, &mut w);
        }
        outer_w[0] = st[0];
        outer_w[1] = st[1];
        outer_w[2] = st[2];
        outer_w[3] = st[3];
        outer_w[4] = st[4];
        outer_w[5] = st[5];
        outer_w[6] = st[6];
        outer_w[7] = st[7];
    } else {
        let mut transposed: [[u32; 8]; 8] = [[0u32; 8]; 8];
        let mut w_i: usize = 0;
        while w_i < 8 {
            unsafe {
                _mm256_storeu_si256(transposed[w_i].as_mut_ptr().cast::<__m256i>(), st[w_i]);
            }
            w_i += 1;
        }
        let tail_off: usize = common_blocks * SHA256_BLOCK_LEN;
        let mut inner_digests: [[u8; SHA256_DIGEST_LEN]; 8] = [[0u8; SHA256_DIGEST_LEN]; 8];
        let mut l: usize = 0;
        while l < 8 {
            let lane_st: [u32; 8] = [
                transposed[0][l],
                transposed[1][l],
                transposed[2][l],
                transposed[3][l],
                transposed[4][l],
                transposed[5][l],
                transposed[6][l],
                transposed[7][l],
            ];
            inner_digests[l] =
                sha256_oneshot_from_state(lane_st, prefix_common, &messages[l][tail_off..]);
            l += 1;
        }
        let mut wi: usize = 0;
        while wi < 8 {
            let o: usize = wi * 4;
            let w0: i32 = u32::from_be_bytes([
                inner_digests[0][o],
                inner_digests[0][o + 1],
                inner_digests[0][o + 2],
                inner_digests[0][o + 3],
            ]) as i32;
            let w1: i32 = u32::from_be_bytes([
                inner_digests[1][o],
                inner_digests[1][o + 1],
                inner_digests[1][o + 2],
                inner_digests[1][o + 3],
            ]) as i32;
            let w2: i32 = u32::from_be_bytes([
                inner_digests[2][o],
                inner_digests[2][o + 1],
                inner_digests[2][o + 2],
                inner_digests[2][o + 3],
            ]) as i32;
            let w3: i32 = u32::from_be_bytes([
                inner_digests[3][o],
                inner_digests[3][o + 1],
                inner_digests[3][o + 2],
                inner_digests[3][o + 3],
            ]) as i32;
            let w4: i32 = u32::from_be_bytes([
                inner_digests[4][o],
                inner_digests[4][o + 1],
                inner_digests[4][o + 2],
                inner_digests[4][o + 3],
            ]) as i32;
            let w5: i32 = u32::from_be_bytes([
                inner_digests[5][o],
                inner_digests[5][o + 1],
                inner_digests[5][o + 2],
                inner_digests[5][o + 3],
            ]) as i32;
            let w6: i32 = u32::from_be_bytes([
                inner_digests[6][o],
                inner_digests[6][o + 1],
                inner_digests[6][o + 2],
                inner_digests[6][o + 3],
            ]) as i32;
            let w7: i32 = u32::from_be_bytes([
                inner_digests[7][o],
                inner_digests[7][o + 1],
                inner_digests[7][o + 2],
                inner_digests[7][o + 3],
            ]) as i32;
            outer_w[wi] = _mm256_setr_epi32(w0, w1, w2, w3, w4, w5, w6, w7);
            wi += 1;
        }
    }
    outer_w[8] = _mm256_set1_epi32(0x8000_0000u32 as i32);
    outer_w[15] = _mm256_set1_epi32(768);
    let mut out_st: [__m256i; 8] = [
        _mm256_set1_epi32(outer_state[0] as i32),
        _mm256_set1_epi32(outer_state[1] as i32),
        _mm256_set1_epi32(outer_state[2] as i32),
        _mm256_set1_epi32(outer_state[3] as i32),
        _mm256_set1_epi32(outer_state[4] as i32),
        _mm256_set1_epi32(outer_state[5] as i32),
        _mm256_set1_epi32(outer_state[6] as i32),
        _mm256_set1_epi32(outer_state[7] as i32),
    ];
    unsafe {
        sha256_block_8way_avx2(&mut out_st, &mut outer_w);
    }
    let mut out_words: [[u32; 8]; 8] = [[0u32; 8]; 8];
    let mut wi: usize = 0;
    while wi < 8 {
        unsafe {
            _mm256_storeu_si256(out_words[wi].as_mut_ptr().cast::<__m256i>(), out_st[wi]);
        }
        wi += 1;
    }
    let mut tags: [[u8; SHA256_DIGEST_LEN]; 8] = [[0u8; SHA256_DIGEST_LEN]; 8];
    let mut l: usize = 0;
    while l < 8 {
        let mut wj: usize = 0;
        while wj < 8 {
            let b: [u8; 4] = out_words[wj][l].to_be_bytes();
            let o: usize = wj * 4;
            tags[l][o] = b[0];
            tags[l][o + 1] = b[1];
            tags[l][o + 2] = b[2];
            tags[l][o + 3] = b[3];
            wj += 1;
        }
        l += 1;
    }
    tags
}

/// Transposes sixteen 64-byte blocks from raw pointers into sixteen 16-lane big-endian AVX-512F word vectors.
///
/// # Arguments
///
/// - `[*const u8; 16]` - Sixteen pointers each referencing 64 readable bytes.
///
/// # Returns
///
/// - `[__m512i; 16]` - Transposed message schedule word vectors `W[0..16]`.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
#[target_feature(enable = "avx512f")]
unsafe fn load_16way_blocks_avx512(ptrs: [*const u8; 16]) -> [__m512i; 16] {
    let mut w: [__m512i; 16] = [_mm512_set1_epi32(0); 16];
    let mut word_idx: usize = 0;
    while word_idx < 16 {
        let off: usize = word_idx * 4;
        // SAFETY: Caller guarantees 64 readable bytes at each pointer in `ptrs`.
        unsafe {
            w[word_idx] = _mm512_setr_epi32(
                u32::from_be(ptrs[0].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[1].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[2].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[3].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[4].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[5].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[6].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[7].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[8].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[9].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[10].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[11].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[12].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[13].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[14].add(off).cast::<u32>().read_unaligned()) as i32,
                u32::from_be(ptrs[15].add(off).cast::<u32>().read_unaligned()) as i32,
            );
        }
        word_idx += 1;
    }
    w
}

/// Computes sixteen independent HMAC-SHA256 tags in parallel using a 16-lane transposed x86_64 AVX-512F kernel.
///
/// # Arguments
///
/// - `&[u32; 8]` - Precomputed inner midstate.
/// - `&[u32; 8]` - Precomputed outer midstate.
/// - `[&[u8]; 16]` - Sixteen independent message slices.
///
/// # Returns
///
/// - `[[u8; SHA256_DIGEST_LEN]; 16]` - Sixteen finalized 32-byte HMAC-SHA256 tags.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
#[target_feature(enable = "avx512f")]
pub(crate) unsafe fn hmac_sha256_sign_batch_16_avx512(
    inner_state: &[u32; 8],
    outer_state: &[u32; 8],
    messages: [&[u8]; 16],
) -> [[u8; SHA256_DIGEST_LEN]; 16] {
    let mut common_blocks: usize = usize::MAX;
    let mut all_same_blocks: bool = true;
    let mut all_short_tail: bool = true;
    let first_blocks: usize = messages[0].len() / SHA256_BLOCK_LEN;
    let mut lane: usize = 0;
    while lane < 16 {
        let blks: usize = messages[lane].len() / SHA256_BLOCK_LEN;
        let rem: usize = messages[lane].len() - blks * SHA256_BLOCK_LEN;
        if blks < common_blocks {
            common_blocks = blks;
        }
        if blks != first_blocks {
            all_same_blocks = false;
        }
        if rem >= 56 {
            all_short_tail = false;
        }
        lane += 1;
    }
    let mut st: [__m512i; 8] = [
        _mm512_set1_epi32(inner_state[0] as i32),
        _mm512_set1_epi32(inner_state[1] as i32),
        _mm512_set1_epi32(inner_state[2] as i32),
        _mm512_set1_epi32(inner_state[3] as i32),
        _mm512_set1_epi32(inner_state[4] as i32),
        _mm512_set1_epi32(inner_state[5] as i32),
        _mm512_set1_epi32(inner_state[6] as i32),
        _mm512_set1_epi32(inner_state[7] as i32),
    ];
    let mut blk_idx: usize = 0;
    while blk_idx < common_blocks {
        let off: usize = blk_idx * SHA256_BLOCK_LEN;
        let ptrs: [*const u8; 16] = unsafe {
            [
                messages[0].as_ptr().add(off),
                messages[1].as_ptr().add(off),
                messages[2].as_ptr().add(off),
                messages[3].as_ptr().add(off),
                messages[4].as_ptr().add(off),
                messages[5].as_ptr().add(off),
                messages[6].as_ptr().add(off),
                messages[7].as_ptr().add(off),
                messages[8].as_ptr().add(off),
                messages[9].as_ptr().add(off),
                messages[10].as_ptr().add(off),
                messages[11].as_ptr().add(off),
                messages[12].as_ptr().add(off),
                messages[13].as_ptr().add(off),
                messages[14].as_ptr().add(off),
                messages[15].as_ptr().add(off),
            ]
        };
        let mut w: [__m512i; 16] = unsafe { load_16way_blocks_avx512(ptrs) };
        unsafe {
            sha256_block_16way_avx512(&mut st, &mut w);
        }
        blk_idx += 1;
    }
    let prefix_common: u64 = (SHA256_BLOCK_LEN as u64)
        .wrapping_add((common_blocks as u64).wrapping_mul(SHA256_BLOCK_LEN as u64));
    let mut outer_w: [__m512i; 16] = [_mm512_set1_epi32(0); 16];
    if all_same_blocks && all_short_tail {
        let tail_off: usize = common_blocks * SHA256_BLOCK_LEN;
        let mut bufs: [[u8; SHA256_BLOCK_LEN]; 16] = [[0u8; SHA256_BLOCK_LEN]; 16];
        let mut l: usize = 0;
        while l < 16 {
            let rem: &[u8] = &messages[l][tail_off..];
            bufs[l][..rem.len()].copy_from_slice(rem);
            bufs[l][rem.len()] = 0x80;
            let bits: u64 = prefix_common.wrapping_add(rem.len() as u64).wrapping_mul(8);
            bufs[l][56..64].copy_from_slice(&bits.to_be_bytes());
            l += 1;
        }
        let ptrs: [*const u8; 16] = [
            bufs[0].as_ptr(),
            bufs[1].as_ptr(),
            bufs[2].as_ptr(),
            bufs[3].as_ptr(),
            bufs[4].as_ptr(),
            bufs[5].as_ptr(),
            bufs[6].as_ptr(),
            bufs[7].as_ptr(),
            bufs[8].as_ptr(),
            bufs[9].as_ptr(),
            bufs[10].as_ptr(),
            bufs[11].as_ptr(),
            bufs[12].as_ptr(),
            bufs[13].as_ptr(),
            bufs[14].as_ptr(),
            bufs[15].as_ptr(),
        ];
        let mut w: [__m512i; 16] = unsafe { load_16way_blocks_avx512(ptrs) };
        unsafe {
            sha256_block_16way_avx512(&mut st, &mut w);
        }
        outer_w[0] = st[0];
        outer_w[1] = st[1];
        outer_w[2] = st[2];
        outer_w[3] = st[3];
        outer_w[4] = st[4];
        outer_w[5] = st[5];
        outer_w[6] = st[6];
        outer_w[7] = st[7];
    } else {
        let mut transposed: [[u32; 16]; 8] = [[0u32; 16]; 8];
        let mut w_i: usize = 0;
        while w_i < 8 {
            unsafe {
                _mm512_storeu_si512(transposed[w_i].as_mut_ptr().cast::<__m512i>(), st[w_i]);
            }
            w_i += 1;
        }
        let tail_off: usize = common_blocks * SHA256_BLOCK_LEN;
        let mut inner_digests: [[u8; SHA256_DIGEST_LEN]; 16] = [[0u8; SHA256_DIGEST_LEN]; 16];
        let mut l: usize = 0;
        while l < 16 {
            let lane_st: [u32; 8] = [
                transposed[0][l],
                transposed[1][l],
                transposed[2][l],
                transposed[3][l],
                transposed[4][l],
                transposed[5][l],
                transposed[6][l],
                transposed[7][l],
            ];
            inner_digests[l] =
                sha256_oneshot_from_state(lane_st, prefix_common, &messages[l][tail_off..]);
            l += 1;
        }
        let mut wi: usize = 0;
        while wi < 8 {
            let o: usize = wi * 4;
            outer_w[wi] = _mm512_setr_epi32(
                u32::from_be_bytes([
                    inner_digests[0][o],
                    inner_digests[0][o + 1],
                    inner_digests[0][o + 2],
                    inner_digests[0][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[1][o],
                    inner_digests[1][o + 1],
                    inner_digests[1][o + 2],
                    inner_digests[1][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[2][o],
                    inner_digests[2][o + 1],
                    inner_digests[2][o + 2],
                    inner_digests[2][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[3][o],
                    inner_digests[3][o + 1],
                    inner_digests[3][o + 2],
                    inner_digests[3][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[4][o],
                    inner_digests[4][o + 1],
                    inner_digests[4][o + 2],
                    inner_digests[4][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[5][o],
                    inner_digests[5][o + 1],
                    inner_digests[5][o + 2],
                    inner_digests[5][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[6][o],
                    inner_digests[6][o + 1],
                    inner_digests[6][o + 2],
                    inner_digests[6][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[7][o],
                    inner_digests[7][o + 1],
                    inner_digests[7][o + 2],
                    inner_digests[7][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[8][o],
                    inner_digests[8][o + 1],
                    inner_digests[8][o + 2],
                    inner_digests[8][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[9][o],
                    inner_digests[9][o + 1],
                    inner_digests[9][o + 2],
                    inner_digests[9][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[10][o],
                    inner_digests[10][o + 1],
                    inner_digests[10][o + 2],
                    inner_digests[10][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[11][o],
                    inner_digests[11][o + 1],
                    inner_digests[11][o + 2],
                    inner_digests[11][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[12][o],
                    inner_digests[12][o + 1],
                    inner_digests[12][o + 2],
                    inner_digests[12][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[13][o],
                    inner_digests[13][o + 1],
                    inner_digests[13][o + 2],
                    inner_digests[13][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[14][o],
                    inner_digests[14][o + 1],
                    inner_digests[14][o + 2],
                    inner_digests[14][o + 3],
                ]) as i32,
                u32::from_be_bytes([
                    inner_digests[15][o],
                    inner_digests[15][o + 1],
                    inner_digests[15][o + 2],
                    inner_digests[15][o + 3],
                ]) as i32,
            );
            wi += 1;
        }
    }
    outer_w[8] = _mm512_set1_epi32(0x8000_0000u32 as i32);
    outer_w[15] = _mm512_set1_epi32(768);
    let mut out_st: [__m512i; 8] = [
        _mm512_set1_epi32(outer_state[0] as i32),
        _mm512_set1_epi32(outer_state[1] as i32),
        _mm512_set1_epi32(outer_state[2] as i32),
        _mm512_set1_epi32(outer_state[3] as i32),
        _mm512_set1_epi32(outer_state[4] as i32),
        _mm512_set1_epi32(outer_state[5] as i32),
        _mm512_set1_epi32(outer_state[6] as i32),
        _mm512_set1_epi32(outer_state[7] as i32),
    ];
    unsafe {
        sha256_block_16way_avx512(&mut out_st, &mut outer_w);
    }
    let mut out_words: [[u32; 16]; 8] = [[0u32; 16]; 8];
    let mut wi: usize = 0;
    while wi < 8 {
        unsafe {
            _mm512_storeu_si512(out_words[wi].as_mut_ptr().cast::<__m512i>(), out_st[wi]);
        }
        wi += 1;
    }
    let mut tags: [[u8; SHA256_DIGEST_LEN]; 16] = [[0u8; SHA256_DIGEST_LEN]; 16];
    let mut l: usize = 0;
    while l < 16 {
        let mut wj: usize = 0;
        while wj < 8 {
            let b: [u8; 4] = out_words[wj][l].to_be_bytes();
            let o: usize = wj * 4;
            tags[l][o] = b[0];
            tags[l][o + 1] = b[1];
            tags[l][o + 2] = b[2];
            tags[l][o + 3] = b[3];
            wj += 1;
        }
        l += 1;
    }
    tags
}
