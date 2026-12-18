use super::*;

/// Canonical wire-tag encoding and upgrade precedence for [`FactStatus`].
impl FactStatus {
    /// Returns the canonical wire tag (`0..=2`) for this status variant.
    ///
    /// # Returns
    ///
    /// - `u8` - Variant tag (`0` observed, `1` consolidated, `2` hypothesis).
    #[inline(always)]
    #[must_use]
    pub fn to_tag(&self) -> u8 {
        match self {
            Self::Observed => TAG_OBSERVED,
            Self::Consolidated => TAG_CONSOLIDATED,
            Self::Hypothesis => TAG_HYPOTHESIS,
        }
    }

    /// Decodes a canonical wire tag (`0..=2`) into a [`FactStatus`].
    ///
    /// # Arguments
    ///
    /// - `u8` - Encoded status tag byte.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Decoded variant or [`EngramError::CorruptData`].
    #[inline(always)]
    pub fn from_tag(tag: u8) -> EngramResult<Self> {
        match tag {
            TAG_OBSERVED => Ok(Self::Observed),
            TAG_CONSOLIDATED => Ok(Self::Consolidated),
            TAG_HYPOTHESIS => Ok(Self::Hypothesis),
            _ => Err(EngramError::CorruptData(
                ERR_INVALID_FACT_STATUS.to_string(),
            )),
        }
    }

    /// Returns the epistemic precedence rank (`Hypothesis < Observed < Consolidated`).
    ///
    /// # Returns
    ///
    /// - `u8` - Ordering rank used when upgrading or combining statuses.
    #[inline(always)]
    #[must_use]
    pub(crate) fn priority_rank(&self) -> u8 {
        match self {
            Self::Hypothesis => RANK_HYPOTHESIS,
            Self::Observed => RANK_OBSERVED,
            Self::Consolidated => RANK_CONSOLIDATED,
        }
    }

    /// Returns the weaker epistemic status between `self` and `other` along a derivation path.
    ///
    /// # Arguments
    ///
    /// - `Self` - Companion status to combine with.
    #[inline(always)]
    #[must_use]
    pub(crate) fn combine_path(&self, other: Self) -> Self {
        if self.priority_rank() <= other.priority_rank() {
            *self
        } else {
            other
        }
    }
}

/// Superposition, scoring, and unbinding operations for [`SparseBundle`].
impl SparseBundle {
    /// Creates an empty sparse bundle accumulator for SDRs of the given width.
    ///
    /// # Arguments
    ///
    /// - `u16` - Fixed SDR width `N`.
    #[inline(always)]
    #[must_use]
    pub fn with_width(width: u16) -> Self {
        Self {
            counts: vec![0; usize::from(width)],
            entry_count: 0,
        }
    }

    /// Superposes a bound SDR into the bundle using saturating addition; ignores mismatched widths.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Bound sparse representation to add.
    pub fn add(&mut self, bound: &Sdr) {
        if usize::from(bound.get_width()) != self.get_counts().len() {
            return;
        }
        let counts: &mut Vec<i16> = self.get_mut_counts();
        for &bit in bound.get_bits() {
            let slot: &mut i16 = &mut counts[usize::from(bit)];
            *slot = slot.saturating_add(1);
        }
        let entries: &mut u32 = self.get_mut_entry_count();
        *entries = entries.saturating_add(1);
    }

    /// Removes a previously added bound SDR using saturating subtraction; ignores mismatched widths.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Bound sparse representation to subtract.
    pub fn remove(&mut self, bound: &Sdr) {
        if usize::from(bound.get_width()) != self.get_counts().len() || self.get_entry_count() == 0
        {
            return;
        }
        let counts: &mut Vec<i16> = self.get_mut_counts();
        for &bit in bound.get_bits() {
            let slot: &mut i16 = &mut counts[usize::from(bit)];
            *slot = slot.saturating_sub(1);
        }
        let entries: &mut u32 = self.get_mut_entry_count();
        *entries = entries.saturating_sub(1);
    }

