use super::*;

/// Computes a 128-bit folded multiplication mix (`(a * b) ^ ((a * b) >> 64)`).
///
/// # Arguments
///
/// - `u64` - First 64-bit operand.
/// - `u64` - Second 64-bit operand.
///
/// # Returns
///
/// - `u64` - Folded 64-bit product.
#[inline(always)]
pub(crate) fn wymix(a: u64, b: u64) -> u64 {
    let r: u128 = (a as u128).wrapping_mul(b as u128);
    (r as u64) ^ ((r >> 64) as u64)
}

/// Finalizes a 64-bit integer with folded 128-bit avalanching.
///
/// # Arguments
///
/// - `u64` - Input word.
///
/// # Returns
///
/// - `u64` - Well-mixed 64-bit hash.
#[inline(always)]
pub(crate) fn mix64(x: u64) -> u64 {
    wymix(x ^ MIX_INC, MIX_M1)
}

/// Reads an unaligned 64-bit little-endian integer at byte offset `off`.
///
/// # Arguments
///
/// - `&[u8]` - Source slice with `bytes.len() >= off + 8`.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `u64` - Little-endian 64-bit word.
#[inline(always)]
fn read_u64_le(bytes: &[u8], off: usize) -> u64 {
    u64::from_le(unsafe { bytes.as_ptr().add(off).cast::<u64>().read_unaligned() })
}

/// Reads an unaligned 32-bit little-endian integer at byte offset `off`, zero-extended to `u64`.
///
/// # Arguments
///
/// - `&[u8]` - Source slice with `bytes.len() >= off + 4`.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `u64` - Zero-extended 32-bit little-endian word.
#[inline(always)]
fn read_u32_le(bytes: &[u8], off: usize) -> u64 {
    u64::from(u32::from_le(unsafe {
        bytes.as_ptr().add(off).cast::<u32>().read_unaligned()
    }))
}

/// Extracts two 64-bit mixing lanes `(a, b)` from an arbitrary byte slice.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
/// - `u64` - Length-mixed initial seed.
///
/// # Returns
///
/// - `(u64, u64)` - Two 64-bit words ready for final 128-bit avalanche mixing.
#[inline(always)]
fn extract_pair(bytes: &[u8], seed: u64) -> (u64, u64) {
    let len: usize = bytes.len();
    if len <= 16 {
        if len >= 8 {
            (read_u64_le(bytes, 0), read_u64_le(bytes, len - 8))
        } else if len >= 4 {
            (read_u32_le(bytes, 0), read_u32_le(bytes, len - 4))
        } else if len > 0 {
            let b0: u64 = u64::from(bytes[0]);
            let b1: u64 = u64::from(bytes[len >> 1]);
            let b2: u64 = u64::from(bytes[len - 1]);
            ((b0 << 16) | (b1 << 8) | b2, 0)
        } else {
            (0, 0)
        }
    } else if len <= 32 {
        (
            read_u64_le(bytes, 0).wrapping_add(read_u64_le(bytes, len - 16).rotate_left(29))
                ^ MIX_M1,
            read_u64_le(bytes, 8).wrapping_add(read_u64_le(bytes, len - 8).rotate_left(35))
                ^ MIX_INC,
        )
    } else {
        let mut s: u64 = seed;
        let mut i: usize = 0;
        while i + 16 <= len {
            s = wymix(
                read_u64_le(bytes, i) ^ MIX_M1,
                read_u64_le(bytes, i + 8) ^ s,
            );
            i += 16;
        }
        (
            read_u64_le(bytes, len - 16) ^ s,
            read_u64_le(bytes, len - 8),
        )
    }
}

/// Computes four independent WyHash-style 64-bit digests for uniform `8..=16`-byte keys without per-key length branching.
///
/// # Arguments
///
/// - `[*const u8; 4]` - Four key data pointers each having `len` readable bytes.
/// - `usize` - Common key byte length (`8..=16`).
///
/// # Returns
///
/// - `[u64; 4]` - Four 64-bit digests matching [`hash_one`] bit-for-bit.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn hash_one_4_same_len_8_16(ptrs: [*const u8; 4], len: usize) -> [u64; 4] {
    let seed: u64 = FNV_OFFSET ^ (len as u64);
    let tail: usize = len - 8;
    let [p0, p1, p2, p3]: [*const u8; 4] = ptrs;
    unsafe {
        let a0: u64 = u64::from_le(p0.cast::<u64>().read_unaligned());
        let b0: u64 = u64::from_le(p0.add(tail).cast::<u64>().read_unaligned());
        let a1: u64 = u64::from_le(p1.cast::<u64>().read_unaligned());
        let b1: u64 = u64::from_le(p1.add(tail).cast::<u64>().read_unaligned());
        let a2: u64 = u64::from_le(p2.cast::<u64>().read_unaligned());
        let b2: u64 = u64::from_le(p2.add(tail).cast::<u64>().read_unaligned());
        let a3: u64 = u64::from_le(p3.cast::<u64>().read_unaligned());
        let b3: u64 = u64::from_le(p3.add(tail).cast::<u64>().read_unaligned());
        [
            wymix(a0 ^ MIX_M2, b0 ^ seed),
            wymix(a1 ^ MIX_M2, b1 ^ seed),
            wymix(a2 ^ MIX_M2, b2 ^ seed),
            wymix(a3 ^ MIX_M2, b3 ^ seed),
        ]
    }
}

/// Computes four independent WyHash-style 64-bit digests for uniform `17..=32`-byte keys without per-key length branching.
///
/// # Arguments
///
/// - `[*const u8; 4]` - Four key data pointers each having `len` readable bytes.
/// - `usize` - Common key byte length (`17..=32`).
///
/// # Returns
///
/// - `[u64; 4]` - Four 64-bit digests matching [`hash_one`] bit-for-bit.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) unsafe fn hash_one_4_same_len_17_32(ptrs: [*const u8; 4], len: usize) -> [u64; 4] {
    let seed: u64 = FNV_OFFSET ^ (len as u64);
    let tail16: usize = len - 16;
    let tail8: usize = len - 8;
    let [p0, p1, p2, p3]: [*const u8; 4] = ptrs;
    unsafe {
        let a0: u64 = u64::from_le(p0.cast::<u64>().read_unaligned()).wrapping_add(
            u64::from_le(p0.add(tail16).cast::<u64>().read_unaligned()).rotate_left(29),
        ) ^ MIX_M1;
        let b0: u64 = u64::from_le(p0.add(8).cast::<u64>().read_unaligned()).wrapping_add(
            u64::from_le(p0.add(tail8).cast::<u64>().read_unaligned()).rotate_left(35),
        ) ^ MIX_INC;
        let a1: u64 = u64::from_le(p1.cast::<u64>().read_unaligned()).wrapping_add(
            u64::from_le(p1.add(tail16).cast::<u64>().read_unaligned()).rotate_left(29),
        ) ^ MIX_M1;
        let b1: u64 = u64::from_le(p1.add(8).cast::<u64>().read_unaligned()).wrapping_add(
            u64::from_le(p1.add(tail8).cast::<u64>().read_unaligned()).rotate_left(35),
        ) ^ MIX_INC;
        let a2: u64 = u64::from_le(p2.cast::<u64>().read_unaligned()).wrapping_add(
            u64::from_le(p2.add(tail16).cast::<u64>().read_unaligned()).rotate_left(29),
        ) ^ MIX_M1;
        let b2: u64 = u64::from_le(p2.add(8).cast::<u64>().read_unaligned()).wrapping_add(
            u64::from_le(p2.add(tail8).cast::<u64>().read_unaligned()).rotate_left(35),
        ) ^ MIX_INC;
        let a3: u64 = u64::from_le(p3.cast::<u64>().read_unaligned()).wrapping_add(
            u64::from_le(p3.add(tail16).cast::<u64>().read_unaligned()).rotate_left(29),
        ) ^ MIX_M1;
        let b3: u64 = u64::from_le(p3.add(8).cast::<u64>().read_unaligned()).wrapping_add(
            u64::from_le(p3.add(tail8).cast::<u64>().read_unaligned()).rotate_left(35),
        ) ^ MIX_INC;
        [
            wymix(a0 ^ MIX_M2, b0 ^ seed),
            wymix(a1 ^ MIX_M2, b1 ^ seed),
            wymix(a2 ^ MIX_M2, b2 ^ seed),
            wymix(a3 ^ MIX_M2, b3 ^ seed),
        ]
    }
}

