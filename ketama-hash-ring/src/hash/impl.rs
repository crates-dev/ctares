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
            return hash_aes_17_32(bytes, seed);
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

    /// Appends `vcount` consecutive seeded digests (`seeds = 1..=vcount`) for one node ID while updating a 10-bit MSB histogram.
    ///
    /// Hoists invariant byte loads and key preprocessing outside the virtual-node loop for `<= 32`-byte node IDs.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Node identifier bytes.
    /// - `usize` - Number of virtual-node points (`seeds 1..=vcount`).
    /// - `u32` - Physical node index stored alongside each hash.
    /// - `&mut Vec<(u64, u32)>` - Destination pair buffer with at least `vcount` spare capacity.
    /// - `&mut [u32; 1024]` - 10-bit MSB radix histogram incremented per emitted hash.
    pub(crate) fn append_vnode_hashes(
        bytes: &[u8],
        vcount: usize,
        node_u32: u32,
        out: &mut Vec<(u64, u32)>,
        counts: &mut [u32; 1024],
    ) {
        let len: usize = bytes.len();
        if len <= 16 {
            let ptr: *const u8 = bytes.as_ptr();
            let (a, b): (u64, u64) = if len >= 8 {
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
            };
            let a_x: u64 = a ^ WYHASH_S1;
            let b_base: u64 = b ^ WYHASH_S0 ^ WYHASH_S2;
            let len_x: u64 = WYHASH_S0 ^ (len as u64);
            unsafe {
                let mut dst: *mut (u64, u32) = out.as_mut_ptr().add(out.len());
                let mut v: usize = 0;
                while v + 4 <= vcount {
                    let s0: u64 = (v as u64).wrapping_add(1);
                    let s1: u64 = (v as u64).wrapping_add(2);
                    let s2: u64 = (v as u64).wrapping_add(3);
                    let s3: u64 = (v as u64).wrapping_add(4);
                    let h0: u64 = wymix(len_x, wymix(a_x, b_base ^ s0));
                    let h1: u64 = wymix(len_x, wymix(a_x, b_base ^ s1));
                    let h2: u64 = wymix(len_x, wymix(a_x, b_base ^ s2));
                    let h3: u64 = wymix(len_x, wymix(a_x, b_base ^ s3));
                    dst.write((h0, node_u32));
                    dst.add(1).write((h1, node_u32));
                    dst.add(2).write((h2, node_u32));
                    dst.add(3).write((h3, node_u32));
                    *counts.get_unchecked_mut((h0 >> 54) as usize) += 1;
                    *counts.get_unchecked_mut((h1 >> 54) as usize) += 1;
                    *counts.get_unchecked_mut((h2 >> 54) as usize) += 1;
                    *counts.get_unchecked_mut((h3 >> 54) as usize) += 1;
                    dst = dst.add(4);
                    v += 4;
                }
                while v < vcount {
                    let s: u64 = (v as u64).wrapping_add(1);
                    let h: u64 = wymix(len_x, wymix(a_x, b_base ^ s));
                    dst.write((h, node_u32));
                    *counts.get_unchecked_mut((h >> 54) as usize) += 1;
                    dst = dst.add(1);
                    v += 1;
                }
                out.set_len(out.len() + vcount);
            }
            return;
        }
        if len <= 32 {
            #[cfg(target_arch = "aarch64")]
            #[cfg(any(target_feature = "aes", target_os = "macos"))]
            {
                unsafe {
                    append_aes_17_32_seeded_aarch64(bytes, vcount, node_u32, out, counts);
                }
                return;
            }
            #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
            {
                unsafe {
                    append_aes_17_32_seeded_x86(bytes, vcount, node_u32, out, counts);
                }
                return;
            }
            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
            #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
            #[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
            {
                #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
                if has_x86_aes() {
                    unsafe {
                        append_aes_17_32_seeded_x86(bytes, vcount, node_u32, out, counts);
                    }
                    return;
                }
                for v in 0..vcount {
                    let point: u64 = hash_aes_17_32(bytes, (v as u64).wrapping_add(1));
                    out.push((point, node_u32));
                    unsafe {
                        *counts.get_unchecked_mut((point >> 54) as usize) += 1;
                    }
                }
                return;
            }
        }
        let ptr: *const u8 = bytes.as_ptr();
        let a_last_x: u64 = unsafe { read_u64_le(ptr.add(len - 16)) } ^ WYHASH_S1;
        let b_last_x: u64 = unsafe { read_u64_le(ptr.add(len - 8)) } ^ WYHASH_S2;
        let len_x: u64 = WYHASH_S0 ^ (len as u64);
        let chunk_limit: usize = len - 16;
        unsafe {
            let mut dst: *mut (u64, u32) = out.as_mut_ptr().add(out.len());
            let mut v: usize = 0;
            while v + 4 <= vcount {
                let mut st0: u64 = ((v as u64).wrapping_add(1)) ^ WYHASH_S0;
                let mut st1: u64 = ((v as u64).wrapping_add(2)) ^ WYHASH_S0;
                let mut st2: u64 = ((v as u64).wrapping_add(3)) ^ WYHASH_S0;
                let mut st3: u64 = ((v as u64).wrapping_add(4)) ^ WYHASH_S0;
                let mut off: usize = 0;
                while off < chunk_limit {
                    let c0: u64 = read_u64_le(ptr.add(off)) ^ WYHASH_S1;
                    let c1: u64 = read_u64_le(ptr.add(off + 8));
                    st0 = wymix(c0, c1 ^ st0);
                    st1 = wymix(c0, c1 ^ st1);
                    st2 = wymix(c0, c1 ^ st2);
                    st3 = wymix(c0, c1 ^ st3);
                    off += 16;
                }
                let h0: u64 = wymix(len_x, wymix(a_last_x, b_last_x ^ st0));
                let h1: u64 = wymix(len_x, wymix(a_last_x, b_last_x ^ st1));
                let h2: u64 = wymix(len_x, wymix(a_last_x, b_last_x ^ st2));
                let h3: u64 = wymix(len_x, wymix(a_last_x, b_last_x ^ st3));
                dst.write((h0, node_u32));
                dst.add(1).write((h1, node_u32));
                dst.add(2).write((h2, node_u32));
                dst.add(3).write((h3, node_u32));
                *counts.get_unchecked_mut((h0 >> 54) as usize) += 1;
                *counts.get_unchecked_mut((h1 >> 54) as usize) += 1;
                *counts.get_unchecked_mut((h2 >> 54) as usize) += 1;
                *counts.get_unchecked_mut((h3 >> 54) as usize) += 1;
                dst = dst.add(4);
                v += 4;
            }
            while v < vcount {
                let mut st: u64 = ((v as u64).wrapping_add(1)) ^ WYHASH_S0;
                let mut off: usize = 0;
                while off < chunk_limit {
                    let c0: u64 = read_u64_le(ptr.add(off)) ^ WYHASH_S1;
                    let c1: u64 = read_u64_le(ptr.add(off + 8));
                    st = wymix(c0, c1 ^ st);
                    off += 16;
                }
                let h: u64 = wymix(len_x, wymix(a_last_x, b_last_x ^ st));
                dst.write((h, node_u32));
                *counts.get_unchecked_mut((h >> 54) as usize) += 1;
                dst = dst.add(1);
                v += 1;
            }
            out.set_len(out.len() + vcount);
        }
    }

    /// Appends `vcount` consecutive seeded digests (`seeds = 1..=vcount`) for one node ID directly into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Node identifier bytes.
    /// - `usize` - Number of virtual-node points (`seeds 1..=vcount`).
    /// - `&mut Vec<u64>` - Destination hash buffer with at least `vcount` spare capacity.
    pub(crate) fn append_vnode_hashes_only(bytes: &[u8], vcount: usize, out: &mut Vec<u64>) {
        let len: usize = bytes.len();
        if len <= 16 {
            let ptr: *const u8 = bytes.as_ptr();
            let (a, b): (u64, u64) = if len >= 8 {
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
            };
            let a_x: u64 = a ^ WYHASH_S1;
            let b_base: u64 = b ^ WYHASH_S0 ^ WYHASH_S2;
            let len_x: u64 = WYHASH_S0 ^ (len as u64);
            unsafe {
                let mut dst: *mut u64 = out.as_mut_ptr().add(out.len());
                let mut v: usize = 0;
                while v + 4 <= vcount {
                    let s0: u64 = (v as u64).wrapping_add(1);
                    let s1: u64 = (v as u64).wrapping_add(2);
                    let s2: u64 = (v as u64).wrapping_add(3);
                    let s3: u64 = (v as u64).wrapping_add(4);
                    dst.write(wymix(len_x, wymix(a_x, b_base ^ s0)));
                    dst.add(1).write(wymix(len_x, wymix(a_x, b_base ^ s1)));
                    dst.add(2).write(wymix(len_x, wymix(a_x, b_base ^ s2)));
                    dst.add(3).write(wymix(len_x, wymix(a_x, b_base ^ s3)));
                    dst = dst.add(4);
                    v += 4;
                }
                while v < vcount {
                    let s: u64 = (v as u64).wrapping_add(1);
                    dst.write(wymix(len_x, wymix(a_x, b_base ^ s)));
                    dst = dst.add(1);
                    v += 1;
                }
                out.set_len(out.len() + vcount);
            }
            return;
        }
        if len <= 32 {
            #[cfg(target_arch = "aarch64")]
            #[cfg(any(target_feature = "aes", target_os = "macos"))]
            {
                unsafe {
                    append_aes_17_32_seeded_only_aarch64(bytes, vcount, out);
                }
                return;
            }
            #[cfg(target_arch = "x86_64")]
            #[cfg(target_feature = "aes")]
            {
                unsafe {
                    append_aes_17_32_seeded_only_x86(bytes, vcount, out);
                }
                return;
            }
            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
            #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
            #[cfg(not(all(target_arch = "x86_64", target_feature = "aes")))]
            {
                #[cfg(target_arch = "x86_64")]
                #[cfg(not(debug_assertions))]
                if has_x86_aes() {
                    unsafe {
                        append_aes_17_32_seeded_only_x86(bytes, vcount, out);
                    }
                    return;
                }
                for v in 0..vcount {
                    out.push(hash_aes_17_32(bytes, (v as u64).wrapping_add(1)));
                }
                return;
            }
        }
        let ptr: *const u8 = bytes.as_ptr();
        let a_last_x: u64 = unsafe { read_u64_le(ptr.add(len - 16)) } ^ WYHASH_S1;
        let b_last_x: u64 = unsafe { read_u64_le(ptr.add(len - 8)) } ^ WYHASH_S2;
        let len_x: u64 = WYHASH_S0 ^ (len as u64);
        let chunk_limit: usize = len - 16;
        unsafe {
            let mut dst: *mut u64 = out.as_mut_ptr().add(out.len());
            let mut v: usize = 0;
            while v + 4 <= vcount {
                let mut st0: u64 = ((v as u64).wrapping_add(1)) ^ WYHASH_S0;
                let mut st1: u64 = ((v as u64).wrapping_add(2)) ^ WYHASH_S0;
                let mut st2: u64 = ((v as u64).wrapping_add(3)) ^ WYHASH_S0;
                let mut st3: u64 = ((v as u64).wrapping_add(4)) ^ WYHASH_S0;
                let mut off: usize = 0;
                while off < chunk_limit {
                    let c0: u64 = read_u64_le(ptr.add(off)) ^ WYHASH_S1;
                    let c1: u64 = read_u64_le(ptr.add(off + 8));
                    st0 = wymix(c0, c1 ^ st0);
                    st1 = wymix(c0, c1 ^ st1);
                    st2 = wymix(c0, c1 ^ st2);
                    st3 = wymix(c0, c1 ^ st3);
                    off += 16;
                }
                dst.write(wymix(len_x, wymix(a_last_x, b_last_x ^ st0)));
                dst.add(1)
                    .write(wymix(len_x, wymix(a_last_x, b_last_x ^ st1)));
                dst.add(2)
                    .write(wymix(len_x, wymix(a_last_x, b_last_x ^ st2)));
                dst.add(3)
                    .write(wymix(len_x, wymix(a_last_x, b_last_x ^ st3)));
                dst = dst.add(4);
                v += 4;
            }
            while v < vcount {
                let mut st: u64 = ((v as u64).wrapping_add(1)) ^ WYHASH_S0;
                let mut off: usize = 0;
                while off < chunk_limit {
                    let c0: u64 = read_u64_le(ptr.add(off)) ^ WYHASH_S1;
                    let c1: u64 = read_u64_le(ptr.add(off + 8));
                    st = wymix(c0, c1 ^ st);
                    off += 16;
                }
                dst.write(wymix(len_x, wymix(a_last_x, b_last_x ^ st)));
                dst = dst.add(1);
                v += 1;
            }
            out.set_len(out.len() + vcount);
        }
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
            #[cfg(target_arch = "aarch64")]
            #[cfg(any(target_feature = "aes", target_os = "macos"))]
            {
                return unsafe {
                    hash_aes_17_32_4_same_len_aarch64(
                        [k0.as_ptr(), k1.as_ptr(), k2.as_ptr(), k3.as_ptr()],
                        l0,
                    )
                };
            }
            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
            #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
            {
                return [
                    hash_aes_17_32(k0, 0),
                    hash_aes_17_32(k1, 0),
                    hash_aes_17_32(k2, 0),
                    hash_aes_17_32(k3, 0),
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
            return [
                hash_aes_17_32(k0, 0),
                hash_aes_17_32(k1, 0),
                hash_aes_17_32(k2, 0),
                hash_aes_17_32(k3, 0),
            ];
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
