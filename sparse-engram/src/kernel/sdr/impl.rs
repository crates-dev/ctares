use super::*;

/// Construction, set algebra, similarity, and invertible sparse block-code operations for [`Sdr`].
impl Sdr {
    /// Creates an empty SDR with the specified width and no active bits.
    ///
    /// # Arguments
    ///
    /// - `u16` - Total SDR width `N`.
    #[inline(always)]
    #[must_use]
    pub fn empty(width: u16) -> Self {
        Self {
            width,
            bits: Vec::new(),
        }
    }

    /// Creates an SDR from a vector that is already strictly ascending, unique, and in bounds.
    ///
    /// # Arguments
    ///
    /// - `u16` - Total SDR width `N`.
    /// - `Vec<u16>` - Candidate active bit indices.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Validated SDR or range/ordering error.
    pub fn from_bits(width: u16, bits: Vec<u16>) -> EngramResult<Self> {
        let mut previous: Option<u16> = None;
        for &bit in &bits {
            if bit >= width {
                return Err(EngramError::BitOutOfRange { bit, width });
            }
            if let Some(prev) = previous
                && bit <= prev
            {
                return Err(EngramError::UnsortedOrDuplicateBits);
            }
            previous = Some(bit);
        }
        Ok(Self { width, bits })
    }

    /// Creates an SDR from arbitrary bit indices by validating bounds, sorting, and deduplicating.
    ///
    /// # Arguments
    ///
    /// - `u16` - Total SDR width `N`.
    /// - `Vec<u16>` - Unsorted candidate active bit indices.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Canonicalized SDR or out-of-range error.
    pub fn from_unsorted(width: u16, mut bits: Vec<u16>) -> EngramResult<Self> {
        for &bit in &bits {
            if bit >= width {
                return Err(EngramError::BitOutOfRange { bit, width });
            }
        }
        bits.sort_unstable();
        bits.dedup();
        Ok(Self { width, bits })
    }

