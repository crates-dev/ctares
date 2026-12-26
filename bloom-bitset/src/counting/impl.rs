use super::*;

/// Core insertion, deletion, and membership methods for [`CountingBloomFilter`].
impl CountingBloomFilter {
    /// Constructs a [`CountingBloomFilter`] sized for `expected_items` and target `false_positive_rate`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Expected number of active elements (`>= 1`).
    /// - `f64` - Target false positive probability in `(0.0, 1.0)`.
    ///
    /// # Returns
    ///
    /// - `Self` - Sized 4-bit counting Bloom filter.
    pub fn with_rate(expected_items: usize, false_positive_rate: f64) -> Self {
        let items: f64 = (expected_items.max(1)) as f64;
        let fpr: f64 = false_positive_rate.clamp(1e-9, 0.5);
        let ln2_sq: f64 = LN_2 * LN_2;
        let min_slots: usize = ((-items * fpr.ln() / ln2_sq).ceil() as usize).max(64);
        let k: u32 = ((min_slots as f64 / items) * LN_2).round().clamp(1.0, 16.0) as u32;
        let slots: usize = min_slots.checked_next_power_of_two().unwrap_or(min_slots);
        Self::with_slots(slots, k)
    }

    /// Constructs a [`CountingBloomFilter`] with explicit `slot_count` and `hash_count`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Total 4-bit counter slots (`>= 2`).
    /// - `u32` - Number of probes per element (`1..=16`).
    ///
    /// # Returns
    ///
    /// - `Self` - Empty counting Bloom filter.
    pub fn with_slots(slot_count: usize, hash_count: u32) -> Self {
        let slots: usize = slot_count.max(2);
        let word_len: usize = slots.div_ceil(8);
        let slot_mask: usize = if slots.is_power_of_two() {
            slots - 1
        } else {
            0
        };
        let block_count: usize = if slots >= 128 && (slots & 127) == 0 {
            slots >> 7
        } else {
            0
        };
        Self {
            nibbles: vec![0u32; word_len],
            slot_count: slots,
            slot_mask,
            block_count,
            hash_count: hash_count.clamp(1, 16),
        }
    }

    /// Reads the 4-bit counter at `slot`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Counter index in `0..slot_count`.
    ///
    /// # Returns
    ///
    /// - `u8` - Counter value in `0..=15`.
    #[inline(always)]
    fn get_counter(&self, slot: usize) -> u8 {
        let Self { nibbles, .. } = self;
        let word: u32 = unsafe { *nibbles.get_unchecked(slot >> 3) };
        let shift: u32 = ((slot & 7) as u32) << 2;
        ((word >> shift) & u32::from(MAX_NIBBLE)) as u8
    }

    /// Writes a 4-bit counter `val` (`0..=15`) into `slot`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Counter index in `0..slot_count`.
    /// - `u8` - New 4-bit value (`0..=15`).
    #[inline(always)]
    fn set_counter(&mut self, slot: usize, val: u8) {
        let Self { nibbles, .. } = self;
        let shift: u32 = ((slot & 7) as u32) << 2;
        let word: &mut u32 = unsafe { nibbles.get_unchecked_mut(slot >> 3) };
        let mask: u32 = u32::from(MAX_NIBBLE) << shift;
        *word = (*word & !mask) | (u32::from(val & MAX_NIBBLE) << shift);
    }

    /// Maps a 64-bit probe word onto `0..slot_count`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Probe hash value.
    ///
    /// # Returns
    ///
    /// - `usize` - Target counter slot index.
    #[inline(always)]
    fn map_probe(&self, probe: u64) -> usize {
        let Self {
            slot_count,
            slot_mask,
            ..
        } = self;
        if *slot_mask != 0 {
            (probe as usize) & *slot_mask
        } else {
            (((probe as u128).wrapping_mul(*slot_count as u128)) >> 64) as usize
        }
    }

