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
        let spec_len: usize = unsafe { items.get_unchecked(0).len() };
        let use_uniform_8_16: bool = (8..=16).contains(&spec_len);
        let use_uniform_17_32: bool = (17..=32).contains(&spec_len);
        let mut uniform_active: bool = use_uniform_8_16 || use_uniform_17_32;
        let mut init: usize = 0;
        while init < HLL_BATCH_PREFETCH {
            let k0: &[u8] = unsafe { items.get_unchecked(init) };
            let k1: &[u8] = unsafe { items.get_unchecked(init + 1) };
            let k2: &[u8] = unsafe { items.get_unchecked(init + 2) };
            let k3: &[u8] = unsafe { items.get_unchecked(init + 3) };
            let hs: [u64; 4] = if uniform_active
                && ((k0.len() ^ spec_len)
                    | (k1.len() ^ spec_len)
                    | (k2.len() ^ spec_len)
                    | (k3.len() ^ spec_len))
                    == 0
            {
                let ptrs: [*const u8; 4] = [k0.as_ptr(), k1.as_ptr(), k2.as_ptr(), k3.as_ptr()];
                if use_uniform_17_32 {
                    unsafe { hash_one_4_same_len_17_32(ptrs, spec_len) }
                } else {
                    unsafe { hash_one_4_same_len_8_16(ptrs, spec_len) }
                }
            } else {
                uniform_active = false;
                hash_one_4(k0, k1, k2, k3)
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
        if uniform_active && use_uniform_17_32 {
            while i + 4 <= main_end {
                let next: usize = i + HLL_BATCH_PREFETCH;
                let k0: &[u8] = unsafe { items.get_unchecked(next) };
                let k1: &[u8] = unsafe { items.get_unchecked(next + 1) };
                let k2: &[u8] = unsafe { items.get_unchecked(next + 2) };
                let k3: &[u8] = unsafe { items.get_unchecked(next + 3) };
                if ((k0.len() ^ spec_len)
                    | (k1.len() ^ spec_len)
                    | (k2.len() ^ spec_len)
                    | (k3.len() ^ spec_len))
                    != 0
                {
                    break;
                }
                let s0: usize = i & (HLL_BATCH_PREFETCH - 1);
                let r0: (usize, u8) = ring[s0];
                let r1: (usize, u8) = ring[s0 + 1];
                let r2: (usize, u8) = ring[s0 + 2];
                let r3: (usize, u8) = ring[s0 + 3];
                let hs: [u64; 4] = unsafe {
                    hash_one_4_same_len_17_32(
                        [k0.as_ptr(), k1.as_ptr(), k2.as_ptr(), k3.as_ptr()],
                        spec_len,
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
        } else if uniform_active {
            while i + 4 <= main_end {
                let next: usize = i + HLL_BATCH_PREFETCH;
                let k0: &[u8] = unsafe { items.get_unchecked(next) };
                let k1: &[u8] = unsafe { items.get_unchecked(next + 1) };
                let k2: &[u8] = unsafe { items.get_unchecked(next + 2) };
                let k3: &[u8] = unsafe { items.get_unchecked(next + 3) };
                if ((k0.len() ^ spec_len)
                    | (k1.len() ^ spec_len)
                    | (k2.len() ^ spec_len)
                    | (k3.len() ^ spec_len))
                    != 0
                {
                    break;
                }
                let s0: usize = i & (HLL_BATCH_PREFETCH - 1);
                let r0: (usize, u8) = ring[s0];
                let r1: (usize, u8) = ring[s0 + 1];
                let r2: (usize, u8) = ring[s0 + 2];
                let r3: (usize, u8) = ring[s0 + 3];
                let hs: [u64; 4] = unsafe {
                    hash_one_4_same_len_8_16(
                        [k0.as_ptr(), k1.as_ptr(), k2.as_ptr(), k3.as_ptr()],
                        spec_len,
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
        }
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

    /// Accumulates `sum(2^(-min(r, 64)))` and zero-register count using x86_64 AVX2 direct IEEE-754 `f64` exponent synthesis.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Register slice with power-of-two length `>= 32`.
    ///
    /// # Returns
    ///
    /// - `(f64, usize)` - Harmonic sum and count of zero registers.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn harmonic_sum_avx2(registers: &[u8]) -> (f64, usize) {
        let len: usize = registers.len();
        let ptr: *const u8 = registers.as_ptr();
        unsafe {
            let vzero: __m256i = _mm256_setzero_si256();
            let v64: __m256i = _mm256_set1_epi8(64);
            let v1023: __m256i = _mm256_set1_epi16(1023);
            let mut acc0: __m256d = _mm256_setzero_pd();
            let mut acc1: __m256d = _mm256_setzero_pd();
            let mut acc2: __m256d = _mm256_setzero_pd();
            let mut acc3: __m256d = _mm256_setzero_pd();
            let mut zeros: usize = 0;
            let mut idx: usize = 0;
            while idx + 32 <= len {
                let v: __m256i = _mm256_loadu_si256(ptr.add(idx).cast::<__m256i>());
                zeros += (_mm256_movemask_epi8(_mm256_cmpeq_epi8(v, vzero)) as u32).count_ones()
                    as usize;
                let r: __m256i = _mm256_min_epu8(v, v64);
                let e_lo: __m256i =
                    _mm256_slli_epi16(_mm256_sub_epi16(v1023, _mm256_unpacklo_epi8(r, vzero)), 4);
                let e_hi: __m256i =
                    _mm256_slli_epi16(_mm256_sub_epi16(v1023, _mm256_unpackhi_epi8(r, vzero)), 4);
                let z0: __m256i = _mm256_unpacklo_epi16(vzero, e_lo);
                let z1: __m256i = _mm256_unpackhi_epi16(vzero, e_lo);
                let z2: __m256i = _mm256_unpacklo_epi16(vzero, e_hi);
                let z3: __m256i = _mm256_unpackhi_epi16(vzero, e_hi);
                acc0 = _mm256_add_pd(acc0, _mm256_castsi256_pd(_mm256_unpacklo_epi32(vzero, z0)));
                acc1 = _mm256_add_pd(acc1, _mm256_castsi256_pd(_mm256_unpackhi_epi32(vzero, z0)));
                acc2 = _mm256_add_pd(acc2, _mm256_castsi256_pd(_mm256_unpacklo_epi32(vzero, z1)));
                acc3 = _mm256_add_pd(acc3, _mm256_castsi256_pd(_mm256_unpackhi_epi32(vzero, z1)));
                acc0 = _mm256_add_pd(acc0, _mm256_castsi256_pd(_mm256_unpacklo_epi32(vzero, z2)));
                acc1 = _mm256_add_pd(acc1, _mm256_castsi256_pd(_mm256_unpackhi_epi32(vzero, z2)));
                acc2 = _mm256_add_pd(acc2, _mm256_castsi256_pd(_mm256_unpacklo_epi32(vzero, z3)));
                acc3 = _mm256_add_pd(acc3, _mm256_castsi256_pd(_mm256_unpackhi_epi32(vzero, z3)));
                idx += 32;
            }
            let sum_v: __m256d =
                _mm256_add_pd(_mm256_add_pd(acc0, acc1), _mm256_add_pd(acc2, acc3));
            let lo128: __m128d = _mm256_castpd256_pd128(sum_v);
            let hi128: __m128d = _mm256_extractf128_pd(sum_v, 1);
            let pair: __m128d = _mm_add_pd(lo128, hi128);
            let sum: f64 = _mm_cvtsd_f64(_mm_add_pd(pair, _mm_unpackhi_pd(pair, pair)));
            (sum, zeros)
        }
    }

    /// Accumulates `sum(2^(-min(r, 64)))` and zero-register count using x86_64 SSE2 direct IEEE-754 `f64` exponent synthesis.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Register slice with power-of-two length `>= 16`.
    ///
    /// # Returns
    ///
    /// - `(f64, usize)` - Harmonic sum and count of zero registers.
    #[cfg(target_arch = "x86_64")]
    fn harmonic_sum_sse2(registers: &[u8]) -> (f64, usize) {
        let len: usize = registers.len();
        let ptr: *const u8 = registers.as_ptr();
        unsafe {
            let vzero: __m128i = _mm_setzero_si128();
            let v64: __m128i = _mm_set1_epi8(64);
            let v1023: __m128i = _mm_set1_epi16(1023);
            let mut acc0: __m128d = _mm_setzero_pd();
            let mut acc1: __m128d = _mm_setzero_pd();
            let mut acc2: __m128d = _mm_setzero_pd();
            let mut acc3: __m128d = _mm_setzero_pd();
            let mut zeros: usize = 0;
            let mut idx: usize = 0;
            while idx + 16 <= len {
                let v: __m128i = _mm_loadu_si128(ptr.add(idx).cast::<__m128i>());
                zeros += (_mm_movemask_epi8(_mm_cmpeq_epi8(v, vzero)) as u32).count_ones() as usize;
                let r: __m128i = _mm_min_epu8(v, v64);
                let e_lo: __m128i =
                    _mm_slli_epi16(_mm_sub_epi16(v1023, _mm_unpacklo_epi8(r, vzero)), 4);
                let e_hi: __m128i =
                    _mm_slli_epi16(_mm_sub_epi16(v1023, _mm_unpackhi_epi8(r, vzero)), 4);
                let z0: __m128i = _mm_unpacklo_epi16(vzero, e_lo);
                let z1: __m128i = _mm_unpackhi_epi16(vzero, e_lo);
                let z2: __m128i = _mm_unpacklo_epi16(vzero, e_hi);
                let z3: __m128i = _mm_unpackhi_epi16(vzero, e_hi);
                acc0 = _mm_add_pd(acc0, _mm_castsi128_pd(_mm_unpacklo_epi32(vzero, z0)));
                acc1 = _mm_add_pd(acc1, _mm_castsi128_pd(_mm_unpackhi_epi32(vzero, z0)));
                acc2 = _mm_add_pd(acc2, _mm_castsi128_pd(_mm_unpacklo_epi32(vzero, z1)));
                acc3 = _mm_add_pd(acc3, _mm_castsi128_pd(_mm_unpackhi_epi32(vzero, z1)));
                acc0 = _mm_add_pd(acc0, _mm_castsi128_pd(_mm_unpacklo_epi32(vzero, z2)));
                acc1 = _mm_add_pd(acc1, _mm_castsi128_pd(_mm_unpackhi_epi32(vzero, z2)));
                acc2 = _mm_add_pd(acc2, _mm_castsi128_pd(_mm_unpacklo_epi32(vzero, z3)));
                acc3 = _mm_add_pd(acc3, _mm_castsi128_pd(_mm_unpackhi_epi32(vzero, z3)));
                idx += 16;
            }
            let pair: __m128d = _mm_add_pd(_mm_add_pd(acc0, acc1), _mm_add_pd(acc2, acc3));
            let sum: f64 = _mm_cvtsd_f64(_mm_add_pd(pair, _mm_unpackhi_pd(pair, pair)));
            (sum, zeros)
        }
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
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        let (sum, zeros): (f64, usize) = unsafe {
            let ptr: *const u8 = registers.as_ptr();
            let vzero8: uint8x16_t = vdupq_n_u8(0);
            let v16: uint8x16_t = vdupq_n_u8(16);
            let lut_hi: uint8x16_t = vld1q_u8(HLL_LUT_HI.as_ptr());
            let lut_lo: uint8x16_t = vld1q_u8(HLL_LUT_LO.as_ptr());
            let mut total_zeros: usize = 0;
            let mut total_hi: u64 = 0;
            let mut total_lo: u64 = 0;
            let mut total_hi2: u64 = 0;
            let mut total_lo2: u64 = 0;
            let mut tail_sum: f64 = 0.0;
            let mut chunk_start: usize = 0;
            while chunk_start < m {
                let chunk_end: usize = (chunk_start + 2048).min(m);
                let mut z_acc: uint8x16_t = vzero8;
                let mut max_v: uint8x16_t = vzero8;
                let mut hi_acc: uint16x8_t = vdupq_n_u16(0);
                let mut lo_acc: uint16x8_t = vdupq_n_u16(0);
                let mut idx: usize = chunk_start;
                while idx + 32 <= chunk_end {
                    let v0: uint8x16_t = vld1q_u8(ptr.add(idx));
                    let v1: uint8x16_t = vld1q_u8(ptr.add(idx + 16));
                    z_acc = vsubq_u8(z_acc, vceqq_u8(v0, vzero8));
                    z_acc = vsubq_u8(z_acc, vceqq_u8(v1, vzero8));
                    max_v = vmaxq_u8(max_v, vmaxq_u8(v0, v1));
                    hi_acc = vpadalq_u8(hi_acc, vqtbl1q_u8(lut_hi, v0));
                    lo_acc = vpadalq_u8(lo_acc, vqtbl1q_u8(lut_lo, v0));
                    hi_acc = vpadalq_u8(hi_acc, vqtbl1q_u8(lut_hi, v1));
                    lo_acc = vpadalq_u8(lo_acc, vqtbl1q_u8(lut_lo, v1));
                    idx += 32;
                }
                if idx < chunk_end {
                    let v0: uint8x16_t = vld1q_u8(ptr.add(idx));
                    z_acc = vsubq_u8(z_acc, vceqq_u8(v0, vzero8));
                    max_v = vmaxq_u8(max_v, v0);
                    hi_acc = vpadalq_u8(hi_acc, vqtbl1q_u8(lut_hi, v0));
                    lo_acc = vpadalq_u8(lo_acc, vqtbl1q_u8(lut_lo, v0));
                }
                total_zeros += usize::from(vaddlvq_u8(z_acc));
                total_hi += u64::from(vaddlvq_u16(hi_acc));
                total_lo += u64::from(vaddlvq_u16(lo_acc));
                let chunk_max: u8 = vmaxvq_u8(max_v);
                if chunk_max >= 16 {
                    let mut hi2_acc: uint16x8_t = vdupq_n_u16(0);
                    let mut lo2_acc: uint16x8_t = vdupq_n_u16(0);
                    let mut tidx: usize = chunk_start;
                    while tidx < chunk_end {
                        let v: uint8x16_t = vld1q_u8(ptr.add(tidx));
                        let vs: uint8x16_t = vsubq_u8(v, v16);
                        hi2_acc = vpadalq_u8(hi2_acc, vqtbl1q_u8(lut_hi, vs));
                        lo2_acc = vpadalq_u8(lo2_acc, vqtbl1q_u8(lut_lo, vs));
                        tidx += 16;
                    }
                    total_hi2 += u64::from(vaddlvq_u16(hi2_acc));
                    total_lo2 += u64::from(vaddlvq_u16(lo2_acc));
                    if chunk_max >= 32 {
                        let mut ridx: usize = chunk_start;
                        while ridx < chunk_end {
                            let reg: u8 = *ptr.add(ridx);
                            if reg >= 32 {
                                tail_sum += *HLL_POW2_NEG.get_unchecked(usize::from(reg).min(64));
                            }
                            ridx += 1;
                        }
                    }
                }
                chunk_start = chunk_end;
            }
            let main_sum: f64 = (((total_hi << 8) + total_lo) as f64) * (1.0 / 32_768.0);
            let mid_sum: f64 = (((total_hi2 << 8) + total_lo2) as f64) * (1.0 / 2_147_483_648.0);
            (main_sum + mid_sum + tail_sum, total_zeros)
        };
        #[cfg(target_arch = "x86_64")]
        let (sum, zeros): (f64, usize) = {
            #[cfg(target_feature = "avx2")]
            {
                if m >= 32 {
                    unsafe { Self::harmonic_sum_avx2(registers) }
                } else {
                    Self::harmonic_sum_sse2(registers)
                }
            }
            #[cfg(not(target_feature = "avx2"))]
            {
                #[cfg(not(debug_assertions))]
                if m >= 32 && has_x86_avx2() {
                    unsafe { Self::harmonic_sum_avx2(registers) }
                } else {
                    Self::harmonic_sum_sse2(registers)
                }
                #[cfg(debug_assertions)]
                {
                    Self::harmonic_sum_sse2(registers)
                }
            }
        };
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(target_arch = "x86_64"))]
        let (sum, zeros): (f64, usize) = {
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
            let z: usize = (h0[0] + h1[0] + h2[0] + h3[0]) as usize;
            let mut s: f64 = 0.0;
            let mut i: usize = 0;
            while i < 65 {
                let count: u32 = h0[i] + h1[i] + h2[i] + h3[i];
                s += (count as f64) * HLL_POW2_NEG[i];
                i += 1;
            }
            (s, z)
        };
        let raw: f64 = alpha * mf * mf / sum;
        if raw <= 2.5 * mf && zeros > 0 {
            mf * (mf / (zeros as f64)).ln()
        } else {
            raw
        }
    }
}
