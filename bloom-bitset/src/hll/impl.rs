use super::*;

/// Default construction for [`HyperLogLog`].
impl Default for HyperLogLog {
    /// Creates a [`HyperLogLog`] with [`HLL_DEFAULT_PRECISION`] (`p = 14`).
    ///
    /// # Returns
    ///
    /// - `Self` - Empty HyperLogLog estimator.
    fn default() -> Self {
        Self::new(HLL_DEFAULT_PRECISION)
    }
}

/// Core cardinality estimation and merge operations for [`HyperLogLog`].
impl HyperLogLog {
    /// Creates a new [`HyperLogLog`] with precision `p` clamped to `4..=16`.
    ///
    /// # Arguments
    ///
    /// - `u8` - Precision parameter `p` (`m = 2^p` registers).
    ///
    /// # Returns
    ///
    /// - `Self` - Empty HyperLogLog estimator.
    pub fn new(precision: u8) -> Self {
        let p: u8 = precision.clamp(HLL_MIN_PRECISION, HLL_MAX_PRECISION);
        let m: usize = 1usize << p;
        Self {
            precision: p,
            registers: vec![0u8; m],
        }
    }

    /// Returns the configured precision `p`.
    ///
    /// # Returns
    ///
    /// - `u8` - Precision in `4..=16`.
    #[inline(always)]
    pub fn precision(&self) -> u8 {
        let Self { precision, .. } = self;
        *precision
    }

    /// Returns the number of registers (`2^p`).
    ///
    /// # Returns
    ///
    /// - `usize` - Register count.
    #[inline(always)]
    pub fn register_len(&self) -> usize {
        let Self { registers, .. } = self;
        registers.len()
    }

    /// Inserts `item` into the cardinality estimator.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Element bytes to observe.
    #[inline]
    pub fn insert(&mut self, item: &[u8]) {
        let h: u64 = hash_one(item);
        let Self {
            precision,
            registers,
        } = self;
        let p: u32 = u32::from(*precision);
        let idx: usize = (h >> (64 - p)) as usize;
        let shifted: u64 = (h << p) | (1u64 << (p - 1));
        let rank: u8 = (shifted.leading_zeros() + 1) as u8;
        let slot: &mut u8 = unsafe { registers.get_unchecked_mut(idx) };
        if rank > *slot {
            *slot = rank;
        }
    }

    /// Merges another [`HyperLogLog`] of identical precision into `self` (register-wise max).
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other HyperLogLog estimator.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if merged, `false` if precisions differed.
    pub fn merge(&mut self, other: &Self) -> bool {
        let Self {
            precision,
            registers,
        } = self;
        let Self {
            precision: other_p,
            registers: other_regs,
        } = other;
        if *precision != *other_p {
            return false;
        }
        for (dst, &src) in registers.iter_mut().zip(other_regs.iter()) {
            *dst = (*dst).max(src);
        }
        true
    }

    /// Returns a borrowed slice of the raw HyperLogLog register array (`len == 2^precision`).
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Raw register values.
    #[inline(always)]
    pub fn as_registers(&self) -> &[u8] {
        let Self { registers, .. } = self;
        registers.as_slice()
    }

    /// Reconstructs a [`HyperLogLog`] from a validated `precision` and raw `registers` slice.
    ///
    /// # Arguments
    ///
    /// - `u8` - Precision parameter `p` in `4..=16`.
    /// - `&[u8]` - Register slice whose length must equal `1 << p`.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - Reconstructed estimator, or `None` when precision or length is invalid.
    pub fn from_registers(precision: u8, registers: &[u8]) -> Option<Self> {
        if !(HLL_MIN_PRECISION..=HLL_MAX_PRECISION).contains(&precision) {
            return None;
        }
        let expected_len: usize = 1usize << precision;
        if registers.len() != expected_len {
            return None;
        }
        Some(Self {
            precision,
            registers: registers.to_vec(),
        })
    }

    /// Resets all registers to zero.
    pub fn clear(&mut self) {
        let Self { registers, .. } = self;
        registers.fill(0);
    }

    /// Estimates the number of distinct elements inserted so far using Flajolet et al. bias correction.
    ///
    /// # Returns
    ///
    /// - `f64` - Estimated distinct cardinality.
    pub fn estimate(&self) -> f64 {
        let Self { registers, .. } = self;
        let m: usize = registers.len();
        let mf: f64 = m as f64;
        let alpha: f64 = match m {
            16 => 0.673,
            32 => 0.697,
            64 => 0.709,
            _ => 0.7213 / (1.0 + 1.079 / mf),
        };
        let mut hist: [u32; 65] = [0u32; 65];
        for &reg in registers {
            let bucket: usize = (reg as usize).min(64);
            unsafe {
                *hist.get_unchecked_mut(bucket) += 1;
            }
        }
        let zeros: usize = hist[0] as usize;
        let mut sum: f64 = 0.0;
        for (i, &count) in hist.iter().enumerate() {
            sum += (count as f64) * HLL_POW2_NEG[i];
        }
        let raw: f64 = alpha * mf * mf / sum;
        if raw <= 2.5 * mf && zeros > 0 {
            mf * (mf / (zeros as f64)).ln()
        } else {
            raw
        }
    }
}
