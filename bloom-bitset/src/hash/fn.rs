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

/// Computes two independent 64-bit hashes `(h1, h2)` of `bytes` with parallel 128-bit avalanche mixes.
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
    let seed: u64 = FNV_OFFSET ^ (bytes.len() as u64);
    let (a, b): (u64, u64) = extract_pair(bytes, seed);
    let r: u128 = ((a ^ MIX_M2) as u128).wrapping_mul((b ^ seed) as u128);
    let lo: u64 = r as u64;
    let hi: u64 = (r >> 64) as u64;
    (lo ^ hi, hi ^ lo.rotate_left(32))
}

/// Computes four independent `(h1, h2)` hash pairs in parallel with hoisted length classification.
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
        let seed0: u64 = FNV_OFFSET ^ (l0 as u64);
        let seed1: u64 = FNV_OFFSET ^ (l1 as u64);
        let seed2: u64 = FNV_OFFSET ^ (l2 as u64);
        let seed3: u64 = FNV_OFFSET ^ (l3 as u64);
        let a0: u64 =
            read_u64_le(k0, 0).wrapping_add(read_u64_le(k0, l0 - 16).rotate_left(29)) ^ MIX_M1;
        let b0: u64 =
            read_u64_le(k0, 8).wrapping_add(read_u64_le(k0, l0 - 8).rotate_left(35)) ^ MIX_INC;
        let a1: u64 =
            read_u64_le(k1, 0).wrapping_add(read_u64_le(k1, l1 - 16).rotate_left(29)) ^ MIX_M1;
        let b1: u64 =
            read_u64_le(k1, 8).wrapping_add(read_u64_le(k1, l1 - 8).rotate_left(35)) ^ MIX_INC;
        let a2: u64 =
            read_u64_le(k2, 0).wrapping_add(read_u64_le(k2, l2 - 16).rotate_left(29)) ^ MIX_M1;
        let b2: u64 =
            read_u64_le(k2, 8).wrapping_add(read_u64_le(k2, l2 - 8).rotate_left(35)) ^ MIX_INC;
        let a3: u64 =
            read_u64_le(k3, 0).wrapping_add(read_u64_le(k3, l3 - 16).rotate_left(29)) ^ MIX_M1;
        let b3: u64 =
            read_u64_le(k3, 8).wrapping_add(read_u64_le(k3, l3 - 8).rotate_left(35)) ^ MIX_INC;
        let r0: u128 = ((a0 ^ MIX_M2) as u128).wrapping_mul((b0 ^ seed0) as u128);
        let r1: u128 = ((a1 ^ MIX_M2) as u128).wrapping_mul((b1 ^ seed1) as u128);
        let r2: u128 = ((a2 ^ MIX_M2) as u128).wrapping_mul((b2 ^ seed2) as u128);
        let r3: u128 = ((a3 ^ MIX_M2) as u128).wrapping_mul((b3 ^ seed3) as u128);
        let lo0: u64 = r0 as u64;
        let hi0: u64 = (r0 >> 64) as u64;
        let lo1: u64 = r1 as u64;
        let hi1: u64 = (r1 >> 64) as u64;
        let lo2: u64 = r2 as u64;
        let hi2: u64 = (r2 >> 64) as u64;
        let lo3: u64 = r3 as u64;
        let hi3: u64 = (r3 >> 64) as u64;
        return [
            (lo0 ^ hi0, hi0 ^ lo0.rotate_left(32)),
            (lo1 ^ hi1, hi1 ^ lo1.rotate_left(32)),
            (lo2 ^ hi2, hi2 ^ lo2.rotate_left(32)),
            (lo3 ^ hi3, hi3 ^ lo3.rotate_left(32)),
        ];
    }
    if (l0.wrapping_sub(8) <= 8)
        & (l1.wrapping_sub(8) <= 8)
        & (l2.wrapping_sub(8) <= 8)
        & (l3.wrapping_sub(8) <= 8)
    {
        let seed0: u64 = FNV_OFFSET ^ (l0 as u64);
        let seed1: u64 = FNV_OFFSET ^ (l1 as u64);
        let seed2: u64 = FNV_OFFSET ^ (l2 as u64);
        let seed3: u64 = FNV_OFFSET ^ (l3 as u64);
        let r0: u128 = ((read_u64_le(k0, 0) ^ MIX_M2) as u128)
            .wrapping_mul((read_u64_le(k0, l0 - 8) ^ seed0) as u128);
        let r1: u128 = ((read_u64_le(k1, 0) ^ MIX_M2) as u128)
            .wrapping_mul((read_u64_le(k1, l1 - 8) ^ seed1) as u128);
        let r2: u128 = ((read_u64_le(k2, 0) ^ MIX_M2) as u128)
            .wrapping_mul((read_u64_le(k2, l2 - 8) ^ seed2) as u128);
        let r3: u128 = ((read_u64_le(k3, 0) ^ MIX_M2) as u128)
            .wrapping_mul((read_u64_le(k3, l3 - 8) ^ seed3) as u128);
        let lo0: u64 = r0 as u64;
        let hi0: u64 = (r0 >> 64) as u64;
        let lo1: u64 = r1 as u64;
        let hi1: u64 = (r1 >> 64) as u64;
        let lo2: u64 = r2 as u64;
        let hi2: u64 = (r2 >> 64) as u64;
        let lo3: u64 = r3 as u64;
        let hi3: u64 = (r3 >> 64) as u64;
        return [
            (lo0 ^ hi0, hi0 ^ lo0.rotate_left(32)),
            (lo1 ^ hi1, hi1 ^ lo1.rotate_left(32)),
            (lo2 ^ hi2, hi2 ^ lo2.rotate_left(32)),
            (lo3 ^ hi3, hi3 ^ lo3.rotate_left(32)),
        ];
    }
    [hash_pair(k0), hash_pair(k1), hash_pair(k2), hash_pair(k3)]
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
