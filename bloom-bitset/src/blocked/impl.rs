use super::*;

/// Core operations for [`BlockedBloomFilter`].
impl BlockedBloomFilter {
    /// Constructs an optimally sized [`BlockedBloomFilter`] for `expected_items` and target `false_positive_rate`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Expected number of distinct elements to insert (`>= 1`).
    /// - `f64` - Target false positive probability in `(0.0, 1.0)` (clamped to `[1e-9, 0.5]`).
    ///
    /// # Returns
    ///
    /// - `Self` - Sized cache-line-blocked Bloom filter.
    pub fn with_rate(expected_items: usize, false_positive_rate: f64) -> Self {
        let items: f64 = (expected_items.max(1)) as f64;
        let fpr: f64 = if false_positive_rate.is_nan() {
            0.01
        } else {
            false_positive_rate.clamp(1e-9, 0.5)
        };
        let ln2_sq: f64 = LN_2 * LN_2;
        let bits: f64 = (-items * fpr.ln() / ln2_sq).ceil();
        let block_count: usize =
            ((bits as usize).saturating_add(BLOCK_BITS - 1) / BLOCK_BITS).max(1);
        let actual_bits: f64 = (block_count * BLOCK_BITS) as f64;
        let k: u32 = ((actual_bits / items) * LN_2).round().clamp(1.0, 16.0) as u32;
        Self::with_blocks(block_count, k)
    }

    /// Constructs a [`BlockedBloomFilter`] with explicit `block_count` and per-block probe count `hash_count`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of 512-bit cache-line blocks (`>= 1`).
    /// - `u32` - Number of bit probes per element (`1..=16`).
    ///
    /// # Returns
    ///
    /// - `Self` - Fresh empty blocked Bloom filter.
    pub fn with_blocks(block_count: usize, hash_count: u32) -> Self {
        let count: usize = block_count.max(1);
        let k: u32 = hash_count.clamp(1, 16);
        Self {
            blocks: vec![BloomBlock::default(); count],
            hash_count: k,
        }
    }

