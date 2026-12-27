use super::*;

/// Construction and branchless quotient evaluation for `FastDivU64`.
impl FastDivU64 {
    /// Precomputes Granlund-Montgomery reciprocal parameters for any positive divisor.
    ///
    /// # Arguments
    ///
    /// - `u64` - Positive divisor (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Precomputed exact divider.
    #[inline(always)]
    pub(crate) const fn new(divisor: u64) -> Self {
        let d: u64 = divisor;
        if d.is_power_of_two() {
            return Self {
                mul: 0,
                sh1: 0,
                sh2: d.trailing_zeros(),
                simple: false,
            };
        }
        let sh: u32 = 63 - d.leading_zeros();
        let p: u128 = 1u128 << (64 + sh);
        let d_u128: u128 = d as u128;
        let rem: u128 = p % d_u128;
        let r: u128 = d_u128 - rem;
        if (u64::MAX as u128) * r < p {
            let simple_mul: u64 = ((p / d_u128) as u64) + 1;
            return Self {
                mul: simple_mul,
                sh1: 0,
                sh2: sh,
                simple: true,
            };
        }
        let l: u32 = 64 - (d - 1).leading_zeros();
        let num: u128 = (1u128 << 64) * ((1u128 << l) - d_u128);
        let mul: u64 = ((num / d_u128) as u64) + 1;
        Self {
            mul,
            sh1: 1,
            sh2: l - 1,
            simple: false,
        }
    }

    /// Returns the reciprocal multiplier.
    ///
    /// # Returns
    ///
    /// - `u64` - Magic multiplier.
    #[inline(always)]
    pub(crate) fn get_mul(&self) -> u64 {
        self.mul
    }

    /// Returns the first right shift count.
    ///
    /// # Returns
    ///
    /// - `u32` - First shift count.
    #[inline(always)]
    pub(crate) fn get_sh1(&self) -> u32 {
        self.sh1
    }

    /// Returns the final right shift count.
    ///
    /// # Returns
    ///
    /// - `u32` - Final shift count.
    #[inline(always)]
    pub(crate) fn get_sh2(&self) -> u32 {
        self.sh2
    }

    /// Returns whether single `umulh` exact division is active.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `(mul * n >> 64) >> sh2` is exact for all `u64`.
    #[inline(always)]
    pub(crate) fn get_simple(&self) -> bool {
        self.simple
    }

    /// Computes exact `n / divisor` branchlessly without hardware integer division.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned dividend.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact unsigned quotient.
    #[inline(always)]
    pub(crate) fn div(&self, n: u64) -> u64 {
        if self.get_simple() {
            return ((((self.get_mul() as u128).wrapping_mul(n as u128)) >> 64) as u64)
                >> self.get_sh2();
        }
        if self.get_mul() == 0 {
            return n >> self.get_sh2();
        }
        self.div_non_simple(n)
    }

    /// Fallback exact quotient computation for 65-bit Granlund-Montgomery divisors.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned dividend.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact unsigned quotient.
    #[cold]
    #[inline(never)]
    fn div_non_simple(&self, n: u64) -> u64 {
        let mul: u64 = self.get_mul();
        let t1: u64 = (((mul as u128).wrapping_mul(n as u128)) >> 64) as u64;
        (((n.wrapping_sub(t1)) >> self.get_sh1()).wrapping_add(t1)) >> self.get_sh2()
    }
}

/// Core hashing primitives for `FastHasher`.
impl FastHasher {
    /// Creates a new `FastHasher` initialized with `seed`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial 64-bit seed.
    #[inline(always)]
    pub(crate) fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Returns the current rolling hash accumulator value.
    ///
    /// # Returns
    ///
    /// - `u64` - Current accumulator state.
    #[inline(always)]
    pub(crate) fn get_state(&self) -> u64 {
        self.state
    }

    /// Updates the rolling hash accumulator state.
    ///
    /// # Arguments
    ///
    /// - `u64` - New accumulator state.
    #[inline(always)]
    pub(crate) fn set_state(&mut self, value: u64) {
        self.state = value;
    }

    /// Folds a 128-bit product `a * b` into a uniformly avalanched 64-bit word.
    ///
    /// # Arguments
    ///
    /// - `u64` - Left 64-bit operand.
    /// - `u64` - Right 64-bit operand.
    ///
    /// # Returns
    ///
    /// - `u64` - Folded 64-bit value (`lo ^ hi`).
    #[inline(always)]
    pub(crate) fn wymix(a: u64, b: u64) -> u64 {
        let full: u128 = (a as u128).wrapping_mul(b as u128);
        (full as u64) ^ ((full >> 64) as u64)
    }

    /// Applies a folded avalanche finalizer to produce uniform 64-bit hash dispersion.
    ///
    /// # Arguments
    ///
    /// - `u64` - Input accumulator value.
    ///
    /// # Returns
    ///
    /// - `u64` - Fully avalanched 64-bit hash.
    #[inline(always)]
    pub(crate) fn avalanche(x: u64) -> u64 {
        Self::wymix(x ^ MIX_PRIME_B, MIX_PRIME_C)
    }