    /// Computes NEON per-lane nibble shift counts and active-lane masks for a 128-nibble block.
    ///
    /// # Arguments
    ///
    /// - `u64` - Secondary 64-bit hash word.
    /// - `u32` - Active probe count (`1..=16`).
    ///
    /// # Returns
    ///
    /// - `([int32x4_t; 4], [uint32x4_t; 4])` - Shift vectors (`0,4,..,28`) and active-lane masks.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    fn build_nibble_lanes_neon(h2: u64, hash_count: u32) -> ([int32x4_t; 4], [uint32x4_t; 4]) {
        unsafe {
            let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
            let vrot: uint32x4_t = vdupq_n_u32(((h2 >> 32) as u32) & 15);
            let v15: uint32x4_t = vdupq_n_u32(15);
            let vk: uint32x4_t = vdupq_n_u32(hash_count);
            let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
            let idx_ptr: *const u32 = LANE_INDICES.as_ptr();
            let s0: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                vmulq_u32(vh, vld1q_u32(salt_ptr)),
            )));
            let s1: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                vmulq_u32(vh, vld1q_u32(salt_ptr.add(4))),
            )));
            let s2: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                vmulq_u32(vh, vld1q_u32(salt_ptr.add(8))),
            )));
            let s3: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                vmulq_u32(vh, vld1q_u32(salt_ptr.add(12))),
            )));
            let a0: uint32x4_t = vcltq_u32(vandq_u32(vsubq_u32(vld1q_u32(idx_ptr), vrot), v15), vk);
            let a1: uint32x4_t = vcltq_u32(
                vandq_u32(vsubq_u32(vld1q_u32(idx_ptr.add(4)), vrot), v15),
                vk,
            );
            let a2: uint32x4_t = vcltq_u32(
                vandq_u32(vsubq_u32(vld1q_u32(idx_ptr.add(8)), vrot), v15),
                vk,
            );
            let a3: uint32x4_t = vcltq_u32(
                vandq_u32(vsubq_u32(vld1q_u32(idx_ptr.add(12)), vrot), v15),
                vk,
            );
            ([s0, s1, s2, s3], [a0, a1, a2, a3])
        }
    }

    /// Increments up to 8 4-bit counters in a 256-bit half-block with saturation using x86_64 AVX2.
    ///
    /// # Arguments
    ///
    /// - `*mut u32` - Pointer to the 8 `u32` words of the target half-block.
    /// - `u64` - Secondary 64-bit hash word.
    /// - `u32` - Active probe count (`1..=8`).
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn insert_half_avx2(ptr: *mut u32, h2: u64, k: u32) {
        unsafe {
            let vh: __m256i = _mm256_set1_epi32(h2 as i32);
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let salt: __m256i = _mm256_loadu_si256(BLOOM_SALT.as_ptr().cast::<__m256i>());
            let shifts: __m256i = _mm256_sllv_epi32(
                _mm256_srli_epi32(_mm256_mullo_epi32(vh, salt), 29),
                _mm256_set1_epi32(2),
            );
            let nib: __m256i = _mm256_loadu_si256(
                ACTIVE_NIBBLE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let one: __m256i = _mm256_loadu_si256(
                ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let cur: __m256i = _mm256_loadu_si256(ptr.cast::<__m256i>());
            let mask: __m256i = _mm256_sllv_epi32(nib, shifts);
            let sat: __m256i = _mm256_cmpeq_epi32(_mm256_and_si256(cur, mask), mask);
            let inc: __m256i = _mm256_andnot_si256(sat, _mm256_sllv_epi32(one, shifts));
            _mm256_storeu_si256(ptr.cast::<__m256i>(), _mm256_add_epi32(cur, inc));
        }
    }

    /// Decrements up to 8 non-zero 4-bit counters in a 256-bit half-block using x86_64 AVX2.
    ///
    /// # Arguments
    ///
    /// - `*mut u32` - Pointer to the 8 `u32` words of the target half-block.
    /// - `u64` - Secondary 64-bit hash word.
    /// - `u32` - Active probe count (`1..=8`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if all active counters were non-zero and decremented.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn remove_half_avx2(ptr: *mut u32, h2: u64, k: u32) -> bool {
        unsafe {
            let vh: __m256i = _mm256_set1_epi32(h2 as i32);
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let salt: __m256i = _mm256_loadu_si256(BLOOM_SALT.as_ptr().cast::<__m256i>());
            let shifts: __m256i = _mm256_sllv_epi32(
                _mm256_srli_epi32(_mm256_mullo_epi32(vh, salt), 29),
                _mm256_set1_epi32(2),
            );
            let nib: __m256i = _mm256_loadu_si256(
                ACTIVE_NIBBLE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let one: __m256i = _mm256_loadu_si256(
                ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let cur: __m256i = _mm256_loadu_si256(ptr.cast::<__m256i>());
            let mask: __m256i = _mm256_sllv_epi32(nib, shifts);
            let val: __m256i = _mm256_and_si256(cur, mask);
            let is_zero: __m256i = _mm256_cmpeq_epi32(val, _mm256_set1_epi32(0));
            if _mm256_testz_si256(is_zero, mask) == 0 {
                return false;
            }
            let sat: __m256i = _mm256_cmpeq_epi32(val, mask);
            let dec: __m256i = _mm256_andnot_si256(sat, _mm256_sllv_epi32(one, shifts));
            _mm256_storeu_si256(ptr.cast::<__m256i>(), _mm256_sub_epi32(cur, dec));
            true
        }
    }

    /// Tests whether up to 8 active 4-bit counters in a 256-bit half-block are non-zero via AVX2.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Pointer to the 8 `u32` words of the target half-block.
    /// - `u64` - Secondary 64-bit hash word.
    /// - `u32` - Active probe count (`1..=8`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every active counter is non-zero.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn contains_half_avx2(ptr: *const u32, h2: u64, k: u32) -> bool {
        unsafe {
            let vh: __m256i = _mm256_set1_epi32(h2 as i32);
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let salt: __m256i = _mm256_loadu_si256(BLOOM_SALT.as_ptr().cast::<__m256i>());
            let shifts: __m256i = _mm256_sllv_epi32(
                _mm256_srli_epi32(_mm256_mullo_epi32(vh, salt), 29),
                _mm256_set1_epi32(2),
            );
            let nib: __m256i = _mm256_loadu_si256(
                ACTIVE_NIBBLE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let cur: __m256i = _mm256_loadu_si256(ptr.cast::<__m256i>());
            let mask: __m256i = _mm256_sllv_epi32(nib, shifts);
            let val: __m256i = _mm256_and_si256(cur, mask);
            let is_zero: __m256i = _mm256_cmpeq_epi32(val, _mm256_set1_epi32(0));
            _mm256_testz_si256(is_zero, mask) != 0
        }
    }

    /// Issues a non-faulting L1 read prefetch hint for `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Target counter word address to prefetch.
    #[inline(always)]
    unsafe fn prefetch_read(ptr: *const u32) {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            asm!(
                "prfm pldl1keep, [{ptr}]",
                ptr = in(reg) ptr,
                options(nostack, preserves_flags, readonly),
            );
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            let _: *const u32 = ptr;
        }
    }

    /// Issues a non-faulting L1 write-intent prefetch hint for `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Target counter word address to prefetch for mutation.
    #[inline(always)]
    unsafe fn prefetch_write(ptr: *const u32) {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            asm!(
                "prfm pstl1keep, [{ptr}]",
                ptr = in(reg) ptr,
                options(nostack, preserves_flags, readonly),
            );
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            let _: *const u32 = ptr;
        }
    }

    /// Inserts `item`, saturating any counter that reaches `15` to prevent overflow wrap.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Element bytes to insert.
    #[inline(always)]
    pub fn insert(&mut self, item: &[u8]) {
        let (h1, h2): (u64, u64) = hash_pair(item);
        self.insert_hashed(h1, h2);
    }

    /// Increments up to 8 counters in a precomputed 256-bit half-block without recomputing fast-range reduction.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed 256-bit half-block index.
    /// - `u64` - Secondary 64-bit hash deriving intra-block nibble positions.
    #[inline(always)]
    fn insert_half_at(&mut self, half_idx: usize, h2: u64) {
        let Self {
            nibbles,
            hash_count,
            ..
        } = self;
        let k: u32 = *hash_count;
        let base: usize = half_idx << 3;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                let rot: usize = ((h2 >> 32) as usize) & 7;
                let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
                let nib_ptr: *const u32 = ACTIVE_NIBBLE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr();
                let one_ptr: *const u32 = ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr();
                let s0: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                    vmulq_u32(vh, vld1q_u32(salt_ptr)),
                )));
                let s1: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                    vmulq_u32(vh, vld1q_u32(salt_ptr.add(4))),
                )));
                let ptr: *mut u32 = nibbles.as_mut_ptr().add(base);
                let b0: uint32x4_t = vld1q_u32(ptr);
                let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                let m0: uint32x4_t = vshlq_u32(vld1q_u32(nib_ptr), s0);
                let m1: uint32x4_t = vshlq_u32(vld1q_u32(nib_ptr.add(4)), s1);
                let inc0: uint32x4_t = vbicq_u32(
                    vshlq_u32(vld1q_u32(one_ptr), s0),
                    vceqq_u32(vandq_u32(b0, m0), m0),
                );
                let inc1: uint32x4_t = vbicq_u32(
                    vshlq_u32(vld1q_u32(one_ptr.add(4)), s1),
                    vceqq_u32(vandq_u32(b1, m1), m1),
                );
                vst1q_u32(ptr, vaddq_u32(b0, inc0));
                vst1q_u32(ptr.add(4), vaddq_u32(b1, inc1));
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        {
            unsafe {
                Self::insert_half_avx2(nibbles.as_mut_ptr().add(base), h2, k);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_avx2() {
                unsafe {
                    Self::insert_half_avx2(nibbles.as_mut_ptr().add(base), h2, k);
                }
                return;
            }
            let h_lo: u32 = h2 as u32;
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 7;
                let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                let word: &mut u32 = unsafe { nibbles.get_unchecked_mut(base + lane) };
                let cur: u32 = (*word >> shift) & u32::from(MAX_NIBBLE);
                if cur < u32::from(MAX_NIBBLE) {
                    *word += 1u32 << shift;
                }
                step += 1;
            }
        }
    }

    /// Inserts pre-hashed `(h1, h2)` into the counting Bloom filter.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash.
    /// - `u64` - Secondary 64-bit hash.
    #[inline(always)]
    fn insert_hashed(&mut self, h1: u64, h2: u64) {
        let Self {
            block_count,
            hash_count,
            ..
        } = self;
        let blocks: usize = *block_count;
        if blocks != 0 && *hash_count <= 8 {
            let half_count: usize = blocks << 1;
            let half_idx: usize = (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
            self.insert_half_at(half_idx, h2);
            return;
        }
        self.insert_slow(h1, h2);
    }

    /// Cold insert fallback for wide (`k > 8`) blocked filters and unblocked small filters.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash.
    /// - `u64` - Secondary 64-bit hash.
    #[cold]
    #[inline(never)]
    fn insert_slow(&mut self, h1: u64, h2: u64) {
        let Self {
            nibbles,
            block_count,
            hash_count,
            ..
        } = self;
        if *block_count != 0 {
            let k: u32 = *hash_count;
            let block_idx: usize =
                (((h1 as u128).wrapping_mul(*block_count as u128)) >> 64) as usize;
            let base: usize = block_idx << 4;
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                unsafe {
                    let (shifts, active): ([int32x4_t; 4], [uint32x4_t; 4]) =
                        Self::build_nibble_lanes_neon(h2, k);
                    let v15: uint32x4_t = vdupq_n_u32(u32::from(MAX_NIBBLE));
                    let vone: uint32x4_t = vdupq_n_u32(1);
                    let ptr: *mut u32 = nibbles.as_mut_ptr().add(base);
                    let b0: uint32x4_t = vld1q_u32(ptr);
                    let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                    let b2: uint32x4_t = vld1q_u32(ptr.add(8));
                    let b3: uint32x4_t = vld1q_u32(ptr.add(12));
                    let m0: uint32x4_t = vshlq_u32(v15, shifts[0]);
                    let m1: uint32x4_t = vshlq_u32(v15, shifts[1]);
                    let m2: uint32x4_t = vshlq_u32(v15, shifts[2]);
                    let m3: uint32x4_t = vshlq_u32(v15, shifts[3]);
                    let c0: uint32x4_t =
                        vandq_u32(active[0], vmvnq_u32(vceqq_u32(vandq_u32(b0, m0), m0)));
                    let c1: uint32x4_t =
                        vandq_u32(active[1], vmvnq_u32(vceqq_u32(vandq_u32(b1, m1), m1)));
                    let c2: uint32x4_t =
                        vandq_u32(active[2], vmvnq_u32(vceqq_u32(vandq_u32(b2, m2), m2)));
                    let c3: uint32x4_t =
                        vandq_u32(active[3], vmvnq_u32(vceqq_u32(vandq_u32(b3, m3), m3)));
                    vst1q_u32(
                        ptr,
                        vaddq_u32(b0, vandq_u32(vshlq_u32(vone, shifts[0]), c0)),
                    );
                    vst1q_u32(
                        ptr.add(4),
                        vaddq_u32(b1, vandq_u32(vshlq_u32(vone, shifts[1]), c1)),
                    );
                    vst1q_u32(
                        ptr.add(8),
                        vaddq_u32(b2, vandq_u32(vshlq_u32(vone, shifts[2]), c2)),
                    );
                    vst1q_u32(
                        ptr.add(12),
                        vaddq_u32(b3, vandq_u32(vshlq_u32(vone, shifts[3]), c3)),
                    );
                }
                return;
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                let h_lo: u32 = h2 as u32;
                let rot: usize = ((h2 >> 32) as usize) & 15;
                let mut step: usize = 0;
                while step < k as usize {
                    let lane: usize = (rot + step) & 15;
                    let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                    let word: &mut u32 = unsafe { nibbles.get_unchecked_mut(base + lane) };
                    let cur: u32 = (*word >> shift) & u32::from(MAX_NIBBLE);
                    if cur < u32::from(MAX_NIBBLE) {
                        *word += 1u32 << shift;
                    }
                    step += 1;
                }
                return;
            }
        }
        let k: u32 = self.hash_count();
        let step: u64 = h2 | 1;
        let mut probe: u64 = h1;
        for _ in 0..k {
            let idx: usize = self.map_probe(probe);
            let cur: u8 = self.get_counter(idx);
            if cur < MAX_NIBBLE {
                self.set_counter(idx, cur + 1);
            }
            probe = probe.wrapping_add(step);
        }
    }

    /// Removes one occurrence of `item` when all its counters are non-zero.
    ///
    /// Saturated counters (`15`) remain saturated to avoid introducing false negatives.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Element bytes to remove.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the item appeared present and counters were decremented.
    #[inline(always)]
    pub fn remove(&mut self, item: &[u8]) -> bool {
        let (h1, h2): (u64, u64) = hash_pair(item);
        let Self {
            nibbles,
            block_count,
            hash_count,
            ..
        } = self;
        let k: u32 = *hash_count;
        if *block_count != 0 && k <= 8 {
            let half_count: usize = *block_count << 1;
            let half_idx: usize = (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
            let base: usize = half_idx << 3;
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                unsafe {
                    let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                    let rot: usize = ((h2 >> 32) as usize) & 7;
                    let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
                    let nib_ptr: *const u32 = ACTIVE_NIBBLE_8
                        .get_unchecked((k - 1) as usize)
                        .get_unchecked(rot)
                        .as_ptr();
                    let one_ptr: *const u32 = ACTIVE_ONE_8
                        .get_unchecked((k - 1) as usize)
                        .get_unchecked(rot)
                        .as_ptr();
                    let s0: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                        vmulq_u32(vh, vld1q_u32(salt_ptr)),
                    )));
                    let s1: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                        vmulq_u32(vh, vld1q_u32(salt_ptr.add(4))),
                    )));
                    let ptr: *mut u32 = nibbles.as_mut_ptr().add(base);
                    let b0: uint32x4_t = vld1q_u32(ptr);
                    let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                    let m0: uint32x4_t = vshlq_u32(vld1q_u32(nib_ptr), s0);
                    let m1: uint32x4_t = vshlq_u32(vld1q_u32(nib_ptr.add(4)), s1);
                    let z0: uint32x4_t = vbicq_u32(m0, vtstq_u32(b0, m0));
                    let z1: uint32x4_t = vbicq_u32(m1, vtstq_u32(b1, m1));
                    if vmaxvq_u32(vorrq_u32(z0, z1)) != 0 {
                        return false;
                    }
                    let dec0: uint32x4_t = vbicq_u32(
                        vshlq_u32(vld1q_u32(one_ptr), s0),
                        vceqq_u32(vandq_u32(b0, m0), m0),
                    );
                    let dec1: uint32x4_t = vbicq_u32(
                        vshlq_u32(vld1q_u32(one_ptr.add(4)), s1),
                        vceqq_u32(vandq_u32(b1, m1), m1),
                    );
                    vst1q_u32(ptr, vsubq_u32(b0, dec0));
                    vst1q_u32(ptr.add(4), vsubq_u32(b1, dec1));
                    return true;
                }
            }
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            {
                return unsafe { Self::remove_half_avx2(nibbles.as_mut_ptr().add(base), h2, k) };
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
            {
                #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
                if has_x86_avx2() {
                    return unsafe {
                        Self::remove_half_avx2(nibbles.as_mut_ptr().add(base), h2, k)
                    };
                }
                let h_lo: u32 = h2 as u32;
                let rot: usize = ((h2 >> 32) as usize) & 7;
                let mut step: usize = 0;
                while step < k as usize {
                    let lane: usize = (rot + step) & 7;
                    let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                    let word: u32 = unsafe { *nibbles.get_unchecked(base + lane) };
                    if ((word >> shift) & u32::from(MAX_NIBBLE)) == 0 {
                        return false;
                    }
                    step += 1;
                }
                let mut dec: usize = 0;
                while dec < k as usize {
                    let lane: usize = (rot + dec) & 7;
                    let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                    let word: &mut u32 = unsafe { nibbles.get_unchecked_mut(base + lane) };
                    let cur: u32 = (*word >> shift) & u32::from(MAX_NIBBLE);
                    if cur < u32::from(MAX_NIBBLE) {
                        *word -= 1u32 << shift;
                    }
                    dec += 1;
                }
                return true;
            }
        }
        self.remove_slow(h1, h2)
    }

    /// Cold remove fallback for wide (`k > 8`) blocked filters and unblocked small filters.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash.
    /// - `u64` - Secondary 64-bit hash.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the item appeared present and counters were decremented.
    #[cold]
    #[inline(never)]
    fn remove_slow(&mut self, h1: u64, h2: u64) -> bool {
        let Self {
            nibbles,
            block_count,
            hash_count,
            ..
        } = self;
        if *block_count != 0 {
            let k: u32 = *hash_count;
            let block_idx: usize =
                (((h1 as u128).wrapping_mul(*block_count as u128)) >> 64) as usize;
            let base: usize = block_idx << 4;
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                unsafe {
                    let (shifts, active): ([int32x4_t; 4], [uint32x4_t; 4]) =
                        Self::build_nibble_lanes_neon(h2, k);
                    let v15: uint32x4_t = vdupq_n_u32(u32::from(MAX_NIBBLE));
                    let vzero: uint32x4_t = vdupq_n_u32(0);
                    let vone: uint32x4_t = vdupq_n_u32(1);
                    let ptr: *mut u32 = nibbles.as_mut_ptr().add(base);
                    let b0: uint32x4_t = vld1q_u32(ptr);
                    let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                    let b2: uint32x4_t = vld1q_u32(ptr.add(8));
                    let b3: uint32x4_t = vld1q_u32(ptr.add(12));
                    let m0: uint32x4_t = vshlq_u32(v15, shifts[0]);
                    let m1: uint32x4_t = vshlq_u32(v15, shifts[1]);
                    let m2: uint32x4_t = vshlq_u32(v15, shifts[2]);
                    let m3: uint32x4_t = vshlq_u32(v15, shifts[3]);
                    let v0: uint32x4_t = vandq_u32(b0, m0);
                    let v1: uint32x4_t = vandq_u32(b1, m1);
                    let v2: uint32x4_t = vandq_u32(b2, m2);
                    let v3: uint32x4_t = vandq_u32(b3, m3);
                    let z0: uint32x4_t = vandq_u32(active[0], vceqq_u32(v0, vzero));
                    let z1: uint32x4_t = vandq_u32(active[1], vceqq_u32(v1, vzero));
                    let z2: uint32x4_t = vandq_u32(active[2], vceqq_u32(v2, vzero));
                    let z3: uint32x4_t = vandq_u32(active[3], vceqq_u32(v3, vzero));
                    let any_zero: uint32x4_t = vorrq_u32(vorrq_u32(z0, z1), vorrq_u32(z2, z3));
                    if vmaxvq_u32(any_zero) != 0 {
                        return false;
                    }
                    let c0: uint32x4_t = vandq_u32(active[0], vmvnq_u32(vceqq_u32(v0, m0)));
                    let c1: uint32x4_t = vandq_u32(active[1], vmvnq_u32(vceqq_u32(v1, m1)));
                    let c2: uint32x4_t = vandq_u32(active[2], vmvnq_u32(vceqq_u32(v2, m2)));
                    let c3: uint32x4_t = vandq_u32(active[3], vmvnq_u32(vceqq_u32(v3, m3)));
                    vst1q_u32(
                        ptr,
                        vsubq_u32(b0, vandq_u32(vshlq_u32(vone, shifts[0]), c0)),
                    );
                    vst1q_u32(
                        ptr.add(4),
                        vsubq_u32(b1, vandq_u32(vshlq_u32(vone, shifts[1]), c1)),
                    );
                    vst1q_u32(
                        ptr.add(8),
                        vsubq_u32(b2, vandq_u32(vshlq_u32(vone, shifts[2]), c2)),
                    );
                    vst1q_u32(
                        ptr.add(12),
                        vsubq_u32(b3, vandq_u32(vshlq_u32(vone, shifts[3]), c3)),
                    );
                    return true;
                }
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                let h_lo: u32 = h2 as u32;
                let rot: usize = ((h2 >> 32) as usize) & 15;
                let mut step: usize = 0;
                while step < k as usize {
                    let lane: usize = (rot + step) & 15;
                    let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                    let word: u32 = unsafe { *nibbles.get_unchecked(base + lane) };
                    if ((word >> shift) & u32::from(MAX_NIBBLE)) == 0 {
                        return false;
                    }
                    step += 1;
                }
                let mut dec: usize = 0;
                while dec < k as usize {
                    let lane: usize = (rot + dec) & 15;
                    let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                    let word: &mut u32 = unsafe { nibbles.get_unchecked_mut(base + lane) };
                    let cur: u32 = (*word >> shift) & u32::from(MAX_NIBBLE);
                    if cur < u32::from(MAX_NIBBLE) {
                        *word -= 1u32 << shift;
                    }
                    dec += 1;
                }
                return true;
            }
        }
        let k: usize = self.hash_count() as usize;
        let step: u64 = h2 | 1;
        let mut cached_slots: [usize; 16] = [0usize; 16];
        let mut probe: u64 = h1;
        let mut i: usize = 0;
        while i < k {
            let idx: usize = self.map_probe(probe);
            if self.get_counter(idx) == 0 {
                return false;
            }
            cached_slots[i] = idx;
            probe = probe.wrapping_add(step);
            i += 1;
        }
        let mut j: usize = 0;
        while j < k {
            let idx: usize = cached_slots[j];
            let cur: u8 = self.get_counter(idx);
            if cur > 0 && cur < MAX_NIBBLE {
                self.set_counter(idx, cur - 1);
            }
            j += 1;
        }
        true
    }

    /// Tests whether `item` may be present in the counting Bloom filter.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Element bytes to query.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[inline(always)]
    pub fn contains(&self, item: &[u8]) -> bool {
        let (h1, h2): (u64, u64) = hash_pair(item);
        self.contains_hashed(h1, h2)
    }

    /// Tests membership in a precomputed 256-bit half-block without recomputing fast-range reduction.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed 256-bit half-block index.
    /// - `u64` - Secondary 64-bit hash deriving intra-block nibble positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[inline(always)]
    fn contains_half_at(&self, half_idx: usize, h2: u64) -> bool {
        let Self {
            nibbles,
            hash_count,
            ..
        } = self;
        let k: u32 = *hash_count;
        let base: usize = half_idx << 3;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                let rot: usize = ((h2 >> 32) as usize) & 7;
                let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
                let nib_ptr: *const u32 = ACTIVE_NIBBLE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr();
                let s0: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                    vmulq_u32(vh, vld1q_u32(salt_ptr)),
                )));
                let s1: int32x4_t = vreinterpretq_s32_u32(vshlq_n_u32::<2>(vshrq_n_u32::<29>(
                    vmulq_u32(vh, vld1q_u32(salt_ptr.add(4))),
                )));
                let ptr: *const u32 = nibbles.as_ptr().add(base);
                let m0: uint32x4_t = vshlq_u32(vld1q_u32(nib_ptr), s0);
                let m1: uint32x4_t = vshlq_u32(vld1q_u32(nib_ptr.add(4)), s1);
                let z0: uint32x4_t = vbicq_u32(m0, vtstq_u32(vld1q_u32(ptr), m0));
                let z1: uint32x4_t = vbicq_u32(m1, vtstq_u32(vld1q_u32(ptr.add(4)), m1));
                vmaxvq_u32(vorrq_u32(z0, z1)) == 0
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        {
            unsafe { Self::contains_half_avx2(nibbles.as_ptr().add(base), h2, k) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_avx2() {
                return unsafe { Self::contains_half_avx2(nibbles.as_ptr().add(base), h2, k) };
            }
            let h_lo: u32 = h2 as u32;
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 7;
                let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                let word: u32 = unsafe { *nibbles.get_unchecked(base + lane) };
                if ((word >> shift) & u32::from(MAX_NIBBLE)) == 0 {
                    return false;
                }
                step += 1;
            }
            true
        }
    }

    /// Tests membership for pre-hashed `(h1, h2)` in the counting Bloom filter.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash.
    /// - `u64` - Secondary 64-bit hash.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[inline(always)]
    fn contains_hashed(&self, h1: u64, h2: u64) -> bool {
        let Self {
            block_count,
            hash_count,
            ..
        } = self;
        let blocks: usize = *block_count;
        if blocks != 0 && *hash_count <= 8 {
            let half_count: usize = blocks << 1;
            let half_idx: usize = (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
            return self.contains_half_at(half_idx, h2);
        }
        self.contains_slow(h1, h2)
    }

    /// Cold membership fallback for wide (`k > 8`) blocked filters and unblocked small filters.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash.
    /// - `u64` - Secondary 64-bit hash.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[cold]
    #[inline(never)]
    fn contains_slow(&self, h1: u64, h2: u64) -> bool {
        let Self {
            nibbles,
            slot_count,
            slot_mask,
            block_count,
            hash_count,
        } = self;
        if *block_count != 0 {
            let k: u32 = *hash_count;
            let block_idx: usize =
                (((h1 as u128).wrapping_mul(*block_count as u128)) >> 64) as usize;
            let base: usize = block_idx << 4;
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                unsafe {
                    let (shifts, active): ([int32x4_t; 4], [uint32x4_t; 4]) =
                        Self::build_nibble_lanes_neon(h2, k);
                    let v15: uint32x4_t = vdupq_n_u32(u32::from(MAX_NIBBLE));
                    let vzero: uint32x4_t = vdupq_n_u32(0);
                    let ptr: *const u32 = nibbles.as_ptr().add(base);
                    let z0: uint32x4_t = vandq_u32(
                        active[0],
                        vceqq_u32(vandq_u32(vld1q_u32(ptr), vshlq_u32(v15, shifts[0])), vzero),
                    );
                    let z1: uint32x4_t = vandq_u32(
                        active[1],
                        vceqq_u32(
                            vandq_u32(vld1q_u32(ptr.add(4)), vshlq_u32(v15, shifts[1])),
                            vzero,
                        ),
                    );
                    let z2: uint32x4_t = vandq_u32(
                        active[2],
                        vceqq_u32(
                            vandq_u32(vld1q_u32(ptr.add(8)), vshlq_u32(v15, shifts[2])),
                            vzero,
                        ),
                    );
                    let z3: uint32x4_t = vandq_u32(
                        active[3],
                        vceqq_u32(
                            vandq_u32(vld1q_u32(ptr.add(12)), vshlq_u32(v15, shifts[3])),
                            vzero,
                        ),
                    );
                    let any_zero: uint32x4_t = vorrq_u32(vorrq_u32(z0, z1), vorrq_u32(z2, z3));
                    return vmaxvq_u32(any_zero) == 0;
                }
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                let h_lo: u32 = h2 as u32;
                let rot: usize = ((h2 >> 32) as usize) & 15;
                let mut step: usize = 0;
                while step < k as usize {
                    let lane: usize = (rot + step) & 15;
                    let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                    let word: u32 = unsafe { *nibbles.get_unchecked(base + lane) };
                    if ((word >> shift) & u32::from(MAX_NIBBLE)) == 0 {
                        return false;
                    }
                    step += 1;
                }
                return true;
            }
        }
        let k: u32 = *hash_count;
        let step: u64 = h2 | 1;
        let mut probe: u64 = h1;
        if *slot_mask != 0 {
            let mask: usize = *slot_mask;
            for _ in 0..k {
                let idx: usize = (probe as usize) & mask;
                let word: u32 = unsafe { *nibbles.get_unchecked(idx >> 3) };
                let shift: u32 = ((idx & 7) as u32) << 2;
                if ((word >> shift) & u32::from(MAX_NIBBLE)) == 0 {
                    return false;
                }
                probe = probe.wrapping_add(step);
            }
            return true;
        }
        let slots: u128 = *slot_count as u128;
        for _ in 0..k {
            let idx: usize = (((probe as u128).wrapping_mul(slots)) >> 64) as usize;
            let word: u32 = unsafe { *nibbles.get_unchecked(idx >> 3) };
            let shift: u32 = ((idx & 7) as u32) << 2;
            if ((word >> shift) & u32::from(MAX_NIBBLE)) == 0 {
                return false;
            }
            probe = probe.wrapping_add(step);
        }
        true
    }

    /// Estimates the multiplicity of `item` as the minimum 4-bit counter across all `k` probes (`0..=15`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Element bytes to query.
    ///
    /// # Returns
    ///
    /// - `u8` - Upper-bound occurrence count in `0..=15`.
    #[inline]
    pub fn estimate_count(&self, item: &[u8]) -> u8 {
        let (h1, h2): (u64, u64) = hash_pair(item);
        let Self {
            nibbles,
            slot_count,
            slot_mask,
            block_count,
            hash_count,
        } = self;
        let k: u32 = *hash_count;
        if *block_count != 0 {
            if k <= 8 {
                let half_count: usize = *block_count << 1;
                let half_idx: usize =
                    (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                let base: usize = half_idx << 3;
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                {
                    unsafe {
                        let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                        let rot: usize = ((h2 >> 32) as usize) & 7;
                        let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
                        let nib_ptr: *const u32 = ACTIVE_NIBBLE_8
                            .get_unchecked((k - 1) as usize)
                            .get_unchecked(rot)
                            .as_ptr();
                        let neg_s0: int32x4_t = vnegq_s32(vreinterpretq_s32_u32(vshlq_n_u32::<2>(
                            vshrq_n_u32::<29>(vmulq_u32(vh, vld1q_u32(salt_ptr))),
                        )));
                        let neg_s1: int32x4_t = vnegq_s32(vreinterpretq_s32_u32(vshlq_n_u32::<2>(
                            vshrq_n_u32::<29>(vmulq_u32(vh, vld1q_u32(salt_ptr.add(4)))),
                        )));
                        let v15: uint32x4_t = vdupq_n_u32(u32::from(MAX_NIBBLE));
                        let ptr: *const u32 = nibbles.as_ptr().add(base);
                        let n0: uint32x4_t = vld1q_u32(nib_ptr);
                        let n1: uint32x4_t = vld1q_u32(nib_ptr.add(4));
                        let v0: uint32x4_t = vorrq_u32(
                            vandq_u32(vshlq_u32(vld1q_u32(ptr), neg_s0), n0),
                            veorq_u32(n0, v15),
                        );
                        let v1: uint32x4_t = vorrq_u32(
                            vandq_u32(vshlq_u32(vld1q_u32(ptr.add(4)), neg_s1), n1),
                            veorq_u32(n1, v15),
                        );
                        return vminvq_u32(vminq_u32(v0, v1)) as u8;
                    }
                }
                #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                {
                    let h_lo: u32 = h2 as u32;
                    let rot: usize = ((h2 >> 32) as usize) & 7;
                    let mut min_val: u8 = MAX_NIBBLE;
                    let mut step: usize = 0;
                    while step < k as usize {
                        let lane: usize = (rot + step) & 7;
                        let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                        let word: u32 = unsafe { *nibbles.get_unchecked(base + lane) };
                        let count: u8 = ((word >> shift) & u32::from(MAX_NIBBLE)) as u8;
                        min_val = min_val.min(count);
                        step += 1;
                    }
                    return min_val;
                }
            }
            let h_lo: u32 = h2 as u32;
            let block_idx: usize =
                (((h1 as u128).wrapping_mul(*block_count as u128)) >> 64) as usize;
            let base: usize = block_idx << 4;
            let rot: usize = ((h2 >> 32) as usize) & 15;
            let mut min_val: u8 = MAX_NIBBLE;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 15;
                let shift: u32 = ((h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 29) << 2;
                let word: u32 = unsafe { *nibbles.get_unchecked(base + lane) };
                let count: u8 = ((word >> shift) & u32::from(MAX_NIBBLE)) as u8;
                min_val = min_val.min(count);
                step += 1;
            }
            return min_val;
        }
        let mut min_val: u8 = MAX_NIBBLE;
        let step: u64 = h2 | 1;
        let mut probe: u64 = h1;
        if *slot_mask != 0 {
            let mask: usize = *slot_mask;
            for _ in 0..k {
                let idx: usize = (probe as usize) & mask;
                min_val = min_val.min(self.get_counter(idx));
                probe = probe.wrapping_add(step);
            }
            return min_val;
        }
        let slots: u128 = *slot_count as u128;
        for _ in 0..k {
            let idx: usize = (((probe as u128).wrapping_mul(slots)) >> 64) as usize;
            min_val = min_val.min(self.get_counter(idx));
            probe = probe.wrapping_add(step);
        }
        min_val
    }

    /// Inserts a batch of elements with 8-ahead software cache-line prefetching on blocked filters.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Slice of element byte slices to insert.
    pub fn insert_batch(&mut self, items: &[&[u8]]) {
        let len: usize = items.len();
        let blocks: usize = {
            let Self { block_count, .. } = self;
            *block_count
        };
        if len < COUNTING_BATCH_PREFETCH || blocks == 0 || self.hash_count() > 8 {
            for &item in items {
                self.insert(item);
            }
            return;
        }
        let half_count: usize = blocks << 1;
        let mut ring: [(usize, u64); COUNTING_BATCH_PREFETCH] = [(0, 0); COUNTING_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < COUNTING_BATCH_PREFETCH {
            let (h1, h2): (u64, u64) = hash_pair(unsafe { items.get_unchecked(init) });
            let idx: usize = (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
            ring[init] = (idx, h2);
            let Self { nibbles, .. } = self;
            unsafe {
                Self::prefetch_write(nibbles.as_ptr().add(idx << 3));
            }
            init += 1;
        }
        let mut i: usize = 0;
        while i < len {
            let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            let next: usize = i + COUNTING_BATCH_PREFETCH;
            if next < len {
                let (nh1, nh2): (u64, u64) = hash_pair(unsafe { items.get_unchecked(next) });
                let nidx: usize = (((nh1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                ring[slot] = (nidx, nh2);
                let Self { nibbles, .. } = self;
                unsafe {
                    Self::prefetch_write(nibbles.as_ptr().add(nidx << 3));
                }
            }
            self.insert_half_at(idx, h2);
            i += 1;
        }
    }

    /// Evaluates a prefetched counting-Bloom membership batch with fully inlined ARMv8 `aes` 4-way hashing.
    ///
    /// # Arguments
    ///
    /// - `usize` - Total 256-bit half-block count (`blocks << 1`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= COUNTING_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline]
    unsafe fn contains_batch_half_neon_aes(
        &self,
        half_count: usize,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let Self { nibbles, .. } = self;
        let base_ptr: *const u32 = nibbles.as_ptr();
        let mut ring: [(usize, u64); COUNTING_BATCH_PREFETCH] = [(0, 0); COUNTING_BATCH_PREFETCH];
        unsafe {
            let mut init: usize = 0;
            while init < COUNTING_BATCH_PREFETCH {
                let hashes: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    items.get_unchecked(init),
                    items.get_unchecked(init + 1),
                    items.get_unchecked(init + 2),
                    items.get_unchecked(init + 3),
                );
                let mut lane: usize = 0;
                while lane < 4 {
                    let (h1, h2): (u64, u64) = hashes[lane];
                    let idx: usize =
                        (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                    ring[init + lane] = (idx, h2);
                    Self::prefetch_read(base_ptr.add(idx << 3));
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - COUNTING_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (idx0, h2_0): (usize, u64) = ring[s0];
                let (idx1, h2_1): (usize, u64) = ring[s0 + 1];
                let (idx2, h2_2): (usize, u64) = ring[s0 + 2];
                let (idx3, h2_3): (usize, u64) = ring[s0 + 3];
                let next: usize = i + COUNTING_BATCH_PREFETCH;
                let [
                    (nh1_0, nh2_0),
                    (nh1_1, nh2_1),
                    (nh1_2, nh2_2),
                    (nh1_3, nh2_3),
                ]: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    items.get_unchecked(next),
                    items.get_unchecked(next + 1),
                    items.get_unchecked(next + 2),
                    items.get_unchecked(next + 3),
                );
                let nidx0: usize =
                    (((nh1_0 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                let nidx1: usize =
                    (((nh1_1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                let nidx2: usize =
                    (((nh1_2 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                let nidx3: usize =
                    (((nh1_3 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                ring[s0] = (nidx0, nh2_0);
                ring[s0 + 1] = (nidx1, nh2_1);
                ring[s0 + 2] = (nidx2, nh2_2);
                ring[s0 + 3] = (nidx3, nh2_3);
                Self::prefetch_read(base_ptr.add(nidx0 << 3));
                Self::prefetch_read(base_ptr.add(nidx1 << 3));
                Self::prefetch_read(base_ptr.add(nidx2 << 3));
                Self::prefetch_read(base_ptr.add(nidx3 << 3));
                dst.add(i).write(self.contains_half_at(idx0, h2_0));
                dst.add(i + 1).write(self.contains_half_at(idx1, h2_1));
                dst.add(i + 2).write(self.contains_half_at(idx2, h2_2));
                dst.add(i + 3).write(self.contains_half_at(idx3, h2_3));
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + COUNTING_BATCH_PREFETCH));
                let nidx: usize = (((nh1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                ring[slot] = (nidx, nh2);
                Self::prefetch_read(base_ptr.add(nidx << 3));
                dst.add(i).write(self.contains_half_at(idx, h2));
                i += 1;
            }
            while i < len {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                dst.add(i).write(self.contains_half_at(idx, h2));
                i += 1;
            }
        }
    }

    /// Tests membership for a batch of elements into a reusable `out` buffer with 8-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Slice of element byte slices to query.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    pub fn contains_batch_into(&self, items: &[&[u8]], out: &mut Vec<bool>) {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let blocks: usize = {
            let Self { block_count, .. } = self;
            *block_count
        };
        if len < COUNTING_BATCH_PREFETCH || blocks == 0 || self.hash_count() > 8 {
            let mut i: usize = 0;
            while i < len {
                unsafe {
                    dst.add(i).write(self.contains(items.get_unchecked(i)));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let half_count: usize = blocks << 1;
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            unsafe {
                self.contains_batch_half_neon_aes(half_count, items, dst);
                out.set_len(len);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        {
            let Self { nibbles, .. } = self;
            let base_ptr: *const u32 = nibbles.as_ptr();
            let mut ring: [(usize, u64); COUNTING_BATCH_PREFETCH] =
                [(0, 0); COUNTING_BATCH_PREFETCH];
            let mut init: usize = 0;
            while init < COUNTING_BATCH_PREFETCH {
                let hashes: [(u64, u64); 4] = unsafe {
                    hash_pair_4(
                        items.get_unchecked(init),
                        items.get_unchecked(init + 1),
                        items.get_unchecked(init + 2),
                        items.get_unchecked(init + 3),
                    )
                };
                let mut lane: usize = 0;
                while lane < 4 {
                    let (h1, h2): (u64, u64) = hashes[lane];
                    let idx: usize =
                        (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                    ring[init + lane] = (idx, h2);
                    unsafe {
                        Self::prefetch_read(base_ptr.add(idx << 3));
                    }
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - COUNTING_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (idx0, h2_0): (usize, u64) = ring[s0];
                let (idx1, h2_1): (usize, u64) = ring[s0 + 1];
                let (idx2, h2_2): (usize, u64) = ring[s0 + 2];
                let (idx3, h2_3): (usize, u64) = ring[s0 + 3];
                let next: usize = i + COUNTING_BATCH_PREFETCH;
                let [
                    (nh1_0, nh2_0),
                    (nh1_1, nh2_1),
                    (nh1_2, nh2_2),
                    (nh1_3, nh2_3),
                ]: [(u64, u64); 4] = unsafe {
                    hash_pair_4(
                        items.get_unchecked(next),
                        items.get_unchecked(next + 1),
                        items.get_unchecked(next + 2),
                        items.get_unchecked(next + 3),
                    )
                };
                let nidx0: usize =
                    (((nh1_0 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                let nidx1: usize =
                    (((nh1_1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                let nidx2: usize =
                    (((nh1_2 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                let nidx3: usize =
                    (((nh1_3 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                ring[s0] = (nidx0, nh2_0);
                ring[s0 + 1] = (nidx1, nh2_1);
                ring[s0 + 2] = (nidx2, nh2_2);
                ring[s0 + 3] = (nidx3, nh2_3);
                unsafe {
                    Self::prefetch_read(base_ptr.add(nidx0 << 3));
                    Self::prefetch_read(base_ptr.add(nidx1 << 3));
                    Self::prefetch_read(base_ptr.add(nidx2 << 3));
                    Self::prefetch_read(base_ptr.add(nidx3 << 3));
                    dst.add(i).write(self.contains_half_at(idx0, h2_0));
                    dst.add(i + 1).write(self.contains_half_at(idx1, h2_1));
                    dst.add(i + 2).write(self.contains_half_at(idx2, h2_2));
                    dst.add(i + 3).write(self.contains_half_at(idx3, h2_3));
                }
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let (nh1, nh2): (u64, u64) =
                    hash_pair(unsafe { items.get_unchecked(i + COUNTING_BATCH_PREFETCH) });
                let nidx: usize = (((nh1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
                ring[slot] = (nidx, nh2);
                unsafe {
                    Self::prefetch_read(base_ptr.add(nidx << 3));
                    dst.add(i).write(self.contains_half_at(idx, h2));
                }
                i += 1;
            }
            while i < len {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                unsafe {
                    dst.add(i).write(self.contains_half_at(idx, h2));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
        }
    }

    /// Inserts a contiguous flat-buffer batch of elements described by prefix-sum `offsets` (`offsets.len() == count + 1`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Contiguous backing byte buffer containing all elements.
    /// - `&[u32]` - Monotonic byte offsets into `data` (`item i = &data[offsets[i]..offsets[i + 1]]`).
    pub fn insert_flat_batch(&mut self, data: &[u8], offsets: &[u32]) {
        let (len, _): (usize, Option<(usize, usize)>) = validate_flat_offsets(data.len(), offsets);
        if len == 0 {
            return;
        }
        let data_ptr: *const u8 = data.as_ptr();
        let off_ptr: *const u32 = offsets.as_ptr();
        let blocks: usize = {
            let Self { block_count, .. } = self;
            *block_count
        };
        if len < COUNTING_BATCH_PREFETCH || blocks == 0 || self.hash_count() > 8 {
            let mut i: usize = 0;
            while i < len {
                let item: &[u8] = unsafe {
                    let s: usize = *off_ptr.add(i) as usize;
                    let e: usize = *off_ptr.add(i + 1) as usize;
                    slice::from_raw_parts(data_ptr.add(s), e - s)
                };
                self.insert(item);
                i += 1;
            }
            return;
        }
        let half_count: usize = blocks << 1;
        let hc_u128: u128 = half_count as u128;
        let mut ring: [(usize, u64); COUNTING_BATCH_PREFETCH] = [(0, 0); COUNTING_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < COUNTING_BATCH_PREFETCH {
            let hashes: [(u64, u64); 4] = unsafe {
                let o0: usize = *off_ptr.add(init) as usize;
                let o1: usize = *off_ptr.add(init + 1) as usize;
                let o2: usize = *off_ptr.add(init + 2) as usize;
                let o3: usize = *off_ptr.add(init + 3) as usize;
                let o4: usize = *off_ptr.add(init + 4) as usize;
                hash_pair_4(
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                )
            };
            let Self { nibbles, .. } = self;
            let pf_base: *const u32 = nibbles.as_ptr();
            let mut lane: usize = 0;
            while lane < 4 {
                let (h1, h2): (u64, u64) = hashes[lane];
                let idx: usize = (((h1 as u128).wrapping_mul(hc_u128)) >> 64) as usize;
                ring[init + lane] = (idx, h2);
                unsafe {
                    Self::prefetch_write(pf_base.add(idx << 3));
                }
                lane += 1;
            }
            init += 4;
        }
        let main_end: usize = len - COUNTING_BATCH_PREFETCH;
        let mut i: usize = 0;
        while i + 4 <= main_end {
            let s0: usize = i & (COUNTING_BATCH_PREFETCH - 1);
            let r0: (usize, u64) = ring[s0];
            let r1: (usize, u64) = ring[s0 + 1];
            let r2: (usize, u64) = ring[s0 + 2];
            let r3: (usize, u64) = ring[s0 + 3];
            let next: usize = i + COUNTING_BATCH_PREFETCH;
            let hashes: [(u64, u64); 4] = unsafe {
                let o0: usize = *off_ptr.add(next) as usize;
                let o1: usize = *off_ptr.add(next + 1) as usize;
                let o2: usize = *off_ptr.add(next + 2) as usize;
                let o3: usize = *off_ptr.add(next + 3) as usize;
                let o4: usize = *off_ptr.add(next + 4) as usize;
                hash_pair_4(
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                )
            };
            let mut lane: usize = 0;
            while lane < 4 {
                let (nh1, nh2): (u64, u64) = hashes[lane];
                let nidx: usize = (((nh1 as u128).wrapping_mul(hc_u128)) >> 64) as usize;
                ring[s0 + lane] = (nidx, nh2);
                let Self { nibbles, .. } = self;
                unsafe {
                    Self::prefetch_write(nibbles.as_ptr().add(nidx << 3));
                }
                lane += 1;
            }
            for (idx, h2) in [r0, r1, r2, r3] {
                self.insert_half_at(idx, h2);
            }
            i += 4;
        }
        while i < main_end {
            let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            let next: usize = i + COUNTING_BATCH_PREFETCH;
            let item: &[u8] = unsafe {
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                slice::from_raw_parts(data_ptr.add(s), e - s)
            };
            let (nh1, nh2): (u64, u64) = hash_pair(item);
            let nidx: usize = (((nh1 as u128).wrapping_mul(hc_u128)) >> 64) as usize;
            ring[slot] = (nidx, nh2);
            let Self { nibbles, .. } = self;
            unsafe {
                Self::prefetch_write(nibbles.as_ptr().add(nidx << 3));
            }
            self.insert_half_at(idx, h2);
            i += 1;
        }
        while i < len {
            let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            self.insert_half_at(idx, h2);
            i += 1;
        }
    }

    /// Tests membership for a contiguous flat-buffer batch into reusable `out` without scattered `&[u8]` pointer chasing.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Contiguous backing byte buffer containing all elements.
    /// - `&[u32]` - Monotonic byte offsets into `data` (`offsets.len() == count + 1`).
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    pub fn contains_flat_batch_into(&self, data: &[u8], offsets: &[u32], out: &mut Vec<bool>) {
        out.clear();
        let (len, _): (usize, Option<(usize, usize)>) = validate_flat_offsets(data.len(), offsets);
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let data_ptr: *const u8 = data.as_ptr();
        let off_ptr: *const u32 = offsets.as_ptr();
        let blocks: usize = {
            let Self { block_count, .. } = self;
            *block_count
        };
        if len < COUNTING_BATCH_PREFETCH || blocks == 0 || self.hash_count() > 8 {
            let mut i: usize = 0;
            while i < len {
                let item: &[u8] = unsafe {
                    let s: usize = *off_ptr.add(i) as usize;
                    let e: usize = *off_ptr.add(i + 1) as usize;
                    slice::from_raw_parts(data_ptr.add(s), e - s)
                };
                unsafe {
                    dst.add(i).write(self.contains(item));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let half_count: usize = blocks << 1;
        let hc_u128: u128 = half_count as u128;
        let Self { nibbles, .. } = self;
        let base_ptr: *const u32 = nibbles.as_ptr();
        let mut ring: [(usize, u64); COUNTING_BATCH_PREFETCH] = [(0, 0); COUNTING_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < COUNTING_BATCH_PREFETCH {
            let hashes: [(u64, u64); 4] = unsafe {
                let o0: usize = *off_ptr.add(init) as usize;
                let o1: usize = *off_ptr.add(init + 1) as usize;
                let o2: usize = *off_ptr.add(init + 2) as usize;
                let o3: usize = *off_ptr.add(init + 3) as usize;
                let o4: usize = *off_ptr.add(init + 4) as usize;
                hash_pair_4(
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                )
            };
            let mut lane: usize = 0;
            while lane < 4 {
                let (h1, h2): (u64, u64) = hashes[lane];
                let idx: usize = (((h1 as u128).wrapping_mul(hc_u128)) >> 64) as usize;
                ring[init + lane] = (idx, h2);
                unsafe {
                    Self::prefetch_read(base_ptr.add(idx << 3));
                }
                lane += 1;
            }
            init += 4;
        }
        let main_end: usize = len - COUNTING_BATCH_PREFETCH;
        let mut i: usize = 0;
        while i + 4 <= main_end {
            let s0: usize = i & (COUNTING_BATCH_PREFETCH - 1);
            let r0: (usize, u64) = ring[s0];
            let r1: (usize, u64) = ring[s0 + 1];
            let r2: (usize, u64) = ring[s0 + 2];
            let r3: (usize, u64) = ring[s0 + 3];
            let next: usize = i + COUNTING_BATCH_PREFETCH;
            let hashes: [(u64, u64); 4] = unsafe {
                let o0: usize = *off_ptr.add(next) as usize;
                let o1: usize = *off_ptr.add(next + 1) as usize;
                let o2: usize = *off_ptr.add(next + 2) as usize;
                let o3: usize = *off_ptr.add(next + 3) as usize;
                let o4: usize = *off_ptr.add(next + 4) as usize;
                hash_pair_4(
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                )
            };
            let mut lane: usize = 0;
            while lane < 4 {
                let (nh1, nh2): (u64, u64) = hashes[lane];
                let nidx: usize = (((nh1 as u128).wrapping_mul(hc_u128)) >> 64) as usize;
                ring[s0 + lane] = (nidx, nh2);
                unsafe {
                    Self::prefetch_read(base_ptr.add(nidx << 3));
                }
                lane += 1;
            }
            unsafe {
                dst.add(i).write(self.contains_half_at(r0.0, r0.1));
                dst.add(i + 1).write(self.contains_half_at(r1.0, r1.1));
                dst.add(i + 2).write(self.contains_half_at(r2.0, r2.1));
                dst.add(i + 3).write(self.contains_half_at(r3.0, r3.1));
            }
            i += 4;
        }
        while i < main_end {
            let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            let next: usize = i + COUNTING_BATCH_PREFETCH;
            let item: &[u8] = unsafe {
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                slice::from_raw_parts(data_ptr.add(s), e - s)
            };
            let (nh1, nh2): (u64, u64) = hash_pair(item);
            let nidx: usize = (((nh1 as u128).wrapping_mul(hc_u128)) >> 64) as usize;
            ring[slot] = (nidx, nh2);
            unsafe {
                Self::prefetch_read(base_ptr.add(nidx << 3));
                dst.add(i).write(self.contains_half_at(idx, h2));
            }
            i += 1;
        }
        while i < len {
            let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            unsafe {
                dst.add(i).write(self.contains_half_at(idx, h2));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Tests membership for a contiguous flat-buffer batch of elements described by prefix-sum `offsets`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Contiguous backing byte buffer containing all elements.
    /// - `&[u32]` - Monotonic byte offsets into `data` (`offsets.len() == count + 1`).
    ///
    /// # Returns
    ///
    /// - `Vec<bool>` - Per-item membership indicators.
    pub fn contains_flat_batch(&self, data: &[u8], offsets: &[u32]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(offsets.len().saturating_sub(1));
        self.contains_flat_batch_into(data, offsets, &mut out);
        out
    }

    /// Tests membership for a batch of elements in input order with 8-ahead software cache-line prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Slice of element byte slices to query.
    ///
    /// # Returns
    ///
    /// - `Vec<bool>` - Per-item membership indicators.
    pub fn contains_batch(&self, items: &[&[u8]]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(items.len());
        self.contains_batch_into(items, &mut out);
        out
    }

    /// Resets all counters to zero.
    pub fn clear(&mut self) {
        let Self { nibbles, .. } = self;
        nibbles.fill(0);
    }

    /// Returns total number of 4-bit counter slots.
    ///
    /// # Returns
    ///
    /// - `usize` - Counter slot count.
    #[inline(always)]
    pub fn slot_len(&self) -> usize {
        let Self { slot_count, .. } = self;
        *slot_count
    }

    /// Returns configured hash probe count.
    ///
    /// # Returns
    ///
    /// - `u32` - Probe count `k`.
    #[inline(always)]
    pub fn hash_count(&self) -> u32 {
        let Self { hash_count, .. } = self;
        *hash_count
    }
}
