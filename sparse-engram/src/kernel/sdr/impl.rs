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

    /// Creates an SDR from a vector already guaranteed strictly ascending, unique, and in bounds.
    ///
    /// # Arguments
    ///
    /// - `u16` - Total SDR width `N`.
    /// - `Vec<u16>` - Strictly ascending active bit indices in `0..width`.
    ///
    /// # Returns
    ///
    /// - `Self` - Constructed SDR without re-validating ordering.
    #[inline(always)]
    #[must_use]
    pub(crate) const fn from_sorted_unchecked(width: u16, bits: Vec<u16>) -> Self {
        Self { width, bits }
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
    /// - `Result<Self, EngramError>` - Validated SDR or range/ordering error.
    pub fn from_bits(width: u16, bits: Vec<u16>) -> Result<Self, EngramError> {
        let len: usize = bits.len();
        let mut idx: usize = 0;
        let ptr: *const u16 = bits.as_ptr();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len >= 8 {
            unsafe {
                let v_width: uint16x8_t = vdupq_n_u16(width);
                let v_max: uint16x8_t = vdupq_n_u16(u16::MAX);
                while idx + 8 <= len {
                    if idx > 0 && *ptr.add(idx - 1) >= *ptr.add(idx) {
                        return Err(EngramError::UnsortedOrDuplicateBits);
                    }
                    let v: uint16x8_t = vld1q_u16(ptr.add(idx));
                    let oob: uint16x8_t = vcgeq_u16(v, v_width);
                    let v_next: uint16x8_t = vextq_u16::<1>(v, v_max);
                    let bad_ord: uint16x8_t = vcgeq_u16(v, v_next);
                    if vmaxvq_u16(vorrq_u16(oob, bad_ord)) != 0 {
                        break;
                    }
                    idx += 8;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        if len >= 8 {
            unsafe {
                let sign: __m128i = _mm_set1_epi16(i16::MIN);
                let v_width_s: __m128i = _mm_xor_si128(_mm_set1_epi16(width as i16), sign);
                let v_max_hi: __m128i = _mm_set1_epi16(i16::MAX);
                while idx + 8 <= len {
                    if idx > 0 && *ptr.add(idx - 1) >= *ptr.add(idx) {
                        return Err(EngramError::UnsortedOrDuplicateBits);
                    }
                    let raw: __m128i = _mm_loadu_si128(ptr.add(idx).cast::<__m128i>());
                    let vs: __m128i = _mm_xor_si128(raw, sign);
                    let oob: __m128i = _mm_or_si128(
                        _mm_cmpgt_epi16(vs, v_width_s),
                        _mm_cmpeq_epi16(vs, v_width_s),
                    );
                    let shifted: __m128i = _mm_srli_si128::<2>(vs);
                    let v_next: __m128i = _mm_or_si128(
                        shifted,
                        _mm_xor_si128(_mm_srli_si128::<14>(v_max_hi), _mm_setzero_si128()),
                    );
                    let bad_ord: __m128i =
                        _mm_or_si128(_mm_cmpgt_epi16(vs, v_next), _mm_cmpeq_epi16(vs, v_next));
                    let mask: i32 = _mm_movemask_epi8(_mm_or_si128(oob, bad_ord));
                    if (mask & 0x3FFF) != 0 || (_mm_movemask_epi8(oob) & 0xC000) != 0 {
                        break;
                    }
                    idx += 8;
                }
            }
        }
        let mut previous: Option<u16> = if idx > 0 {
            Some(unsafe { *ptr.add(idx - 1) })
        } else {
            None
        };
        while idx < len {
            let bit: u16 = unsafe { *ptr.add(idx) };
            if bit >= width {
                return Err(EngramError::BitOutOfRange { bit, width });
            }
            if let Some(prev) = previous
                && bit <= prev
            {
                return Err(EngramError::UnsortedOrDuplicateBits);
            }
            previous = Some(bit);
            idx += 1;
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
    /// - `Result<Self, EngramError>` - Canonicalized SDR or out-of-range error.
    pub fn from_unsorted(width: u16, mut bits: Vec<u16>) -> Result<Self, EngramError> {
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
    /// - `Result<Self, EngramError>` - Sampled sparse block code or configuration error.
    pub fn random_block_code(
        width: u16,
        block_size: u16,
        rng: &mut SeededRng,
    ) -> Result<Self, EngramError> {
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
    pub const fn len(&self) -> usize {
        let Self { bits, .. }: &Self = self;
        bits.len()
    }

    /// Returns `true` when this SDR contains zero active bits.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the active bit list is empty.
    #[inline(always)]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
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
        let a_len: usize = left.len();
        let b_len: usize = right.len();
        let a_ptr: *const u16 = left.as_ptr();
        let b_ptr: *const u16 = right.as_ptr();
        let mut i: usize = 0;
        let mut j: usize = 0;
        let mut count: u32 = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if a_len >= 8 && b_len >= 8 {
            let a_end: usize = a_len - 7;
            let b_end: usize = b_len - 7;
            unsafe {
                let mut acc: uint16x8_t = vdupq_n_u16(0);
                while i < a_end && j < b_end {
                    let va: uint16x8_t = vld1q_u16(a_ptr.add(i));
                    let vb: uint16x8_t = vld1q_u16(b_ptr.add(j));
                    let a_max: u16 = *a_ptr.add(i + 7);
                    let b_max: u16 = *b_ptr.add(j + 7);
                    let m0: uint16x8_t =
                        vorrq_u16(vceqq_u16(va, vb), vceqq_u16(va, vextq_u16::<1>(vb, vb)));
                    let m1: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<2>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<3>(vb, vb)),
                    );
                    let m2: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<4>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<5>(vb, vb)),
                    );
                    let m3: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<6>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<7>(vb, vb)),
                    );
                    let hit: uint16x8_t = vorrq_u16(vorrq_u16(m0, m1), vorrq_u16(m2, m3));
                    acc = vsubq_u16(acc, hit);
                    i += usize::from(a_max <= b_max) << 3;
                    j += usize::from(b_max <= a_max) << 3;
                }
                count = u32::from(vaddvq_u16(acc));
            }
        }
        #[cfg(target_arch = "x86_64")]
        if a_len >= 8 && b_len >= 8 {
            let a_end: usize = a_len - 7;
            let b_end: usize = b_len - 7;
            // SAFETY: SSE2 is baseline on x86_64 and `i + 8 <= a_len`, `j + 8 <= b_len`.
            unsafe {
                while i < a_end && j < b_end {
                    let va: __m128i = _mm_loadu_si128(a_ptr.add(i).cast::<__m128i>());
                    let vb: __m128i = _mm_loadu_si128(b_ptr.add(j).cast::<__m128i>());
                    let a_max: u16 = *a_ptr.add(i + 7);
                    let b_max: u16 = *b_ptr.add(j + 7);
                    let mask: u32 = Self::match_8x8_u16_sse2(va, vb);
                    count += mask.count_ones();
                    i += usize::from(a_max <= b_max) << 3;
                    j += usize::from(b_max <= a_max) << 3;
                }
            }
        }
        while i < a_len && j < b_len {
            let a: u16 = unsafe { *a_ptr.add(i) };
            let b: u16 = unsafe { *b_ptr.add(j) };
            count += u32::from(a == b);
            i += usize::from(a <= b);
            j += usize::from(a >= b);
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

    /// Computes an 8-bit lane match mask where lane `k` is set iff `va[k]` equals any of the 8 lanes of `vb`.
    ///
    /// # Arguments
    ///
    /// - `__m128i` - Eight sorted `u16` lanes from the left SDR.
    /// - `__m128i` - Eight sorted `u16` lanes from the right SDR.
    ///
    /// # Returns
    ///
    /// - `u32` - Low 8 bits indicating matching lanes of `va`.
    #[cfg(target_arch = "x86_64")]
    #[inline]
    unsafe fn match_8x8_u16_sse2(va: __m128i, vb: __m128i) -> u32 {
        // SAFETY: SSE2 is baseline on x86_64.
        unsafe {
            let vb_r1: __m128i = _mm_shufflehi_epi16::<0x39>(_mm_shufflelo_epi16::<0x39>(vb));
            let vb_r2: __m128i = _mm_shufflehi_epi16::<0x4E>(_mm_shufflelo_epi16::<0x4E>(vb));
            let vb_r3: __m128i = _mm_shufflehi_epi16::<0x93>(_mm_shufflelo_epi16::<0x93>(vb));
            let m0: __m128i = _mm_or_si128(_mm_cmpeq_epi16(va, vb), _mm_cmpeq_epi16(va, vb_r1));
            let m1: __m128i = _mm_or_si128(_mm_cmpeq_epi16(va, vb_r2), _mm_cmpeq_epi16(va, vb_r3));
            let vb_sw: __m128i = _mm_shuffle_epi32::<0x4E>(vb);
            let vb_s1: __m128i = _mm_shufflehi_epi16::<0x39>(_mm_shufflelo_epi16::<0x39>(vb_sw));
            let vb_s2: __m128i = _mm_shufflehi_epi16::<0x4E>(_mm_shufflelo_epi16::<0x4E>(vb_sw));
            let vb_s3: __m128i = _mm_shufflehi_epi16::<0x93>(_mm_shufflelo_epi16::<0x93>(vb_sw));
            let m2: __m128i = _mm_or_si128(_mm_cmpeq_epi16(va, vb_sw), _mm_cmpeq_epi16(va, vb_s1));
            let m3: __m128i = _mm_or_si128(_mm_cmpeq_epi16(va, vb_s2), _mm_cmpeq_epi16(va, vb_s3));
            let hit: __m128i = _mm_or_si128(_mm_or_si128(m0, m1), _mm_or_si128(m2, m3));
            (_mm_movemask_epi8(_mm_packs_epi16(hit, _mm_setzero_si128())) as u32) & 0xFF
        }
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
        let a_len: usize = left.len();
        let b_len: usize = right.len();
        let mut bits: Vec<u16> = Vec::with_capacity(a_len + b_len);
        let a_ptr: *const u16 = left.as_ptr();
        let b_ptr: *const u16 = right.as_ptr();
        let out_ptr: *mut u16 = bits.as_mut_ptr();
        let mut i: usize = 0;
        let mut j: usize = 0;
        let mut out_len: usize = 0;
        // SAFETY: `bits` has capacity `a_len + b_len` and each iteration consumes at least one input element.
        unsafe {
            while i < a_len && j < b_len {
                let a: u16 = *a_ptr.add(i);
                let b: u16 = *b_ptr.add(j);
                if a < b {
                    out_ptr.add(out_len).write(a);
                    out_len += 1;
                    i += 1;
                } else if b < a {
                    out_ptr.add(out_len).write(b);
                    out_len += 1;
                    j += 1;
                } else {
                    out_ptr.add(out_len).write(a);
                    out_len += 1;
                    i += 1;
                    j += 1;
                }
            }
            let rem_a: usize = a_len - i;
            if rem_a > 0 {
                copy_nonoverlapping(a_ptr.add(i), out_ptr.add(out_len), rem_a);
                out_len += rem_a;
            }
            let rem_b: usize = b_len - j;
            if rem_b > 0 {
                copy_nonoverlapping(b_ptr.add(j), out_ptr.add(out_len), rem_b);
                out_len += rem_b;
            }
            bits.set_len(out_len);
        }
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
        let a_len: usize = left.len();
        let b_len: usize = right.len();
        let mut bits: Vec<u16> = Vec::with_capacity(a_len.min(b_len));
        let a_ptr: *const u16 = left.as_ptr();
        let b_ptr: *const u16 = right.as_ptr();
        let out_ptr: *mut u16 = bits.as_mut_ptr();
        let mut i: usize = 0;
        let mut j: usize = 0;
        let mut out_len: usize = 0;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        if a_len >= 8 && b_len >= 8 {
            let a_end: usize = a_len - 7;
            let b_end: usize = b_len - 7;
            // SAFETY: NEON is baseline on little-endian aarch64; `i < a_end` and `j < b_end` guarantee 8 readable `u16` elements, and `bits` has capacity `min(a_len, b_len)`.
            unsafe {
                let bit_weights: uint16x8_t = vld1q_u16(SDR_LANE_BITS_8.as_ptr());
                while i < a_end && j < b_end {
                    let va: uint16x8_t = vld1q_u16(a_ptr.add(i));
                    let vb: uint16x8_t = vld1q_u16(b_ptr.add(j));
                    let a_max: u16 = *a_ptr.add(i + 7);
                    let b_max: u16 = *b_ptr.add(j + 7);
                    let m0: uint16x8_t =
                        vorrq_u16(vceqq_u16(va, vb), vceqq_u16(va, vextq_u16::<1>(vb, vb)));
                    let m1: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<2>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<3>(vb, vb)),
                    );
                    let m2: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<4>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<5>(vb, vb)),
                    );
                    let m3: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<6>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<7>(vb, vb)),
                    );
                    let hit: uint16x8_t = vorrq_u16(vorrq_u16(m0, m1), vorrq_u16(m2, m3));
                    let mut mask: u32 = u32::from(vaddvq_u16(vandq_u16(hit, bit_weights)));
                    while mask != 0 {
                        let lane: usize = mask.trailing_zeros() as usize;
                        out_ptr.add(out_len).write(*a_ptr.add(i + lane));
                        out_len += 1;
                        mask &= mask - 1;
                    }
                    i += usize::from(a_max <= b_max) << 3;
                    j += usize::from(b_max <= a_max) << 3;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        if a_len >= 8 && b_len >= 8 {
            let a_end: usize = a_len - 7;
            let b_end: usize = b_len - 7;
            // SAFETY: SSE2 is baseline on x86_64; `i < a_end` and `j < b_end` guarantee 8 readable `u16` elements.
            unsafe {
                while i < a_end && j < b_end {
                    let va: __m128i = _mm_loadu_si128(a_ptr.add(i).cast::<__m128i>());
                    let vb: __m128i = _mm_loadu_si128(b_ptr.add(j).cast::<__m128i>());
                    let a_max: u16 = *a_ptr.add(i + 7);
                    let b_max: u16 = *b_ptr.add(j + 7);
                    let mut mask: u32 = Self::match_8x8_u16_sse2(va, vb);
                    while mask != 0 {
                        let lane: usize = mask.trailing_zeros() as usize;
                        out_ptr.add(out_len).write(*a_ptr.add(i + lane));
                        out_len += 1;
                        mask &= mask - 1;
                    }
                    i += usize::from(a_max <= b_max) << 3;
                    j += usize::from(b_max <= a_max) << 3;
                }
            }
        }
        // SAFETY: `bits` has capacity `min(a_len, b_len) + 8` and every element written is a unique match from `left`.
        unsafe {
            while i < a_len && j < b_len {
                let a: u16 = *a_ptr.add(i);
                let b: u16 = *b_ptr.add(j);
                if a == b {
                    out_ptr.add(out_len).write(a);
                    out_len += 1;
                }
                i += usize::from(a <= b);
                j += usize::from(b <= a);
            }
            bits.set_len(out_len);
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
        let a_len: usize = left.len();
        let b_len: usize = right.len();
        let mut bits: Vec<u16> = Vec::with_capacity(a_len + 8);
        let a_ptr: *const u16 = left.as_ptr();
        let b_ptr: *const u16 = right.as_ptr();
        let out_ptr: *mut u16 = bits.as_mut_ptr();
        let mut i: usize = 0;
        let mut j: usize = 0;
        let mut out_len: usize = 0;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        if a_len >= 8 && b_len >= 8 {
            let a_end: usize = a_len - 7;
            let b_end: usize = b_len - 7;
            let mut kept_mask: u32 = 0xFF;
            // SAFETY: NEON is baseline on little-endian aarch64; `i < a_end` and `j < b_end` guarantee 8 readable `u16` elements, and `bits` has capacity `a_len + 8` for safe 16-byte compress stores.
            unsafe {
                let bit_weights: uint16x8_t = vld1q_u16(SDR_LANE_BITS_8.as_ptr());
                while i < a_end && j < b_end {
                    let va: uint16x8_t = vld1q_u16(a_ptr.add(i));
                    let a_min: u16 = *a_ptr.add(i);
                    let a_max: u16 = *a_ptr.add(i + 7);
                    let b_min: u16 = *b_ptr.add(j);
                    let b_max: u16 = *b_ptr.add(j + 7);
                    if b_max < a_min {
                        j += 8;
                        continue;
                    }
                    if a_max < b_min {
                        let shuf: uint8x16_t = vld1q_u8(
                            SDR_COMPRESS_U16_LUT
                                .get_unchecked(kept_mask as usize)
                                .as_ptr(),
                        );
                        let packed: uint8x16_t = vqtbl1q_u8(vreinterpretq_u8_u16(va), shuf);
                        vst1q_u8(out_ptr.add(out_len).cast::<u8>(), packed);
                        out_len += kept_mask.count_ones() as usize;
                        i += 8;
                        kept_mask = 0xFF;
                        continue;
                    }
                    let vb: uint16x8_t = vld1q_u16(b_ptr.add(j));
                    let m0: uint16x8_t =
                        vorrq_u16(vceqq_u16(va, vb), vceqq_u16(va, vextq_u16::<1>(vb, vb)));
                    let m1: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<2>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<3>(vb, vb)),
                    );
                    let m2: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<4>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<5>(vb, vb)),
                    );
                    let m3: uint16x8_t = vorrq_u16(
                        vceqq_u16(va, vextq_u16::<6>(vb, vb)),
                        vceqq_u16(va, vextq_u16::<7>(vb, vb)),
                    );
                    let hit: uint16x8_t = vorrq_u16(vorrq_u16(m0, m1), vorrq_u16(m2, m3));
                    let hit_mask: u32 = u32::from(vaddvq_u16(vandq_u16(hit, bit_weights)));
                    kept_mask &= !hit_mask;
                    if a_max <= b_max {
                        if kept_mask != 0 {
                            let shuf: uint8x16_t = vld1q_u8(
                                SDR_COMPRESS_U16_LUT
                                    .get_unchecked(kept_mask as usize)
                                    .as_ptr(),
                            );
                            let packed: uint8x16_t = vqtbl1q_u8(vreinterpretq_u8_u16(va), shuf);
                            vst1q_u8(out_ptr.add(out_len).cast::<u8>(), packed);
                            out_len += kept_mask.count_ones() as usize;
                        }
                        i += 8;
                        kept_mask = 0xFF;
                        if b_max == a_max {
                            j += 8;
                        }
                    } else {
                        j += 8;
                    }
                }
                if kept_mask != 0xFF {
                    let mut km: u32 = kept_mask;
                    while km != 0 {
                        let lane: usize = km.trailing_zeros() as usize;
                        let a_val: u16 = *a_ptr.add(i + lane);
                        while j < b_len && *b_ptr.add(j) < a_val {
                            j += 1;
                        }
                        if j < b_len && *b_ptr.add(j) == a_val {
                            j += 1;
                        } else {
                            out_ptr.add(out_len).write(a_val);
                            out_len += 1;
                        }
                        km &= km - 1;
                    }
                    i += 8;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        if a_len >= 8 && b_len >= 8 {
            let a_end: usize = a_len - 7;
            let b_end: usize = b_len - 7;
            let mut kept_mask: u32 = 0xFF;
            // SAFETY: SSE2 is baseline on x86_64; `i < a_end` and `j < b_end` guarantee 8 readable `u16` elements.
            unsafe {
                while i < a_end && j < b_end {
                    let a_min: u16 = *a_ptr.add(i);
                    let a_max: u16 = *a_ptr.add(i + 7);
                    let b_min: u16 = *b_ptr.add(j);
                    let b_max: u16 = *b_ptr.add(j + 7);
                    if b_max < a_min {
                        j += 8;
                        continue;
                    }
                    if a_max < b_min {
                        if kept_mask == 0xFF {
                            copy_nonoverlapping(a_ptr.add(i), out_ptr.add(out_len), 8);
                            out_len += 8;
                        } else {
                            let mut km: u32 = kept_mask;
                            while km != 0 {
                                let lane: usize = km.trailing_zeros() as usize;
                                out_ptr.add(out_len).write(*a_ptr.add(i + lane));
                                out_len += 1;
                                km &= km - 1;
                            }
                        }
                        i += 8;
                        kept_mask = 0xFF;
                        continue;
                    }
                    let va: __m128i = _mm_loadu_si128(a_ptr.add(i).cast::<__m128i>());
                    let vb: __m128i = _mm_loadu_si128(b_ptr.add(j).cast::<__m128i>());
                    let hit_mask: u32 = Self::match_8x8_u16_sse2(va, vb);
                    kept_mask &= !hit_mask;
                    if a_max <= b_max {
                        let mut km: u32 = kept_mask;
                        while km != 0 {
                            let lane: usize = km.trailing_zeros() as usize;
                            out_ptr.add(out_len).write(*a_ptr.add(i + lane));
                            out_len += 1;
                            km &= km - 1;
                        }
                        i += 8;
                        kept_mask = 0xFF;
                        if b_max == a_max {
                            j += 8;
                        }
                    } else {
                        j += 8;
                    }
                }
                if kept_mask != 0xFF {
                    let mut km: u32 = kept_mask;
                    while km != 0 {
                        let lane: usize = km.trailing_zeros() as usize;
                        let a_val: u16 = *a_ptr.add(i + lane);
                        while j < b_len && *b_ptr.add(j) < a_val {
                            j += 1;
                        }
                        if j < b_len && *b_ptr.add(j) == a_val {
                            j += 1;
                        } else {
                            out_ptr.add(out_len).write(a_val);
                            out_len += 1;
                        }
                        km &= km - 1;
                    }
                    i += 8;
                }
            }
        }
        // SAFETY: `bits` has capacity `a_len` and every written element is a distinct element of `left`.
        unsafe {
            while i < a_len && j < b_len {
                let a: u16 = *a_ptr.add(i);
                let b: u16 = *b_ptr.add(j);
                if a < b {
                    out_ptr.add(out_len).write(a);
                    out_len += 1;
                }
                i += usize::from(a <= b);
                j += usize::from(b <= a);
            }
            let rem_a: usize = a_len - i;
            if rem_a > 0 {
                copy_nonoverlapping(a_ptr.add(i), out_ptr.add(out_len), rem_a);
                out_len += rem_a;
            }
            bits.set_len(out_len);
        }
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
        let shift_bits: u16 = shift_blocks * block_size;
        let split: u16 = width - shift_bits;
        let src: &[u16] = self.get_bits().as_slice();
        let pivot: usize = src.partition_point(|&bit: &u16| bit < split);
        let mut bits: Vec<u16> = Vec::with_capacity(src.len());
        for &bit in &src[pivot..] {
            bits.push(bit - split);
        }
        for &bit in &src[..pivot] {
            bits.push(bit + shift_bits);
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
        let is_pow2: bool = block_size.is_power_of_two();
        let shift: u32 = block_size.trailing_zeros();
        let mut bits: Vec<u16> = Vec::with_capacity(left.len().min(right.len()));
        let mut sorted_unique: bool = true;
        let mut i: usize = 0;
        let mut j: usize = 0;
        while i < left.len() && j < right.len() {
            let block_a: u16 = Self::block_of(left[i], block_size, is_pow2, shift);
            let block_b: u16 = Self::block_of(right[j], block_size, is_pow2, shift);
            if block_a < block_b {
                i += 1;
            } else if block_a > block_b {
                j += 1;
            } else {
                let base: u16 = if is_pow2 {
                    block_a << shift
                } else {
                    block_a * block_size
                };
                let block_end: u16 = base + block_size;
                let mut i_end: usize = i + 1;
                while i_end < left.len() && left[i_end] < block_end {
                    i_end += 1;
                }
                let mut j_end: usize = j + 1;
                while j_end < right.len() && right[j_end] < block_end {
                    j_end += 1;
                }
                if i_end - i > 1 || j_end - j > 1 {
                    sorted_unique = false;
                }
                for &bit_a in &left[i..i_end] {
                    let off_a: u16 = bit_a - base;
                    for &bit_b in &right[j..j_end] {
                        let off_b: u16 = bit_b - base;
                        let combined: u16 = if add {
                            let sum: u32 = u32::from(off_a) + u32::from(off_b);
                            let limit: u32 = u32::from(block_size);
                            if sum >= limit {
                                (sum - limit) as u16
                            } else {
                                sum as u16
                            }
                        } else if off_a >= off_b {
                            off_a - off_b
                        } else {
                            block_size - off_b + off_a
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
        let mut total_bits: usize = 0;
        let mut weight_sum: u64 = 0;
        for &(sdr, weight) in weighted {
            if weight > 0 && sdr.get_width() == width {
                total_bits = total_bits.saturating_add(sdr.len());
                weight_sum = weight_sum.saturating_add(u64::from(weight));
            }
        }
        if total_bits == 0 {
            return Self::empty(width);
        }
        if usize::from(width) <= BUNDLE_STACK_WIDTH && weight_sum <= u64::from(u32::MAX) {
            return Self::bundle_blocks_stack(width, block_size, weighted);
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
        if usize::from(width) <= BUNDLE_STACK_WIDTH
            && scores.len() >= 16
            && let Some(sdr) = Self::thin_top_w_stack(width, scores, target)
        {
            return sdr;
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
        if ranked.len() > target {
            ranked.select_nth_unstable_by_key(target, |&(bit, score): &(u16, u64)| {
                (Reverse(score), bit)
            });
            ranked.truncate(target);
        }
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

    /// Computes the zero-based block index of `bit`, using a right shift when `block_size` is a power of two.
    ///
    /// # Arguments
    ///
    /// - `u16` - Bit index within the SDR width.
    /// - `u16` - Non-zero block size `L`.
    /// - `bool` - Whether `block_size` is a power of two.
    /// - `u32` - Trailing zero count of `block_size`.
    ///
    /// # Returns
    ///
    /// - `u16` - Zero-based block index.
    #[inline(always)]
    fn block_of(bit: u16, block_size: u16, is_pow2: bool, shift: u32) -> u16 {
        if is_pow2 {
            bit >> shift
        } else {
            bit / block_size
        }
    }

    /// Selects up to `target` highest-scoring bits via stack accumulation without initial sorting when sums fit in `u32`.
    ///
    /// # Arguments
    ///
    /// - `u16` - Target SDR width `N <= BUNDLE_STACK_WIDTH`.
    /// - `&[(u16, u32)]` - Candidate `(bit, score)` pairs.
    /// - `usize` - Maximum number of active bits to keep.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - Selected SDR on stack-path completion, or `None` if any bit sum overflows `u32`.
    #[inline]
    fn thin_top_w_stack(width: u16, scores: &[(u16, u32)], target: usize) -> Option<Self> {
        let mut acc: [MaybeUninit<u32>; BUNDLE_STACK_WIDTH] =
            [MaybeUninit::uninit(); BUNDLE_STACK_WIDTH];
        let w_usize: usize = usize::from(width);
        let acc_ptr: *mut u32 = acc.as_mut_ptr().cast::<u32>();
        // SAFETY: `w_usize <= BUNDLE_STACK_WIDTH`, zeroing only `acc[..w_usize]`.
        unsafe {
            write_bytes(acc_ptr, 0, w_usize);
        }
        for &(bit, score) in scores {
            if bit < width && score > 0 {
                // SAFETY: `bit < width <= BUNDLE_STACK_WIDTH`.
                let slot: &mut u32 = unsafe { &mut *acc_ptr.add(usize::from(bit)) };
                let sum: u32 = (*slot).checked_add(score)?;
                *slot = sum;
            }
        }
        let mut ranked: Vec<(u16, u32)> = Vec::with_capacity(scores.len().min(w_usize));
        let mut idx: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            while idx + 16 <= w_usize {
                let v0: uint32x4_t = vld1q_u32(acc_ptr.add(idx));
                let v1: uint32x4_t = vld1q_u32(acc_ptr.add(idx + 4));
                let v2: uint32x4_t = vld1q_u32(acc_ptr.add(idx + 8));
                let v3: uint32x4_t = vld1q_u32(acc_ptr.add(idx + 12));
                if vmaxvq_u32(vorrq_u32(vorrq_u32(v0, v1), vorrq_u32(v2, v3))) != 0 {
                    let end: usize = idx + 16;
                    let mut j: usize = idx;
                    while j < end {
                        let s: u32 = *acc_ptr.add(j);
                        if s != 0 {
                            ranked.push((j as u16, s));
                        }
                        j += 1;
                    }
                }
                idx += 16;
            }
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let zero: __m128i = _mm_setzero_si128();
            while idx + 16 <= w_usize {
                let v0: __m128i = _mm_loadu_si128(acc_ptr.add(idx).cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(acc_ptr.add(idx + 4).cast::<__m128i>());
                let v2: __m128i = _mm_loadu_si128(acc_ptr.add(idx + 8).cast::<__m128i>());
                let v3: __m128i = _mm_loadu_si128(acc_ptr.add(idx + 12).cast::<__m128i>());
                let any: __m128i = _mm_or_si128(_mm_or_si128(v0, v1), _mm_or_si128(v2, v3));
                if _mm_movemask_epi8(_mm_cmpeq_epi32(any, zero)) != 0xFFFF {
                    let end: usize = idx + 16;
                    let mut j: usize = idx;
                    while j < end {
                        let s: u32 = *acc_ptr.add(j);
                        if s != 0 {
                            ranked.push((j as u16, s));
                        }
                        j += 1;
                    }
                }
                idx += 16;
            }
        }
        while idx < w_usize {
            let s: u32 = unsafe { *acc_ptr.add(idx) };
            if s != 0 {
                ranked.push((idx as u16, s));
            }
            idx += 1;
        }
        if ranked.is_empty() {
            return Some(Self::empty(width));
        }
        if ranked.len() <= target {
            let bits: Vec<u16> = ranked.into_iter().map(|(bit, _): (u16, u32)| bit).collect();
            return Some(Self { width, bits });
        }
        ranked
            .select_nth_unstable_by_key(target, |&(bit, score): &(u16, u32)| (Reverse(score), bit));
        ranked.truncate(target);
        let mut bits: Vec<u16> = ranked.into_iter().map(|(bit, _): (u16, u32)| bit).collect();
        bits.sort_unstable();
        Some(Self { width, bits })
    }

    /// Bundles weighted SDRs into a stack-allocated `u32` vote buffer without sorting.
    ///
    /// # Arguments
    ///
    /// - `u16` - Target SDR width `N <= BUNDLE_STACK_WIDTH`.
    /// - `u16` - Non-zero block size `L` dividing `width`.
    /// - `&[(&Self, u32)]` - Input `(sdr, weight)` slice whose valid weights sum to `<= u32::MAX`.
    ///
    /// # Returns
    ///
    /// - `Self` - Per-block argmax SDR with ties broken toward the lowest offset.
    fn bundle_blocks_stack(width: u16, block_size: u16, weighted: &[(&Self, u32)]) -> Self {
        let mut votes: [MaybeUninit<u32>; BUNDLE_STACK_WIDTH] =
            [MaybeUninit::uninit(); BUNDLE_STACK_WIDTH];
        let votes_ptr: *mut u32 = votes.as_mut_ptr().cast::<u32>();
        // SAFETY: `usize::from(width) <= BUNDLE_STACK_WIDTH`, zeroing only active range.
        unsafe {
            write_bytes(votes_ptr, 0, usize::from(width));
        }
        for &(sdr, weight) in weighted {
            if weight > 0 && sdr.get_width() == width {
                for &bit in sdr.get_bits() {
                    // SAFETY: Every active bit in `sdr` satisfies `bit < sdr.get_width() == width <= BUNDLE_STACK_WIDTH`.
                    unsafe {
                        *votes_ptr.add(usize::from(bit)) += weight;
                    }
                }
            }
        }
        let step: usize = usize::from(block_size);
        let num_blocks: usize = usize::from(width / block_size);
        let mut bits: Vec<u16> = Vec::with_capacity(num_blocks);
        let mut block_idx: usize = 0;
        while block_idx < num_blocks {
            let base_off: usize = block_idx * step;
            let chunk_ptr: *const u32 = unsafe { votes_ptr.add(base_off) };
            let mut best_score: u32 = 0;
            let mut best_off: usize = 0;
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            if step >= 16 {
                unsafe {
                    let mut m0: uint32x4_t = vdupq_n_u32(0);
                    let mut m1: uint32x4_t = vdupq_n_u32(0);
                    let mut m2: uint32x4_t = vdupq_n_u32(0);
                    let mut m3: uint32x4_t = vdupq_n_u32(0);
                    let mut k: usize = 0;
                    while k + 16 <= step {
                        m0 = vmaxq_u32(m0, vld1q_u32(chunk_ptr.add(k)));
                        m1 = vmaxq_u32(m1, vld1q_u32(chunk_ptr.add(k + 4)));
                        m2 = vmaxq_u32(m2, vld1q_u32(chunk_ptr.add(k + 8)));
                        m3 = vmaxq_u32(m3, vld1q_u32(chunk_ptr.add(k + 12)));
                        k += 16;
                    }
                    let mut max_vec: uint32x4_t = vmaxq_u32(vmaxq_u32(m0, m1), vmaxq_u32(m2, m3));
                    while k + 4 <= step {
                        max_vec = vmaxq_u32(max_vec, vld1q_u32(chunk_ptr.add(k)));
                        k += 4;
                    }
                    let mut max_val: u32 = vmaxvq_u32(max_vec);
                    while k < step {
                        let v: u32 = *chunk_ptr.add(k);
                        if v > max_val {
                            max_val = v;
                        }
                        k += 1;
                    }
                    if max_val > 0 {
                        let v_max: uint32x4_t = vdupq_n_u32(max_val);
                        let mut pos: usize = 0;
                        while pos + 4 <= step {
                            if vmaxvq_u32(vceqq_u32(vld1q_u32(chunk_ptr.add(pos)), v_max)) != 0 {
                                break;
                            }
                            pos += 4;
                        }
                        loop {
                            if *chunk_ptr.add(pos) == max_val {
                                best_off = pos;
                                break;
                            }
                            pos += 1;
                        }
                        bits.push((base_off + best_off) as u16);
                    }
                    block_idx += 1;
                    continue;
                }
            }
            #[cfg(target_arch = "x86_64")]
            if step >= 16 {
                unsafe {
                    let zero: __m128i = _mm_setzero_si128();
                    let mut any0: __m128i = zero;
                    let mut any1: __m128i = zero;
                    let mut k: usize = 0;
                    while k + 8 <= step {
                        any0 =
                            _mm_or_si128(any0, _mm_loadu_si128(chunk_ptr.add(k).cast::<__m128i>()));
                        any1 = _mm_or_si128(
                            any1,
                            _mm_loadu_si128(chunk_ptr.add(k + 4).cast::<__m128i>()),
                        );
                        k += 8;
                    }
                    let mut has_nonzero: bool =
                        _mm_movemask_epi8(_mm_cmpeq_epi32(_mm_or_si128(any0, any1), zero))
                            != 0xFFFF;
                    while !has_nonzero && k < step {
                        if *chunk_ptr.add(k) != 0 {
                            has_nonzero = true;
                            break;
                        }
                        k += 1;
                    }
                    if !has_nonzero {
                        block_idx += 1;
                        continue;
                    }
                }
            }
            let mut off: usize = 0;
            while off < step {
                let score: u32 = unsafe { *chunk_ptr.add(off) };
                if score > best_score {
                    best_score = score;
                    best_off = off;
                }
                off += 1;
            }
            if best_score > 0 {
                bits.push((base_off + best_off) as u16);
            }
            block_idx += 1;
        }
        Self { width, bits }
    }
}