    /// Out-of-line streaming path for byte slices longer than 16 bytes.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Byte slice with length strictly greater than 16.
    #[inline(never)]
    fn write_long(&mut self, bytes: &[u8]) {
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let mut state: u64 = self.get_state();
        let mut idx: usize = 0;
        while idx + 16 <= len {
            let w0: u64 = u64::from_le(unsafe { ptr.add(idx).cast::<u64>().read_unaligned() });
            let w1: u64 = u64::from_le(unsafe { ptr.add(idx + 8).cast::<u64>().read_unaligned() });
            state = Self::wymix(w0 ^ MIX_PRIME_A, w1 ^ state);
            idx += 16;
        }
        if idx < len {
            let w0: u64 = u64::from_le(unsafe { ptr.add(len - 16).cast::<u64>().read_unaligned() });
            let w1: u64 = u64::from_le(unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned() });
            state = Self::wymix(w0 ^ MIX_PRIME_A, w1 ^ state);
        }
        self.set_state(state ^ (len as u64));
    }
}

/// Seeded builder operations for `FastBuildHasher`.
impl FastBuildHasher {
    /// Creates a new `FastBuildHasher` with an explicit 64-bit seed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Per-instance seed value.
    #[inline(always)]
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            seed: FastHasher::avalanche(seed ^ MIX_PRIME_A),
        }
    }

    /// Returns the stored 64-bit seed.
    ///
    /// # Returns
    ///
    /// - `u64` - The 64-bit hash seed.
    #[inline(always)]
    pub(crate) fn get_seed(&self) -> u64 {
        self.seed
    }

    /// Computes a single-shot 64-bit hash for any `Hash` value.
    ///
    /// # Arguments
    ///
    /// - `&T` - Value to hash.
    ///
    /// # Returns
    ///
    /// - `u64` - Avalanched 64-bit hash value.
    #[inline(always)]
    pub(crate) fn hash_value<T>(&self, value: &T) -> u64
    where
        T: Hash + ?Sized,
    {
        self.hash_one(value)
    }

    /// Computes two 64-bit string hashes in parallel, overlapping 128-bit `wymix` multiplies for short keys.
    ///
    /// Matches `(self.hash_str(a), self.hash_str(b))` bit-for-bit across all key lengths.
    ///
    /// # Arguments
    ///
    /// - `&str` - First borrowed UTF-8 key slice.
    /// - `&str` - Second borrowed UTF-8 key slice.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Pair of avalanched 64-bit hashes `(hash_str(a), hash_str(b))`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn hash_str_pair(&self, a: &str, b: &str) -> (u64, u64) {
        let ba: &[u8] = a.as_bytes();
        let bb: &[u8] = b.as_bytes();
        let la: usize = ba.len();
        let lb: usize = bb.len();
        if la.wrapping_sub(WORD_BYTES).max(lb.wrapping_sub(WORD_BYTES)) <= 8 {
            let seed: u64 = self.get_seed();
            let pa: *const u8 = ba.as_ptr();
            let pb: *const u8 = bb.as_ptr();
            let a0: u64 = u64::from_le(unsafe { pa.cast::<u64>().read_unaligned() });
            let a1: u64 =
                u64::from_le(unsafe { pa.add(la - WORD_BYTES).cast::<u64>().read_unaligned() });
            let b0: u64 = u64::from_le(unsafe { pb.cast::<u64>().read_unaligned() });
            let b1: u64 =
                u64::from_le(unsafe { pb.add(lb - WORD_BYTES).cast::<u64>().read_unaligned() });
            let ha: u64 =
                FastHasher::wymix(a0 ^ MIX_PRIME_A ^ (la as u64), a1.rotate_left(32) ^ seed) ^ 0xff;
            let hb: u64 =
                FastHasher::wymix(b0 ^ MIX_PRIME_A ^ (lb as u64), b1.rotate_left(32) ^ seed) ^ 0xff;
            return (ha, hb);
        }
        (self.hash_str(a), self.hash_str(b))
    }

    /// Computes a single-shot 64-bit hash directly for `&str` matching `str::hash` bit-for-bit.
    ///
    /// # Arguments
    ///
    /// - `&str` - Borrowed UTF-8 key slice.
    ///
    /// # Returns
    ///
    /// - `u64` - Avalanched 64-bit hash identical to `hash_value::<str>(key)`.
    #[inline(always)]
    pub(crate) fn hash_str(&self, key: &str) -> u64 {
        let bytes: &[u8] = key.as_bytes();
        let len: usize = bytes.len();
        let seed: u64 = self.get_seed();
        if len > 16 {
            let mut hasher: FastHasher = FastHasher::new(seed);
            hasher.write_long(bytes);
            return hasher.get_state() ^ 0xff;
        }
        let ptr: *const u8 = bytes.as_ptr();
        let (a, b): (u64, u64) = if len >= WORD_BYTES {
            let w0: u64 = u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() });
            let w1: u64 =
                u64::from_le(unsafe { ptr.add(len - WORD_BYTES).cast::<u64>().read_unaligned() });
            (w0, w1.rotate_left(32))
        } else if len >= 4 {
            let lo: u64 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64;
            let hi: u64 =
                u32::from_le(unsafe { ptr.add(len - 4).cast::<u32>().read_unaligned() }) as u64;
            (lo, hi)
        } else if len > 0 {
            let packed: u64 = ((unsafe { *ptr } as u64) << 16)
                | ((unsafe { *ptr.add(len >> 1) } as u64) << 8)
                | (unsafe { *ptr.add(len - 1) } as u64);
            (packed, 0)
        } else {
            (0, 0)
        };
        FastHasher::wymix(a ^ MIX_PRIME_A ^ (len as u64), b ^ seed) ^ 0xff
    }
}