/// Computes four independent WyHash-style 64-bit digests in parallel for 4x multiplication ILP.
///
/// # Arguments
///
/// - `&[u8]` - First input byte slice.
/// - `&[u8]` - Second input byte slice.
/// - `&[u8]` - Third input byte slice.
/// - `&[u8]` - Fourth input byte slice.
///
/// # Returns
///
/// - `[u64; 4]` - Four well-mixed 64-bit digests matching [`hash_one`] bit-for-bit.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn hash_one_4(k0: &[u8], k1: &[u8], k2: &[u8], k3: &[u8]) -> [u64; 4] {
    let s0: u64 = FNV_OFFSET ^ (k0.len() as u64);
    let s1: u64 = FNV_OFFSET ^ (k1.len() as u64);
    let s2: u64 = FNV_OFFSET ^ (k2.len() as u64);
    let s3: u64 = FNV_OFFSET ^ (k3.len() as u64);
    let (a0, b0): (u64, u64) = extract_pair(k0, s0);
    let (a1, b1): (u64, u64) = extract_pair(k1, s1);
    let (a2, b2): (u64, u64) = extract_pair(k2, s2);
    let (a3, b3): (u64, u64) = extract_pair(k3, s3);
    [
        wymix(a0 ^ MIX_M2, b0 ^ s0),
        wymix(a1 ^ MIX_M2, b1 ^ s1),
        wymix(a2 ^ MIX_M2, b2 ^ s2),
        wymix(a3 ^ MIX_M2, b3 ^ s3),
    ]
}

/// Computes one fast WyHash-style 64-bit digest of `bytes`.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
///
/// # Returns
///
/// - `u64` - Well-mixed 64-bit digest.
#[inline(always)]
pub(crate) fn hash_one(bytes: &[u8]) -> u64 {
    let seed: u64 = FNV_OFFSET ^ (bytes.len() as u64);
    let (a, b): (u64, u64) = extract_pair(bytes, seed);
    wymix(a ^ MIX_M2, b ^ seed)
}

/// Applies one FIPS-197 AES encryption round (`MixColumns(ShiftRows(SubBytes(state))) ^ key`) in portable scalar math.
///
/// # Arguments
///
/// - `[u8; 16]` - 16-byte input state block.
/// - `[u8; 16]` - 16-byte post-MixColumns round key XORed onto the output.
///
/// # Returns
///
/// - `[u8; 16]` - Bit-exact FIPS-197 AES round output matching ARMv8 `aese+aesmc` and x86_64 `aesenc`.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
#[inline]
fn aes_enc_round_scalar(state: [u8; 16], key: [u8; 16]) -> [u8; 16] {
    let sb: [u8; 16] = [
        AES_SBOX[state[0] as usize],
        AES_SBOX[state[5] as usize],
        AES_SBOX[state[10] as usize],
        AES_SBOX[state[15] as usize],
        AES_SBOX[state[4] as usize],
        AES_SBOX[state[9] as usize],
        AES_SBOX[state[14] as usize],
        AES_SBOX[state[3] as usize],
        AES_SBOX[state[8] as usize],
        AES_SBOX[state[13] as usize],
        AES_SBOX[state[2] as usize],
        AES_SBOX[state[7] as usize],
        AES_SBOX[state[12] as usize],
        AES_SBOX[state[1] as usize],
        AES_SBOX[state[6] as usize],
        AES_SBOX[state[11] as usize],
    ];
    let mut out: [u8; 16] = [0u8; 16];
    let mut c: usize = 0;
    while c < 4 {
        let base: usize = c * 4;
        let s0: u8 = sb[base];
        let s1: u8 = sb[base + 1];
        let s2: u8 = sb[base + 2];
        let s3: u8 = sb[base + 3];
        let t: u8 = s0 ^ s1 ^ s2 ^ s3;
        let x01: u8 = s0 ^ s1;
        let x12: u8 = s1 ^ s2;
        let x23: u8 = s2 ^ s3;
        let x30: u8 = s3 ^ s0;
        let m01: u8 = (x01 << 1) ^ (0x1b & 0u8.wrapping_sub(x01 >> 7));
        let m12: u8 = (x12 << 1) ^ (0x1b & 0u8.wrapping_sub(x12 >> 7));
        let m23: u8 = (x23 << 1) ^ (0x1b & 0u8.wrapping_sub(x23 >> 7));
        let m30: u8 = (x30 << 1) ^ (0x1b & 0u8.wrapping_sub(x30 >> 7));
        out[base] = s0 ^ t ^ m01 ^ key[base];
        out[base + 1] = s1 ^ t ^ m12 ^ key[base + 1];
        out[base + 2] = s2 ^ t ^ m23 ^ key[base + 2];
        out[base + 3] = s3 ^ t ^ m30 ^ key[base + 3];
        c += 1;
    }
    out
}

/// Loads a 16-byte block from `bytes` at `off`.
///
/// # Arguments
///
/// - `&[u8]` - Source slice with `bytes.len() >= off + 16`.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `[u8; 16]` - Copied 16-byte block.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
#[inline(always)]
fn read_block_16(bytes: &[u8], off: usize) -> [u8; 16] {
    unsafe { bytes.as_ptr().add(off).cast::<[u8; 16]>().read_unaligned() }
}

/// Computes a 128-bit AES-mixed hash pair `(h1, h2)` for `8..=16`-byte keys using portable scalar AES rounds.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `8..=16`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests matching hardware ARMv8 AES and x86_64 AES-NI bit-for-bit.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
#[inline]
fn hash_pair_aes_8_16_scalar(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let mut inp: [u8; 16] = [0u8; 16];
    let lo: [u8; 8] = read_u64_le(bytes, 0).to_le_bytes();
    let hi: [u8; 8] = if len == 8 {
        [0u8; 8]
    } else {
        read_u64_le(bytes, len - 8).to_le_bytes()
    };
    let len_le: [u8; 8] = (len as u64).to_le_bytes();
    let mut i: usize = 0;
    while i < 8 {
        inp[i] = lo[i] ^ (AES_KEY0[i] ^ len_le[i]);
        inp[i + 8] = hi[i] ^ AES_KEY0[i + 8];
        i += 1;
    }
    let a: [u8; 16] = aes_enc_round_scalar(inp, AES_KEY1);
    let out: [u8; 16] = aes_enc_round_scalar(a, [0u8; 16]);
    (
        u64::from_le_bytes([
            out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
        ]),
        u64::from_le_bytes([
            out[8], out[9], out[10], out[11], out[12], out[13], out[14], out[15],
        ]),
    )
}

/// Computes a 128-bit AES-mixed hash pair `(h1, h2)` for `17..=32`-byte keys using portable scalar AES rounds.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `17..=32`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests matching hardware ARMv8 AES and x86_64 AES-NI bit-for-bit.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
#[inline]
fn hash_pair_aes_17_32_scalar(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let mut lo: [u8; 16] = read_block_16(bytes, 0);
    let mut hi: [u8; 16] = read_block_16(bytes, len - 16);
    let len_le: [u8; 8] = (len as u64).to_le_bytes();
    let mut i: usize = 0;
    while i < 8 {
        lo[i] ^= AES_KEY0[i] ^ len_le[i];
        lo[i + 8] ^= AES_KEY0[i + 8];
        hi[i] ^= AES_KEY1[i];
        hi[i + 8] ^= AES_KEY1[i + 8];
        i += 1;
    }
    let a: [u8; 16] = aes_enc_round_scalar(lo, [0u8; 16]);
    let b: [u8; 16] = aes_enc_round_scalar(hi, [0u8; 16]);
    let mut ab: [u8; 16] = [0u8; 16];
    let mut j: usize = 0;
    while j < 16 {
        ab[j] = a[j] ^ b[j];
        j += 1;
    }
    let out: [u8; 16] = aes_enc_round_scalar(ab, [0u8; 16]);
    (
        u64::from_le_bytes([
            out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
        ]),
        u64::from_le_bytes([
            out[8], out[9], out[10], out[11], out[12], out[13], out[14], out[15],
        ]),
    )
}

