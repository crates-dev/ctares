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

    /// Issues a write-intent L1D prefetch hint for an HLL register byte on supported architectures.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Target register byte address.
    #[inline(always)]
    unsafe fn prefetch_reg_write(ptr: *const u8) {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            asm!("prfm pstl1keep, [{p}]", p = in(reg) ptr, options(nostack, readonly, preserves_flags));
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let _: *const u8 = ptr;
    }

    /// Inserts a batch of elements with 4-way parallel hashing and 8-ahead software register cache-line prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Slice of element byte slices to observe.
    pub fn insert_batch(&mut self, items: &[&[u8]]) {
        let len: usize = items.len();
        if len < HLL_BATCH_PREFETCH {
            for &item in items {
                self.insert(item);
            }
            return;
        }
        let Self {
            precision,
            registers,
        } = self;
        let p: u32 = u32::from(*precision);
        let shift: u32 = 64 - p;
        let sentinel: u64 = 1u64 << (p - 1);
        let base: *mut u8 = registers.as_mut_ptr();
        let mut ring: [(usize, u8); HLL_BATCH_PREFETCH] = [(0, 0); HLL_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < HLL_BATCH_PREFETCH {
            let hs: [u64; 4] = unsafe {
                hash_one_4(
                    items.get_unchecked(init),
                    items.get_unchecked(init + 1),
                    items.get_unchecked(init + 2),
                    items.get_unchecked(init + 3),
                )
            };
            let mut lane: usize = 0;
            while lane < 4 {
                let h: u64 = hs[lane];
                let idx: usize = (h >> shift) as usize;
                let rank: u8 = (((h << p) | sentinel).leading_zeros() + 1) as u8;
                ring[init + lane] = (idx, rank);
                unsafe {
                    Self::prefetch_reg_write(base.add(idx));
                }
                lane += 1;
            }
            init += 4;
        }
        let main_end: usize = len - HLL_BATCH_PREFETCH;
        let mut i: usize = 0;
        while i + 4 <= main_end {
            let s0: usize = i & (HLL_BATCH_PREFETCH - 1);
            let r0: (usize, u8) = ring[s0];
            let r1: (usize, u8) = ring[s0 + 1];
            let r2: (usize, u8) = ring[s0 + 2];
            let r3: (usize, u8) = ring[s0 + 3];
            let next: usize = i + HLL_BATCH_PREFETCH;
            let hs: [u64; 4] = unsafe {
                hash_one_4(
                    items.get_unchecked(next),
                    items.get_unchecked(next + 1),
                    items.get_unchecked(next + 2),
                    items.get_unchecked(next + 3),
                )
            };
            let mut lane: usize = 0;
            while lane < 4 {
                let nh: u64 = hs[lane];
                let nidx: usize = (nh >> shift) as usize;
                let nrank: u8 = (((nh << p) | sentinel).leading_zeros() + 1) as u8;
                ring[s0 + lane] = (nidx, nrank);
                unsafe {
                    Self::prefetch_reg_write(base.add(nidx));
                }
                lane += 1;
            }
            for (idx, rank) in [r0, r1, r2, r3] {
                unsafe {
                    let dst: *mut u8 = base.add(idx);
                    if rank > *dst {
                        *dst = rank;
                    }
                }
            }
            i += 4;
        }
        while i < main_end {
            let slot: usize = i & (HLL_BATCH_PREFETCH - 1);
            let (idx, rank): (usize, u8) = ring[slot];
            let next: usize = i + HLL_BATCH_PREFETCH;
            let nh: u64 = hash_one(unsafe { items.get_unchecked(next) });
            let nidx: usize = (nh >> shift) as usize;
            let nrank: u8 = (((nh << p) | sentinel).leading_zeros() + 1) as u8;
            ring[slot] = (nidx, nrank);
            unsafe {
                Self::prefetch_reg_write(base.add(nidx));
                let dst: *mut u8 = base.add(idx);
                if rank > *dst {
                    *dst = rank;
                }
            }
            i += 1;
        }
        while i < len {
            let slot: usize = i & (HLL_BATCH_PREFETCH - 1);
            let (idx, rank): (usize, u8) = ring[slot];
            unsafe {
                let dst: *mut u8 = base.add(idx);
                if rank > *dst {
                    *dst = rank;
                }
            }
            i += 1;
        }
    }

    /// Register-wise unsigned byte max merge using x86_64 AVX2 256-bit vectors (4x unrolled).
    ///
    /// # Arguments
    ///
    /// - `&mut [u8]` - Destination registers (power-of-two length `>= 16`).
    /// - `&[u8]` - Source registers of identical length.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn merge_regs_avx2(dst: &mut [u8], src: &[u8]) {
        let len: usize = dst.len();
        let d_base: *mut u8 = dst.as_mut_ptr();
        let s_base: *const u8 = src.as_ptr();
        let mut idx: usize = 0;
        unsafe {
            while idx + 128 <= len {
                let d0: __m256i = _mm256_loadu_si256(d_base.add(idx).cast::<__m256i>());
                let s0: __m256i = _mm256_loadu_si256(s_base.add(idx).cast::<__m256i>());
                let d1: __m256i = _mm256_loadu_si256(d_base.add(idx + 32).cast::<__m256i>());
                let s1: __m256i = _mm256_loadu_si256(s_base.add(idx + 32).cast::<__m256i>());
                let d2: __m256i = _mm256_loadu_si256(d_base.add(idx + 64).cast::<__m256i>());
                let s2: __m256i = _mm256_loadu_si256(s_base.add(idx + 64).cast::<__m256i>());
                let d3: __m256i = _mm256_loadu_si256(d_base.add(idx + 96).cast::<__m256i>());
                let s3: __m256i = _mm256_loadu_si256(s_base.add(idx + 96).cast::<__m256i>());
                _mm256_storeu_si256(d_base.add(idx).cast::<__m256i>(), _mm256_max_epu8(d0, s0));
                _mm256_storeu_si256(
                    d_base.add(idx + 32).cast::<__m256i>(),
                    _mm256_max_epu8(d1, s1),
                );
                _mm256_storeu_si256(
                    d_base.add(idx + 64).cast::<__m256i>(),
                    _mm256_max_epu8(d2, s2),
                );
                _mm256_storeu_si256(
                    d_base.add(idx + 96).cast::<__m256i>(),
                    _mm256_max_epu8(d3, s3),
                );
                idx += 128;
            }
            while idx + 32 <= len {
                let d: __m256i = _mm256_loadu_si256(d_base.add(idx).cast::<__m256i>());
                let s: __m256i = _mm256_loadu_si256(s_base.add(idx).cast::<__m256i>());
                _mm256_storeu_si256(d_base.add(idx).cast::<__m256i>(), _mm256_max_epu8(d, s));
                idx += 32;
            }
            while idx + 16 <= len {
                let d: __m128i = _mm_loadu_si128(d_base.add(idx).cast::<__m128i>());
                let s: __m128i = _mm_loadu_si128(s_base.add(idx).cast::<__m128i>());
                _mm_storeu_si128(d_base.add(idx).cast::<__m128i>(), _mm_max_epu8(d, s));
                idx += 16;
            }
        }
    }

    /// Register-wise unsigned byte max merge using baseline x86_64 SSE2 128-bit vectors (4x unrolled).
    ///
    /// # Arguments
    ///
    /// - `&mut [u8]` - Destination registers (power-of-two length `>= 16`).
    /// - `&[u8]` - Source registers of identical length.
    #[cfg(target_arch = "x86_64")]
    #[cfg(not(target_feature = "avx2"))]
    fn merge_regs_sse2(dst: &mut [u8], src: &[u8]) {
        let len: usize = dst.len();
        let d_base: *mut u8 = dst.as_mut_ptr();
        let s_base: *const u8 = src.as_ptr();
        let mut idx: usize = 0;
        unsafe {
            while idx + 64 <= len {
                let d0: __m128i = _mm_loadu_si128(d_base.add(idx).cast::<__m128i>());
                let s0: __m128i = _mm_loadu_si128(s_base.add(idx).cast::<__m128i>());
                let d1: __m128i = _mm_loadu_si128(d_base.add(idx + 16).cast::<__m128i>());
                let s1: __m128i = _mm_loadu_si128(s_base.add(idx + 16).cast::<__m128i>());
                let d2: __m128i = _mm_loadu_si128(d_base.add(idx + 32).cast::<__m128i>());
                let s2: __m128i = _mm_loadu_si128(s_base.add(idx + 32).cast::<__m128i>());
                let d3: __m128i = _mm_loadu_si128(d_base.add(idx + 48).cast::<__m128i>());
                let s3: __m128i = _mm_loadu_si128(s_base.add(idx + 48).cast::<__m128i>());
                _mm_storeu_si128(d_base.add(idx).cast::<__m128i>(), _mm_max_epu8(d0, s0));
                _mm_storeu_si128(d_base.add(idx + 16).cast::<__m128i>(), _mm_max_epu8(d1, s1));
                _mm_storeu_si128(d_base.add(idx + 32).cast::<__m128i>(), _mm_max_epu8(d2, s2));
                _mm_storeu_si128(d_base.add(idx + 48).cast::<__m128i>(), _mm_max_epu8(d3, s3));
                idx += 64;
            }
            while idx + 16 <= len {
                let d: __m128i = _mm_loadu_si128(d_base.add(idx).cast::<__m128i>());
                let s: __m128i = _mm_loadu_si128(s_base.add(idx).cast::<__m128i>());
                _mm_storeu_si128(d_base.add(idx).cast::<__m128i>(), _mm_max_epu8(d, s));
                idx += 16;
            }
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
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let len: usize = registers.len();
            let d_base: *mut u8 = registers.as_mut_ptr();
            let s_base: *const u8 = other_regs.as_ptr();
            let mut idx: usize = 0;
            unsafe {
                while idx + 64 <= len {
                    let m0: uint8x16_t =
                        vmaxq_u8(vld1q_u8(d_base.add(idx)), vld1q_u8(s_base.add(idx)));
                    let m1: uint8x16_t = vmaxq_u8(
                        vld1q_u8(d_base.add(idx + 16)),
                        vld1q_u8(s_base.add(idx + 16)),
                    );
                    let m2: uint8x16_t = vmaxq_u8(
                        vld1q_u8(d_base.add(idx + 32)),
                        vld1q_u8(s_base.add(idx + 32)),
                    );
                    let m3: uint8x16_t = vmaxq_u8(
                        vld1q_u8(d_base.add(idx + 48)),
                        vld1q_u8(s_base.add(idx + 48)),
                    );
                    vst1q_u8(d_base.add(idx), m0);
                    vst1q_u8(d_base.add(idx + 16), m1);
                    vst1q_u8(d_base.add(idx + 32), m2);
                    vst1q_u8(d_base.add(idx + 48), m3);
                    idx += 64;
                }
                while idx + 16 <= len {
                    let m: uint8x16_t =
                        vmaxq_u8(vld1q_u8(d_base.add(idx)), vld1q_u8(s_base.add(idx)));
                    vst1q_u8(d_base.add(idx), m);
                    idx += 16;
                }
            }
            true
        }
        #[cfg(target_arch = "x86_64")]
        {
            #[cfg(target_feature = "avx2")]
            unsafe {
                Self::merge_regs_avx2(registers, other_regs);
            }
            #[cfg(not(target_feature = "avx2"))]
            {
                #[cfg(not(debug_assertions))]
                if has_x86_avx2() {
                    unsafe {
                        Self::merge_regs_avx2(registers, other_regs);
                    }
                    return true;
                }
                Self::merge_regs_sse2(registers, other_regs);
            }
            true
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(target_arch = "x86_64"))]
        {
            for (dst, &src) in registers.iter_mut().zip(other_regs.iter()) {
                *dst = (*dst).max(src);
            }
            true
        }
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
        let mut h0: [u32; 65] = [0u32; 65];
        let mut h1: [u32; 65] = [0u32; 65];
        let mut h2: [u32; 65] = [0u32; 65];
        let mut h3: [u32; 65] = [0u32; 65];
        let (quads, _): (&[[u8; 4]], &[u8]) = registers.as_chunks::<4>();
        for &[r0, r1, r2, r3] in quads {
            unsafe {
                *h0.get_unchecked_mut(usize::from(r0).min(64)) += 1;
                *h1.get_unchecked_mut(usize::from(r1).min(64)) += 1;
                *h2.get_unchecked_mut(usize::from(r2).min(64)) += 1;
                *h3.get_unchecked_mut(usize::from(r3).min(64)) += 1;
            }
        }
        let zeros: usize = (h0[0] + h1[0] + h2[0] + h3[0]) as usize;
        let mut sum: f64 = 0.0;
        let mut i: usize = 0;
        while i < 65 {
            let count: u32 = h0[i] + h1[i] + h2[i] + h3[i];
            sum += (count as f64) * HLL_POW2_NEG[i];
            i += 1;
        }
        let raw: f64 = alpha * mf * mf / sum;
        if raw <= 2.5 * mf && zeros > 0 {
            mf * (mf / (zeros as f64)).ln()
        } else {
            raw
        }
    }
}