/// Implements `BuildHasher` for `FastBuildHasher`.
impl BuildHasher for FastBuildHasher {
    type Hasher = FastHasher;

    /// Instantiates a fresh `FastHasher` seeded from this builder.
    ///
    /// # Returns
    ///
    /// - `Self::Hasher` - Newly seeded `FastHasher`.
    #[inline(always)]
    fn build_hasher(&self) -> Self::Hasher {
        FastHasher::new(self.get_seed())
    }
}

/// Implements `Hasher` for `FastHasher`.
impl Hasher for FastHasher {
    /// Finalizes and returns the avalanched 64-bit hash digest.
    ///
    /// # Returns
    ///
    /// - `u64` - Final 64-bit hash digest.
    #[inline(always)]
    fn finish(&self) -> u64 {
        self.get_state()
    }

    /// Feeds an arbitrary byte slice into the hasher using 128-bit folded WyHash mixing.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice.
    #[inline(always)]
    fn write(&mut self, bytes: &[u8]) {
        let len: usize = bytes.len();
        if len > 16 {
            self.write_long(bytes);
            return;
        }
        let state: u64 = self.get_state();
        let ptr: *const u8 = bytes.as_ptr();
        let (a, b): (u64, u64) = if len >= WORD_BYTES {
            let w0: u64 = u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() });
            let w1: u64 =
                u64::from_le(unsafe { ptr.add(len - WORD_BYTES).cast::<u64>().read_unaligned() });
            (w0, w1.rotate_left(32))
        } else if len >= 4 {
            let lo: u64 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64;
            let hi: u64 =
                u32::from_le(unsafe { ptr.add(len - 4).cast::<u32>().read_unaligned() }) as u64;
            (lo, hi)
        } else if len > 0 {
            let packed: u64 = ((unsafe { *ptr } as u64) << 16)
                | ((unsafe { *ptr.add(len >> 1) } as u64) << 8)
                | (unsafe { *ptr.add(len - 1) } as u64);
            (packed, 0)
        } else {
            (0, 0)
        };
        self.set_state(Self::wymix(a ^ MIX_PRIME_A ^ (len as u64), b ^ state));
    }

    /// Mixes a `u8` directly into the hash state (`str::hash` delimiter fast path) in a single XOR.
    ///
    /// # Arguments
    ///
    /// - `u8` - Byte value to hash.
    #[inline(always)]
    fn write_u8(&mut self, value: u8) {
        self.set_state(self.get_state() ^ (value as u64));
    }

    /// Mixes a `u16` directly into the hash state.
    ///
    /// # Arguments
    ///
    /// - `u16` - 16-bit integer to hash.
    #[inline(always)]
    fn write_u16(&mut self, value: u16) {
        self.write_u64(value as u64);
    }

    /// Mixes a `u32` directly into the hash state.
    ///
    /// # Arguments
    ///
    /// - `u32` - 32-bit integer to hash.
    #[inline(always)]
    fn write_u32(&mut self, value: u32) {
        self.write_u64(value as u64);
    }

    /// Mixes a `u64` directly into the hash state.
    ///
    /// # Arguments
    ///
    /// - `u64` - 64-bit integer to hash.
    #[inline(always)]
    fn write_u64(&mut self, value: u64) {
        self.set_state(Self::wymix(
            self.get_state().rotate_left(MIX_ROTATE_BITS) ^ value,
            MIX_PRIME_A,
        ));
    }

    /// Mixes a `u128` directly into the hash state.
    ///
    /// # Arguments
    ///
    /// - `u128` - 128-bit integer to hash.
    #[inline(always)]
    fn write_u128(&mut self, value: u128) {
        self.set_state(Self::wymix(
            (value as u64) ^ MIX_PRIME_A,
            ((value >> 64) as u64) ^ self.get_state(),
        ));
    }

    /// Mixes a `usize` directly into the hash state.
    ///
    /// # Arguments
    ///
    /// - `usize` - Pointer-sized integer to hash.
    #[inline(always)]
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }
}
