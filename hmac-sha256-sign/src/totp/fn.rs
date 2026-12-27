use super::*;

/// Applies RFC 4226 dynamic truncation directly to register-resident big-endian SHA-256 `(abcd, efgh)` words.
///
/// # Arguments
///
/// - `uint32x4_t` - Final digest `[a, b, c, d]` words.
/// - `uint32x4_t` - Final digest `[e, f, g, h]` words.
/// - `u32` - Modulo divisor (`10^digits`).
///
/// # Returns
///
/// - `u32` - Truncated one-time numeric passcode.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn hotp_truncate_regs_aarch64(abcd: uint32x4_t, efgh: uint32x4_t, modulo: u32) -> u32 {
    unsafe {
        let offset: usize = (vgetq_lane_u32::<3>(efgh) & 0x0f) as usize;
        let words: [u32; 5] = [
            vgetq_lane_u32::<0>(abcd),
            vgetq_lane_u32::<1>(abcd),
            vgetq_lane_u32::<2>(abcd),
            vgetq_lane_u32::<3>(abcd),
            vgetq_lane_u32::<0>(efgh),
        ];
        let w_idx: usize = offset >> 2;
        let pair: u64 = (u64::from(*words.get_unchecked(w_idx)) << 32)
            | u64::from(*words.get_unchecked(w_idx + 1));
        let raw: u32 = (pair >> (32 - ((offset & 3) << 3))) as u32;
        (raw & 0x7fff_ffff) % modulo
    }
}

/// Builds a register-resident big-endian 4-word message vector `[hi32, lo32, 0x8000_0000, 0]` for an 8-byte counter.
///
/// # Arguments
///
/// - `u64` - 64-bit HOTP/TOTP counter.
/// - `uint32x4_t` - Zero vector.
///
/// # Returns
///
/// - `uint32x4_t` - First 4 SHA-256 big-endian words of the padded 8-byte message block.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
unsafe fn hmac_totp_m0_aarch64(counter: u64, zero: uint32x4_t) -> uint32x4_t {
    unsafe {
        let hi: u32 = (counter >> 32) as u32;
        let lo: u32 = counter as u32;
        vsetq_lane_u32::<2>(
            0x8000_0000,
            vsetq_lane_u32::<1>(lo, vsetq_lane_u32::<0>(hi, zero)),
        )
    }
}

/// Computes a single RFC 4226 HOTP-SHA256 code in pure ARMv8 SHA-2 registers with zero stack staging.
///
/// # Arguments
///
/// - `&[u8]` - Shared secret bytes.
/// - `u64` - 64-bit moving counter value.
/// - `u32` - Modulo divisor (`10^digits`).
///
/// # Returns
///
/// - `u32` - Truncated one-time numeric passcode.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
pub(crate) unsafe fn hmac_hotp_single_aarch64(secret: &[u8], counter: u64, modulo: u32) -> u32 {
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let ((in_a, in_e), (out_a, out_e)): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
            hmac_key_regs_aarch64(secret, k_ptr);
        let zero: uint32x4_t = vdupq_n_u32(0);
        let m0: uint32x4_t = hmac_totp_m0_aarch64(counter, zero);
        let m3: uint32x4_t = vsetq_lane_u32::<3>(576, zero);
        let (ia, ie): (uint32x4_t, uint32x4_t) =
            sha256_block_regs_aarch64(in_a, in_e, m0, zero, zero, m3, k_ptr);
        let pad2: uint32x4_t = vsetq_lane_u32::<0>(0x8000_0000, zero);
        let pad3: uint32x4_t = vsetq_lane_u32::<3>(768, zero);
        let (fa, fe): (uint32x4_t, uint32x4_t) =
            sha256_block_regs_aarch64(out_a, out_e, ia, ie, pad2, pad3, k_ptr);
        hotp_truncate_regs_aarch64(fa, fe, modulo)
    }
}