/// Computes a 128-bit AES-mixed hash pair `(h1, h2)` for `33..=64`-byte keys using portable scalar AES rounds.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `33..=64`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests matching hardware ARMv8 AES and x86_64 AES-NI bit-for-bit.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
#[inline]
fn hash_pair_aes_33_64_scalar(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let mut b0: [u8; 16] = read_block_16(bytes, 0);
    let b1: [u8; 16] = read_block_16(bytes, 16);
    let mut b2: [u8; 16] = read_block_16(bytes, len - 32);
    let b3: [u8; 16] = read_block_16(bytes, len - 16);
    let len_le: [u8; 8] = (len as u64).to_le_bytes();
    let mut i: usize = 0;
    while i < 8 {
        b0[i] ^= AES_KEY0[i] ^ len_le[i];
        b0[i + 8] ^= AES_KEY0[i + 8];
        b2[i] ^= AES_KEY1[i];
        b2[i + 8] ^= AES_KEY1[i + 8];
        i += 1;
    }
    let a: [u8; 16] = aes_enc_round_scalar(b0, b1);
    let b: [u8; 16] = aes_enc_round_scalar(b2, b3);
    let mut ab: [u8; 16] = [0u8; 16];
    let mut j: usize = 0;
    while j < 16 {
        ab[j] = a[j] ^ b[j];
        j += 1;
    }
    let c: [u8; 16] = aes_enc_round_scalar(ab, AES_KEY1);
    let out: [u8; 16] = aes_enc_round_scalar(c, [0u8; 16]);
    (
        u64::from_le_bytes([
            out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
        ]),
        u64::from_le_bytes([
            out[8], out[9], out[10], out[11], out[12], out[13], out[14], out[15],
        ]),
    )
}

/// Computes a 128-bit hardware AES hash pair `(h1, h2)` for `8..=16`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `8..=16`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests.
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
unsafe fn hash_pair_aes_8_16_aarch64(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
        let len_v: uint64x2_t = vsetq_lane_u64(len as u64, vdupq_n_u64(0), 0);
        let k0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(key0, len_v));
        let lo: uint8x8_t = vld1_u8(ptr);
        let hi: uint8x8_t = if len == 8 {
            vdup_n_u8(0)
        } else {
            vld1_u8(ptr.add(len - 8))
        };
        let inp: uint8x16_t = vcombine_u8(lo, hi);
        let a: uint8x16_t = vaesmcq_u8(vaeseq_u8(inp, k0));
        let out: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a, key1)));
        (vgetq_lane_u64(out, 0), vgetq_lane_u64(out, 1))
    }
}

/// Computes four independent 128-bit hardware AES digests directly in NEON `uint64x2_t` registers for `8..=16`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`8..=16` bytes).
/// - `&[u8]` - Second key slice (`8..=16` bytes).
/// - `&[u8]` - Third key slice (`8..=16` bytes).
/// - `&[u8]` - Fourth key slice (`8..=16` bytes).
///
/// # Returns
///
/// - `[uint64x2_t; 4]` - Four register-resident `(h1, h2)` 128-bit digests matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
unsafe fn hash_pair_4_regs_aes_8_16_aarch64(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [uint64x2_t; 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    let p0: *const u8 = k0.as_ptr();
    let p1: *const u8 = k1.as_ptr();
    let p2: *const u8 = k2.as_ptr();
    let p3: *const u8 = k3.as_ptr();
    unsafe {
        let zero64: uint64x2_t = vdupq_n_u64(0);
        let zero8: uint8x8_t = vdup_n_u8(0);
        let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
        let rk0: uint8x16_t =
            vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l0 as u64, zero64, 0)));
        let rk1: uint8x16_t =
            vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l1 as u64, zero64, 0)));
        let rk2: uint8x16_t =
            vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l2 as u64, zero64, 0)));
        let rk3: uint8x16_t =
            vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l3 as u64, zero64, 0)));
        let i0: uint8x16_t = vcombine_u8(
            vld1_u8(p0),
            if l0 == 8 {
                zero8
            } else {
                vld1_u8(p0.add(l0 - 8))
            },
        );
        let i1: uint8x16_t = vcombine_u8(
            vld1_u8(p1),
            if l1 == 8 {
                zero8
            } else {
                vld1_u8(p1.add(l1 - 8))
            },
        );
        let i2: uint8x16_t = vcombine_u8(
            vld1_u8(p2),
            if l2 == 8 {
                zero8
            } else {
                vld1_u8(p2.add(l2 - 8))
            },
        );
        let i3: uint8x16_t = vcombine_u8(
            vld1_u8(p3),
            if l3 == 8 {
                zero8
            } else {
                vld1_u8(p3.add(l3 - 8))
            },
        );
        let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(i0, rk0));
        let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(i1, rk1));
        let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(i2, rk2));
        let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(i3, rk3));
        [
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, key1))),
        ]
    }
}

/// Computes four independent 128-bit hardware AES hash pairs in parallel for `8..=16`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`8..=16` bytes).
/// - `&[u8]` - Second key slice (`8..=16` bytes).
/// - `&[u8]` - Third key slice (`8..=16` bytes).
/// - `&[u8]` - Fourth key slice (`8..=16` bytes).
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
unsafe fn hash_pair_4_aes_8_16_aarch64(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [(u64, u64); 4] {
    unsafe {
        let [o0, o1, o2, o3]: [uint64x2_t; 4] = hash_pair_4_regs_aes_8_16_aarch64(k0, k1, k2, k3);
        [
            (vgetq_lane_u64(o0, 0), vgetq_lane_u64(o0, 1)),
            (vgetq_lane_u64(o1, 0), vgetq_lane_u64(o1, 1)),
            (vgetq_lane_u64(o2, 0), vgetq_lane_u64(o2, 1)),
            (vgetq_lane_u64(o3, 0), vgetq_lane_u64(o3, 1)),
        ]
    }
}

/// Computes a 128-bit hardware AES hash pair `(h1, h2)` for `17..=32`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `17..=32`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests.
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
unsafe fn hash_pair_aes_17_32_aarch64(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
        let len_v: uint64x2_t = vsetq_lane_u64(len as u64, vdupq_n_u64(0), 0);
        let k0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(key0, len_v));
        let lo: uint8x16_t = vld1q_u8(ptr);
        let hi: uint8x16_t = vld1q_u8(ptr.add(len - 16));
        let a: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo, k0));
        let b: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi, key1));
        let out: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a, b)));
        (vgetq_lane_u64(out, 0), vgetq_lane_u64(out, 1))
    }
}

/// Computes a 128-bit hardware AES hash pair `(h1, h2)` for `33..=64`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `33..=64`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests.
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
unsafe fn hash_pair_aes_33_64_aarch64(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
        let len_v: uint64x2_t = vsetq_lane_u64(len as u64, vdupq_n_u64(0), 0);
        let k0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(key0, len_v));
        let b0: uint8x16_t = vld1q_u8(ptr);
        let b1: uint8x16_t = vld1q_u8(ptr.add(16));
        let b2: uint8x16_t = vld1q_u8(ptr.add(len - 32));
        let b3: uint8x16_t = vld1q_u8(ptr.add(len - 16));
        let a: uint8x16_t = veorq_u8(vaesmcq_u8(vaeseq_u8(b0, k0)), b1);
        let b: uint8x16_t = veorq_u8(vaesmcq_u8(vaeseq_u8(b2, key1)), b3);
        let c: uint8x16_t = vaesmcq_u8(vaeseq_u8(a, b));
        let out: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(c, key1)));
        (vgetq_lane_u64(out, 0), vgetq_lane_u64(out, 1))
    }
}

/// Computes four independent 128-bit hardware AES digests directly in NEON `uint64x2_t` registers for `17..=32`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`17..=32` bytes).
/// - `&[u8]` - Second key slice (`17..=32` bytes).
/// - `&[u8]` - Third key slice (`17..=32` bytes).
/// - `&[u8]` - Fourth key slice (`17..=32` bytes).
///
/// # Returns
///
/// - `[uint64x2_t; 4]` - Four register-resident `(h1, h2)` 128-bit digests matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
unsafe fn hash_pair_4_regs_aes_17_32_aarch64(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [uint64x2_t; 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    unsafe {
        let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
        let zero: uint64x2_t = vdupq_n_u64(0);
        let p0: *const u8 = k0.as_ptr();
        let p1: *const u8 = k1.as_ptr();
        let p2: *const u8 = k2.as_ptr();
        let p3: *const u8 = k3.as_ptr();
        let (rk0, rk1, rk2, rk3, hi0, hi1, hi2, hi3): (
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
        ) = if ((l0 ^ l1) | (l2 ^ l3) | (l0 ^ l2)) == 0 {
            let rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l0 as u64, zero, 0)));
            let off: usize = l0 - 16;
            (
                rk,
                rk,
                rk,
                rk,
                vld1q_u8(p0.add(off)),
                vld1q_u8(p1.add(off)),
                vld1q_u8(p2.add(off)),
                vld1q_u8(p3.add(off)),
            )
        } else {
            (
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l0 as u64, zero, 0))),
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l1 as u64, zero, 0))),
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l2 as u64, zero, 0))),
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l3 as u64, zero, 0))),
                vld1q_u8(p0.add(l0 - 16)),
                vld1q_u8(p1.add(l1 - 16)),
                vld1q_u8(p2.add(l2 - 16)),
                vld1q_u8(p3.add(l3 - 16)),
            )
        };
        let lo0: uint8x16_t = vld1q_u8(p0);
        let lo1: uint8x16_t = vld1q_u8(p1);
        let lo2: uint8x16_t = vld1q_u8(p2);
        let lo3: uint8x16_t = vld1q_u8(p3);
        let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo0, rk0));
        let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi0, key1));
        let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo1, rk1));
        let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi1, key1));
        let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo2, rk2));
        let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi2, key1));
        let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo3, rk3));
        let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi3, key1));
        [
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))),
        ]
    }
}

