use super::*;

/// Computes a 128-bit folded multiplication mix (`(a * b) ^ ((a * b) >> 64)`).
///
/// # Arguments
///
/// - `u64` - First 64-bit word.
/// - `u64` - Second 64-bit word.
///
/// # Returns
///
/// - `u64` - Folded 64-bit mixed output.
#[inline(always)]
fn wymix(a: u64, b: u64) -> u64 {
    let prod: u128 = (a as u128).wrapping_mul(b as u128);
    (prod as u64) ^ ((prod >> 64) as u64)
}

/// Reads an unaligned little-endian `u64` from `ptr`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 8 valid bytes.
///
/// # Returns
///
/// - `u64` - Little-endian 64-bit word.
#[inline(always)]
unsafe fn read_u64_le(ptr: *const u8) -> u64 {
    u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() })
}

/// Reads an unaligned little-endian `u32` from `ptr` zero-extended to `u64`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 4 valid bytes.
///
/// # Returns
///
/// - `u64` - Zero-extended 32-bit word.
#[inline(always)]
unsafe fn read_u32_le(ptr: *const u8) -> u64 {
    u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64
}

/// Computes a fast 64-bit hash of a byte slice with a seed using 8-byte unaligned WyHash.
///
/// # Arguments
///
/// - `&[u8]` - Key bytes to hash.
/// - `u64` - Seed value for independent hash functions.
///
/// # Returns
///
/// - `u64` - Well-avalanched 64-bit digest.
#[inline(always)]
pub fn hash_bytes_seeded(bytes: &[u8], seed: u64) -> u64 {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut state: u64 = seed ^ WYHASH_S0;
    let (a, b): (u64, u64) = if len <= 16 {
        if len >= 8 {
            unsafe { (read_u64_le(ptr), read_u64_le(ptr.add(len - 8))) }
        } else if len >= 4 {
            unsafe { (read_u32_le(ptr), read_u32_le(ptr.add(len - 4))) }
        } else if len > 0 {
            let v: u64 = ((bytes[0] as u64) << 16)
                | ((bytes[len >> 1] as u64) << 8)
                | (bytes[len - 1] as u64);
            (v, 0)
        } else {
            (0, 0)
        }
    } else if len <= 32 {
        let (p0, p1): (u64, u64) = unsafe {
            (
                wymix(
                    read_u64_le(ptr) ^ WYHASH_S1,
                    read_u64_le(ptr.add(8)) ^ state,
                ),
                wymix(
                    read_u64_le(ptr.add(len - 16)) ^ WYHASH_S1,
                    read_u64_le(ptr.add(len - 8)) ^ WYHASH_S2,
                ),
            )
        };
        return wymix(WYHASH_S0 ^ (len as u64), p0 ^ p1);
    } else {
        let mut off: usize = 0;
        while off + 16 < len {
            unsafe {
                state = wymix(
                    read_u64_le(ptr.add(off)) ^ WYHASH_S1,
                    read_u64_le(ptr.add(off + 8)) ^ state,
                );
            }
            off += 16;
        }
        unsafe {
            (
                read_u64_le(ptr.add(len - 16)),
                read_u64_le(ptr.add(len - 8)),
            )
        }
    };
    wymix(
        WYHASH_S0 ^ (len as u64),
        wymix(a ^ WYHASH_S1, b ^ state ^ WYHASH_S2),
    )
}

/// Computes a fast 64-bit hash of a byte slice with zero seed.
///
/// # Arguments
///
/// - `&[u8]` - Key bytes to hash.
///
/// # Returns
///
/// - `u64` - 64-bit digest.
#[inline(always)]
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    hash_bytes_seeded(bytes, 0)
}

/// Hashes any [`Hash`] key into a 64-bit digest suitable for consistent hashing.
///
/// # Arguments
///
/// - `&K` - Key reference implementing [`Hash`].
///
/// # Returns
///
/// - `u64` - 64-bit hash digest.
#[inline(always)]
pub fn hash_key<K>(key: &K) -> u64
where
    K: Hash + ?Sized,
{
    let mut hasher: DefaultHasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// Computes the Lamping-Veach Jump Consistent Hash mapping `key` to `[0, buckets)`.
///
/// Zero-allocation, O(ln N) time, and mathematically minimal key movement when `buckets` changes.
/// Returns `0` when `buckets <= 1`.
///
/// # Arguments
///
/// - `u64` - 64-bit hashed key.
/// - `u32` - Total number of buckets.
///
/// # Returns
///
/// - `u32` - Selected bucket index in `0..buckets.max(1)`.
#[inline(always)]
pub fn jump_consistent_hash(mut key: u64, buckets: u32) -> u32 {
    if buckets <= 1 {
        return 0;
    }
    let limit_f: f64 = f64::from(buckets);
    let mut b: f64 = 0.0;
    let mut j: f64 = 0.0;
    loop {
        let k1: u64 = key.wrapping_mul(JUMP_MULTIPLIER).wrapping_add(1);
        let k2: u64 = k1.wrapping_mul(JUMP_MULTIPLIER).wrapping_add(1);
        let k3: u64 = k2.wrapping_mul(JUMP_MULTIPLIER).wrapping_add(1);
        let k4: u64 = k3.wrapping_mul(JUMP_MULTIPLIER).wrapping_add(1);
        let r1: f64 = JUMP_SCALE / (((k1 >> 33) + 1) as f64);
        let r2: f64 = JUMP_SCALE / (((k2 >> 33) + 1) as f64);
        let r3: f64 = JUMP_SCALE / (((k3 >> 33) + 1) as f64);
        let r4: f64 = JUMP_SCALE / (((k4 >> 33) + 1) as f64);
        j = ((j + 1.0) * r1).floor();
        b = if j < limit_f { j } else { b };
        j = ((j + 1.0) * r2).floor();
        b = if j < limit_f { j } else { b };
        j = ((j + 1.0) * r3).floor();
        b = if j < limit_f { j } else { b };
        j = ((j + 1.0) * r4).floor();
        if j >= limit_f {
            return b as u32;
        }
        b = j;
        key = k4;
    }
}