/// Verifies an RFC 6238 TOTP-SHA256 code across `[start, end]` via register-resident ARMv8 SHA-2.
///
/// Uses a zero-bubble dual-pipe schedule (`in0||in1`, `out0||in2`, `out1||out2`) for 3-step windows
/// (`skew_steps == 1`), 4-way interleaved ARMv8 SHA-2 for `>= 4`-step windows, and pure register-resident
/// 1-step/2-step tails with zero stack key stores or message-block copies.
///
/// # Arguments
///
/// - `&[u8]` - Shared secret bytes.
/// - `u32` - Candidate numeric code supplied by user.
/// - `u64` - Inclusive starting time-step counter.
/// - `u64` - Inclusive ending time-step counter (`end >= start`).
/// - `u32` - Modulo divisor (`10^digits`).
///
/// # Returns
///
/// - `bool` - `true` iff `code` matches any step in `[start, end]`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
#[inline]
pub(crate) unsafe fn hmac_verify_totp_aarch64(
    secret: &[u8],
    code: u32,
    start: u64,
    end: u64,
    modulo: u32,
) -> bool {
    unsafe {
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let (inner, outer): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
            hmac_key_regs_aarch64(secret, k_ptr);
        let zero: uint32x4_t = vdupq_n_u32(0);
        let pad_m3: uint32x4_t = vsetq_lane_u32::<3>(576, zero);
        let pad2: uint32x4_t = vsetq_lane_u32::<0>(0x8000_0000, zero);
        let pad3: uint32x4_t = vsetq_lane_u32::<3>(768, zero);
        let mut matched: u32 = 0;
        let mut step: u64 = start;
        while end - step >= 3 {
            let m0s: [uint32x4_t; 4] = [
                hmac_totp_m0_aarch64(step, zero),
                hmac_totp_m0_aarch64(step + 1, zero),
                hmac_totp_m0_aarch64(step + 2, zero),
                hmac_totp_m0_aarch64(step + 3, zero),
            ];
            let inner_states: [(uint32x4_t, uint32x4_t); 4] =
                sha256_block_quad_short16_shared_aarch64(inner, m0s, zero, pad_m3, k_ptr);
            let final_states: [(uint32x4_t, uint32x4_t); 4] =
                sha256_block_quad_outer_aarch64(outer, inner_states, k_ptr);
            if hotp_truncate_regs_aarch64(final_states[0].0, final_states[0].1, modulo) == code
                || hotp_truncate_regs_aarch64(final_states[1].0, final_states[1].1, modulo) == code
                || hotp_truncate_regs_aarch64(final_states[2].0, final_states[2].1, modulo) == code
                || hotp_truncate_regs_aarch64(final_states[3].0, final_states[3].1, modulo) == code
            {
                matched |= 1;
            }
            if step + 3 == end {
                return black_box(matched) != 0;
            }
            step += 4;
        }
        let rem: u64 = end - step;
        if rem == 2 {
            let m0_0: uint32x4_t = hmac_totp_m0_aarch64(step, zero);
            let m0_1: uint32x4_t = hmac_totp_m0_aarch64(step + 1, zero);
            let (in0, in1): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
                sha256_block_dual_regs_aarch64(
                    inner,
                    [m0_0, zero, zero, pad_m3],
                    [m0_1, zero, zero, pad_m3],
                    k_ptr,
                );
            let m0_2: uint32x4_t = hmac_totp_m0_aarch64(step + 2, zero);
            let ((fa0, fe0), in2): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
                sha256_block_dual_distinct_regs_aarch64(
                    outer,
                    inner,
                    [in0.0, in0.1, pad2, pad3],
                    [m0_2, zero, zero, pad_m3],
                    k_ptr,
                );
            let ((fa1, fe1), (fa2, fe2)): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
                sha256_block_dual_regs_aarch64(
                    outer,
                    [in1.0, in1.1, pad2, pad3],
                    [in2.0, in2.1, pad2, pad3],
                    k_ptr,
                );
            if hotp_truncate_regs_aarch64(fa0, fe0, modulo) == code
                || hotp_truncate_regs_aarch64(fa1, fe1, modulo) == code
                || hotp_truncate_regs_aarch64(fa2, fe2, modulo) == code
            {
                matched |= 1;
            }
            return black_box(matched) != 0;
        }
        if rem == 1 {
            let m0_0: uint32x4_t = hmac_totp_m0_aarch64(step, zero);
            let m0_1: uint32x4_t = hmac_totp_m0_aarch64(step + 1, zero);
            let (in0, in1): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
                sha256_block_dual_regs_aarch64(
                    inner,
                    [m0_0, zero, zero, pad_m3],
                    [m0_1, zero, zero, pad_m3],
                    k_ptr,
                );
            let ((fa0, fe0), (fa1, fe1)): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) =
                sha256_block_dual_regs_aarch64(
                    outer,
                    [in0.0, in0.1, pad2, pad3],
                    [in1.0, in1.1, pad2, pad3],
                    k_ptr,
                );
            if hotp_truncate_regs_aarch64(fa0, fe0, modulo) == code
                || hotp_truncate_regs_aarch64(fa1, fe1, modulo) == code
            {
                matched |= 1;
            }
            return black_box(matched) != 0;
        }
        let m0: uint32x4_t = hmac_totp_m0_aarch64(step, zero);
        let (ia, ie): (uint32x4_t, uint32x4_t) =
            sha256_block_regs_aarch64(inner.0, inner.1, m0, zero, zero, pad_m3, k_ptr);
        let (fa, fe): (uint32x4_t, uint32x4_t) =
            sha256_block_regs_aarch64(outer.0, outer.1, ia, ie, pad2, pad3, k_ptr);
        if hotp_truncate_regs_aarch64(fa, fe, modulo) == code {
            matched |= 1;
        }
        black_box(matched) != 0
    }
}

/// Applies RFC 4226 dynamic truncation to a 32-byte HMAC-SHA256 digest.
///
/// # Arguments
///
/// - `&[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 tag.
/// - `u32` - Modulo divisor (`10^digits`).
///
/// # Returns
///
/// - `u32` - Truncated one-time numeric passcode.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline(always)]
pub(crate) fn hotp_truncate(mac: &[u8; SHA256_DIGEST_LEN], modulo: u32) -> u32 {
    let offset: usize = (mac[SHA256_DIGEST_LEN - 1] & 0x0f) as usize;
    let bin_code: u32 = (u32::from(mac[offset] & 0x7f) << 24)
        | (u32::from(mac[offset + 1]) << 16)
        | (u32::from(mac[offset + 2]) << 8)
        | u32::from(mac[offset + 3]);
    bin_code % modulo
}

/// Computes an RFC 4226 HOTP-SHA256 code using a precomputed [`HmacSha256Key`].
///
/// # Arguments
///
/// - `&HmacSha256Key` - Precomputed HMAC-SHA256 key.
/// - `u64` - 64-bit moving counter value.
/// - `u32` - Modulo divisor (`10^digits`).
///
/// # Returns
///
/// - `u32` - Truncated one-time numeric passcode.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
#[inline(always)]
pub(crate) fn hotp_sha256_with_key(key: &HmacSha256Key, counter: u64, modulo: u32) -> u32 {
    let mac: [u8; SHA256_DIGEST_LEN] = key.sign(&counter.to_be_bytes());
    hotp_truncate(&mac, modulo)
}