/// Computes four independent 128-bit hardware AES digests directly in NEON `uint64x2_t` registers for `33..=64`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`33..=64` bytes).
/// - `&[u8]` - Second key slice (`33..=64` bytes).
/// - `&[u8]` - Third key slice (`33..=64` bytes).
/// - `&[u8]` - Fourth key slice (`33..=64` bytes).
///
/// # Returns
///
/// - `[uint64x2_t; 4]` - Four register-resident `(h1, h2)` 128-bit digests matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(never)]
unsafe fn hash_pair_4_regs_aes_33_64_aarch64(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [uint64x2_t; 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    unsafe {
        let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
        let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
        let zero64: uint64x2_t = vdupq_n_u64(0);
        let p0: *const u8 = k0.as_ptr();
        let p1: *const u8 = k1.as_ptr();
        let p2: *const u8 = k2.as_ptr();
        let p3: *const u8 = k3.as_ptr();
        let rk0: uint8x16_t =
            vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l0 as u64, zero64, 0)));
        let rk1: uint8x16_t =
            vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l1 as u64, zero64, 0)));
        let rk2: uint8x16_t =
            vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l2 as u64, zero64, 0)));
        let rk3: uint8x16_t =
            vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(l3 as u64, zero64, 0)));
        let a0: uint8x16_t = veorq_u8(
            vaesmcq_u8(vaeseq_u8(vld1q_u8(p0), rk0)),
            vld1q_u8(p0.add(16)),
        );
        let b0: uint8x16_t = veorq_u8(
            vaesmcq_u8(vaeseq_u8(vld1q_u8(p0.add(l0 - 32)), key1)),
            vld1q_u8(p0.add(l0 - 16)),
        );
        let a1: uint8x16_t = veorq_u8(
            vaesmcq_u8(vaeseq_u8(vld1q_u8(p1), rk1)),
            vld1q_u8(p1.add(16)),
        );
        let b1: uint8x16_t = veorq_u8(
            vaesmcq_u8(vaeseq_u8(vld1q_u8(p1.add(l1 - 32)), key1)),
            vld1q_u8(p1.add(l1 - 16)),
        );
        let a2: uint8x16_t = veorq_u8(
            vaesmcq_u8(vaeseq_u8(vld1q_u8(p2), rk2)),
            vld1q_u8(p2.add(16)),
        );
        let b2: uint8x16_t = veorq_u8(
            vaesmcq_u8(vaeseq_u8(vld1q_u8(p2.add(l2 - 32)), key1)),
            vld1q_u8(p2.add(l2 - 16)),
        );
        let a3: uint8x16_t = veorq_u8(
            vaesmcq_u8(vaeseq_u8(vld1q_u8(p3), rk3)),
            vld1q_u8(p3.add(16)),
        );
        let b3: uint8x16_t = veorq_u8(
            vaesmcq_u8(vaeseq_u8(vld1q_u8(p3.add(l3 - 32)), key1)),
            vld1q_u8(p3.add(l3 - 16)),
        );
        let c0: uint8x16_t = vaesmcq_u8(vaeseq_u8(a0, b0));
        let c1: uint8x16_t = vaesmcq_u8(vaeseq_u8(a1, b1));
        let c2: uint8x16_t = vaesmcq_u8(vaeseq_u8(a2, b2));
        let c3: uint8x16_t = vaesmcq_u8(vaeseq_u8(a3, b3));
        [
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(c0, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(c1, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(c2, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(c3, key1))),
        ]
    }
}

/// Computes four independent `(h1, h2)` digests in NEON `uint64x2_t` registers with full inlining of 4-way ARMv8 `aes` on `17..=64`-byte keys.
///
/// # Arguments
///
/// - `&[u8]` - First key slice.
/// - `&[u8]` - Second key slice.
/// - `&[u8]` - Third key slice.
/// - `&[u8]` - Fourth key slice.
///
/// # Returns
///
/// - `[uint64x2_t; 4]` - Four register-resident `(h1, h2)` digests matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
pub(crate) unsafe fn hash_pair_4_regs_aarch64_aes(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [uint64x2_t; 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    if (l0.wrapping_sub(17) | l1.wrapping_sub(17) | l2.wrapping_sub(17) | l3.wrapping_sub(17)) < 16
    {
        return unsafe { hash_pair_4_regs_aes_17_32_aarch64(k0, k1, k2, k3) };
    }
    if ((l0.wrapping_sub(8) <= 8) & (l1.wrapping_sub(8) <= 8))
        & ((l2.wrapping_sub(8) <= 8) & (l3.wrapping_sub(8) <= 8))
    {
        return unsafe { hash_pair_4_regs_aes_8_16_aarch64(k0, k1, k2, k3) };
    }
    let [(a0, b0), (a1, b1), (a2, b2), (a3, b3)]: [(u64, u64); 4] = hash_pair_4(k0, k1, k2, k3);
    unsafe {
        let z: uint64x2_t = vdupq_n_u64(0);
        [
            vsetq_lane_u64(b0, vsetq_lane_u64(a0, z, 0), 1),
            vsetq_lane_u64(b1, vsetq_lane_u64(a1, z, 0), 1),
            vsetq_lane_u64(b2, vsetq_lane_u64(a2, z, 0), 1),
            vsetq_lane_u64(b3, vsetq_lane_u64(a3, z, 0), 1),
        ]
    }
}

/// Computes four independent 128-bit hardware AES digests for uniform-stride `8..=16`-byte flat keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to the first key (`4 * stride` readable bytes).
/// - `usize` - Uniform key stride in `8..=16`.
/// - `uint8x16_t` - Pre-XORed round key `AES_KEY0 ^ stride`.
/// - `uint8x16_t` - Preloaded `AES_KEY1`.
///
/// # Returns
///
/// - `[uint64x2_t; 4]` - Four register-resident `(h1, h2)` digests matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
pub(crate) unsafe fn hash_pair_4_stride_8_16_aarch64(
    p0: *const u8,
    stride: usize,
    spec_rk: uint8x16_t,
    key1: uint8x16_t,
) -> [uint64x2_t; 4] {
    unsafe {
        let p1: *const u8 = p0.add(stride);
        let p2: *const u8 = p1.add(stride);
        let p3: *const u8 = p2.add(stride);
        let (i0, i1, i2, i3): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) = if stride == 8 {
            let zero8: uint8x8_t = vdup_n_u8(0);
            (
                vcombine_u8(vld1_u8(p0), zero8),
                vcombine_u8(vld1_u8(p1), zero8),
                vcombine_u8(vld1_u8(p2), zero8),
                vcombine_u8(vld1_u8(p3), zero8),
            )
        } else {
            let off: usize = stride - 8;
            (
                vcombine_u8(vld1_u8(p0), vld1_u8(p0.add(off))),
                vcombine_u8(vld1_u8(p1), vld1_u8(p1.add(off))),
                vcombine_u8(vld1_u8(p2), vld1_u8(p2.add(off))),
                vcombine_u8(vld1_u8(p3), vld1_u8(p3.add(off))),
            )
        };
        let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(i0, spec_rk));
        let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(i1, spec_rk));
        let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(i2, spec_rk));
        let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(i3, spec_rk));
        [
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, key1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, key1))),
        ]
    }
}