    /// Samples a deterministic full sparse block code with one active bit per block.
    ///
    /// # Arguments
    ///
    /// - `u16` - Total SDR width `N` (must be `1..=MAX_SDR_WIDTH` and divisible by `block_size`).
    /// - `u16` - Block size `L` (must be non-zero).
    /// - `&mut SeededRng` - Deterministic pseudorandom generator.
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Sampled sparse block code or configuration error.
    pub fn random_block_code(
        width: u16,
        block_size: u16,
        rng: &mut SeededRng,
    ) -> EngramResult<Self> {
        if width == 0
            || block_size == 0
            || width > MAX_SDR_WIDTH
            || !width.is_multiple_of(block_size)
        {
            return Err(EngramError::InvalidConfig(
                ERR_INVALID_BLOCK_GEOMETRY.to_string(),
            ));
        }
        let num_blocks: u16 = width / block_size;
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(num_blocks));
        for block_idx in 0..num_blocks {
            let offset: u16 = rng.next_range(u64::from(block_size)) as u16;
            bits.push(block_idx * block_size + offset);
        }
        Ok(Self { width, bits })
    }

    /// Returns the number of active bits in this SDR.
    ///
    /// # Returns
    ///
    /// - `usize` - Active bit count.
    #[inline(always)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.get_bits().len()
    }

    /// Returns `true` when this SDR contains zero active bits.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the active bit list is empty.
    #[inline(always)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.get_bits().is_empty()
    }

    /// Checks whether a specific bit index is active in this SDR.
    ///
    /// # Arguments
    ///
    /// - `u16` - Zero-based bit index to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `bit` is present.
    #[inline(always)]
    #[must_use]
    pub fn contains(&self, bit: u16) -> bool {
        self.get_bits().binary_search(&bit).is_ok()
    }

    /// Counts shared active bits using a linear two-pointer merge; returns `0` on width mismatch.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other SDR to compare against.
    ///
    /// # Returns
    ///
    /// - `u32` - Number of shared active bits.
    #[must_use]
    pub fn overlap(&self, other: &Self) -> u32 {
        if self.get_width() != other.get_width() {
            return 0;
        }
        let left: &[u16] = self.get_bits().as_slice();
        let right: &[u16] = other.get_bits().as_slice();
        let mut i: usize = 0;
        let mut j: usize = 0;
        let mut count: u32 = 0;
        while i < left.len() && j < right.len() {
            let a: u16 = left[i];
            let b: u16 = right[j];
            if a == b {
                count += 1;
                i += 1;
                j += 1;
            } else if a < b {
                i += 1;
            } else {
                j += 1;
            }
        }
        count
    }

    /// Computes symmetric similarity `overlap * 10_000 / max(1, max(|self|, |other|))`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other SDR to compare against.
    ///
    /// # Returns
    ///
    /// - `u16` - Similarity score in basis points (`0..=10_000`).
    #[inline(always)]
    #[must_use]
    pub fn similarity_bps(&self, other: &Self) -> u16 {
        let shared: u64 = u64::from(self.overlap(other));
        let denom: u64 = (self.len().max(other.len()) as u64).max(1);
        ((shared * u64::from(BPS_SCALE)) / denom) as u16
    }

    /// Computes directional containment `overlap * 10_000 / max(1, |self|)`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Candidate superset SDR.
    ///
    /// # Returns
    ///
    /// - `u16` - Fraction of `self` contained in `other` in basis points (`0..=10_000`).
    #[inline(always)]
    #[must_use]
    pub fn containment_bps(&self, other: &Self) -> u16 {
        let shared: u64 = u64::from(self.overlap(other));
        let denom: u64 = (self.len() as u64).max(1);
        ((shared * u64::from(BPS_SCALE)) / denom) as u16
    }

    /// Computes Jaccard similarity `overlap * 10_000 / max(1, |self| + |other| - overlap)`.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other SDR to compare against.
    ///
    /// # Returns
    ///
    /// - `u16` - Jaccard score in basis points (`0..=10_000`).
    #[inline(always)]
    #[must_use]
    pub fn jaccard_bps(&self, other: &Self) -> u16 {
        let shared: u64 = u64::from(self.overlap(other));
        let total: u64 = (self.len() as u64) + (other.len() as u64);
        let denom: u64 = total.saturating_sub(shared).max(1);
        ((shared * u64::from(BPS_SCALE)) / denom) as u16
    }

    /// Returns the sorted set union of two equal-width SDRs, or empty on width mismatch.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other SDR to merge with.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        let width: u16 = self.get_width();
        if width != other.get_width() {
            return Self::empty(width);
        }
        let left: &[u16] = self.get_bits().as_slice();
        let right: &[u16] = other.get_bits().as_slice();
        let mut bits: Vec<u16> = Vec::with_capacity(left.len() + right.len());
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < left.len() && j < right.len() {
            let a: u16 = left[i];
            let b: u16 = right[j];
            if a == b {
                bits.push(a);
                i += 1;
                j += 1;
            } else if a < b {
                bits.push(a);
                i += 1;
            } else {
                bits.push(b);
                j += 1;
            }
        }
        bits.extend_from_slice(&left[i..]);
        bits.extend_from_slice(&right[j..]);
        Self { width, bits }
    }

    /// Returns the sorted set intersection of two equal-width SDRs, or empty on width mismatch.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other SDR to intersect with.
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Self {
        let width: u16 = self.get_width();
        if width != other.get_width() {
            return Self::empty(width);
        }
        let left: &[u16] = self.get_bits().as_slice();
        let right: &[u16] = other.get_bits().as_slice();
        let mut bits: Vec<u16> = Vec::with_capacity(left.len().min(right.len()));
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < left.len() && j < right.len() {
            let a: u16 = left[i];
            let b: u16 = right[j];
            if a == b {
                bits.push(a);
                i += 1;
                j += 1;
            } else if a < b {
                i += 1;
            } else {
                j += 1;
            }
        }
        Self { width, bits }
    }

    /// Returns active bits present in `self` and absent from `other`, or empty on width mismatch.
    ///
    /// # Arguments
    ///
    /// - `&Self` - SDR whose active bits are excluded.
    #[must_use]
    pub fn difference(&self, other: &Self) -> Self {
        let width: u16 = self.get_width();
        if width != other.get_width() {
            return Self::empty(width);
        }
        let left: &[u16] = self.get_bits().as_slice();
        let right: &[u16] = other.get_bits().as_slice();
        let mut bits: Vec<u16> = Vec::with_capacity(left.len());
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < left.len() && j < right.len() {
            let a: u16 = left[i];
            let b: u16 = right[j];
            if a == b {
                i += 1;
                j += 1;
            } else if a < b {
                bits.push(a);
                i += 1;
            } else {
                j += 1;
            }
        }
        bits.extend_from_slice(&left[i..]);
        Self { width, bits }
    }

    /// Cyclically shifts each bit's block index by `shift` using Euclidean modulo.
    ///
    /// # Arguments
    ///
    /// - `i32` - Signed block shift distance.
    /// - `u16` - Block size `L`; returns empty if `0` or not dividing `width`.
    #[must_use]
    pub fn permute_blocks(&self, shift: i32, block_size: u16) -> Self {
        let width: u16 = self.get_width();
        if block_size == 0 || width == 0 || !width.is_multiple_of(block_size) {
            return Self::empty(width);
        }
        let num_blocks_u16: u16 = width / block_size;
        let num_blocks: i64 = i64::from(num_blocks_u16);
        let shift_blocks: u16 = i64::from(shift).rem_euclid(num_blocks) as u16;
        if shift_blocks == 0 {
            return self.clone();
        }
        let limit: u16 = num_blocks_u16 - shift_blocks;
        let mut bits: Vec<u16> = Vec::with_capacity(self.len());
        let mut wrap_start: usize = 0;
        let mut prev_bit: u16 = 0;
        let mut has_prev: bool = false;
        for &bit in self.get_bits() {
            let block: u16 = bit / block_size;
            let offset: u16 = bit % block_size;
            let shifted: u16 = if block >= limit {
                block - limit
            } else {
                block + shift_blocks
            };
            let mapped: u16 = shifted * block_size + offset;
            if has_prev && mapped < prev_bit {
                wrap_start = bits.len();
            }
            prev_bit = mapped;
            has_prev = true;
            bits.push(mapped);
        }
        if wrap_start > 0 {
            bits.rotate_left(wrap_start);
        }
        Self { width, bits }
    }

    /// Performs invertible blockwise modular-addition SBC binding (`self ⊗ other`).
    ///
    /// # Arguments
    ///
    /// - `&Self` - Second operand SDR (must share `width`).
    /// - `u16` - Block size `L`; returns empty if `0` or not dividing `width`.
    #[inline(always)]
    #[must_use]
    pub fn bind(&self, other: &Self, block_size: u16) -> Self {
        self.combine_blocks(other, block_size, true)
    }

    /// Performs exact inverse blockwise modular-subtraction SBC unbinding (`self ⊘ other`).
    ///
    /// # Arguments
    ///
    /// - `&Self` - Operand SDR to unbind (must share `width`).
    /// - `u16` - Block size `L`; returns empty if `0` or not dividing `width`.
    #[inline(always)]
    #[must_use]
    pub fn unbind(&self, other: &Self, block_size: u16) -> Self {
        self.combine_blocks(other, block_size, false)
    }

    /// Combines same-block offsets via modular addition (`add = true`) or subtraction (`false`).
    ///
    /// # Arguments
    ///
    /// - `&Self` - Second operand SDR.
    /// - `u16` - Block size `L`.
    /// - `bool` - `true` for binding addition, `false` for unbinding subtraction.
    fn combine_blocks(&self, other: &Self, block_size: u16, add: bool) -> Self {
        let width: u16 = self.get_width();
        if width != other.get_width()
            || block_size == 0
            || width == 0
            || !width.is_multiple_of(block_size)
        {
            return Self::empty(width);
        }
        let left: &[u16] = self.get_bits().as_slice();
        let right: &[u16] = other.get_bits().as_slice();
        let modulus: u32 = u32::from(block_size);
        let mut bits: Vec<u16> = Vec::with_capacity(left.len().min(right.len()));
        let mut sorted_unique: bool = true;
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < left.len() && j < right.len() {
            let block_a: u16 = left[i] / block_size;
            let block_b: u16 = right[j] / block_size;
            if block_a < block_b {
                i += 1;
            } else if block_a > block_b {
                j += 1;
            } else {
                let mut i_end: usize = i + 1;
                while i_end < left.len() && left[i_end] / block_size == block_a {
                    i_end += 1;
                }
                let mut j_end: usize = j + 1;
                while j_end < right.len() && right[j_end] / block_size == block_b {
                    j_end += 1;
                }
                if i_end - i > 1 || j_end - j > 1 {
                    sorted_unique = false;
                }
                let base: u16 = block_a * block_size;
                for &bit_a in &left[i..i_end] {
                    let off_a: u32 = u32::from(bit_a % block_size);
                    for &bit_b in &right[j..j_end] {
                        let off_b: u32 = u32::from(bit_b % block_size);
                        let combined: u16 = if add {
                            ((off_a + off_b) % modulus) as u16
                        } else {
                            ((off_a + modulus - off_b) % modulus) as u16
                        };
                        bits.push(base + combined);
                    }
                }
                i = i_end;
                j = j_end;
            }
        }
        if !sorted_unique {
            bits.sort_unstable();
            bits.dedup();
        }
        Self { width, bits }
    }

    /// Bundles weighted SDRs by per-block argmax, breaking ties toward the lowest offset.
    ///
    /// # Arguments
    ///
    /// - `u16` - Target SDR width `N`.
    /// - `u16` - Block size `L`; returns empty if `0` or not dividing `width`.
    /// - `&[(&Self, u32)]` - Slice of `(sdr, weight)` inputs; zero weights and wrong widths are ignored.
    #[must_use]
    pub fn bundle_blocks(width: u16, block_size: u16, weighted: &[(&Self, u32)]) -> Self {
        if width == 0 || block_size == 0 || !width.is_multiple_of(block_size) || weighted.is_empty()
        {
            return Self::empty(width);
        }
        let total_bits: usize = weighted
            .iter()
            .filter(|&&(sdr, weight): &&(&Self, u32)| weight > 0 && sdr.get_width() == width)
            .map(|&(sdr, _): &(&Self, u32)| sdr.len())
            .sum();
        if total_bits == 0 {
            return Self::empty(width);
        }
        let mut raw_votes: Vec<(u16, u32)> = Vec::with_capacity(total_bits);
        for &(sdr, weight) in weighted {
            if weight == 0 || sdr.get_width() != width {
                continue;
            }
            for &bit in sdr.get_bits() {
                raw_votes.push((bit, weight));
            }
        }
        raw_votes.sort_unstable_by_key(|&(bit, _): &(u16, u32)| bit);
        let mut bits: Vec<u16> = Vec::with_capacity(usize::from(width / block_size));
        let mut current_block: Option<u16> = None;
        let mut best_bit: u16 = 0;
        let mut best_score: u64 = 0;
        let mut idx: usize = 0;
        while idx < raw_votes.len() {
            let bit: u16 = raw_votes[idx].0;
            let mut score: u64 = u64::from(raw_votes[idx].1);
            idx += 1;
            while idx < raw_votes.len() && raw_votes[idx].0 == bit {
                score = score.saturating_add(u64::from(raw_votes[idx].1));
                idx += 1;
            }
            let block: u16 = bit / block_size;
            if current_block == Some(block) {
                if score > best_score {
                    best_bit = bit;
                    best_score = score;
                }
            } else {
                if current_block.is_some() {
                    bits.push(best_bit);
                }
                current_block = Some(block);
                best_bit = bit;
                best_score = score;
            }
        }
        bits.push(best_bit);
        Self { width, bits }
    }

    /// Selects up to `target` highest-scoring in-bounds bits, summing duplicates and breaking ties lowest-first.
    ///
    /// # Arguments
    ///
    /// - `u16` - Target SDR width `N`.
    /// - `&[(u16, u32)]` - Candidate `(bit, score)` pairs; out-of-range bits and zero scores are ignored.
    /// - `usize` - Maximum number of active bits to keep.
    #[must_use]
    pub fn thin_top_w(width: u16, scores: &[(u16, u32)], target: usize) -> Self {
        if width == 0 || target == 0 || scores.is_empty() {
            return Self::empty(width);
        }
        let mut raw: Vec<(u16, u32)> = Vec::with_capacity(scores.len());
        for &(bit, score) in scores {
            if bit < width && score > 0 {
                raw.push((bit, score));
            }
        }
        if raw.is_empty() {
            return Self::empty(width);
        }
        raw.sort_unstable_by_key(|&(bit, _): &(u16, u32)| bit);
        let mut ranked: Vec<(u16, u64)> = Vec::with_capacity(raw.len());
        let mut idx: usize = 0;
        while idx < raw.len() {
            let bit: u16 = raw[idx].0;
            let mut sum: u64 = u64::from(raw[idx].1);
            idx += 1;
            while idx < raw.len() && raw[idx].0 == bit {
                sum = sum.saturating_add(u64::from(raw[idx].1));
                idx += 1;
            }
            ranked.push((bit, sum));
        }
        ranked.sort_unstable_by_key(|&(bit, score): &(u16, u64)| (Reverse(score), bit));
        ranked.truncate(target);
        let mut bits: Vec<u16> = ranked.into_iter().map(|(bit, _): (u16, u64)| bit).collect();
        bits.sort_unstable();
        Self { width, bits }
    }

    /// Deterministically retains `min(target, self.len())` active bits without replacement.
    ///
    /// # Arguments
    ///
    /// - `usize` - Target number of retained active bits.
    /// - `&mut SeededRng` - Deterministic pseudorandom generator.
    #[must_use]
    pub fn subsample(&self, target: usize, rng: &mut SeededRng) -> Self {
        let width: u16 = self.get_width();
        if target == 0 || self.is_empty() {
            return Self::empty(width);
        }
        let mut bits: Vec<u16> = self.get_bits().clone();
        if bits.len() <= target {
            return Self { width, bits };
        }
        for idx in 0..target {
            let remaining: u64 = (bits.len() - idx) as u64;
            let swap_idx: usize = idx + (rng.next_range(remaining) as usize);
            bits.swap(idx, swap_idx);
        }
        bits.truncate(target);
        bits.sort_unstable();
        Self { width, bits }
    }

    /// Replaces `min(count, active_blocks)` distinct active blocks with a different intra-block offset.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of distinct blocks to corrupt.
    /// - `u16` - Block size `L`; returns an unchanged clone when `L < 2` or not dividing `width`.
    /// - `&mut SeededRng` - Deterministic pseudorandom generator.
    #[must_use]
    pub fn corrupt_blocks(&self, count: usize, block_size: u16, rng: &mut SeededRng) -> Self {
        let width: u16 = self.get_width();
        if block_size < 2 || count == 0 || self.is_empty() || !width.is_multiple_of(block_size) {
            return self.clone();
        }
        let src: &[u16] = self.get_bits().as_slice();
        let all_single: bool = src
            .windows(2)
            .all(|pair: &[u16]| pair[0] / block_size != pair[1] / block_size);
        if all_single {
            let mut bits: Vec<u16> = src.to_vec();
            let mut order: Vec<usize> = (0..bits.len()).collect();
            let to_corrupt: usize = count.min(order.len());
            for idx in 0..to_corrupt {
                let remaining: u64 = (order.len() - idx) as u64;
                let swap_idx: usize = idx + (rng.next_range(remaining) as usize);
                order.swap(idx, swap_idx);
            }
            let span: u64 = u64::from(block_size - 1);
            let modulus: u32 = u32::from(block_size);
            for &pos in &order[..to_corrupt] {
                let bit: u16 = bits[pos];
                let base: u16 = (bit / block_size) * block_size;
                let old_offset: u32 = u32::from(bit % block_size);
                let step: u32 = 1 + (rng.next_range(span) as u32);
                bits[pos] = base + ((old_offset + step) % modulus) as u16;
            }
            return Self { width, bits };
        }
        let mut grouped: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
        for &bit in self.get_bits() {
            grouped.entry(bit / block_size).or_default().push(bit);
        }
        let mut groups: Vec<(u16, Vec<u16>)> = grouped.into_iter().collect();
        let to_corrupt: usize = count.min(groups.len());
        for idx in 0..to_corrupt {
            let remaining: u64 = (groups.len() - idx) as u64;
            let swap_idx: usize = idx + (rng.next_range(remaining) as usize);
            groups.swap(idx, swap_idx);
        }
        let span: u64 = u64::from(block_size - 1);
        let modulus: u32 = u32::from(block_size);
        for (block, entries) in &mut groups[..to_corrupt] {
            let base: u16 = *block * block_size;
            if entries.len() == 1 {
                let old_offset: u32 = u32::from(entries[0] % block_size);
                let step: u32 = 1 + (rng.next_range(span) as u32);
                entries[0] = base + ((old_offset + step) % modulus) as u16;
            } else {
                let old_offsets: Vec<u16> =
                    entries.iter().map(|bit: &u16| bit % block_size).collect();
                let unused: Vec<u16> = (0..block_size)
                    .filter(|off: &u16| !old_offsets.contains(off))
                    .collect();
                if !unused.is_empty() {
                    let pick: usize = rng.next_range(unused.len() as u64) as usize;
                    entries[0] = base + unused[pick];
                }
            }
        }
        let mut bits: Vec<u16> = groups
            .into_iter()
            .flat_map(|(_, entries): (u16, Vec<u16>)| entries)
            .collect();
        bits.sort_unstable();
        bits.dedup();
        Self { width, bits }
    }
}