    /// Computes the four 128-bit NEON probe bitmasks for a 512-bit block (`16 x u32` lanes).
    ///
    /// # Arguments
    ///
    /// - `u64` - Secondary 64-bit hash word.
    /// - `u32` - Active probe count (`1..=16`).
    ///
    /// # Returns
    ///
    /// - `[uint32x4_t; 4]` - Four NEON vectors covering all 16 lanes of the 512-bit block.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    fn build_masks_neon(h2: u64, hash_count: u32) -> [uint32x4_t; 4] {
        unsafe {
            let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
            let vrot: uint32x4_t = vdupq_n_u32(((h2 >> 32) as u32) & 15);
            let v15: uint32x4_t = vdupq_n_u32(15);
            let vk: uint32x4_t = vdupq_n_u32(hash_count);
            let vone: uint32x4_t = vdupq_n_u32(1);
            let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
            let idx_ptr: *const u32 = LANE_INDICES.as_ptr();
            let s0: int32x4_t =
                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, vld1q_u32(salt_ptr))));
            let s1: int32x4_t =
                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, vld1q_u32(salt_ptr.add(4)))));
            let s2: int32x4_t =
                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, vld1q_u32(salt_ptr.add(8)))));
            let s3: int32x4_t = vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                vh,
                vld1q_u32(salt_ptr.add(12)),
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
            [
                vandq_u32(vshlq_u32(vone, s0), a0),
                vandq_u32(vshlq_u32(vone, s1), a1),
                vandq_u32(vshlq_u32(vone, s2), a2),
                vandq_u32(vshlq_u32(vone, s3), a3),
            ]
        }
    }

    /// Inserts up to 8 probes into a 256-bit half-block using x86_64 AVX2 `vpsllvd`.
    ///
    /// # Arguments
    ///
    /// - `*mut u32` - Pointer to the 8 `u32` words of the target half-block.
    /// - `u64` - Secondary 64-bit hash word.
    /// - `u32` - Active probe count (`1..=8`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bit changed from `0` to `1`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn insert_half_avx2(ptr: *mut u32, h2: u64, k: u32) -> bool {
        unsafe {
            let vh: __m256i = _mm256_set1_epi32(h2 as i32);
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let salt: __m256i = _mm256_loadu_si256(BLOOM_SALT.as_ptr().cast::<__m256i>());
            let ones: __m256i = _mm256_loadu_si256(
                ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let shifts: __m256i = _mm256_srli_epi32(_mm256_mullo_epi32(vh, salt), 27);
            let mask: __m256i = _mm256_sllv_epi32(ones, shifts);
            let cur: __m256i = _mm256_loadu_si256(ptr.cast::<__m256i>());
            let updated: __m256i = _mm256_or_si256(cur, mask);
            _mm256_storeu_si256(ptr.cast::<__m256i>(), updated);
            _mm256_testc_si256(cur, mask) == 0
        }
    }

    /// Tests up to 8 probes against a 256-bit half-block using x86_64 AVX2 `vpsllvd`.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Pointer to the 8 `u32` words of the target half-block.
    /// - `u64` - Secondary 64-bit hash word.
    /// - `u32` - Active probe count (`1..=8`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all active probe bits are set.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn contains_half_avx2(ptr: *const u32, h2: u64, k: u32) -> bool {
        unsafe {
            let vh: __m256i = _mm256_set1_epi32(h2 as i32);
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let salt: __m256i = _mm256_loadu_si256(BLOOM_SALT.as_ptr().cast::<__m256i>());
            let ones: __m256i = _mm256_loadu_si256(
                ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let shifts: __m256i = _mm256_srli_epi32(_mm256_mullo_epi32(vh, salt), 27);
            let mask: __m256i = _mm256_sllv_epi32(ones, shifts);
            let cur: __m256i = _mm256_loadu_si256(ptr.cast::<__m256i>());
            _mm256_testc_si256(cur, mask) != 0
        }
    }

    /// Bitwise-ORs two equal-length block slices using x86_64 AVX2 256-bit registers.
    ///
    /// # Arguments
    ///
    /// - `&mut [BloomBlock]` - Destination blocks updated in place.
    /// - `&[BloomBlock]` - Source blocks of identical length.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn union_blocks_avx2(dst: &mut [BloomBlock], src: &[BloomBlock]) {
        unsafe {
            let mut d_ptr: *mut __m256i = dst.as_mut_ptr().cast::<__m256i>();
            let mut s_ptr: *const __m256i = src.as_ptr().cast::<__m256i>();
            let count: usize = dst.len() * 2;
            let mut i: usize = 0;
            while i < count {
                let a: __m256i = _mm256_loadu_si256(d_ptr);
                let b: __m256i = _mm256_loadu_si256(s_ptr);
                _mm256_storeu_si256(d_ptr, _mm256_or_si256(a, b));
                d_ptr = d_ptr.add(1);
                s_ptr = s_ptr.add(1);
                i += 1;
            }
        }
    }

    /// Bitwise-ANDs two equal-length block slices using x86_64 AVX2 256-bit registers.
    ///
    /// # Arguments
    ///
    /// - `&mut [BloomBlock]` - Destination blocks updated in place.
    /// - `&[BloomBlock]` - Source blocks of identical length.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn intersect_blocks_avx2(dst: &mut [BloomBlock], src: &[BloomBlock]) {
        unsafe {
            let mut d_ptr: *mut __m256i = dst.as_mut_ptr().cast::<__m256i>();
            let mut s_ptr: *const __m256i = src.as_ptr().cast::<__m256i>();
            let count: usize = dst.len() * 2;
            let mut i: usize = 0;
            while i < count {
                let a: __m256i = _mm256_loadu_si256(d_ptr);
                let b: __m256i = _mm256_loadu_si256(s_ptr);
                _mm256_storeu_si256(d_ptr, _mm256_and_si256(a, b));
                d_ptr = d_ptr.add(1);
                s_ptr = s_ptr.add(1);
                i += 1;
            }
        }
    }

    /// Issues a non-faulting L1 read prefetch hint for `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Target block address to prefetch.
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
    /// - `*const u32` - Target block address to prefetch for mutation.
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

    /// Inserts `item` into the filter and returns `true` if at least one bit changed from `0` to `1`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Element bytes to insert.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `item` was definitely not previously present.
    #[inline(always)]
    pub fn insert(&mut self, item: &[u8]) -> bool {
        let (h1, h2): (u64, u64) = hash_pair(item);
        self.insert_hashed(h1, h2)
    }

    /// Inserts into a precomputed 256-bit half-block index (`hash_count <= 8`) without recomputing fast-range reduction.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed 256-bit half-block index.
    /// - `u64` - Secondary 64-bit hash deriving intra-block bit positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bit changed from `0` to `1`.
    #[inline(always)]
    fn insert_half_at(&mut self, half_idx: usize, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                let rot: usize = ((h2 >> 32) as usize) & 7;
                let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
                let one_ptr: *const u32 = ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr();
                let s0: int32x4_t =
                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, vld1q_u32(salt_ptr))));
                let s1: int32x4_t = vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                    vh,
                    vld1q_u32(salt_ptr.add(4)),
                )));
                let mask0: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr), s0);
                let mask1: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr.add(4)), s1);
                let ptr: *mut u32 = blocks.as_mut_ptr().cast::<u32>().add(half_idx << 3);
                let b0: uint32x4_t = vld1q_u32(ptr);
                let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                let m0: uint32x4_t = vbicq_u32(mask0, b0);
                let m1: uint32x4_t = vbicq_u32(mask1, b1);
                vst1q_u32(ptr, vorrq_u32(b0, mask0));
                vst1q_u32(ptr.add(4), vorrq_u32(b1, mask1));
                vmaxvq_u32(vorrq_u32(m0, m1)) != 0
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        {
            let ptr: *mut u32 = unsafe { blocks.as_mut_ptr().cast::<u32>().add(half_idx << 3) };
            unsafe { Self::insert_half_avx2(ptr, h2, k) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_avx2() {
                let ptr: *mut u32 = unsafe { blocks.as_mut_ptr().cast::<u32>().add(half_idx << 3) };
                return unsafe { Self::insert_half_avx2(ptr, h2, k) };
            }
            let block: &mut BloomBlock = unsafe { blocks.get_unchecked_mut(half_idx >> 1) };
            let word_base: usize = (half_idx & 1) << 2;
            let h_lo: u32 = h2 as u32;
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let mut changed: bool = false;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 7;
                let shift: u32 = (h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 27;
                let word: &mut u64 =
                    unsafe { block.words.get_unchecked_mut(word_base + (lane >> 1)) };
                let bit_shift: u32 = shift + (((lane & 1) as u32) << 5);
                let mask: u64 = 1u64 << bit_shift;
                let prev: u64 = *word;
                *word = prev | mask;
                changed |= (prev & mask) == 0;
                step += 1;
            }
            changed
        }
    }

    /// Inserts pre-hashed `(h1, h2)` into the filter and returns `true` if any bit flipped `0 -> 1`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash selecting the target block or half-block.
    /// - `u64` - Secondary 64-bit hash deriving intra-block bit positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bit changed from `0` to `1`.
    #[inline(always)]
    fn insert_hashed(&mut self, h1: u64, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        if k <= 8 {
            let half_count: usize = blocks.len() << 1;
            let half_idx: usize = (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
            return self.insert_half_at(half_idx, h2);
        }
        let block_idx: usize = (((h1 as u128).wrapping_mul(blocks.len() as u128)) >> 64) as usize;
        self.insert_wide_at(block_idx, h2)
    }

    /// Cold 512-bit block insert fallback when `hash_count > 8` using a precomputed block index.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed 512-bit block index.
    /// - `u64` - Secondary 64-bit hash deriving intra-block bit masks.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bit changed from `0` to `1`.
    #[cold]
    #[inline(never)]
    fn insert_wide_at(&mut self, block_idx: usize, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        let block: &mut BloomBlock = unsafe { blocks.get_unchecked_mut(block_idx) };
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let masks: [uint32x4_t; 4] = Self::build_masks_neon(h2, k);
                let ptr: *mut u32 = block.words.as_mut_ptr().cast::<u32>();
                let b0: uint32x4_t = vld1q_u32(ptr);
                let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                let b2: uint32x4_t = vld1q_u32(ptr.add(8));
                let b3: uint32x4_t = vld1q_u32(ptr.add(12));
                let m0: uint32x4_t = vbicq_u32(masks[0], b0);
                let m1: uint32x4_t = vbicq_u32(masks[1], b1);
                let m2: uint32x4_t = vbicq_u32(masks[2], b2);
                let m3: uint32x4_t = vbicq_u32(masks[3], b3);
                vst1q_u32(ptr, vorrq_u32(b0, masks[0]));
                vst1q_u32(ptr.add(4), vorrq_u32(b1, masks[1]));
                vst1q_u32(ptr.add(8), vorrq_u32(b2, masks[2]));
                vst1q_u32(ptr.add(12), vorrq_u32(b3, masks[3]));
                let diff: uint32x4_t = vorrq_u32(vorrq_u32(m0, m1), vorrq_u32(m2, m3));
                vmaxvq_u32(diff) != 0
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let h_lo: u32 = h2 as u32;
            let rot: usize = ((h2 >> 32) as usize) & 15;
            let mut changed: bool = false;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 15;
                let shift: u32 = (h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 27;
                let word: &mut u64 = unsafe { block.words.get_unchecked_mut(lane >> 1) };
                let bit_shift: u32 = shift + (((lane & 1) as u32) << 5);
                let mask: u64 = 1u64 << bit_shift;
                let prev: u64 = *word;
                *word = prev | mask;
                changed |= (prev & mask) == 0;
                step += 1;
            }
            changed
        }
    }

    /// Tests whether `item` may be present in the filter (zero false negatives).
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

    /// Tests membership against a precomputed 256-bit half-block index (`hash_count <= 8`) without recomputing fast-range reduction.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed 256-bit half-block index.
    /// - `u64` - Secondary 64-bit hash deriving intra-block bit positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[inline(always)]
    fn contains_half_at(&self, half_idx: usize, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                let rot: usize = ((h2 >> 32) as usize) & 7;
                let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
                let one_ptr: *const u32 = ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr();
                let s0: int32x4_t =
                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, vld1q_u32(salt_ptr))));
                let s1: int32x4_t = vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                    vh,
                    vld1q_u32(salt_ptr.add(4)),
                )));
                let mask0: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr), s0);
                let mask1: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr.add(4)), s1);
                let ptr: *const u32 = blocks.as_ptr().cast::<u32>().add(half_idx << 3);
                let m0: uint32x4_t = vbicq_u32(mask0, vld1q_u32(ptr));
                let m1: uint32x4_t = vbicq_u32(mask1, vld1q_u32(ptr.add(4)));
                vmaxvq_u32(vorrq_u32(m0, m1)) == 0
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        {
            let ptr: *const u32 = unsafe { blocks.as_ptr().cast::<u32>().add(half_idx << 3) };
            unsafe { Self::contains_half_avx2(ptr, h2, k) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_avx2() {
                let ptr: *const u32 = unsafe { blocks.as_ptr().cast::<u32>().add(half_idx << 3) };
                return unsafe { Self::contains_half_avx2(ptr, h2, k) };
            }
            let block: &BloomBlock = unsafe { blocks.get_unchecked(half_idx >> 1) };
            let word_base: usize = (half_idx & 1) << 2;
            let h_lo: u32 = h2 as u32;
            let rot: usize = ((h2 >> 32) as usize) & 7;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 7;
                let shift: u32 = (h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 27;
                let word: u64 = unsafe { *block.words.get_unchecked(word_base + (lane >> 1)) };
                let bit_shift: u32 = shift + (((lane & 1) as u32) << 5);
                if (word & (1u64 << bit_shift)) == 0 {
                    return false;
                }
                step += 1;
            }
            true
        }
    }

    /// Tests membership for a pre-hashed `(h1, h2)` pair.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash selecting the target block or half-block.
    /// - `u64` - Secondary 64-bit hash deriving intra-block bit positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[inline(always)]
    fn contains_hashed(&self, h1: u64, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        if k <= 8 {
            let half_count: usize = blocks.len() << 1;
            let half_idx: usize = (((h1 as u128).wrapping_mul(half_count as u128)) >> 64) as usize;
            return self.contains_half_at(half_idx, h2);
        }
        let block_idx: usize = (((h1 as u128).wrapping_mul(blocks.len() as u128)) >> 64) as usize;
        self.contains_wide_at(block_idx, h2)
    }

    /// Cold 512-bit block membership fallback when `hash_count > 8` using a precomputed block index.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed 512-bit block index.
    /// - `u64` - Secondary 64-bit hash deriving intra-block bit masks.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[cold]
    #[inline(never)]
    fn contains_wide_at(&self, block_idx: usize, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        let block: &BloomBlock = unsafe { blocks.get_unchecked(block_idx) };
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let masks: [uint32x4_t; 4] = Self::build_masks_neon(h2, k);
                let ptr: *const u32 = block.words.as_ptr().cast::<u32>();
                let m0: uint32x4_t = vbicq_u32(masks[0], vld1q_u32(ptr));
                let m1: uint32x4_t = vbicq_u32(masks[1], vld1q_u32(ptr.add(4)));
                let m2: uint32x4_t = vbicq_u32(masks[2], vld1q_u32(ptr.add(8)));
                let m3: uint32x4_t = vbicq_u32(masks[3], vld1q_u32(ptr.add(12)));
                let miss: uint32x4_t = vorrq_u32(vorrq_u32(m0, m1), vorrq_u32(m2, m3));
                vmaxvq_u32(miss) == 0
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let h_lo: u32 = h2 as u32;
            let rot: usize = ((h2 >> 32) as usize) & 15;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 15;
                let shift: u32 = (h_lo.wrapping_mul(BLOOM_SALT[lane])) >> 27;
                let word: u64 = unsafe { *block.words.get_unchecked(lane >> 1) };
                let bit_shift: u32 = shift + (((lane & 1) as u32) << 5);
                if (word & (1u64 << bit_shift)) == 0 {
                    return false;
                }
                step += 1;
            }
            true
        }
    }

    /// Clears all bits to zero while keeping allocated capacity.
    pub fn clear(&mut self) {
        let Self { blocks, .. } = self;
        for block in blocks.iter_mut() {
            block.words = [0u64; BLOCK_WORDS];
        }
    }

    /// Returns total bit capacity (`block_count * 512`).
    ///
    /// # Returns
    ///
    /// - `usize` - Total bits stored.
    #[inline(always)]
    pub fn bit_len(&self) -> usize {
        let Self { blocks, .. } = self;
        blocks.len() * BLOCK_BITS
    }

    /// Returns the number of configured hash probes per element.
    ///
    /// # Returns
    ///
    /// - `u32` - Probe count `k`.
    #[inline(always)]
    pub fn hash_count(&self) -> u32 {
        let Self { hash_count, .. } = self;
        *hash_count
    }

    /// Counts total set bits across all blocks using NEON `vcntq_u8` vector popcount on aarch64.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of `1` bits currently set.
    pub fn count_ones(&self) -> usize {
        let Self { blocks, .. } = self;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let mut acc: uint64x2_t = vdupq_n_u64(0);
                let mut ptr: *const u8 = blocks.as_ptr().cast::<u8>();
                let mut rem: usize = blocks.len();
                while rem >= 4 {
                    let s0: uint8x16_t = vaddq_u8(
                        vaddq_u8(vcntq_u8(vld1q_u8(ptr)), vcntq_u8(vld1q_u8(ptr.add(16)))),
                        vaddq_u8(
                            vcntq_u8(vld1q_u8(ptr.add(32))),
                            vcntq_u8(vld1q_u8(ptr.add(48))),
                        ),
                    );
                    let s1: uint8x16_t = vaddq_u8(
                        vaddq_u8(
                            vcntq_u8(vld1q_u8(ptr.add(64))),
                            vcntq_u8(vld1q_u8(ptr.add(80))),
                        ),
                        vaddq_u8(
                            vcntq_u8(vld1q_u8(ptr.add(96))),
                            vcntq_u8(vld1q_u8(ptr.add(112))),
                        ),
                    );
                    let s2: uint8x16_t = vaddq_u8(
                        vaddq_u8(
                            vcntq_u8(vld1q_u8(ptr.add(128))),
                            vcntq_u8(vld1q_u8(ptr.add(144))),
                        ),
                        vaddq_u8(
                            vcntq_u8(vld1q_u8(ptr.add(160))),
                            vcntq_u8(vld1q_u8(ptr.add(176))),
                        ),
                    );
                    let s3: uint8x16_t = vaddq_u8(
                        vaddq_u8(
                            vcntq_u8(vld1q_u8(ptr.add(192))),
                            vcntq_u8(vld1q_u8(ptr.add(208))),
                        ),
                        vaddq_u8(
                            vcntq_u8(vld1q_u8(ptr.add(224))),
                            vcntq_u8(vld1q_u8(ptr.add(240))),
                        ),
                    );
                    let sum8: uint8x16_t = vaddq_u8(vaddq_u8(s0, s1), vaddq_u8(s2, s3));
                    let sum32: uint32x4_t = vpaddlq_u16(vpaddlq_u8(sum8));
                    acc = vpadalq_u32(acc, sum32);
                    ptr = ptr.add(256);
                    rem -= 4;
                }
                while rem > 0 {
                    let c0: uint8x16_t = vcntq_u8(vld1q_u8(ptr));
                    let c1: uint8x16_t = vcntq_u8(vld1q_u8(ptr.add(16)));
                    let c2: uint8x16_t = vcntq_u8(vld1q_u8(ptr.add(32)));
                    let c3: uint8x16_t = vcntq_u8(vld1q_u8(ptr.add(48)));
                    let sum8: uint8x16_t = vaddq_u8(vaddq_u8(c0, c1), vaddq_u8(c2, c3));
                    let sum32: uint32x4_t = vpaddlq_u16(vpaddlq_u8(sum8));
                    acc = vpadalq_u32(acc, sum32);
                    ptr = ptr.add(64);
                    rem -= 1;
                }
                vaddvq_u64(acc) as usize
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let mut ones: usize = 0;
            for block in blocks {
                for &word in &block.words {
                    ones += word.count_ones() as usize;
                }
            }
            ones
        }
    }

    /// Estimates the number of distinct inserted elements from bit density.
    ///
    /// # Returns
    ///
    /// - `f64` - Estimated cardinality.
    pub fn estimated_count(&self) -> f64 {
        let m: f64 = self.bit_len() as f64;
        let x: f64 = self.count_ones() as f64;
        if x == 0.0 || x >= m {
            return x;
        }
        let k: f64 = f64::from(self.hash_count());
        -(m / k) * (1.0 - x / m).ln()
    }

    /// Computes bitwise union (`self |= other`) when dimensions and hash counts match.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other filter with identical dimensions.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if merged, `false` if dimensions or hash counts differed.
    pub fn union_with(&mut self, other: &Self) -> bool {
        let Self { blocks, hash_count } = self;
        let Self {
            blocks: other_blocks,
            hash_count: other_k,
        } = other;
        if blocks.len() != other_blocks.len() || *hash_count != *other_k {
            return false;
        }
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let mut dst_ptr: *mut u64 = blocks.as_mut_ptr().cast::<u64>();
                let mut src_ptr: *const u64 = other_blocks.as_ptr().cast::<u64>();
                let mut rem: usize = blocks.len();
                while rem >= 2 {
                    let d0: uint64x2_t = vorrq_u64(vld1q_u64(dst_ptr), vld1q_u64(src_ptr));
                    let d1: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(2)), vld1q_u64(src_ptr.add(2)));
                    let d2: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(4)), vld1q_u64(src_ptr.add(4)));
                    let d3: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(6)), vld1q_u64(src_ptr.add(6)));
                    let d4: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(8)), vld1q_u64(src_ptr.add(8)));
                    let d5: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(10)), vld1q_u64(src_ptr.add(10)));
                    let d6: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(12)), vld1q_u64(src_ptr.add(12)));
                    let d7: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(14)), vld1q_u64(src_ptr.add(14)));
                    vst1q_u64(dst_ptr, d0);
                    vst1q_u64(dst_ptr.add(2), d1);
                    vst1q_u64(dst_ptr.add(4), d2);
                    vst1q_u64(dst_ptr.add(6), d3);
                    vst1q_u64(dst_ptr.add(8), d4);
                    vst1q_u64(dst_ptr.add(10), d5);
                    vst1q_u64(dst_ptr.add(12), d6);
                    vst1q_u64(dst_ptr.add(14), d7);
                    dst_ptr = dst_ptr.add(BLOCK_WORDS * 2);
                    src_ptr = src_ptr.add(BLOCK_WORDS * 2);
                    rem -= 2;
                }
                if rem != 0 {
                    let d0: uint64x2_t = vorrq_u64(vld1q_u64(dst_ptr), vld1q_u64(src_ptr));
                    let d1: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(2)), vld1q_u64(src_ptr.add(2)));
                    let d2: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(4)), vld1q_u64(src_ptr.add(4)));
                    let d3: uint64x2_t =
                        vorrq_u64(vld1q_u64(dst_ptr.add(6)), vld1q_u64(src_ptr.add(6)));
                    vst1q_u64(dst_ptr, d0);
                    vst1q_u64(dst_ptr.add(2), d1);
                    vst1q_u64(dst_ptr.add(4), d2);
                    vst1q_u64(dst_ptr.add(6), d3);
                }
            }
            true
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        {
            unsafe {
                Self::union_blocks_avx2(blocks, other_blocks);
            }
            true
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_avx2() {
                unsafe {
                    Self::union_blocks_avx2(blocks, other_blocks);
                }
                return true;
            }
            for (dst, src) in blocks.iter_mut().zip(other_blocks.iter()) {
                for (d, s) in dst.words.iter_mut().zip(src.words.iter()) {
                    *d |= *s;
                }
            }
            true
        }
    }

    /// Computes bitwise intersection (`self &= other`) when dimensions and hash counts match.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Other filter with identical dimensions.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if intersected, `false` if dimensions or hash counts differed.
    pub fn intersect_with(&mut self, other: &Self) -> bool {
        let Self { blocks, hash_count } = self;
        let Self {
            blocks: other_blocks,
            hash_count: other_k,
        } = other;
        if blocks.len() != other_blocks.len() || *hash_count != *other_k {
            return false;
        }
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let mut dst_ptr: *mut u64 = blocks.as_mut_ptr().cast::<u64>();
                let mut src_ptr: *const u64 = other_blocks.as_ptr().cast::<u64>();
                let mut rem: usize = blocks.len();
                while rem >= 2 {
                    let d0: uint64x2_t = vandq_u64(vld1q_u64(dst_ptr), vld1q_u64(src_ptr));
                    let d1: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(2)), vld1q_u64(src_ptr.add(2)));
                    let d2: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(4)), vld1q_u64(src_ptr.add(4)));
                    let d3: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(6)), vld1q_u64(src_ptr.add(6)));
                    let d4: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(8)), vld1q_u64(src_ptr.add(8)));
                    let d5: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(10)), vld1q_u64(src_ptr.add(10)));
                    let d6: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(12)), vld1q_u64(src_ptr.add(12)));
                    let d7: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(14)), vld1q_u64(src_ptr.add(14)));
                    vst1q_u64(dst_ptr, d0);
                    vst1q_u64(dst_ptr.add(2), d1);
                    vst1q_u64(dst_ptr.add(4), d2);
                    vst1q_u64(dst_ptr.add(6), d3);
                    vst1q_u64(dst_ptr.add(8), d4);
                    vst1q_u64(dst_ptr.add(10), d5);
                    vst1q_u64(dst_ptr.add(12), d6);
                    vst1q_u64(dst_ptr.add(14), d7);
                    dst_ptr = dst_ptr.add(BLOCK_WORDS * 2);
                    src_ptr = src_ptr.add(BLOCK_WORDS * 2);
                    rem -= 2;
                }
                if rem != 0 {
                    let d0: uint64x2_t = vandq_u64(vld1q_u64(dst_ptr), vld1q_u64(src_ptr));
                    let d1: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(2)), vld1q_u64(src_ptr.add(2)));
                    let d2: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(4)), vld1q_u64(src_ptr.add(4)));
                    let d3: uint64x2_t =
                        vandq_u64(vld1q_u64(dst_ptr.add(6)), vld1q_u64(src_ptr.add(6)));
                    vst1q_u64(dst_ptr, d0);
                    vst1q_u64(dst_ptr.add(2), d1);
                    vst1q_u64(dst_ptr.add(4), d2);
                    vst1q_u64(dst_ptr.add(6), d3);
                }
            }
            true
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        {
            unsafe {
                Self::intersect_blocks_avx2(blocks, other_blocks);
            }
            true
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        {
            #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
            if has_x86_avx2() {
                unsafe {
                    Self::intersect_blocks_avx2(blocks, other_blocks);
                }
                return true;
            }
            for (dst, src) in blocks.iter_mut().zip(other_blocks.iter()) {
                for (d, s) in dst.words.iter_mut().zip(src.words.iter()) {
                    *d &= *s;
                }
            }
            true
        }
    }

    /// Returns the fraction of bits currently set (`count_ones / bit_len`) in `[0.0, 1.0]`.
    ///
    /// # Returns
    ///
    /// - `f64` - Bit fill ratio.
    pub fn fill_ratio(&self) -> f64 {
        (self.count_ones() as f64) / (self.bit_len() as f64)
    }

    /// Inserts a batch of elements with 8-ahead software cache-line prefetching and returns how many flipped at least one bit.
    ///
    /// # Arguments
    ///
    /// - `&[&[u8]]` - Slice of element byte slices to insert.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of items that mutated the filter.
    pub fn insert_batch(&mut self, items: &[&[u8]]) -> usize {
        let len: usize = items.len();
        if len < BLOOM_BATCH_PREFETCH {
            let mut added: usize = 0;
            for &item in items {
                added += usize::from(self.insert(item));
            }
            return added;
        }
        let is_half: bool = self.hash_count() <= 8;
        let units: usize = if is_half {
            self.bit_len() >> 8
        } else {
            self.bit_len() >> 9
        };
        let shift: usize = if is_half { 3 } else { 4 };
        let mut ring: [(usize, u64); BLOOM_BATCH_PREFETCH] = [(0, 0); BLOOM_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < BLOOM_BATCH_PREFETCH {
            let hashes: [(u64, u64); 4] = unsafe {
                hash_pair_4(
                    items.get_unchecked(init),
                    items.get_unchecked(init + 1),
                    items.get_unchecked(init + 2),
                    items.get_unchecked(init + 3),
                )
            };
            let Self { blocks, .. } = self;
            let pf_base: *const u32 = blocks.as_ptr().cast::<u32>();
            let mut lane: usize = 0;
            while lane < 4 {
                let (h1, h2): (u64, u64) = hashes[lane];
                let idx: usize = (((h1 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                ring[init + lane] = (idx, h2);
                unsafe {
                    Self::prefetch_write(pf_base.add(idx << shift));
                }
                lane += 1;
            }
            init += 4;
        }
        let mut added: usize = 0;
        let main_end: usize = len - BLOOM_BATCH_PREFETCH;
        let mut i: usize = 0;
        if is_half {
            let Self { blocks, hash_count } = self;
            let base_ptr: *mut u32 = blocks.as_mut_ptr().cast::<u32>();
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                let k: u32 = *hash_count;
                unsafe {
                    let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
                    let salt0: uint32x4_t = vld1q_u32(salt_ptr);
                    let salt1: uint32x4_t = vld1q_u32(salt_ptr.add(4));
                    let k_table: &[[u32; 8]; 8] = ACTIVE_ONE_8.get_unchecked((k - 1) as usize);
                    while i + 4 <= main_end {
                        let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                        let (idx0, h2_0): (usize, u64) = ring[s0];
                        let (idx1, h2_1): (usize, u64) = ring[s0 + 1];
                        let (idx2, h2_2): (usize, u64) = ring[s0 + 2];
                        let (idx3, h2_3): (usize, u64) = ring[s0 + 3];
                        let next: usize = i + BLOOM_BATCH_PREFETCH;
                        let [
                            (nh1_0, nh2_0),
                            (nh1_1, nh2_1),
                            (nh1_2, nh2_2),
                            (nh1_3, nh2_3),
                        ]: [(u64, u64); 4] = hash_pair_4(
                            items.get_unchecked(next),
                            items.get_unchecked(next + 1),
                            items.get_unchecked(next + 2),
                            items.get_unchecked(next + 3),
                        );
                        let nidx0: usize =
                            (((nh1_0 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                        let nidx1: usize =
                            (((nh1_1 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                        let nidx2: usize =
                            (((nh1_2 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                        let nidx3: usize =
                            (((nh1_3 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                        ring[s0] = (nidx0, nh2_0);
                        ring[s0 + 1] = (nidx1, nh2_1);
                        ring[s0 + 2] = (nidx2, nh2_2);
                        ring[s0 + 3] = (nidx3, nh2_3);
                        Self::prefetch_write(base_ptr.add(nidx0 << 3));
                        Self::prefetch_write(base_ptr.add(nidx1 << 3));
                        Self::prefetch_write(base_ptr.add(nidx2 << 3));
                        Self::prefetch_write(base_ptr.add(nidx3 << 3));
                        for (idx, h2) in [(idx0, h2_0), (idx1, h2_1), (idx2, h2_2), (idx3, h2_3)] {
                            let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                            let rot: usize = ((h2 >> 32) as usize) & 7;
                            let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                            let sh0: int32x4_t =
                                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt0)));
                            let sh1: int32x4_t =
                                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt1)));
                            let mask0: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr), sh0);
                            let mask1: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr.add(4)), sh1);
                            let ptr: *mut u32 = base_ptr.add(idx << 3);
                            let b0: uint32x4_t = vld1q_u32(ptr);
                            let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                            let m0: uint32x4_t = vbicq_u32(mask0, b0);
                            let m1: uint32x4_t = vbicq_u32(mask1, b1);
                            vst1q_u32(ptr, vorrq_u32(b0, mask0));
                            vst1q_u32(ptr.add(4), vorrq_u32(b1, mask1));
                            added += usize::from(vmaxvq_u32(vorrq_u32(m0, m1)) != 0);
                        }
                        i += 4;
                    }
                    while i < main_end {
                        let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                        let (idx, h2): (usize, u64) = ring[slot];
                        let (nh1, nh2): (u64, u64) =
                            hash_pair(items.get_unchecked(i + BLOOM_BATCH_PREFETCH));
                        let nidx: usize =
                            (((nh1 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                        ring[slot] = (nidx, nh2);
                        Self::prefetch_write(base_ptr.add(nidx << 3));
                        let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                        let rot: usize = ((h2 >> 32) as usize) & 7;
                        let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                        let sh0: int32x4_t =
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt0)));
                        let sh1: int32x4_t =
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt1)));
                        let mask0: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr), sh0);
                        let mask1: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr.add(4)), sh1);
                        let ptr: *mut u32 = base_ptr.add(idx << 3);
                        let b0: uint32x4_t = vld1q_u32(ptr);
                        let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                        let m0: uint32x4_t = vbicq_u32(mask0, b0);
                        let m1: uint32x4_t = vbicq_u32(mask1, b1);
                        vst1q_u32(ptr, vorrq_u32(b0, mask0));
                        vst1q_u32(ptr.add(4), vorrq_u32(b1, mask1));
                        added += usize::from(vmaxvq_u32(vorrq_u32(m0, m1)) != 0);
                        i += 1;
                    }
                    while i < len {
                        let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                        let (idx, h2): (usize, u64) = ring[slot];
                        let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                        let rot: usize = ((h2 >> 32) as usize) & 7;
                        let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                        let sh0: int32x4_t =
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt0)));
                        let sh1: int32x4_t =
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt1)));
                        let mask0: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr), sh0);
                        let mask1: uint32x4_t = vshlq_u32(vld1q_u32(one_ptr.add(4)), sh1);
                        let ptr: *mut u32 = base_ptr.add(idx << 3);
                        let b0: uint32x4_t = vld1q_u32(ptr);
                        let b1: uint32x4_t = vld1q_u32(ptr.add(4));
                        let m0: uint32x4_t = vbicq_u32(mask0, b0);
                        let m1: uint32x4_t = vbicq_u32(mask1, b1);
                        vst1q_u32(ptr, vorrq_u32(b0, mask0));
                        vst1q_u32(ptr.add(4), vorrq_u32(b1, mask1));
                        added += usize::from(vmaxvq_u32(vorrq_u32(m0, m1)) != 0);
                        i += 1;
                    }
                }
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                let _: (*mut u32, &u32) = (base_ptr, hash_count);
                while i < main_end {
                    let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                    let (idx, h2): (usize, u64) = ring[slot];
                    let (nh1, nh2): (u64, u64) =
                        hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
                    let nidx: usize = (((nh1 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                    ring[slot] = (nidx, nh2);
                    let Self { blocks, .. } = self;
                    unsafe {
                        Self::prefetch_write(blocks.as_ptr().cast::<u32>().add(nidx << 3));
                    }
                    added += usize::from(self.insert_half_at(idx, h2));
                    i += 1;
                }
                while i < len {
                    let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                    let (idx, h2): (usize, u64) = ring[slot];
                    added += usize::from(self.insert_half_at(idx, h2));
                    i += 1;
                }
            }
        } else {
            while i < main_end {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let (nh1, nh2): (u64, u64) =
                    hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
                let nidx: usize = (((nh1 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                ring[slot] = (nidx, nh2);
                let Self { blocks, .. } = self;
                unsafe {
                    Self::prefetch_write(blocks.as_ptr().cast::<u32>().add(nidx << 4));
                }
                added += usize::from(self.insert_wide_at(idx, h2));
                i += 1;
            }
            while i < len {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                added += usize::from(self.insert_wide_at(idx, h2));
                i += 1;
            }
        }
        added
    }

    /// Evaluates an L2-resident 8-ahead register-only NEON + ARMv8 `aes` membership batch keeping `h1`/`h2` digests in NEON `uint64x2_t` registers.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= BLOOM_BATCH_PREFETCH`, `items[0].len() in 17..=32`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_half_neon_aes_l2(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        unsafe {
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
            let salt0: uint32x4_t = vld1q_u32(salt_ptr);
            let salt1: uint32x4_t = vld1q_u32(salt_ptr.add(4));
            let vone: uint32x4_t = vdupq_n_u32(1);
            let k_table: &[[u32; 8]; 8] = ACTIVE_ONE_8.get_unchecked((k - 1) as usize);
            let spec_len: usize = items.get_unchecked(0).len();
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(spec_len as u64, zero64, 0)));
            let spec_off: usize = spec_len - 16;
            let [mut cur0, mut cur1, mut cur2, mut cur3]: [uint64x2_t; 4] =
                hash_pair_4_regs_aarch64_aes(
                    items.get_unchecked(0),
                    items.get_unchecked(1),
                    items.get_unchecked(2),
                    items.get_unchecked(3),
                );
            let mut p0: *const u32 = base_ptr.add(
                ((((vgetq_lane_u64(cur0, 0) as u128).wrapping_mul(units as u128)) >> 64) as usize)
                    << 3,
            );
            let mut p1: *const u32 = base_ptr.add(
                ((((vgetq_lane_u64(cur1, 0) as u128).wrapping_mul(units as u128)) >> 64) as usize)
                    << 3,
            );
            let mut p2: *const u32 = base_ptr.add(
                ((((vgetq_lane_u64(cur2, 0) as u128).wrapping_mul(units as u128)) >> 64) as usize)
                    << 3,
            );
            let mut p3: *const u32 = base_ptr.add(
                ((((vgetq_lane_u64(cur3, 0) as u128).wrapping_mul(units as u128)) >> 64) as usize)
                    << 3,
            );
            Self::prefetch_read(p0);
            Self::prefetch_read(p1);
            Self::prefetch_read(p2);
            Self::prefetch_read(p3);
            let [mut mid0, mut mid1, mut mid2, mut mid3]: [uint64x2_t; 4] =
                hash_pair_4_regs_aarch64_aes(
                    items.get_unchecked(4),
                    items.get_unchecked(5),
                    items.get_unchecked(6),
                    items.get_unchecked(7),
                );
            let mut mp0: *const u32 = base_ptr.add(
                ((((vgetq_lane_u64(mid0, 0) as u128).wrapping_mul(units as u128)) >> 64) as usize)
                    << 3,
            );
            let mut mp1: *const u32 = base_ptr.add(
                ((((vgetq_lane_u64(mid1, 0) as u128).wrapping_mul(units as u128)) >> 64) as usize)
                    << 3,
            );
            let mut mp2: *const u32 = base_ptr.add(
                ((((vgetq_lane_u64(mid2, 0) as u128).wrapping_mul(units as u128)) >> 64) as usize)
                    << 3,
            );
            let mut mp3: *const u32 = base_ptr.add(
                ((((vgetq_lane_u64(mid3, 0) as u128).wrapping_mul(units as u128)) >> 64) as usize)
                    << 3,
            );
            Self::prefetch_read(mp0);
            Self::prefetch_read(mp1);
            Self::prefetch_read(mp2);
            Self::prefetch_read(mp3);
            let mut i: usize = 0;
            while i + 12 <= len {
                let b0_a: uint32x4_t = vld1q_u32(p0);
                let b0_b: uint32x4_t = vld1q_u32(p0.add(4));
                let b1_a: uint32x4_t = vld1q_u32(p1);
                let b1_b: uint32x4_t = vld1q_u32(p1.add(4));
                let b2_a: uint32x4_t = vld1q_u32(p2);
                let b2_b: uint32x4_t = vld1q_u32(p2.add(4));
                let b3_a: uint32x4_t = vld1q_u32(p3);
                let b3_b: uint32x4_t = vld1q_u32(p3.add(4));
                let u0: uint32x4_t = vreinterpretq_u32_u64(cur0);
                let u1: uint32x4_t = vreinterpretq_u32_u64(cur1);
                let u2: uint32x4_t = vreinterpretq_u32_u64(cur2);
                let u3: uint32x4_t = vreinterpretq_u32_u64(cur3);
                let o0: *const u32 = k_table
                    .get_unchecked((vgetq_lane_u32(u0, 3) as usize) & 7)
                    .as_ptr();
                let o1: *const u32 = k_table
                    .get_unchecked((vgetq_lane_u32(u1, 3) as usize) & 7)
                    .as_ptr();
                let o2: *const u32 = k_table
                    .get_unchecked((vgetq_lane_u32(u2, 3) as usize) & 7)
                    .as_ptr();
                let o3: *const u32 = k_table
                    .get_unchecked((vgetq_lane_u32(u3, 3) as usize) & 7)
                    .as_ptr();
                let v0: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o0),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt0, u0,
                            ))),
                        ),
                        b0_a,
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o0.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt1, u0,
                            ))),
                        ),
                        b0_b,
                    ),
                );
                let v1: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o1),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt0, u1,
                            ))),
                        ),
                        b1_a,
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o1.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt1, u1,
                            ))),
                        ),
                        b1_b,
                    ),
                );
                let v2: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o2),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt0, u2,
                            ))),
                        ),
                        b2_a,
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o2.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt1, u2,
                            ))),
                        ),
                        b2_b,
                    ),
                );
                let v3: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o3),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt0, u3,
                            ))),
                        ),
                        b3_a,
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o3.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt1, u3,
                            ))),
                        ),
                        b3_b,
                    ),
                );
                let p0123: uint32x4_t = vpmaxq_u32(vpmaxq_u32(v0, v1), vpmaxq_u32(v2, v3));
                let hits: uint32x4_t = vandq_u32(vceqzq_u32(p0123), vone);
                let n16: uint16x4_t = vmovn_u32(hits);
                let n8: uint8x8_t = vmovn_u16(vcombine_u16(n16, n16));
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(vget_lane_u32(vreinterpret_u32_u8(n8), 0));
                let next: usize = i + 8;
                let k0: &[u8] = items.get_unchecked(next);
                let k1: &[u8] = items.get_unchecked(next + 1);
                let k2: &[u8] = items.get_unchecked(next + 2);
                let k3: &[u8] = items.get_unchecked(next + 3);
                let [ho0, ho1, ho2, ho3]: [uint64x2_t; 4] = if ((k0.len() ^ spec_len)
                    | (k1.len() ^ spec_len)
                    | (k2.len() ^ spec_len)
                    | (k3.len() ^ spec_len))
                    == 0
                {
                    let kp0: *const u8 = k0.as_ptr();
                    let kp1: *const u8 = k1.as_ptr();
                    let kp2: *const u8 = k2.as_ptr();
                    let kp3: *const u8 = k3.as_ptr();
                    let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp0), spec_rk));
                    let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp0.add(spec_off)), key1));
                    let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp1), spec_rk));
                    let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp1.add(spec_off)), key1));
                    let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp2), spec_rk));
                    let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp2.add(spec_off)), key1));
                    let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp3), spec_rk));
                    let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp3.add(spec_off)), key1));
                    [
                        vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))),
                        vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))),
                        vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))),
                        vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))),
                    ]
                } else {
                    hash_pair_4_regs_aarch64_aes(k0, k1, k2, k3)
                };
                p0 = mp0;
                p1 = mp1;
                p2 = mp2;
                p3 = mp3;
                cur0 = mid0;
                cur1 = mid1;
                cur2 = mid2;
                cur3 = mid3;
                mp0 = base_ptr.add(
                    ((((vgetq_lane_u64(ho0, 0) as u128).wrapping_mul(units as u128)) >> 64)
                        as usize)
                        << 3,
                );
                mp1 = base_ptr.add(
                    ((((vgetq_lane_u64(ho1, 0) as u128).wrapping_mul(units as u128)) >> 64)
                        as usize)
                        << 3,
                );
                mp2 = base_ptr.add(
                    ((((vgetq_lane_u64(ho2, 0) as u128).wrapping_mul(units as u128)) >> 64)
                        as usize)
                        << 3,
                );
                mp3 = base_ptr.add(
                    ((((vgetq_lane_u64(ho3, 0) as u128).wrapping_mul(units as u128)) >> 64)
                        as usize)
                        << 3,
                );
                mid0 = ho0;
                mid1 = ho1;
                mid2 = ho2;
                mid3 = ho3;
                Self::prefetch_read(mp0);
                Self::prefetch_read(mp1);
                Self::prefetch_read(mp2);
                Self::prefetch_read(mp3);
                i += 4;
            }
            for (dp, dc) in [
                ([p0, p1, p2, p3], [cur0, cur1, cur2, cur3]),
                ([mp0, mp1, mp2, mp3], [mid0, mid1, mid2, mid3]),
            ] {
                let u0: uint32x4_t = vreinterpretq_u32_u64(dc[0]);
                let u1: uint32x4_t = vreinterpretq_u32_u64(dc[1]);
                let u2: uint32x4_t = vreinterpretq_u32_u64(dc[2]);
                let u3: uint32x4_t = vreinterpretq_u32_u64(dc[3]);
                let o0: *const u32 = k_table
                    .get_unchecked((vgetq_lane_u32(u0, 3) as usize) & 7)
                    .as_ptr();
                let o1: *const u32 = k_table
                    .get_unchecked((vgetq_lane_u32(u1, 3) as usize) & 7)
                    .as_ptr();
                let o2: *const u32 = k_table
                    .get_unchecked((vgetq_lane_u32(u2, 3) as usize) & 7)
                    .as_ptr();
                let o3: *const u32 = k_table
                    .get_unchecked((vgetq_lane_u32(u3, 3) as usize) & 7)
                    .as_ptr();
                let v0: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o0),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt0, u0,
                            ))),
                        ),
                        vld1q_u32(dp[0]),
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o0.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt1, u0,
                            ))),
                        ),
                        vld1q_u32(dp[0].add(4)),
                    ),
                );
                let v1: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o1),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt0, u1,
                            ))),
                        ),
                        vld1q_u32(dp[1]),
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o1.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt1, u1,
                            ))),
                        ),
                        vld1q_u32(dp[1].add(4)),
                    ),
                );
                let v2: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o2),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt0, u2,
                            ))),
                        ),
                        vld1q_u32(dp[2]),
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o2.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt1, u2,
                            ))),
                        ),
                        vld1q_u32(dp[2].add(4)),
                    ),
                );
                let v3: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o3),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt0, u3,
                            ))),
                        ),
                        vld1q_u32(dp[3]),
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o3.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_laneq_u32::<2>(
                                salt1, u3,
                            ))),
                        ),
                        vld1q_u32(dp[3].add(4)),
                    ),
                );
                let p0123: uint32x4_t = vpmaxq_u32(vpmaxq_u32(v0, v1), vpmaxq_u32(v2, v3));
                let hits: uint32x4_t = vandq_u32(vceqzq_u32(p0123), vone);
                let n16: uint16x4_t = vmovn_u32(hits);
                let n8: uint8x8_t = vmovn_u16(vcombine_u16(n16, n16));
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(vget_lane_u32(vreinterpret_u32_u8(n8), 0));
                i += 4;
            }
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let ptr: *const u32 = base_ptr
                    .add(((((h1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                let one_ptr: *const u32 = k_table.get_unchecked(((h2 >> 32) as usize) & 7).as_ptr();
                let m0: uint32x4_t = vbicq_u32(
                    vshlq_u32(
                        vld1q_u32(one_ptr),
                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt0))),
                    ),
                    vld1q_u32(ptr),
                );
                let m1: uint32x4_t = vbicq_u32(
                    vshlq_u32(
                        vld1q_u32(one_ptr.add(4)),
                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt1))),
                    ),
                    vld1q_u32(ptr.add(4)),
                );
                dst.add(i).write(vmaxvq_u32(vorrq_u32(m0, m1)) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates a 32-ahead software-prefetched NEON Bloom membership batch with fully inlined ARMv8 `aes` 4-way hashing.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= BLOOM_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline]
    unsafe fn contains_batch_half_neon_ring_aes(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        unsafe {
            if units <= 16_384 && items.get_unchecked(0).len().wrapping_sub(17) < 16 {
                Self::contains_batch_half_neon_aes_l2(base_ptr, units, k, items, dst);
                return;
            }
            let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
            let salt0: uint32x4_t = vld1q_u32(salt_ptr);
            let salt1: uint32x4_t = vld1q_u32(salt_ptr.add(4));
            let vone: uint32x4_t = vdupq_n_u32(1);
            let k_table: &[[u32; 8]; 8] = ACTIVE_ONE_8.get_unchecked((k - 1) as usize);
            let mut ring: [(*const u32, u64); BLOOM_BATCH_PREFETCH] =
                [(base_ptr, 0); BLOOM_BATCH_PREFETCH];
            let mut init: usize = 0;
            while init < BLOOM_BATCH_PREFETCH {
                let hashes: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    items.get_unchecked(init),
                    items.get_unchecked(init + 1),
                    items.get_unchecked(init + 2),
                    items.get_unchecked(init + 3),
                );
                let mut lane: usize = 0;
                while lane < 4 {
                    let (h1, h2): (u64, u64) = hashes[lane];
                    let ptr: *const u32 = base_ptr
                        .add(((((h1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                    ring[init + lane] = (ptr, h2);
                    Self::prefetch_read(ptr);
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - BLOOM_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (rp0, h2_0): (*const u32, u64) = ring[s0];
                let (rp1, h2_1): (*const u32, u64) = ring[s0 + 1];
                let (rp2, h2_2): (*const u32, u64) = ring[s0 + 2];
                let (rp3, h2_3): (*const u32, u64) = ring[s0 + 3];
                let b0_a: uint32x4_t = vld1q_u32(rp0);
                let b0_b: uint32x4_t = vld1q_u32(rp0.add(4));
                let b1_a: uint32x4_t = vld1q_u32(rp1);
                let b1_b: uint32x4_t = vld1q_u32(rp1.add(4));
                let b2_a: uint32x4_t = vld1q_u32(rp2);
                let b2_b: uint32x4_t = vld1q_u32(rp2.add(4));
                let b3_a: uint32x4_t = vld1q_u32(rp3);
                let b3_b: uint32x4_t = vld1q_u32(rp3.add(4));
                let vh0: uint32x4_t = vdupq_n_u32(h2_0 as u32);
                let vh1: uint32x4_t = vdupq_n_u32(h2_1 as u32);
                let vh2: uint32x4_t = vdupq_n_u32(h2_2 as u32);
                let vh3: uint32x4_t = vdupq_n_u32(h2_3 as u32);
                let o0: *const u32 = k_table.get_unchecked(((h2_0 >> 32) as usize) & 7).as_ptr();
                let o1: *const u32 = k_table.get_unchecked(((h2_1 >> 32) as usize) & 7).as_ptr();
                let o2: *const u32 = k_table.get_unchecked(((h2_2 >> 32) as usize) & 7).as_ptr();
                let o3: *const u32 = k_table.get_unchecked(((h2_3 >> 32) as usize) & 7).as_ptr();
                let v0: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o0),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh0, salt0))),
                        ),
                        b0_a,
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o0.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh0, salt1))),
                        ),
                        b0_b,
                    ),
                );
                let v1: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o1),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh1, salt0))),
                        ),
                        b1_a,
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o1.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh1, salt1))),
                        ),
                        b1_b,
                    ),
                );
                let v2: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o2),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh2, salt0))),
                        ),
                        b2_a,
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o2.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh2, salt1))),
                        ),
                        b2_b,
                    ),
                );
                let v3: uint32x4_t = vorrq_u32(
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o3),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh3, salt0))),
                        ),
                        b3_a,
                    ),
                    vbicq_u32(
                        vshlq_u32(
                            vld1q_u32(o3.add(4)),
                            vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh3, salt1))),
                        ),
                        b3_b,
                    ),
                );
                let p0123: uint32x4_t = vpmaxq_u32(vpmaxq_u32(v0, v1), vpmaxq_u32(v2, v3));
                let hits: uint32x4_t = vandq_u32(vceqzq_u32(p0123), vone);
                let n16: uint16x4_t = vmovn_u32(hits);
                let n8: uint8x8_t = vmovn_u16(vcombine_u16(n16, n16));
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(vget_lane_u32(vreinterpret_u32_u8(n8), 0));
                let next: usize = i + BLOOM_BATCH_PREFETCH;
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
                let np0: *const u32 = base_ptr
                    .add(((((nh1_0 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                let np1: *const u32 = base_ptr
                    .add(((((nh1_1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                let np2: *const u32 = base_ptr
                    .add(((((nh1_2 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                let np3: *const u32 = base_ptr
                    .add(((((nh1_3 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                ring[s0] = (np0, nh2_0);
                ring[s0 + 1] = (np1, nh2_1);
                ring[s0 + 2] = (np2, nh2_2);
                ring[s0 + 3] = (np3, nh2_3);
                Self::prefetch_read(np0);
                Self::prefetch_read(np1);
                Self::prefetch_read(np2);
                Self::prefetch_read(np3);
                i += 4;
            }
            while i < main_end {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u32, u64) = ring[s];
                let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                let one_ptr: *const u32 = k_table.get_unchecked(((h2 >> 32) as usize) & 7).as_ptr();
                let m0: uint32x4_t = vbicq_u32(
                    vshlq_u32(
                        vld1q_u32(one_ptr),
                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt0))),
                    ),
                    vld1q_u32(ptr),
                );
                let m1: uint32x4_t = vbicq_u32(
                    vshlq_u32(
                        vld1q_u32(one_ptr.add(4)),
                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt1))),
                    ),
                    vld1q_u32(ptr.add(4)),
                );
                dst.add(i).write(vmaxvq_u32(vorrq_u32(m0, m1)) == 0);
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + BLOOM_BATCH_PREFETCH));
                let np: *const u32 = base_ptr
                    .add(((((nh1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                ring[s] = (np, nh2);
                Self::prefetch_read(np);
                i += 1;
            }
            while i < len {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u32, u64) = ring[s];
                let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                let one_ptr: *const u32 = k_table.get_unchecked(((h2 >> 32) as usize) & 7).as_ptr();
                let m0: uint32x4_t = vbicq_u32(
                    vshlq_u32(
                        vld1q_u32(one_ptr),
                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt0))),
                    ),
                    vld1q_u32(ptr),
                );
                let m1: uint32x4_t = vbicq_u32(
                    vshlq_u32(
                        vld1q_u32(one_ptr.add(4)),
                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt1))),
                    ),
                    vld1q_u32(ptr.add(4)),
                );
                dst.add(i).write(vmaxvq_u32(vorrq_u32(m0, m1)) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates a 32-ahead software-prefetched AVX2 + AES-NI Bloom membership batch on x86_64 release builds.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= BLOOM_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2,aes,sse4.1")]
    unsafe fn contains_batch_half_x86_aes_avx2(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let mut ring: [(*const u32, u64); BLOOM_BATCH_PREFETCH] =
            [(base_ptr, 0); BLOOM_BATCH_PREFETCH];
        unsafe {
            let mut init: usize = 0;
            while init < BLOOM_BATCH_PREFETCH {
                let hashes: [(u64, u64); 4] = hash_pair_4_x86_aes(
                    items.get_unchecked(init),
                    items.get_unchecked(init + 1),
                    items.get_unchecked(init + 2),
                    items.get_unchecked(init + 3),
                );
                let mut lane: usize = 0;
                while lane < 4 {
                    let (h1, h2): (u64, u64) = hashes[lane];
                    let ptr: *const u32 = base_ptr
                        .add(((((h1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                    ring[init + lane] = (ptr, h2);
                    Self::prefetch_read(ptr);
                    lane += 1;
                }
                init += 4;
            }
            let salt: __m256i = _mm256_loadu_si256(BLOOM_SALT.as_ptr().cast::<__m256i>());
            let k_table: &[[u32; 8]; 8] = ACTIVE_ONE_8.get_unchecked((k - 1) as usize);
            let main_end: usize = len - BLOOM_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (p0, h2_0): (*const u32, u64) = ring[s0];
                let (p1, h2_1): (*const u32, u64) = ring[s0 + 1];
                let (p2, h2_2): (*const u32, u64) = ring[s0 + 2];
                let (p3, h2_3): (*const u32, u64) = ring[s0 + 3];
                let o0: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2_0 >> 32) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let o1: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2_1 >> 32) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let o2: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2_2 >> 32) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let o3: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2_3 >> 32) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let m0: __m256i = _mm256_sllv_epi32(
                    o0,
                    _mm256_srli_epi32(_mm256_mullo_epi32(_mm256_set1_epi32(h2_0 as i32), salt), 27),
                );
                let m1: __m256i = _mm256_sllv_epi32(
                    o1,
                    _mm256_srli_epi32(_mm256_mullo_epi32(_mm256_set1_epi32(h2_1 as i32), salt), 27),
                );
                let m2: __m256i = _mm256_sllv_epi32(
                    o2,
                    _mm256_srli_epi32(_mm256_mullo_epi32(_mm256_set1_epi32(h2_2 as i32), salt), 27),
                );
                let m3: __m256i = _mm256_sllv_epi32(
                    o3,
                    _mm256_srli_epi32(_mm256_mullo_epi32(_mm256_set1_epi32(h2_3 as i32), salt), 27),
                );
                dst.add(i)
                    .write(_mm256_testc_si256(_mm256_loadu_si256(p0.cast::<__m256i>()), m0) != 0);
                dst.add(i + 1)
                    .write(_mm256_testc_si256(_mm256_loadu_si256(p1.cast::<__m256i>()), m1) != 0);
                dst.add(i + 2)
                    .write(_mm256_testc_si256(_mm256_loadu_si256(p2.cast::<__m256i>()), m2) != 0);
                dst.add(i + 3)
                    .write(_mm256_testc_si256(_mm256_loadu_si256(p3.cast::<__m256i>()), m3) != 0);
                let next: usize = i + BLOOM_BATCH_PREFETCH;
                let [
                    (nh1_0, nh2_0),
                    (nh1_1, nh2_1),
                    (nh1_2, nh2_2),
                    (nh1_3, nh2_3),
                ]: [(u64, u64); 4] = hash_pair_4_x86_aes(
                    items.get_unchecked(next),
                    items.get_unchecked(next + 1),
                    items.get_unchecked(next + 2),
                    items.get_unchecked(next + 3),
                );
                let np0: *const u32 = base_ptr
                    .add(((((nh1_0 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                let np1: *const u32 = base_ptr
                    .add(((((nh1_1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                let np2: *const u32 = base_ptr
                    .add(((((nh1_2 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                let np3: *const u32 = base_ptr
                    .add(((((nh1_3 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                ring[s0] = (np0, nh2_0);
                ring[s0 + 1] = (np1, nh2_1);
                ring[s0 + 2] = (np2, nh2_2);
                ring[s0 + 3] = (np3, nh2_3);
                Self::prefetch_read(np0);
                Self::prefetch_read(np1);
                Self::prefetch_read(np2);
                Self::prefetch_read(np3);
                i += 4;
            }
            while i < main_end {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u32, u64) = ring[s];
                let ones: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2 >> 32) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let mask: __m256i = _mm256_sllv_epi32(
                    ones,
                    _mm256_srli_epi32(_mm256_mullo_epi32(_mm256_set1_epi32(h2 as i32), salt), 27),
                );
                dst.add(i).write(
                    _mm256_testc_si256(_mm256_loadu_si256(ptr.cast::<__m256i>()), mask) != 0,
                );
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + BLOOM_BATCH_PREFETCH));
                let np: *const u32 = base_ptr
                    .add(((((nh1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3);
                ring[s] = (np, nh2);
                Self::prefetch_read(np);
                i += 1;
            }
            while i < len {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u32, u64) = ring[s];
                let ones: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2 >> 32) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let mask: __m256i = _mm256_sllv_epi32(
                    ones,
                    _mm256_srli_epi32(_mm256_mullo_epi32(_mm256_set1_epi32(h2 as i32), salt), 27),
                );
                dst.add(i).write(
                    _mm256_testc_si256(_mm256_loadu_si256(ptr.cast::<__m256i>()), mask) != 0,
                );
                i += 1;
            }
        }
    }

    /// Tests membership for a batch of elements into a reusable `out` buffer with 8-ahead software cache-line prefetching.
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
        if len < BLOOM_BATCH_PREFETCH {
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
        let is_half: bool = self.hash_count() <= 8;
        let units: usize = if is_half {
            self.bit_len() >> 8
        } else {
            self.bit_len() >> 9
        };
        let shift: usize = if is_half { 3 } else { 4 };
        let Self { blocks, .. } = self;
        let base_ptr: *const u32 = blocks.as_ptr().cast::<u32>();
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        if is_half {
            unsafe {
                Self::contains_batch_half_neon_ring_aes(
                    base_ptr,
                    units,
                    self.hash_count(),
                    items,
                    dst,
                );
                out.set_len(len);
            }
            return;
        }
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if is_half && has_x86_aes_avx2() {
            unsafe {
                Self::contains_batch_half_x86_aes_avx2(
                    base_ptr,
                    units,
                    self.hash_count(),
                    items,
                    dst,
                );
                out.set_len(len);
            }
            return;
        }
        let mut ring: [(*const u32, u64); BLOOM_BATCH_PREFETCH] =
            [(base_ptr, 0); BLOOM_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < BLOOM_BATCH_PREFETCH {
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
                let idx: usize = (((h1 as u128).wrapping_mul(units as u128)) >> 64) as usize;
                let ptr: *const u32 = unsafe { base_ptr.add(idx << shift) };
                ring[init + lane] = (ptr, h2);
                unsafe {
                    Self::prefetch_read(ptr);
                }
                lane += 1;
            }
            init += 4;
        }
        let main_end: usize = len - BLOOM_BATCH_PREFETCH;
        let mut i: usize = 0;
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        if is_half {
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                let k: u32 = self.hash_count();
                unsafe {
                    let salt_ptr: *const u32 = BLOOM_SALT.as_ptr();
                    let salt0: uint32x4_t = vld1q_u32(salt_ptr);
                    let salt1: uint32x4_t = vld1q_u32(salt_ptr.add(4));
                    let vone: uint32x4_t = vdupq_n_u32(1);
                    let k_table: &[[u32; 8]; 8] = ACTIVE_ONE_8.get_unchecked((k - 1) as usize);
                    if k == 8 {
                        while i + 4 <= main_end {
                            let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                            let (p0, h2_0): (*const u32, u64) = ring[s0];
                            let (p1, h2_1): (*const u32, u64) = ring[s0 + 1];
                            let (p2, h2_2): (*const u32, u64) = ring[s0 + 2];
                            let (p3, h2_3): (*const u32, u64) = ring[s0 + 3];
                            let b0_a: uint32x4_t = vld1q_u32(p0);
                            let b0_b: uint32x4_t = vld1q_u32(p0.add(4));
                            let b1_a: uint32x4_t = vld1q_u32(p1);
                            let b1_b: uint32x4_t = vld1q_u32(p1.add(4));
                            let b2_a: uint32x4_t = vld1q_u32(p2);
                            let b2_b: uint32x4_t = vld1q_u32(p2.add(4));
                            let b3_a: uint32x4_t = vld1q_u32(p3);
                            let b3_b: uint32x4_t = vld1q_u32(p3.add(4));
                            let vh0: uint32x4_t = vdupq_n_u32(h2_0 as u32);
                            let vh1: uint32x4_t = vdupq_n_u32(h2_1 as u32);
                            let vh2: uint32x4_t = vdupq_n_u32(h2_2 as u32);
                            let vh3: uint32x4_t = vdupq_n_u32(h2_3 as u32);
                            let v0: uint32x4_t = vorrq_u32(
                                vbicq_u32(
                                    vshlq_u32(
                                        vone,
                                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                                            vh0, salt0,
                                        ))),
                                    ),
                                    b0_a,
                                ),
                                vbicq_u32(
                                    vshlq_u32(
                                        vone,
                                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                                            vh0, salt1,
                                        ))),
                                    ),
                                    b0_b,
                                ),
                            );
                            let v1: uint32x4_t = vorrq_u32(
                                vbicq_u32(
                                    vshlq_u32(
                                        vone,
                                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                                            vh1, salt0,
                                        ))),
                                    ),
                                    b1_a,
                                ),
                                vbicq_u32(
                                    vshlq_u32(
                                        vone,
                                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                                            vh1, salt1,
                                        ))),
                                    ),
                                    b1_b,
                                ),
                            );
                            let v2: uint32x4_t = vorrq_u32(
                                vbicq_u32(
                                    vshlq_u32(
                                        vone,
                                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                                            vh2, salt0,
                                        ))),
                                    ),
                                    b2_a,
                                ),
                                vbicq_u32(
                                    vshlq_u32(
                                        vone,
                                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                                            vh2, salt1,
                                        ))),
                                    ),
                                    b2_b,
                                ),
                            );
                            let v3: uint32x4_t = vorrq_u32(
                                vbicq_u32(
                                    vshlq_u32(
                                        vone,
                                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                                            vh3, salt0,
                                        ))),
                                    ),
                                    b3_a,
                                ),
                                vbicq_u32(
                                    vshlq_u32(
                                        vone,
                                        vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(
                                            vh3, salt1,
                                        ))),
                                    ),
                                    b3_b,
                                ),
                            );
                            let p0123: uint32x4_t =
                                vpmaxq_u32(vpmaxq_u32(v0, v1), vpmaxq_u32(v2, v3));
                            let hits: uint32x4_t = vandq_u32(vceqzq_u32(p0123), vone);
                            let n16: uint16x4_t = vmovn_u32(hits);
                            let n8: uint8x8_t = vmovn_u16(vcombine_u16(n16, n16));
                            let packed: u32 = vget_lane_u32(vreinterpret_u32_u8(n8), 0);
                            dst.add(i).cast::<u32>().write_unaligned(packed);
                            let next: usize = i + BLOOM_BATCH_PREFETCH;
                            let [
                                (nh1_0, nh2_0),
                                (nh1_1, nh2_1),
                                (nh1_2, nh2_2),
                                (nh1_3, nh2_3),
                            ]: [(u64, u64); 4] = hash_pair_4(
                                items.get_unchecked(next),
                                items.get_unchecked(next + 1),
                                items.get_unchecked(next + 2),
                                items.get_unchecked(next + 3),
                            );
                            let np0: *const u32 = base_ptr.add(
                                ((((nh1_0 as u128).wrapping_mul(units as u128)) >> 64) as usize)
                                    << 3,
                            );
                            let np1: *const u32 = base_ptr.add(
                                ((((nh1_1 as u128).wrapping_mul(units as u128)) >> 64) as usize)
                                    << 3,
                            );
                            let np2: *const u32 = base_ptr.add(
                                ((((nh1_2 as u128).wrapping_mul(units as u128)) >> 64) as usize)
                                    << 3,
                            );
                            let np3: *const u32 = base_ptr.add(
                                ((((nh1_3 as u128).wrapping_mul(units as u128)) >> 64) as usize)
                                    << 3,
                            );
                            ring[s0] = (np0, nh2_0);
                            ring[s0 + 1] = (np1, nh2_1);
                            ring[s0 + 2] = (np2, nh2_2);
                            ring[s0 + 3] = (np3, nh2_3);
                            Self::prefetch_read(np0);
                            Self::prefetch_read(np1);
                            Self::prefetch_read(np2);
                            Self::prefetch_read(np3);
                            i += 4;
                        }
                    } else {
                        while i + 4 <= main_end {
                            let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                            let (p0, h2_0): (*const u32, u64) = ring[s0];
                            let (p1, h2_1): (*const u32, u64) = ring[s0 + 1];
                            let (p2, h2_2): (*const u32, u64) = ring[s0 + 2];
                            let (p3, h2_3): (*const u32, u64) = ring[s0 + 3];
                            let b0_a: uint32x4_t = vld1q_u32(p0);
                            let b0_b: uint32x4_t = vld1q_u32(p0.add(4));
                            let b1_a: uint32x4_t = vld1q_u32(p1);
                            let b1_b: uint32x4_t = vld1q_u32(p1.add(4));
                            let b2_a: uint32x4_t = vld1q_u32(p2);
                            let b2_b: uint32x4_t = vld1q_u32(p2.add(4));
                            let b3_a: uint32x4_t = vld1q_u32(p3);
                            let b3_b: uint32x4_t = vld1q_u32(p3.add(4));
                            let vh0: uint32x4_t = vdupq_n_u32(h2_0 as u32);
                            let vh1: uint32x4_t = vdupq_n_u32(h2_1 as u32);
                            let vh2: uint32x4_t = vdupq_n_u32(h2_2 as u32);
                            let vh3: uint32x4_t = vdupq_n_u32(h2_3 as u32);
                            let o0: *const u32 =
                                k_table.get_unchecked(((h2_0 >> 32) as usize) & 7).as_ptr();
                            let o1: *const u32 =
                                k_table.get_unchecked(((h2_1 >> 32) as usize) & 7).as_ptr();
                            let o2: *const u32 =
                                k_table.get_unchecked(((h2_2 >> 32) as usize) & 7).as_ptr();
                            let o3: *const u32 =
                                k_table.get_unchecked(((h2_3 >> 32) as usize) & 7).as_ptr();
                            let m0_a: uint32x4_t = vbicq_u32(
                                vshlq_u32(
                                    vld1q_u32(o0),
                                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh0, salt0))),
                                ),
                                b0_a,
                            );
                            let m0_b: uint32x4_t = vbicq_u32(
                                vshlq_u32(
                                    vld1q_u32(o0.add(4)),
                                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh0, salt1))),
                                ),
                                b0_b,
                            );
                            let m1_a: uint32x4_t = vbicq_u32(
                                vshlq_u32(
                                    vld1q_u32(o1),
                                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh1, salt0))),
                                ),
                                b1_a,
                            );
                            let m1_b: uint32x4_t = vbicq_u32(
                                vshlq_u32(
                                    vld1q_u32(o1.add(4)),
                                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh1, salt1))),
                                ),
                                b1_b,
                            );
                            let m2_a: uint32x4_t = vbicq_u32(
                                vshlq_u32(
                                    vld1q_u32(o2),
                                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh2, salt0))),
                                ),
                                b2_a,
                            );
                            let m2_b: uint32x4_t = vbicq_u32(
                                vshlq_u32(
                                    vld1q_u32(o2.add(4)),
                                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh2, salt1))),
                                ),
                                b2_b,
                            );
                            let m3_a: uint32x4_t = vbicq_u32(
                                vshlq_u32(
                                    vld1q_u32(o3),
                                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh3, salt0))),
                                ),
                                b3_a,
                            );
                            let m3_b: uint32x4_t = vbicq_u32(
                                vshlq_u32(
                                    vld1q_u32(o3.add(4)),
                                    vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh3, salt1))),
                                ),
                                b3_b,
                            );
                            let v0: uint32x4_t = vorrq_u32(m0_a, m0_b);
                            let v1: uint32x4_t = vorrq_u32(m1_a, m1_b);
                            let v2: uint32x4_t = vorrq_u32(m2_a, m2_b);
                            let v3: uint32x4_t = vorrq_u32(m3_a, m3_b);
                            let p0123: uint32x4_t =
                                vpmaxq_u32(vpmaxq_u32(v0, v1), vpmaxq_u32(v2, v3));
                            let hits: uint32x4_t = vandq_u32(vceqzq_u32(p0123), vone);
                            let n16: uint16x4_t = vmovn_u32(hits);
                            let n8: uint8x8_t = vmovn_u16(vcombine_u16(n16, n16));
                            let packed: u32 = vget_lane_u32(vreinterpret_u32_u8(n8), 0);
                            dst.add(i).cast::<u32>().write_unaligned(packed);
                            let next: usize = i + BLOOM_BATCH_PREFETCH;
                            let [
                                (nh1_0, nh2_0),
                                (nh1_1, nh2_1),
                                (nh1_2, nh2_2),
                                (nh1_3, nh2_3),
                            ]: [(u64, u64); 4] = hash_pair_4(
                                items.get_unchecked(next),
                                items.get_unchecked(next + 1),
                                items.get_unchecked(next + 2),
                                items.get_unchecked(next + 3),
                            );
                            let np0: *const u32 = base_ptr.add(
                                ((((nh1_0 as u128).wrapping_mul(units as u128)) >> 64) as usize)
                                    << 3,
                            );
                            let np1: *const u32 = base_ptr.add(
                                ((((nh1_1 as u128).wrapping_mul(units as u128)) >> 64) as usize)
                                    << 3,
                            );
                            let np2: *const u32 = base_ptr.add(
                                ((((nh1_2 as u128).wrapping_mul(units as u128)) >> 64) as usize)
                                    << 3,
                            );
                            let np3: *const u32 = base_ptr.add(
                                ((((nh1_3 as u128).wrapping_mul(units as u128)) >> 64) as usize)
                                    << 3,
                            );
                            ring[s0] = (np0, nh2_0);
                            ring[s0 + 1] = (np1, nh2_1);
                            ring[s0 + 2] = (np2, nh2_2);
                            ring[s0 + 3] = (np3, nh2_3);
                            Self::prefetch_read(np0);
                            Self::prefetch_read(np1);
                            Self::prefetch_read(np2);
                            Self::prefetch_read(np3);
                            i += 4;
                        }
                    }
                    while i < main_end {
                        let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                        let (ptr, h2): (*const u32, u64) = ring[s];
                        let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                        let one_ptr: *const u32 =
                            k_table.get_unchecked(((h2 >> 32) as usize) & 7).as_ptr();
                        let m0: uint32x4_t = vbicq_u32(
                            vshlq_u32(
                                vld1q_u32(one_ptr),
                                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt0))),
                            ),
                            vld1q_u32(ptr),
                        );
                        let m1: uint32x4_t = vbicq_u32(
                            vshlq_u32(
                                vld1q_u32(one_ptr.add(4)),
                                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt1))),
                            ),
                            vld1q_u32(ptr.add(4)),
                        );
                        dst.add(i).write(vmaxvq_u32(vorrq_u32(m0, m1)) == 0);
                        let (nh1, nh2): (u64, u64) =
                            hash_pair(items.get_unchecked(i + BLOOM_BATCH_PREFETCH));
                        let np: *const u32 = base_ptr.add(
                            ((((nh1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        );
                        ring[s] = (np, nh2);
                        Self::prefetch_read(np);
                        i += 1;
                    }
                    while i < len {
                        let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                        let (ptr, h2): (*const u32, u64) = ring[s];
                        let vh: uint32x4_t = vdupq_n_u32(h2 as u32);
                        let one_ptr: *const u32 =
                            k_table.get_unchecked(((h2 >> 32) as usize) & 7).as_ptr();
                        let m0: uint32x4_t = vbicq_u32(
                            vshlq_u32(
                                vld1q_u32(one_ptr),
                                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt0))),
                            ),
                            vld1q_u32(ptr),
                        );
                        let m1: uint32x4_t = vbicq_u32(
                            vshlq_u32(
                                vld1q_u32(one_ptr.add(4)),
                                vreinterpretq_s32_u32(vshrq_n_u32::<27>(vmulq_u32(vh, salt1))),
                            ),
                            vld1q_u32(ptr.add(4)),
                        );
                        dst.add(i).write(vmaxvq_u32(vorrq_u32(m0, m1)) == 0);
                        i += 1;
                    }
                }
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                while i + 4 <= main_end {
                    let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                    let (p0, h2_0): (*const u32, u64) = ring[s0];
                    let (p1, h2_1): (*const u32, u64) = ring[s0 + 1];
                    let (p2, h2_2): (*const u32, u64) = ring[s0 + 2];
                    let (p3, h2_3): (*const u32, u64) = ring[s0 + 3];
                    let idx0: usize = (unsafe { p0.offset_from(base_ptr) } as usize) >> 3;
                    let idx1: usize = (unsafe { p1.offset_from(base_ptr) } as usize) >> 3;
                    let idx2: usize = (unsafe { p2.offset_from(base_ptr) } as usize) >> 3;
                    let idx3: usize = (unsafe { p3.offset_from(base_ptr) } as usize) >> 3;
                    unsafe {
                        dst.add(i).write(self.contains_half_at(idx0, h2_0));
                        dst.add(i + 1).write(self.contains_half_at(idx1, h2_1));
                        dst.add(i + 2).write(self.contains_half_at(idx2, h2_2));
                        dst.add(i + 3).write(self.contains_half_at(idx3, h2_3));
                    }
                    let next: usize = i + BLOOM_BATCH_PREFETCH;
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
                    let np0: *const u32 = unsafe {
                        base_ptr.add(
                            ((((nh1_0 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        )
                    };
                    let np1: *const u32 = unsafe {
                        base_ptr.add(
                            ((((nh1_1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        )
                    };
                    let np2: *const u32 = unsafe {
                        base_ptr.add(
                            ((((nh1_2 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        )
                    };
                    let np3: *const u32 = unsafe {
                        base_ptr.add(
                            ((((nh1_3 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        )
                    };
                    ring[s0] = (np0, nh2_0);
                    ring[s0 + 1] = (np1, nh2_1);
                    ring[s0 + 2] = (np2, nh2_2);
                    ring[s0 + 3] = (np3, nh2_3);
                    unsafe {
                        Self::prefetch_read(np0);
                        Self::prefetch_read(np1);
                        Self::prefetch_read(np2);
                        Self::prefetch_read(np3);
                    }
                    i += 4;
                }
                while i < main_end {
                    let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                    let (ptr, h2): (*const u32, u64) = ring[s];
                    let idx: usize = (unsafe { ptr.offset_from(base_ptr) } as usize) >> 3;
                    let hit: bool = self.contains_half_at(idx, h2);
                    unsafe {
                        dst.add(i).write(hit);
                    }
                    let (nh1, nh2): (u64, u64) =
                        hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
                    let np: *const u32 = unsafe {
                        base_ptr.add(
                            ((((nh1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        )
                    };
                    ring[s] = (np, nh2);
                    unsafe {
                        Self::prefetch_read(np);
                    }
                    i += 1;
                }
                while i < len {
                    let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                    let (ptr, h2): (*const u32, u64) = ring[s];
                    let idx: usize = (unsafe { ptr.offset_from(base_ptr) } as usize) >> 3;
                    let hit: bool = self.contains_half_at(idx, h2);
                    unsafe {
                        dst.add(i).write(hit);
                    }
                    i += 1;
                }
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        while i < main_end {
            let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (ptr, h2): (*const u32, u64) = ring[s];
            let idx: usize = (unsafe { ptr.offset_from(base_ptr) } as usize) >> 4;
            let hit: bool = self.contains_wide_at(idx, h2);
            unsafe {
                dst.add(i).write(hit);
            }
            let (nh1, nh2): (u64, u64) =
                hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
            let np: *const u32 = unsafe {
                base_ptr.add(((((nh1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 4)
            };
            ring[s] = (np, nh2);
            unsafe {
                Self::prefetch_read(np);
            }
            i += 1;
        }
        while i < len {
            let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (ptr, h2): (*const u32, u64) = ring[s];
            let idx: usize = (unsafe { ptr.offset_from(base_ptr) } as usize) >> 4;
            let hit: bool = self.contains_wide_at(idx, h2);
            unsafe {
                dst.add(i).write(hit);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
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

    /// Serializes this filter into a canonical little-endian byte buffer.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - Encoded header (`hash_count`, `block_count`) followed by all 64-bit block words.
    pub fn to_bytes(&self) -> Vec<u8> {
        let Self { blocks, hash_count } = self;
        let block_count: usize = blocks.len();
        let mut out: Vec<u8> = Vec::with_capacity(8 + block_count * BLOCK_WORDS * 8);
        out.extend_from_slice(&hash_count.to_le_bytes());
        out.extend_from_slice(&(block_count as u32).to_le_bytes());
        for block in blocks {
            for &word in &block.words {
                out.extend_from_slice(&word.to_le_bytes());
            }
        }
        out
    }

    /// Deserializes a [`BlockedBloomFilter`] from bytes produced by [`Self::to_bytes`].
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Canonical little-endian encoded filter bytes.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - Decoded filter, or `None` if malformed, truncated, or out of range.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 8 {
            return None;
        }
        let hash_count: u32 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let block_count: usize =
            u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        if !(1..=16).contains(&hash_count) || block_count == 0 {
            return None;
        }
        let expected_len: usize = 8usize.checked_add(block_count.checked_mul(BLOCK_WORDS * 8)?)?;
        if bytes.len() != expected_len {
            return None;
        }
        let mut blocks: Vec<BloomBlock> = Vec::with_capacity(block_count);
        let mut offset: usize = 8;
        for _ in 0..block_count {
            let mut words: [u64; BLOCK_WORDS] = [0u64; BLOCK_WORDS];
            for word in &mut words {
                *word = u64::from_le_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                    bytes[offset + 4],
                    bytes[offset + 5],
                    bytes[offset + 6],
                    bytes[offset + 7],
                ]);
                offset += 8;
            }
            blocks.push(BloomBlock { words });
        }
        Some(Self { blocks, hash_count })
    }
}