/// Computes four independent 128-bit hardware AES digests for uniform-stride `17..=32`-byte flat keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to the first key (`4 * stride` readable bytes).
/// - `usize` - Uniform key stride in `17..=32`.
/// - `uint8x16_t` - Pre-XORed round key `AES_KEY0 ^ stride`.
/// - `uint8x16_t` - Preloaded `AES_KEY1`.
///
/// # Returns
///
/// - `[uint64x2_t; 4]` - Four register-resident `(h1, h2)` digests matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
pub(crate) unsafe fn hash_pair_4_stride_17_32_aarch64(
    p0: *const u8,
    stride: usize,
    spec_rk: uint8x16_t,
    key1: uint8x16_t,
) -> [uint64x2_t; 4] {
    unsafe {
        let p1: *const u8 = p0.add(stride);
        let p2: *const u8 = p1.add(stride);
        let p3: *const u8 = p2.add(stride);
        let off: usize = stride - 16;
        let lo0: uint8x16_t = vld1q_u8(p0);
        let lo1: uint8x16_t = vld1q_u8(p1);
        let lo2: uint8x16_t = vld1q_u8(p2);
        let lo3: uint8x16_t = vld1q_u8(p3);
        let hi0: uint8x16_t = vld1q_u8(p0.add(off));
        let hi1: uint8x16_t = vld1q_u8(p1.add(off));
        let hi2: uint8x16_t = vld1q_u8(p2.add(off));
        let hi3: uint8x16_t = vld1q_u8(p3.add(off));
        let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo0, spec_rk));
        let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi0, key1));
        let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo1, spec_rk));
        let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi1, key1));
        let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo2, spec_rk));
        let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi2, key1));
        let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(lo3, spec_rk));
        let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(hi3, key1));
        [
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))),
            vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))),
        ]
    }
}

/// Computes four independent `(h1, h2)` digest pairs inside an ARMv8 `aes`-enabled caller with full inlining of 4-way AES on `17..=32`-byte keys.
///
/// # Arguments
///
/// - `&[u8]` - First key slice.
/// - `&[u8]` - Second key slice.
/// - `&[u8]` - Third key slice.
/// - `&[u8]` - Fourth key slice.
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
pub(crate) unsafe fn hash_pair_4_aarch64_aes(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [(u64, u64); 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    if (l0.wrapping_sub(17) | l1.wrapping_sub(17) | l2.wrapping_sub(17) | l3.wrapping_sub(17)) < 16
    {
        return unsafe { hash_pair_4_aes_17_32_aarch64(k0, k1, k2, k3) };
    }
    if ((l0.wrapping_sub(8) <= 8) & (l1.wrapping_sub(8) <= 8))
        & ((l2.wrapping_sub(8) <= 8) & (l3.wrapping_sub(8) <= 8))
    {
        return unsafe { hash_pair_4_aes_8_16_aarch64(k0, k1, k2, k3) };
    }
    hash_pair_4(k0, k1, k2, k3)
}

/// Computes four independent 128-bit hardware AES hash pairs in parallel for `17..=32`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`17..=32` bytes).
/// - `&[u8]` - Second key slice (`17..=32` bytes).
/// - `&[u8]` - Third key slice (`17..=32` bytes).
/// - `&[u8]` - Fourth key slice (`17..=32` bytes).
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
unsafe fn hash_pair_4_aes_17_32_aarch64(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [(u64, u64); 4] {
    unsafe {
        let [o0, o1, o2, o3]: [uint64x2_t; 4] = hash_pair_4_regs_aes_17_32_aarch64(k0, k1, k2, k3);
        [
            (vgetq_lane_u64(o0, 0), vgetq_lane_u64(o0, 1)),
            (vgetq_lane_u64(o1, 0), vgetq_lane_u64(o1, 1)),
            (vgetq_lane_u64(o2, 0), vgetq_lane_u64(o2, 1)),
            (vgetq_lane_u64(o3, 0), vgetq_lane_u64(o3, 1)),
        ]
    }
}

/// Computes four independent 128-bit hardware AES hash pairs in parallel for `33..=64`-byte keys on ARMv8 `aes`.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`33..=64` bytes).
/// - `&[u8]` - Second key slice (`33..=64` bytes).
/// - `&[u8]` - Third key slice (`33..=64` bytes).
/// - `&[u8]` - Fourth key slice (`33..=64` bytes).
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
#[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
#[inline(always)]
unsafe fn hash_pair_4_aes_33_64_aarch64(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [(u64, u64); 4] {
    unsafe {
        let [o0, o1, o2, o3]: [uint64x2_t; 4] = hash_pair_4_regs_aes_33_64_aarch64(k0, k1, k2, k3);
        [
            (vgetq_lane_u64(o0, 0), vgetq_lane_u64(o0, 1)),
            (vgetq_lane_u64(o1, 0), vgetq_lane_u64(o1, 1)),
            (vgetq_lane_u64(o2, 0), vgetq_lane_u64(o2, 1)),
            (vgetq_lane_u64(o3, 0), vgetq_lane_u64(o3, 1)),
        ]
    }
}

/// Computes a 128-bit hardware AES-NI hash pair `(h1, h2)` for `8..=16`-byte keys on x86_64.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `8..=16`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests matching ARMv8 AES and scalar fallback bit-for-bit.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes,sse4.1")]
unsafe fn hash_pair_aes_8_16_x86(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
        let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
        let k0: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(len as i64));
        let lo: __m128i = _mm_loadl_epi64(ptr.cast::<__m128i>());
        let inp: __m128i = if len == 8 {
            lo
        } else {
            _mm_unpacklo_epi64(lo, _mm_loadl_epi64(ptr.add(len - 8).cast::<__m128i>()))
        };
        let a: __m128i = _mm_aesenc_si128(_mm_xor_si128(inp, k0), key1);
        let out: __m128i = _mm_aesenc_si128(a, _mm_setzero_si128());
        (
            _mm_cvtsi128_si64(out) as u64,
            _mm_extract_epi64(out, 1) as u64,
        )
    }
}

/// Computes four independent 128-bit hardware AES-NI hash pairs in parallel for `8..=16`-byte keys on x86_64.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`8..=16` bytes).
/// - `&[u8]` - Second key slice (`8..=16` bytes).
/// - `&[u8]` - Third key slice (`8..=16` bytes).
/// - `&[u8]` - Fourth key slice (`8..=16` bytes).
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes,sse4.1")]
unsafe fn hash_pair_4_aes_8_16_x86(k0: &[u8], k1: &[u8], k2: &[u8], k3: &[u8]) -> [(u64, u64); 4] {
    unsafe {
        [
            hash_pair_aes_8_16_x86(k0),
            hash_pair_aes_8_16_x86(k1),
            hash_pair_aes_8_16_x86(k2),
            hash_pair_aes_8_16_x86(k3),
        ]
    }
}

/// Computes a 128-bit hardware AES-NI hash pair `(h1, h2)` for `17..=32`-byte keys on x86_64.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `17..=32`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests matching ARMv8 AES and scalar fallback bit-for-bit.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes,sse4.1")]
unsafe fn hash_pair_aes_17_32_x86(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
        let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
        let k0: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(len as i64));
        let zero: __m128i = _mm_setzero_si128();
        let lo: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let hi: __m128i = _mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>());
        let a: __m128i = _mm_aesenc_si128(_mm_xor_si128(lo, k0), zero);
        let b: __m128i = _mm_aesenc_si128(_mm_xor_si128(hi, key1), zero);
        let out: __m128i = _mm_aesenc_si128(_mm_xor_si128(a, b), zero);
        (
            _mm_cvtsi128_si64(out) as u64,
            _mm_extract_epi64(out, 1) as u64,
        )
    }
}

/// Computes a 128-bit hardware AES-NI hash pair `(h1, h2)` for `33..=64`-byte keys on x86_64.
///
/// # Arguments
///
/// - `&[u8]` - Input slice with length in `33..=64`.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests matching ARMv8 AES and scalar fallback bit-for-bit.
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes,sse4.1")]
unsafe fn hash_pair_aes_33_64_x86(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
        let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
        let k0: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(len as i64));
        let b0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let b1: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
        let b2: __m128i = _mm_loadu_si128(ptr.add(len - 32).cast::<__m128i>());
        let b3: __m128i = _mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>());
        let a: __m128i = _mm_aesenc_si128(_mm_xor_si128(b0, k0), b1);
        let b: __m128i = _mm_aesenc_si128(_mm_xor_si128(b2, key1), b3);
        let c: __m128i = _mm_aesenc_si128(_mm_xor_si128(a, b), key1);
        let out: __m128i = _mm_aesenc_si128(c, _mm_setzero_si128());
        (
            _mm_cvtsi128_si64(out) as u64,
            _mm_extract_epi64(out, 1) as u64,
        )
    }
}

