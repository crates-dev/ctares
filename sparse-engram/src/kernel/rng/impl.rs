use super::*;

/// Default seed construction for [`SeededRng`].
impl Default for SeededRng {
    /// Creates a generator initialized with [`DEFAULT_SEED`].
    #[inline(always)]
    fn default() -> Self {
        Self::from_seed(DEFAULT_SEED)
    }
}

/// Deterministic sampling and hashing methods for [`SeededRng`].
impl SeededRng {
    /// Creates a generator from an explicit 64-bit seed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial 64-bit SplitMix64 state.
    #[inline(always)]
    #[must_use]
    pub fn from_seed(seed: u64) -> Self {
        Self::new(seed)
    }

    /// Applies the SplitMix64 Stafford variant 13 bit-mixing finalizer.
    ///
    /// # Arguments
    ///
    /// - `u64` - Raw 64-bit input integer.
    ///
    /// # Returns
    ///
    /// - `u64` - Avalanched 64-bit output integer.
    #[inline(always)]
    #[must_use]
    pub fn mix64(value: u64) -> u64 {
        let step_a: u64 = (value ^ (value >> HASH_SHIFT_A)).wrapping_mul(SPLITMIX_MUL_A);
        let step_b: u64 = (step_a ^ (step_a >> HASH_SHIFT_B)).wrapping_mul(SPLITMIX_MUL_B);
        step_b ^ (step_b >> HASH_SHIFT_C)
    }

    /// Hashes a byte slice with a seeded FNV-1a-64 pass followed by SplitMix64 mixing.
    ///
    /// # Arguments
    ///
    /// - `u64` - Domain-separation seed.
    /// - `&[u8]` - Input byte slice to hash.
    ///
    /// # Returns
    ///
    /// - `u64` - Deterministic 64-bit hash digest.
    #[inline(always)]
    #[must_use]
    pub fn hash_bytes(seed: u64, bytes: &[u8]) -> u64 {
        let mut hash: u64 = FNV_OFFSET_BASIS ^ Self::mix64(seed);
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        Self::mix64(hash)
    }

    /// Hashes a UTF-8 string slice with a seeded FNV-1a-64 pass followed by SplitMix64 mixing.
    ///
    /// # Arguments
    ///
    /// - `u64` - Domain-separation seed.
    /// - `&str` - Input string slice to hash.
    ///
    /// # Returns
    ///
    /// - `u64` - Deterministic 64-bit hash digest.
    #[inline(always)]
    #[must_use]
    pub fn hash_str(seed: u64, text: &str) -> u64 {
        Self::hash_bytes(seed, text.as_bytes())
    }

    /// Advances the generator and returns the next 64-bit unsigned integer.
    ///
    /// # Returns
    ///
    /// - `u64` - Next pseudorandom 64-bit value.
    #[inline(always)]
    #[must_use]
    pub fn next_u64(&mut self) -> u64 {
        let next_state: u64 = self.get_state().wrapping_add(SPLITMIX_GAMMA);
        self.set_state(next_state);
        Self::mix64(next_state)
    }

    /// Advances the generator and returns the upper 32 bits of the next 64-bit value.
    ///
    /// # Returns
    ///
    /// - `u32` - Next pseudorandom 32-bit value.
    #[inline(always)]
    #[must_use]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> HIGH_WORD_SHIFT) as u32
    }

    /// Returns a uniformly sampled integer in `0..bound`, or `0` when `bound == 0`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Exclusive upper bound.
    ///
    /// # Returns
    ///
    /// - `u64` - Unbiased pseudorandom integer strictly less than `bound`, or `0`.
    #[inline(always)]
    #[must_use]
    pub fn next_range(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        let threshold: u64 = bound.wrapping_neg() % bound;
        loop {
            let sample: u64 = self.next_u64();
            if sample >= threshold {
                return sample % bound;
            }
        }
    }
}
