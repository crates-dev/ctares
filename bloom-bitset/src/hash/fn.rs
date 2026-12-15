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
        let s1: u64 = wymix(read_u64_le(bytes, 0) ^ MIX_M1, read_u64_le(bytes, 8) ^ seed);
        (
            read_u64_le(bytes, len - 16) ^ s1,
            read_u64_le(bytes, len - 8),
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

/// Computes two independent 64-bit digests for any [`Hash`] key.
///
/// # Arguments
///
/// - `&K` - Key reference implementing [`Hash`].
///
/// # Returns
///
/// - `(u64, u64)` - Two independent 64-bit hashes.
#[inline(always)]
pub fn hash_key_pair<K>(key: &K) -> (u64, u64)
where
    K: Hash + ?Sized,
{
    let mut hasher: DefaultHasher = DefaultHasher::new();
    key.hash(&mut hasher);
    let raw: u64 = hasher.finish();
    (mix64(raw), mix64(raw ^ SECOND_SEED))
}