/// Computes four independent 128-bit hardware AES-NI hash pairs in parallel for `17..=32`-byte keys on x86_64.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`17..=32` bytes).
/// - `&[u8]` - Second key slice (`17..=32` bytes).
/// - `&[u8]` - Third key slice (`17..=32` bytes).
/// - `&[u8]` - Fourth key slice (`17..=32` bytes).
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes,sse4.1")]
unsafe fn hash_pair_4_aes_17_32_x86(k0: &[u8], k1: &[u8], k2: &[u8], k3: &[u8]) -> [(u64, u64); 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    unsafe {
        let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
        let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
        let p0: *const u8 = k0.as_ptr();
        let p1: *const u8 = k1.as_ptr();
        let p2: *const u8 = k2.as_ptr();
        let p3: *const u8 = k3.as_ptr();
        let rk0: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(l0 as i64));
        let rk1: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(l1 as i64));
        let rk2: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(l2 as i64));
        let rk3: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(l3 as i64));
        let zero: __m128i = _mm_setzero_si128();
        let hi0: __m128i = _mm_loadu_si128(p0.add(l0 - 16).cast::<__m128i>());
        let hi1: __m128i = _mm_loadu_si128(p1.add(l1 - 16).cast::<__m128i>());
        let hi2: __m128i = _mm_loadu_si128(p2.add(l2 - 16).cast::<__m128i>());
        let hi3: __m128i = _mm_loadu_si128(p3.add(l3 - 16).cast::<__m128i>());
        let lo0: __m128i = _mm_loadu_si128(p0.cast::<__m128i>());
        let lo1: __m128i = _mm_loadu_si128(p1.cast::<__m128i>());
        let lo2: __m128i = _mm_loadu_si128(p2.cast::<__m128i>());
        let lo3: __m128i = _mm_loadu_si128(p3.cast::<__m128i>());
        let a0: __m128i = _mm_aesenc_si128(_mm_xor_si128(lo0, rk0), zero);
        let b0: __m128i = _mm_aesenc_si128(_mm_xor_si128(hi0, key1), zero);
        let a1: __m128i = _mm_aesenc_si128(_mm_xor_si128(lo1, rk1), zero);
        let b1: __m128i = _mm_aesenc_si128(_mm_xor_si128(hi1, key1), zero);
        let a2: __m128i = _mm_aesenc_si128(_mm_xor_si128(lo2, rk2), zero);
        let b2: __m128i = _mm_aesenc_si128(_mm_xor_si128(hi2, key1), zero);
        let a3: __m128i = _mm_aesenc_si128(_mm_xor_si128(lo3, rk3), zero);
        let b3: __m128i = _mm_aesenc_si128(_mm_xor_si128(hi3, key1), zero);
        let o0: __m128i = _mm_aesenc_si128(_mm_xor_si128(a0, b0), zero);
        let o1: __m128i = _mm_aesenc_si128(_mm_xor_si128(a1, b1), zero);
        let o2: __m128i = _mm_aesenc_si128(_mm_xor_si128(a2, b2), zero);
        let o3: __m128i = _mm_aesenc_si128(_mm_xor_si128(a3, b3), zero);
        [
            (
                _mm_cvtsi128_si64(o0) as u64,
                _mm_extract_epi64(o0, 1) as u64,
            ),
            (
                _mm_cvtsi128_si64(o1) as u64,
                _mm_extract_epi64(o1, 1) as u64,
            ),
            (
                _mm_cvtsi128_si64(o2) as u64,
                _mm_extract_epi64(o2, 1) as u64,
            ),
            (
                _mm_cvtsi128_si64(o3) as u64,
                _mm_extract_epi64(o3, 1) as u64,
            ),
        ]
    }
}

/// Computes four independent 128-bit hardware AES-NI hash pairs in parallel for `33..=64`-byte keys on x86_64.
///
/// # Arguments
///
/// - `&[u8]` - First key slice (`33..=64` bytes).
/// - `&[u8]` - Second key slice (`33..=64` bytes).
/// - `&[u8]` - Third key slice (`33..=64` bytes).
/// - `&[u8]` - Fourth key slice (`33..=64` bytes).
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
#[target_feature(enable = "aes,sse4.1")]
unsafe fn hash_pair_4_aes_33_64_x86(k0: &[u8], k1: &[u8], k2: &[u8], k3: &[u8]) -> [(u64, u64); 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    unsafe {
        let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
        let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
        let p0: *const u8 = k0.as_ptr();
        let p1: *const u8 = k1.as_ptr();
        let p2: *const u8 = k2.as_ptr();
        let p3: *const u8 = k3.as_ptr();
        let rk0: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(l0 as i64));
        let rk1: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(l1 as i64));
        let rk2: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(l2 as i64));
        let rk3: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(l3 as i64));
        let a0: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(p0.cast::<__m128i>()), rk0),
            _mm_loadu_si128(p0.add(16).cast::<__m128i>()),
        );
        let b0: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(p0.add(l0 - 32).cast::<__m128i>()), key1),
            _mm_loadu_si128(p0.add(l0 - 16).cast::<__m128i>()),
        );
        let a1: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(p1.cast::<__m128i>()), rk1),
            _mm_loadu_si128(p1.add(16).cast::<__m128i>()),
        );
        let b1: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(p1.add(l1 - 32).cast::<__m128i>()), key1),
            _mm_loadu_si128(p1.add(l1 - 16).cast::<__m128i>()),
        );
        let a2: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(p2.cast::<__m128i>()), rk2),
            _mm_loadu_si128(p2.add(16).cast::<__m128i>()),
        );
        let b2: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(p2.add(l2 - 32).cast::<__m128i>()), key1),
            _mm_loadu_si128(p2.add(l2 - 16).cast::<__m128i>()),
        );
        let a3: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(p3.cast::<__m128i>()), rk3),
            _mm_loadu_si128(p3.add(16).cast::<__m128i>()),
        );
        let b3: __m128i = _mm_aesenc_si128(
            _mm_xor_si128(_mm_loadu_si128(p3.add(l3 - 32).cast::<__m128i>()), key1),
            _mm_loadu_si128(p3.add(l3 - 16).cast::<__m128i>()),
        );
        let zero: __m128i = _mm_setzero_si128();
        let o0: __m128i = _mm_aesenc_si128(_mm_aesenc_si128(_mm_xor_si128(a0, b0), key1), zero);
        let o1: __m128i = _mm_aesenc_si128(_mm_aesenc_si128(_mm_xor_si128(a1, b1), key1), zero);
        let o2: __m128i = _mm_aesenc_si128(_mm_aesenc_si128(_mm_xor_si128(a2, b2), key1), zero);
        let o3: __m128i = _mm_aesenc_si128(_mm_aesenc_si128(_mm_xor_si128(a3, b3), key1), zero);
        [
            (
                _mm_cvtsi128_si64(o0) as u64,
                _mm_extract_epi64(o0, 1) as u64,
            ),
            (
                _mm_cvtsi128_si64(o1) as u64,
                _mm_extract_epi64(o1, 1) as u64,
            ),
            (
                _mm_cvtsi128_si64(o2) as u64,
                _mm_extract_epi64(o2, 1) as u64,
            ),
            (
                _mm_cvtsi128_si64(o3) as u64,
                _mm_extract_epi64(o3, 1) as u64,
            ),
        ]
    }
}

/// Computes four independent `(h1, h2)` digest pairs inside an x86_64 AES-NI caller with full inlining on `17..=64`-byte keys.
///
/// # Arguments
///
/// - `&[u8]` - First key slice.
/// - `&[u8]` - Second key slice.
/// - `&[u8]` - Third key slice.
/// - `&[u8]` - Fourth key slice.
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[target_feature(enable = "aes,sse4.1")]
pub(crate) unsafe fn hash_pair_4_x86_aes(
    k0: &[u8],
    k1: &[u8],
    k2: &[u8],
    k3: &[u8],
) -> [(u64, u64); 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    if (l0.wrapping_sub(17) | l1.wrapping_sub(17) | l2.wrapping_sub(17) | l3.wrapping_sub(17)) < 16
    {
        return unsafe { hash_pair_4_aes_17_32_x86(k0, k1, k2, k3) };
    }
    if (l0.wrapping_sub(33) | l1.wrapping_sub(33) | l2.wrapping_sub(33) | l3.wrapping_sub(33)) < 32
    {
        return unsafe { hash_pair_4_aes_33_64_x86(k0, k1, k2, k3) };
    }
    if ((l0.wrapping_sub(8) <= 8) & (l1.wrapping_sub(8) <= 8))
        & ((l2.wrapping_sub(8) <= 8) & (l3.wrapping_sub(8) <= 8))
    {
        return unsafe { hash_pair_4_aes_8_16_x86(k0, k1, k2, k3) };
    }
    hash_pair_4(k0, k1, k2, k3)
}

