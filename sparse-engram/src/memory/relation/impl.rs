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
    pub(crate) const fn to_tag(self) -> u8 {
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
    /// - `Result<Self, EngramError>` - Decoded variant or [`EngramError::CorruptData`].
    #[inline(always)]
    pub(crate) fn from_tag(tag: u8) -> Result<Self, EngramError> {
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
    ///
    /// # Returns
    ///
    /// - `Self` - Weaker of `self` and `other`.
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

/// Safe optional-SDR accessors for [`FactInput`].
impl FactInput {
    /// Returns a borrowed reference to the optional subject SDR.
    ///
    /// # Returns
    ///
    /// - `Option<&Sdr>` - Borrowed subject SDR, or `None` when absent.
    #[inline(always)]
    #[must_use]
    pub fn get_subject_sdr(&self) -> Option<&Sdr> {
        self.subject_sdr.as_ref()
    }

    /// Returns a borrowed reference to the optional object SDR.
    ///
    /// # Returns
    ///
    /// - `Option<&Sdr>` - Borrowed object SDR, or `None` when absent.
    #[inline(always)]
    #[must_use]
    pub fn get_object_sdr(&self) -> Option<&Sdr> {
        self.object_sdr.as_ref()
    }
}

/// Compares two [`SparseBundle`] instances by canonical accumulator counts and entry count.
impl PartialEq for SparseBundle {
    /// Returns `true` when both bundles hold identical counts and entry counts, ignoring cached sums.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other sparse bundle to compare against.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether canonical bundle state matches.
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        (self.get_counts(), self.get_entry_count()) == (other.get_counts(), other.get_entry_count())
    }
}

/// Superposition, scoring, and unbinding operations for [`SparseBundle`].
impl SparseBundle {
    /// Creates an empty sparse bundle accumulator for SDRs of the given width.
    ///
    /// # Arguments
    ///
    /// - `u16` - Fixed SDR width `N`.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty uncached sparse bundle.
    #[inline(always)]
    #[must_use]
    pub fn with_width(width: u16) -> Self {
        Self {
            counts: vec![0; usize::from(width)],
            entry_count: 0,
            block_size: 0,
            block_pos_sums: Vec::new(),
        }
    }

    /// Creates an empty sparse bundle with cached per-block positive sums for validated block geometry.
    ///
    /// # Arguments
    ///
    /// - `u16` - Fixed SDR width `N` divisible by `block_size`.
    /// - `u16` - Non-zero sparse block-code block size `L`.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty geometry-cached sparse bundle.
    #[inline(always)]
    #[must_use]
    pub(crate) fn with_geometry(width: u16, block_size: u16) -> Self {
        let blocks: usize = usize::from(width / block_size);
        Self {
            counts: vec![0; usize::from(width)],
            entry_count: 0,
            block_size,
            block_pos_sums: vec![0; blocks],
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
        let (counts, block_sums, block_len): (&mut [i16], &mut [i32], usize) =
            self.get_mut_storage();
        for &bit in bound.get_bits() {
            Self::adjust_slot(counts, block_sums, block_len, usize::from(bit), 1);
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
        let (counts, block_sums, block_len): (&mut [i16], &mut [i32], usize) =
            self.get_mut_storage();
        for &bit in bound.get_bits() {
            Self::adjust_slot(counts, block_sums, block_len, usize::from(bit), -1);
        }
        let entries: &mut u32 = self.get_mut_entry_count();
        *entries = entries.saturating_sub(1);
    }

    /// Superposes `subject ⊗ π_1(object)` directly without temporary SDR allocations when canonical.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Subject SDR matching bundle width.
    /// - `&Sdr` - Object SDR matching bundle width.
    /// - `u16` - Non-zero sparse block-code block size `L` dividing bundle width.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bound bit was applied and `entry_count` incremented.
    #[inline(always)]
    pub(crate) fn add_bound_pair(&mut self, subject: &Sdr, object: &Sdr, block_size: u16) -> bool {
        self.apply_bound_pair(subject, object, block_size, true)
    }

    /// Subtracts `subject ⊗ π_1(object)` directly without temporary SDR allocations when canonical.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Subject SDR matching bundle width.
    /// - `&Sdr` - Object SDR matching bundle width.
    /// - `u16` - Non-zero sparse block-code block size `L` dividing bundle width.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bound bit was subtracted and `entry_count` decremented.
    #[inline(always)]
    pub(crate) fn remove_bound_pair(
        &mut self,
        subject: &Sdr,
        object: &Sdr,
        block_size: u16,
    ) -> bool {
        self.apply_bound_pair(subject, object, block_size, false)
    }

    /// Scores how strongly `candidate_bound` exceeds the expected binomial chance baseline in basis points.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Candidate bound SDR (for relations, `subject.bind(&object.permute_blocks(1, block_size), block_size)`).
    /// - `u16` - Sparse block-code block size `L` used for saturation-aware block baselines.
    ///
    /// # Returns
    ///
    /// - `u16` - Chance-normalized support score in basis points (`0..=10_000`).
    #[must_use]
    pub fn score_bound_bps(&self, candidate_bound: &Sdr, block_size: u16) -> u16 {
        let counts: &[i16] = self.get_counts().as_slice();
        let width: usize = counts.len();
        let entries: u32 = self.get_entry_count();
        if entries == 0
            || candidate_bound.is_empty()
            || usize::from(candidate_bound.get_width()) != width
        {
            return 0;
        }
        let block_len: usize = usize::from(block_size);
        let valid_blocks: bool = block_len > 1 && width.is_multiple_of(block_len);
        let use_baseline: bool = valid_blocks && entries > u32::from(block_size);
        let use_cache: bool = use_baseline && self.get_block_size() == block_size;
        let block_sums: &[i32] = self.get_block_pos_sums().as_slice();
        let mut hits: u64 = 0;
        for &bit in candidate_bound.get_bits() {
            let idx: usize = usize::from(bit);
            let value: i16 = counts[idx];
            if value <= 0 {
                continue;
            }
            if use_baseline {
                let block_sum: i64 = if use_cache {
                    i64::from(block_sums[idx / block_len])
                } else {
                    let start: usize = (idx / block_len) * block_len;
                    let end: usize = start + block_len;
                    counts[start..end]
                        .iter()
                        .map(|c: &i16| i64::from((*c).max(0)))
                        .sum()
                };
                if i64::from(value) * (block_len as i64) > block_sum {
                    hits += 1;
                }
            } else {
                hits += 1;
            }
        }
        let denom: u128 = candidate_bound.len() as u128;
        if !valid_blocks {
            return ((u128::from(hits) * u128::from(BPS_SCALE)) / denom) as u16;
        }
        let q_zero: u128 = Self::chance_non_hit_prob(entries, u64::from(block_size), use_baseline);
        let miss_prob: u128 = ((denom - u128::from(hits)) * BUNDLE_PROB_SCALE) / denom;
        if q_zero <= miss_prob {
            return 0;
        }
        (((q_zero - miss_prob) * u128::from(BPS_SCALE)) / q_zero) as u16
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
        let counts: &[i16] = self.get_counts().as_slice();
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
        size_of::<Self>()
            + self.get_counts().capacity() * size_of::<i16>()
            + self.get_block_pos_sums().capacity() * size_of::<i32>()
    }

    /// Returns disjoint mutable slices for `counts` and `block_pos_sums` alongside cached `block_size`.
    ///
    /// # Returns
    ///
    /// - `(&mut [i16], &mut [i32], usize)` - Mutable counts, positive block sums, and cached block length.
    #[inline(always)]
    fn get_mut_storage(&mut self) -> (&mut [i16], &mut [i32], usize) {
        (
            self.counts.as_mut_slice(),
            self.block_pos_sums.as_mut_slice(),
            usize::from(self.block_size),
        )
    }

    /// Applies `delta` (`+1` or `-1`) to slot `idx` and keeps `block_sums` synchronized when cached.
    ///
    /// # Arguments
    ///
    /// - `&mut [i16]` - Per-bit count buffer.
    /// - `&mut [i32]` - Optional per-block positive-sum cache.
    /// - `usize` - Cached block length (`0` when uncached).
    /// - `usize` - Bit slot index.
    /// - `i16` - Signed unit delta (`1` or `-1`).
    #[inline(always)]
    fn adjust_slot(
        counts: &mut [i16],
        block_sums: &mut [i32],
        block_len: usize,
        idx: usize,
        delta: i16,
    ) {
        let prev: i16 = counts[idx];
        let next: i16 = prev.saturating_add(delta);
        counts[idx] = next;
        if let Some(block_idx) = idx.checked_div(block_len) {
            let diff: i32 = i32::from(next.max(0)) - i32::from(prev.max(0));
            let bucket: &mut i32 = &mut block_sums[block_idx];
            *bucket = bucket.saturating_add(diff);
        }
    }

    /// Returns `true` when any block contains more than one active bit in sorted `bits`.
    ///
    /// # Arguments
    ///
    /// - `&[u16]` - Strictly ascending active bit indices.
    /// - `u16` - Non-zero block size `L`.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether a duplicate block exists.
    #[inline(always)]
    fn has_multi_bit_block(bits: &[u16], block_size: u16) -> bool {
        bits.windows(2)
            .any(|pair: &[u16]| pair[0] / block_size == pair[1] / block_size)
    }

    /// Adds or subtracts `subject ⊗ π_1(object)` in place, falling back to `Sdr::bind` for multi-bit blocks.
    ///
    /// # Arguments
    ///
    /// - `&Sdr` - Subject SDR matching bundle width.
    /// - `&Sdr` - Object SDR matching bundle width.
    /// - `u16` - Non-zero block size `L` dividing bundle width.
    /// - `bool` - `true` to add, `false` to subtract.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bound bit was applied.
    fn apply_bound_pair(
        &mut self,
        subject: &Sdr,
        object: &Sdr,
        block_size: u16,
        add: bool,
    ) -> bool {
        let s_bits: &[u16] = subject.get_bits().as_slice();
        let o_bits: &[u16] = object.get_bits().as_slice();
        if Self::has_multi_bit_block(s_bits, block_size)
            || Self::has_multi_bit_block(o_bits, block_size)
        {
            let bound: Sdr = subject.bind(&object.permute_blocks(1, block_size), block_size);
            if bound.is_empty() {
                return false;
            }
            if add {
                self.add(&bound);
            } else {
                self.remove(&bound);
            }
            return true;
        }
        let width: u16 = self.get_counts().len() as u16;
        let last_start: u16 = width - block_size;
        let split: usize = o_bits.partition_point(|bit: &u16| *bit < last_start);
        let o_len: usize = o_bits.len();
        let delta: i16 = if add { 1 } else { -1 };
        let (counts, block_sums, block_len): (&mut [i16], &mut [i32], usize) =
            self.get_mut_storage();
        let mut s_idx: usize = 0;
        let mut o_pos: usize = 0;
        let mut applied: bool = false;
        while s_idx < s_bits.len() && o_pos < o_len {
            let s_bit: u16 = s_bits[s_idx];
            let s_block: u16 = s_bit / block_size;
            let raw_idx: usize = if split + o_pos < o_len {
                split + o_pos
            } else {
                split + o_pos - o_len
            };
            let o_bit: u16 = o_bits[raw_idx];
            let o_block: u16 = if raw_idx >= split {
                0
            } else {
                (o_bit / block_size) + 1
            };
            if s_block < o_block {
                s_idx += 1;
            } else if s_block > o_block {
                o_pos += 1;
            } else {
                let s_off: u16 = s_bit - s_block * block_size;
                let o_off: u16 = o_bit % block_size;
                let sum: u16 = s_off + o_off;
                let combined: u16 = if sum >= block_size {
                    sum - block_size
                } else {
                    sum
                };
                let target: usize = usize::from(s_block * block_size + combined);
                Self::adjust_slot(counts, block_sums, block_len, target, delta);
                applied = true;
                s_idx += 1;
                o_pos += 1;
            }
        }
        if applied {
            let entries: &mut u32 = self.get_mut_entry_count();
            if add {
                *entries = entries.saturating_add(1);
            } else {
                *entries = entries.saturating_sub(1);
            }
        }
        applied
    }

    /// Computes `P(X <= threshold)` in `10^18` fixed-point for `X ~ Binomial(entries, 1 / block_size)`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Number of superposed bundle entries `n >= 1`.
    /// - `u64` - Block size `L >= 2`.
    /// - `bool` - When `true`, sums up to `floor(n / L)`; otherwise returns `P(X == 0)`.
    ///
    /// # Returns
    ///
    /// - `u128` - Non-hit probability `q_0` scaled by [`BUNDLE_PROB_SCALE`] (`1..=BUNDLE_PROB_SCALE`).
    fn chance_non_hit_prob(entries: u32, block_size: u64, use_baseline: bool) -> u128 {
        let mut base: u128 =
            (u128::from(block_size - 1) * BUNDLE_PROB_SCALE) / u128::from(block_size);
        let mut acc: u128 = BUNDLE_PROB_SCALE;
        let mut exp: u32 = entries;
        while exp > 0 {
            if (exp & 1) == 1 {
                acc = (acc * base) / BUNDLE_PROB_SCALE;
            }
            exp >>= 1;
            if exp > 0 {
                base = (base * base) / BUNDLE_PROB_SCALE;
            }
        }
        if !use_baseline {
            return acc;
        }
        if acc == 0 {
            return BUNDLE_HALF_PROB;
        }
        let k: u64 = u64::from(entries) / block_size;
        let l_minus_1: u128 = u128::from(block_size - 1);
        let n_u: u128 = u128::from(entries);
        let mut term: u128 = acc;
        let mut cdf: u128 = acc;
        for j in 0..k {
            let j_u: u128 = u128::from(j);
            term = (term * (n_u - j_u)) / ((j_u + 1) * l_minus_1);
            cdf = cdf.saturating_add(term);
        }
        cdf.min(BUNDLE_PROB_SCALE)
    }
}