    /// Scores how strongly `candidate_bound` is supported by this bundle in basis points.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Candidate bound SDR (for relations, `subject.bind(&object.permute_blocks(1, block_size), block_size)`).
    /// - `u16` - Sparse block-code block size `L` used for saturation-aware block baselines.
    ///
    /// # Returns
    ///
    /// - `u16` - Support score in basis points (`0..=10_000`).
    #[must_use]
    pub fn score_bound_bps(&self, candidate_bound: &Sdr, block_size: u16) -> u16 {
        let counts: &Vec<i16> = self.get_counts();
        let width: usize = counts.len();
        let entries: u32 = self.get_entry_count();
        if entries == 0
            || candidate_bound.is_empty()
            || usize::from(candidate_bound.get_width()) != width
        {
            return 0;
        }
        let block_len: usize = usize::from(block_size);
        let use_baseline: bool =
            block_len > 0 && width.is_multiple_of(block_len) && entries > u32::from(block_size);
        let mut hits: u64 = 0;
        for &bit in candidate_bound.get_bits() {
            let idx: usize = usize::from(bit);
            let value: i16 = counts.get(idx).copied().unwrap_or(0);
            if value <= 0 {
                continue;
            }
            if use_baseline {
                let start: usize = (idx / block_len) * block_len;
                let end: usize = start + block_len;
                let block_sum: i64 = counts[start..end]
                    .iter()
                    .map(|c: &i16| i64::from((*c).max(0)))
                    .sum();
                if i64::from(value) * (block_len as i64) > block_sum {
                    hits += 1;
                }
            } else {
                hits += 1;
            }
        }
        let denom: u64 = (candidate_bound.len() as u64).max(1);
        ((hits * u64::from(BPS_SCALE)) / denom).min(u64::from(BPS_SCALE)) as u16
    }

    /// Extracts positive per-block peak offsets from the bundle and unbinds them against `key`.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Key SDR to unbind against the bundle peaks.
    /// - `u16` - Sparse block-code block size `L`.
    ///
    /// # Returns
    ///
    /// - `Sdr` - Unbound candidate SDR, or empty SDR on invalid geometry or mismatched width.
    #[must_use]
    pub fn unbind_to_sdr(&self, key: &Sdr, block_size: u16) -> Sdr {
        let counts: &Vec<i16> = self.get_counts();
        let width: u16 = counts.len() as u16;
        if width == 0
            || block_size == 0
            || !width.is_multiple_of(block_size)
            || key.get_width() != width
            || self.get_entry_count() == 0
        {
            return Sdr::empty(key.get_width());
        }
        let num_blocks: usize = usize::from(width / block_size);
        let block_len: usize = usize::from(block_size);
        let mut peak_bits: Vec<u16> = Vec::with_capacity(num_blocks);
        for block_idx in 0..num_blocks {
            let start: usize = block_idx * block_len;
            let end: usize = start + block_len;
            let slice: &[i16] = &counts[start..end];
            let mut max_val: i16 = 0;
            for &val in slice {
                if val > max_val {
                    max_val = val;
                }
            }
            if max_val > 0 {
                for (offset, &val) in slice.iter().enumerate() {
                    if val == max_val {
                        peak_bits.push((start + offset) as u16);
                    }
                }
            }
        }
        let peak_sdr: Sdr = Sdr::from_bits(width, peak_bits).unwrap_or_else(|_| Sdr::empty(width));
        peak_sdr.unbind(key, block_size)
    }

    /// Returns the number of currently superposed entries in this bundle.
    ///
    /// # Returns
    ///
    /// - `u32` - Active entry count.
    #[inline(always)]
    #[must_use]
    pub fn entry_count(&self) -> u32 {
        self.get_entry_count()
    }

    /// Counts how many bit positions currently hold a non-zero accumulator value.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of non-zero bit slots.
    #[inline(always)]
    #[must_use]
    pub fn nonzero_count(&self) -> usize {
        self.get_counts().iter().filter(|c: &&i16| **c != 0).count()
    }

    /// Estimates the resident heap and stack memory footprint of this bundle in bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate allocated memory size in bytes.
    #[inline(always)]
    #[must_use]
    pub fn estimated_ram_bytes(&self) -> usize {
        size_of::<Self>() + self.get_counts().capacity() * size_of::<i16>()
    }
}