/// Computes two independent 64-bit hashes `(h1, h2)` of `bytes` with hardware AES mixing on `17..=64`-byte keys and WyHash elsewhere.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit digests for double-hashing and block selection.
#[inline(always)]
pub(crate) fn hash_pair(bytes: &[u8]) -> (u64, u64) {
    let len: usize = bytes.len();
    if len.wrapping_sub(8) <= 8 {
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            return unsafe { hash_pair_aes_8_16_aarch64(bytes) };
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
        {
            return unsafe { hash_pair_aes_8_16_x86(bytes) };
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_aes() {
                return unsafe { hash_pair_aes_8_16_x86(bytes) };
            }
            return hash_pair_aes_8_16_scalar(bytes);
        }
    }
    if len.wrapping_sub(17) < 48 {
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            return if len <= 32 {
                unsafe { hash_pair_aes_17_32_aarch64(bytes) }
            } else {
                unsafe { hash_pair_aes_33_64_aarch64(bytes) }
            };
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
        {
            return if len <= 32 {
                unsafe { hash_pair_aes_17_32_x86(bytes) }
            } else {
                unsafe { hash_pair_aes_33_64_x86(bytes) }
            };
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_aes() {
                return if len <= 32 {
                    unsafe { hash_pair_aes_17_32_x86(bytes) }
                } else {
                    unsafe { hash_pair_aes_33_64_x86(bytes) }
                };
            }
            return if len <= 32 {
                hash_pair_aes_17_32_scalar(bytes)
            } else {
                hash_pair_aes_33_64_scalar(bytes)
            };
        }
    }
    let seed: u64 = FNV_OFFSET ^ (len as u64);
    let (a, b): (u64, u64) = extract_pair(bytes, seed);
    let r: u128 = ((a ^ MIX_M2) as u128).wrapping_mul((b ^ seed) as u128);
    let lo: u64 = r as u64;
    let hi: u64 = (r >> 64) as u64;
    (lo ^ hi, hi ^ lo.rotate_left(32))
}

/// Computes four independent `(h1, h2)` hash pairs in parallel with hoisted length classification and 4-way hardware AES on `17..=32`-byte keys.
///
/// Produces bit-for-bit identical digests to four calls to [`hash_pair`], eliminating per-key
/// length branches and exposing 4-way instruction-level parallelism on uniform short keys.
///
/// # Arguments
///
/// - `&[u8]` - First key slice.
/// - `&[u8]` - Second key slice.
/// - `&[u8]` - Third key slice.
/// - `&[u8]` - Fourth key slice.
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching `hash_pair`.
#[inline(always)]
pub(crate) fn hash_pair_4(k0: &[u8], k1: &[u8], k2: &[u8], k3: &[u8]) -> [(u64, u64); 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    if (l0.wrapping_sub(17) | l1.wrapping_sub(17) | l2.wrapping_sub(17) | l3.wrapping_sub(17)) < 16
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            return unsafe { hash_pair_4_aes_17_32_aarch64(k0, k1, k2, k3) };
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
        {
            return unsafe { hash_pair_4_aes_17_32_x86(k0, k1, k2, k3) };
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_aes() {
                return unsafe { hash_pair_4_aes_17_32_x86(k0, k1, k2, k3) };
            }
            return [
                hash_pair_aes_17_32_scalar(k0),
                hash_pair_aes_17_32_scalar(k1),
                hash_pair_aes_17_32_scalar(k2),
                hash_pair_aes_17_32_scalar(k3),
            ];
        }
    }
    if ((l0.wrapping_sub(8) <= 8) & (l1.wrapping_sub(8) <= 8))
        & ((l2.wrapping_sub(8) <= 8) & (l3.wrapping_sub(8) <= 8))
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            return unsafe { hash_pair_4_aes_8_16_aarch64(k0, k1, k2, k3) };
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
        {
            return unsafe { hash_pair_4_aes_8_16_x86(k0, k1, k2, k3) };
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_aes() {
                return unsafe { hash_pair_4_aes_8_16_x86(k0, k1, k2, k3) };
            }
            return [
                hash_pair_aes_8_16_scalar(k0),
                hash_pair_aes_8_16_scalar(k1),
                hash_pair_aes_8_16_scalar(k2),
                hash_pair_aes_8_16_scalar(k3),
            ];
        }
    }
    hash_pair_4_slow(k0, k1, k2, k3)
}

/// Out-of-line 4-way digest fallback accelerating `33..=64`-byte batches via 4-way hardware AES without bloating hot `<= 32`-byte callers.
///
/// # Arguments
///
/// - `&[u8]` - First key slice.
/// - `&[u8]` - Second key slice.
/// - `&[u8]` - Third key slice.
/// - `&[u8]` - Fourth key slice.
///
/// # Returns
///
/// - `[(u64, u64); 4]` - Four `(h1, h2)` digest pairs matching [`hash_pair`].
#[inline(never)]
fn hash_pair_4_slow(k0: &[u8], k1: &[u8], k2: &[u8], k3: &[u8]) -> [(u64, u64); 4] {
    let l0: usize = k0.len();
    let l1: usize = k1.len();
    let l2: usize = k2.len();
    let l3: usize = k3.len();
    if (l0.wrapping_sub(33) | l1.wrapping_sub(33) | l2.wrapping_sub(33) | l3.wrapping_sub(33)) < 32
    {
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            return unsafe { hash_pair_4_aes_33_64_aarch64(k0, k1, k2, k3) };
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
        {
            return unsafe { hash_pair_4_aes_33_64_x86(k0, k1, k2, k3) };
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_aes() {
                return unsafe { hash_pair_4_aes_33_64_x86(k0, k1, k2, k3) };
            }
            return [
                hash_pair_aes_33_64_scalar(k0),
                hash_pair_aes_33_64_scalar(k1),
                hash_pair_aes_33_64_scalar(k2),
                hash_pair_aes_33_64_scalar(k3),
            ];
        }
    }
    [hash_pair(k0), hash_pair(k1), hash_pair(k2), hash_pair(k3)]
}

/// Scans CSR `offsets[..=count]` in 8-wide AVX2 vectors on x86_64 release builds to verify monotonicity and uniform stride.
///
/// # Arguments
///
/// - `*const u32` - Pointer to `offsets[0]`.
/// - `usize` - Number of items (`offsets.len() - 1`).
/// - `u32` - Expected uniform stride `offsets[1].wrapping_sub(offsets[0])`.
///
/// # Returns
///
/// - `(usize, bool, bool)` - `(processed_count, monotonic, uniform)` for the vectorized prefix.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn validate_flat_offsets_avx2(
    ptr: *const u32,
    count: usize,
    expected_u32: u32,
) -> (usize, bool, bool) {
    unsafe {
        let v_exp: __m256i = _mm256_set1_epi32(expected_u32 as i32);
        let mut mono_acc: __m256i = _mm256_set1_epi32(-1);
        let mut unif_acc: __m256i = _mm256_set1_epi32(-1);
        let mut idx: usize = 0;
        while idx + 8 <= count {
            let v0: __m256i = _mm256_loadu_si256(ptr.add(idx).cast::<__m256i>());
            let v1: __m256i = _mm256_loadu_si256(ptr.add(idx + 1).cast::<__m256i>());
            let diff: __m256i = _mm256_sub_epi32(v1, v0);
            mono_acc = _mm256_and_si256(mono_acc, _mm256_cmpeq_epi32(_mm256_min_epu32(v0, v1), v0));
            unif_acc = _mm256_and_si256(unif_acc, _mm256_cmpeq_epi32(diff, v_exp));
            idx += 8;
        }
        (
            idx,
            _mm256_movemask_epi8(mono_acc) == -1,
            _mm256_movemask_epi8(unif_acc) == -1,
        )
    }
}

