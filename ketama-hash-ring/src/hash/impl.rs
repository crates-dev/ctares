use super::*;

/// Stateless consistent-hashing helpers for [`KetamaHasher`].
impl KetamaHasher {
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
        Self::hash_bytes_seeded(bytes, 0)
    }

    /// Computes four fast zero-seed 64-bit WyHash digests in parallel with hoisted length classification.
    ///
    /// Produces bit-for-bit identical digests to four calls to [`Self::hash_bytes`], eliminating
    /// per-key length branches and exposing 4-way instruction-level parallelism on uniform short keys.
    ///
    /// # Arguments
    ///
    /// - `[&[u8]; 4]` - Four key byte slices to hash.
    ///
    /// # Returns
    ///
    /// - `[u64; 4]` - Four 64-bit digests matching [`Self::hash_bytes`].
    #[inline(always)]
    pub(crate) fn hash_bytes_4(keys: [&[u8]; 4]) -> [u64; 4] {
        let [k0, k1, k2, k3]: [&[u8]; 4] = keys;
        let l0: usize = k0.len();
        let l1: usize = k1.len();
        let l2: usize = k2.len();
        let l3: usize = k3.len();
        let same_len: bool = ((l0 ^ l1) | (l2 ^ l3) | (l0 ^ l2)) == 0;
        if same_len && l0.wrapping_sub(17) < 16 {
            let p0: *const u8 = k0.as_ptr();
            let p1: *const u8 = k1.as_ptr();
            let p2: *const u8 = k2.as_ptr();
            let p3: *const u8 = k3.as_ptr();
            let off16: usize = l0 - 16;
            let off8: usize = l0 - 8;
            let len_seed: u64 = WYHASH_S0 ^ (l0 as u64);
            unsafe {
                let a0: u64 = wymix(
                    read_u64_le(p0) ^ WYHASH_S1,
                    read_u64_le(p0.add(8)) ^ WYHASH_S0,
                );
                let a1: u64 = wymix(
                    read_u64_le(p1) ^ WYHASH_S1,
                    read_u64_le(p1.add(8)) ^ WYHASH_S0,
                );
                let a2: u64 = wymix(
                    read_u64_le(p2) ^ WYHASH_S1,
                    read_u64_le(p2.add(8)) ^ WYHASH_S0,
                );
                let a3: u64 = wymix(
                    read_u64_le(p3) ^ WYHASH_S1,
                    read_u64_le(p3.add(8)) ^ WYHASH_S0,
                );
                let b0: u64 = wymix(
                    read_u64_le(p0.add(off16)) ^ WYHASH_S1,
                    read_u64_le(p0.add(off8)) ^ WYHASH_S2,
                );
                let b1: u64 = wymix(
                    read_u64_le(p1.add(off16)) ^ WYHASH_S1,
                    read_u64_le(p1.add(off8)) ^ WYHASH_S2,
                );
                let b2: u64 = wymix(
                    read_u64_le(p2.add(off16)) ^ WYHASH_S1,
                    read_u64_le(p2.add(off8)) ^ WYHASH_S2,
                );
                let b3: u64 = wymix(
                    read_u64_le(p3.add(off16)) ^ WYHASH_S1,
                    read_u64_le(p3.add(off8)) ^ WYHASH_S2,
                );
                return [
                    wymix(len_seed, a0 ^ b0),
                    wymix(len_seed, a1 ^ b1),
                    wymix(len_seed, a2 ^ b2),
                    wymix(len_seed, a3 ^ b3),
                ];
            }
        }
        if same_len && l0.wrapping_sub(8) <= 8 {
            let p0: *const u8 = k0.as_ptr();
            let p1: *const u8 = k1.as_ptr();
            let p2: *const u8 = k2.as_ptr();
            let p3: *const u8 = k3.as_ptr();
            let off8: usize = l0 - 8;
            let len_seed: u64 = WYHASH_S0 ^ (l0 as u64);
            let s02: u64 = WYHASH_S0 ^ WYHASH_S2;
            unsafe {
                let m0: u64 = wymix(read_u64_le(p0) ^ WYHASH_S1, read_u64_le(p0.add(off8)) ^ s02);
                let m1: u64 = wymix(read_u64_le(p1) ^ WYHASH_S1, read_u64_le(p1.add(off8)) ^ s02);
                let m2: u64 = wymix(read_u64_le(p2) ^ WYHASH_S1, read_u64_le(p2.add(off8)) ^ s02);
                let m3: u64 = wymix(read_u64_le(p3) ^ WYHASH_S1, read_u64_le(p3.add(off8)) ^ s02);
                return [
                    wymix(len_seed, m0),
                    wymix(len_seed, m1),
                    wymix(len_seed, m2),
                    wymix(len_seed, m3),
                ];
            }
        }
        if (l0.wrapping_sub(17) | l1.wrapping_sub(17) | l2.wrapping_sub(17) | l3.wrapping_sub(17))
            < 16
        {
            let p0: *const u8 = k0.as_ptr();
            let p1: *const u8 = k1.as_ptr();
            let p2: *const u8 = k2.as_ptr();
            let p3: *const u8 = k3.as_ptr();
            unsafe {
                let a0: u64 = wymix(
                    read_u64_le(p0) ^ WYHASH_S1,
                    read_u64_le(p0.add(8)) ^ WYHASH_S0,
                );
                let a1: u64 = wymix(
                    read_u64_le(p1) ^ WYHASH_S1,
                    read_u64_le(p1.add(8)) ^ WYHASH_S0,
                );
                let a2: u64 = wymix(
                    read_u64_le(p2) ^ WYHASH_S1,
                    read_u64_le(p2.add(8)) ^ WYHASH_S0,
                );
                let a3: u64 = wymix(
                    read_u64_le(p3) ^ WYHASH_S1,
                    read_u64_le(p3.add(8)) ^ WYHASH_S0,
                );
                let b0: u64 = wymix(
                    read_u64_le(p0.add(l0 - 16)) ^ WYHASH_S1,
                    read_u64_le(p0.add(l0 - 8)) ^ WYHASH_S2,
                );
                let b1: u64 = wymix(
                    read_u64_le(p1.add(l1 - 16)) ^ WYHASH_S1,
                    read_u64_le(p1.add(l1 - 8)) ^ WYHASH_S2,
                );
                let b2: u64 = wymix(
                    read_u64_le(p2.add(l2 - 16)) ^ WYHASH_S1,
                    read_u64_le(p2.add(l2 - 8)) ^ WYHASH_S2,
                );
                let b3: u64 = wymix(
                    read_u64_le(p3.add(l3 - 16)) ^ WYHASH_S1,
                    read_u64_le(p3.add(l3 - 8)) ^ WYHASH_S2,
                );
                return [
                    wymix(WYHASH_S0 ^ (l0 as u64), a0 ^ b0),
                    wymix(WYHASH_S0 ^ (l1 as u64), a1 ^ b1),
                    wymix(WYHASH_S0 ^ (l2 as u64), a2 ^ b2),
                    wymix(WYHASH_S0 ^ (l3 as u64), a3 ^ b3),
                ];
            }
        }
        if (l0.wrapping_sub(8) <= 8)
            & (l1.wrapping_sub(8) <= 8)
            & (l2.wrapping_sub(8) <= 8)
            & (l3.wrapping_sub(8) <= 8)
        {
            let p0: *const u8 = k0.as_ptr();
            let p1: *const u8 = k1.as_ptr();
            let p2: *const u8 = k2.as_ptr();
            let p3: *const u8 = k3.as_ptr();
            let s02: u64 = WYHASH_S0 ^ WYHASH_S2;
            unsafe {
                let m0: u64 = wymix(
                    read_u64_le(p0) ^ WYHASH_S1,
                    read_u64_le(p0.add(l0 - 8)) ^ s02,
                );
                let m1: u64 = wymix(
                    read_u64_le(p1) ^ WYHASH_S1,
                    read_u64_le(p1.add(l1 - 8)) ^ s02,
                );
                let m2: u64 = wymix(
                    read_u64_le(p2) ^ WYHASH_S1,
                    read_u64_le(p2.add(l2 - 8)) ^ s02,
                );
                let m3: u64 = wymix(
                    read_u64_le(p3) ^ WYHASH_S1,
                    read_u64_le(p3.add(l3 - 8)) ^ s02,
                );
                return [
                    wymix(WYHASH_S0 ^ (l0 as u64), m0),
                    wymix(WYHASH_S0 ^ (l1 as u64), m1),
                    wymix(WYHASH_S0 ^ (l2 as u64), m2),
                    wymix(WYHASH_S0 ^ (l3 as u64), m3),
                ];
            }
        }
        [
            Self::hash_bytes(k0),
            Self::hash_bytes(k1),
            Self::hash_bytes(k2),
            Self::hash_bytes(k3),
        ]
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
}