/// Validates monotonic CSR flat-buffer `offsets` against `data_len` and detects uniform-length slices.
///
/// # Arguments
///
/// - `usize` - Byte length of the backing contiguous `data` buffer.
/// - `&[u32]` - Prefix-sum byte offsets (`len == count + 1`).
///
/// # Returns
///
/// - `(usize, Option<(usize, usize)>)` - `(item_count, Some((first_start, uniform_len)))` when all items share one length, else `(item_count, None)`.
#[inline]
pub(crate) fn validate_flat_offsets(
    data_len: usize,
    offsets: &[u32],
) -> (usize, Option<(usize, usize)>) {
    if offsets.len() < 2 {
        return (0, None);
    }
    let count: usize = offsets.len() - 1;
    let first_u32: u32 = offsets[0];
    let first_start: usize = first_u32 as usize;
    let expected_u32: u32 = offsets[1].wrapping_sub(first_u32);
    let mut monotonic: bool = true;
    let mut uniform: bool = true;
    let mut idx: usize = 1;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if count >= 16 {
        let ptr: *const u32 = offsets.as_ptr();
        let no_overflow: bool = expected_u32
            .checked_mul(count as u32)
            .and_then(|span: u32| first_u32.checked_add(span))
            .is_some();
        if no_overflow {
            unsafe {
                let d: u32 = expected_u32;
                let step4: uint32x4_t = vdupq_n_u32(d.wrapping_mul(4));
                let step16: uint32x4_t = vdupq_n_u32(d.wrapping_mul(16));
                let step32: uint32x4_t = vdupq_n_u32(d.wrapping_mul(32));
                let init_arr: [u32; 4] = [
                    first_u32,
                    first_u32.wrapping_add(d),
                    first_u32.wrapping_add(d.wrapping_mul(2)),
                    first_u32.wrapping_add(d.wrapping_mul(3)),
                ];
                let mut e0: uint32x4_t = vld1q_u32(init_arr.as_ptr());
                let mut e1: uint32x4_t = vaddq_u32(e0, step4);
                let mut e2: uint32x4_t = vaddq_u32(e1, step4);
                let mut e3: uint32x4_t = vaddq_u32(e2, step4);
                let mut e4: uint32x4_t = vaddq_u32(e3, step4);
                let mut e5: uint32x4_t = vaddq_u32(e4, step4);
                let mut e6: uint32x4_t = vaddq_u32(e5, step4);
                let mut e7: uint32x4_t = vaddq_u32(e6, step4);
                let mut diff0: uint32x4_t = vdupq_n_u32(0);
                let mut diff1: uint32x4_t = vdupq_n_u32(0);
                let mut diff2: uint32x4_t = vdupq_n_u32(0);
                let mut diff3: uint32x4_t = vdupq_n_u32(0);
                let mut pos: usize = 0;
                while pos + 32 <= count + 1 {
                    let a0: uint32x4_t = vld1q_u32(ptr.add(pos));
                    let a1: uint32x4_t = vld1q_u32(ptr.add(pos + 4));
                    let a2: uint32x4_t = vld1q_u32(ptr.add(pos + 8));
                    let a3: uint32x4_t = vld1q_u32(ptr.add(pos + 12));
                    let a4: uint32x4_t = vld1q_u32(ptr.add(pos + 16));
                    let a5: uint32x4_t = vld1q_u32(ptr.add(pos + 20));
                    let a6: uint32x4_t = vld1q_u32(ptr.add(pos + 24));
                    let a7: uint32x4_t = vld1q_u32(ptr.add(pos + 28));
                    diff0 = vorrq_u32(diff0, vorrq_u32(veorq_u32(a0, e0), veorq_u32(a1, e1)));
                    diff1 = vorrq_u32(diff1, vorrq_u32(veorq_u32(a2, e2), veorq_u32(a3, e3)));
                    diff2 = vorrq_u32(diff2, vorrq_u32(veorq_u32(a4, e4), veorq_u32(a5, e5)));
                    diff3 = vorrq_u32(diff3, vorrq_u32(veorq_u32(a6, e6), veorq_u32(a7, e7)));
                    e0 = vaddq_u32(e0, step32);
                    e1 = vaddq_u32(e1, step32);
                    e2 = vaddq_u32(e2, step32);
                    e3 = vaddq_u32(e3, step32);
                    e4 = vaddq_u32(e4, step32);
                    e5 = vaddq_u32(e5, step32);
                    e6 = vaddq_u32(e6, step32);
                    e7 = vaddq_u32(e7, step32);
                    pos += 32;
                }
                while pos + 16 <= count + 1 {
                    let a0: uint32x4_t = vld1q_u32(ptr.add(pos));
                    let a1: uint32x4_t = vld1q_u32(ptr.add(pos + 4));
                    let a2: uint32x4_t = vld1q_u32(ptr.add(pos + 8));
                    let a3: uint32x4_t = vld1q_u32(ptr.add(pos + 12));
                    diff0 = vorrq_u32(diff0, vorrq_u32(veorq_u32(a0, e0), veorq_u32(a1, e1)));
                    diff1 = vorrq_u32(diff1, vorrq_u32(veorq_u32(a2, e2), veorq_u32(a3, e3)));
                    e0 = vaddq_u32(e0, step16);
                    e1 = vaddq_u32(e1, step16);
                    e2 = vaddq_u32(e2, step16);
                    e3 = vaddq_u32(e3, step16);
                    pos += 16;
                }
                if vmaxvq_u32(vorrq_u32(vorrq_u32(diff0, diff1), vorrq_u32(diff2, diff3))) == 0 {
                    idx = pos;
                }
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    if count >= 8 && has_x86_avx2_any() {
        let (done, m_ok, u_ok): (usize, bool, bool) =
            unsafe { validate_flat_offsets_avx2(offsets.as_ptr(), count, expected_u32) };
        monotonic = m_ok;
        uniform = u_ok;
        idx = done + 1;
    }
    let mut prev: u32 = unsafe { *offsets.get_unchecked(idx - 1) };
    while idx <= count {
        // SAFETY: `idx <= count == offsets.len() - 1 < offsets.len()`.
        let cur: u32 = unsafe { *offsets.get_unchecked(idx) };
        monotonic &= cur >= prev;
        uniform &= cur.wrapping_sub(prev) == expected_u32;
        prev = cur;
        idx += 1;
    }
    assert!(monotonic, "flat batch offsets must be non-decreasing");
    assert!(
        (prev as usize) <= data_len,
        "flat batch offset exceeds backing data length"
    );
    let uniform_info: Option<(usize, usize)> = if uniform {
        Some((first_start, expected_u32 as usize))
    } else {
        None
    };
    (count, uniform_info)
}

/// Returns whether AVX2 instructions are available at compile time or runtime in non-debug x86_64 builds.
///
/// # Returns
///
/// - `bool` - `true` when AVX2 is available.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[inline(always)]
fn has_x86_avx2_any() -> bool {
    #[cfg(target_feature = "avx2")]
    {
        true
    }
    #[cfg(not(target_feature = "avx2"))]
    {
        has_x86_avx2()
    }
}

/// Returns whether the host x86_64 CPU supports AES-NI + SSE4.1 at runtime in non-debug builds.
///
/// # Returns
///
/// - `bool` - `true` when AES-NI and SSE4.1 instructions are supported at runtime.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "aes"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
fn has_x86_aes() -> bool {
    is_x86_feature_detected!("aes") && is_x86_feature_detected!("sse4.1")
}

/// Returns whether the host x86_64 CPU supports AVX2 at runtime in non-debug builds.
///
/// # Returns
///
/// - `bool` - `true` when AVX2 instructions are supported at runtime.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn has_x86_avx2() -> bool {
    is_x86_feature_detected!("avx2")
}

/// Returns whether the host x86_64 CPU supports AVX2 + AES-NI + SSE4.1 in non-debug builds.
///
/// # Returns
///
/// - `bool` - `true` when AVX2, AES-NI, and SSE4.1 are available.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[inline(always)]
pub(crate) fn has_x86_aes_avx2() -> bool {
    let aes_ok: bool = {
        #[cfg(target_feature = "aes")]
        {
            true
        }
        #[cfg(not(target_feature = "aes"))]
        {
            has_x86_aes()
        }
    };
    let avx2_ok: bool = {
        #[cfg(target_feature = "avx2")]
        {
            true
        }
        #[cfg(not(target_feature = "avx2"))]
        {
            has_x86_avx2()
        }
    };
    aes_ok && avx2_ok
}
