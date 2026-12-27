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

    /// Derives the 64-bit fixed-lane probe mask for `k` (`1..=8`) active bits from secondary hash `h2`.
    ///
    /// # Arguments
    ///
    /// - `u32` - Configured probe count (`1..=8`).
    /// - `u64` - Secondary 64-bit hash word.
    ///
    /// # Returns
    ///
    /// - `u64` - 64-bit bitmask with `k` active bits in bytes `0..k`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn mask_sub64(k: u32, h2: u64) -> u64 {
        let mut mask: u64 = 0;
        let mut lane: u32 = 0;
        while lane < k {
            let bit: u32 = ((h2 >> (lane * 8)) & 7) as u32;
            mask |= 1u64 << (lane * 8 + bit);
            lane += 1;
        }
        mask
    }

    /// Inserts a fixed-lane `u64` mask into the 8-byte sub-window at `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Byte pointer to the target 8-byte sub-window.
    /// - `u32` - Configured probe count (`1..=8`).
    /// - `u64` - Secondary 64-bit hash word.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bit changed from `0` to `1`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn insert_sub64_at_ptr(ptr: *mut u8, k: u32, h2: u64) -> bool {
        unsafe {
            let mask: u64 = Self::mask_sub64(k, h2);
            let word_ptr: *mut u64 = ptr.cast::<u64>();
            let prev: u64 = u64::from_le(word_ptr.read_unaligned());
            word_ptr.write_unaligned((prev | mask).to_le());
            (mask & !prev) != 0
        }
    }

    /// Packs four 8-byte sub-window probes into four little-endian `bool` bytes inside a `u32`.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 4]` - Four target 8-byte sub-window byte pointers.
    /// - `[u64; 4]` - Four precomputed 64-bit probe masks.
    ///
    /// # Returns
    ///
    /// - `u32` - Four packed `0`/`1` membership bytes ready for unaligned 4-byte store.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn probe_4_sub64_pack(ptrs: [*const u8; 4], masks: [u64; 4]) -> u32 {
        unsafe {
            let w0: u64 = u64::from_le(ptrs[0].cast::<u64>().read_unaligned());
            let w1: u64 = u64::from_le(ptrs[1].cast::<u64>().read_unaligned());
            let w2: u64 = u64::from_le(ptrs[2].cast::<u64>().read_unaligned());
            let w3: u64 = u64::from_le(ptrs[3].cast::<u64>().read_unaligned());
            let b0: u32 = u32::from((masks[0] & !w0) == 0);
            let b1: u32 = u32::from((masks[1] & !w1) == 0);
            let b2: u32 = u32::from((masks[2] & !w2) == 0);
            let b3: u32 = u32::from((masks[3] & !w3) == 0);
            (b0 | (b1 << 8)) | ((b2 << 16) | (b3 << 24))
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
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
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
        let mut d_ptr: *mut __m256i = dst.as_mut_ptr().cast::<__m256i>();
        let mut s_ptr: *const __m256i = src.as_ptr().cast::<__m256i>();
        let mut rem: usize = dst.len();
        while rem > 0 {
            unsafe {
                let d0: __m256i =
                    _mm256_or_si256(_mm256_loadu_si256(d_ptr), _mm256_loadu_si256(s_ptr));
                let d1: __m256i = _mm256_or_si256(
                    _mm256_loadu_si256(d_ptr.add(1)),
                    _mm256_loadu_si256(s_ptr.add(1)),
                );
                _mm256_storeu_si256(d_ptr, d0);
                _mm256_storeu_si256(d_ptr.add(1), d1);
                d_ptr = d_ptr.add(2);
                s_ptr = s_ptr.add(2);
            }
            rem -= 1;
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
        let mut d_ptr: *mut __m256i = dst.as_mut_ptr().cast::<__m256i>();
        let mut s_ptr: *const __m256i = src.as_ptr().cast::<__m256i>();
        let mut rem: usize = dst.len();
        while rem > 0 {
            unsafe {
                let d0: __m256i =
                    _mm256_and_si256(_mm256_loadu_si256(d_ptr), _mm256_loadu_si256(s_ptr));
                let d1: __m256i = _mm256_and_si256(
                    _mm256_loadu_si256(d_ptr.add(1)),
                    _mm256_loadu_si256(s_ptr.add(1)),
                );
                _mm256_storeu_si256(d_ptr, d0);
                _mm256_storeu_si256(d_ptr.add(1), d1);
                d_ptr = d_ptr.add(2);
                s_ptr = s_ptr.add(2);
            }
            rem -= 1;
        }
    }

    /// Issues a non-faulting L1 read prefetch hint for `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Target Bloom word address to prefetch.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn prefetch_read(ptr: *const u64) {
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
            let _: *const u64 = ptr;
        }
    }

    /// Issues a non-faulting L1 write-intent prefetch hint for `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Target Bloom word address to prefetch for mutation.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn prefetch_write(ptr: *const u64) {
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
            let _: *const u64 = ptr;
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

    /// Inserts into a precomputed byte-offset 8-byte sub-window (`hash_count <= 8`) without recomputing fast-range reduction.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed byte-offset sub-window index.
    /// - `u64` - Secondary 64-bit hash deriving intra-window bit positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bit changed from `0` to `1`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn insert_half_at(&mut self, sub_idx: usize, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        unsafe { Self::insert_sub64_at_ptr(blocks.as_mut_ptr().cast::<u8>().add(sub_idx), k, h2) }
    }

    /// Inserts pre-hashed `(h1, h2)` into the filter and returns `true` if any bit flipped `0 -> 1`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash selecting the target block or 8-byte sub-window.
    /// - `u64` - Secondary 64-bit hash deriving intra-block bit positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when at least one bit changed from `0` to `1`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn insert_hashed(&mut self, h1: u64, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        if k <= 8 {
            let sub_count: usize = (blocks.len() << 6) - 7;
            let sub_idx: usize =
                (((h1 as u32 as u64).wrapping_mul(sub_count as u64)) >> 32) as usize;
            return self.insert_half_at(sub_idx, h2);
        }
        let block_idx: usize =
            (((h1 as u32 as u64).wrapping_mul(blocks.len() as u64)) >> 32) as usize;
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

    /// Tests membership in a precomputed byte-offset 8-byte sub-window (`hash_count <= 8`) without recomputing fast-range reduction.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed byte-offset sub-window index.
    /// - `u64` - Secondary 64-bit hash deriving intra-window bit positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn contains_half_at(&self, sub_idx: usize, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        let mask: u64 = Self::mask_sub64(k, h2);
        let word: u64 = unsafe {
            u64::from_le(
                blocks
                    .as_ptr()
                    .cast::<u8>()
                    .add(sub_idx)
                    .cast::<u64>()
                    .read_unaligned(),
            )
        };
        (mask & !word) == 0
    }

    /// Tests membership for a pre-hashed `(h1, h2)` pair.
    ///
    /// # Arguments
    ///
    /// - `u64` - Primary 64-bit hash selecting the target block or 8-byte sub-window.
    /// - `u64` - Secondary 64-bit hash deriving intra-block bit positions.
    ///
    /// # Returns
    ///
    /// - `bool` - `false` if definitely absent, `true` if probably present.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn contains_hashed(&self, h1: u64, h2: u64) -> bool {
        let Self { blocks, hash_count } = self;
        let k: u32 = *hash_count;
        if k <= 8 {
            let sub_count: usize = (blocks.len() << 6) - 7;
            let sub_idx: usize =
                (((h1 as u32 as u64).wrapping_mul(sub_count as u64)) >> 32) as usize;
            return self.contains_half_at(sub_idx, h2);
        }
        let block_idx: usize =
            (((h1 as u32 as u64).wrapping_mul(blocks.len() as u64)) >> 32) as usize;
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
                while rem >= 16 {
                    let mut a0: uint8x16_t = vdupq_n_u8(0);
                    let mut a1: uint8x16_t = vdupq_n_u8(0);
                    let mut a2: uint8x16_t = vdupq_n_u8(0);
                    let mut a3: uint8x16_t = vdupq_n_u8(0);
                    let mut step: usize = 0;
                    while step < 16 {
                        a0 = vaddq_u8(a0, vcntq_u8(vld1q_u8(ptr)));
                        a1 = vaddq_u8(a1, vcntq_u8(vld1q_u8(ptr.add(16))));
                        a2 = vaddq_u8(a2, vcntq_u8(vld1q_u8(ptr.add(32))));
                        a3 = vaddq_u8(a3, vcntq_u8(vld1q_u8(ptr.add(48))));
                        ptr = ptr.add(64);
                        step += 1;
                    }
                    let s16: uint16x8_t = vaddq_u16(
                        vaddq_u16(vpaddlq_u8(a0), vpaddlq_u8(a1)),
                        vaddq_u16(vpaddlq_u8(a2), vpaddlq_u8(a3)),
                    );
                    acc = vpadalq_u32(acc, vpaddlq_u16(s16));
                    rem -= 16;
                }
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

    /// Estimates the number of distinct inserted elements via `-m/k * ln(1 - X/m)`.
    ///
    /// # Returns
    ///
    /// - `f64` - Approximate cardinality.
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

    /// Inserts a batch of elements with software cache-line prefetching and returns how many flipped at least one bit.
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
            (self.bit_len() >> 3) - 7
        } else {
            self.bit_len() >> 9
        };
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
            let pf_base: *const u8 = blocks.as_ptr().cast::<u8>();
            let mut lane: usize = 0;
            while lane < 4 {
                let (h1, h2): (u64, u64) = hashes[lane];
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize;
                ring[init + lane] = (idx, h2);
                let byte_off: usize = if is_half { idx } else { idx << 6 };
                unsafe {
                    Self::prefetch_write(pf_base.add(byte_off).cast::<u64>());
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
            let base_u8: *mut u8 = blocks.as_mut_ptr().cast::<u8>();
            #[cfg(target_arch = "aarch64")]
            #[cfg(any(target_feature = "aes", target_os = "macos"))]
            {
                let k: u32 = *hash_count;
                return unsafe {
                    Self::insert_batch_half_neon_aes(base_u8, units, k, items, &mut ring)
                };
            }
            #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
            {
                let k: u32 = *hash_count;
                while i < main_end {
                    let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                    let (idx, h2): (usize, u64) = ring[slot];
                    let (nh1, nh2): (u64, u64) =
                        hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
                    let nidx: usize =
                        (((nh1 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize;
                    ring[slot] = (nidx, nh2);
                    unsafe {
                        Self::prefetch_write(base_u8.add(nidx).cast::<u64>());
                        added += usize::from(Self::insert_sub64_at_ptr(base_u8.add(idx), k, h2));
                    }
                    i += 1;
                }
                while i < len {
                    let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                    let (idx, h2): (usize, u64) = ring[slot];
                    unsafe {
                        added += usize::from(Self::insert_sub64_at_ptr(base_u8.add(idx), k, h2));
                    }
                    i += 1;
                }
            }
        } else {
            while i < main_end {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let (nh1, nh2): (u64, u64) =
                    hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize;
                ring[slot] = (nidx, nh2);
                let Self { blocks, .. } = self;
                unsafe {
                    Self::prefetch_write(blocks.as_ptr().cast::<u64>().add(nidx << 3));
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

    /// Inserts a batch of elements into byte-offset 8-byte sub-windows with inlined 4-way ARMv8 `aes` hashing and write prefetching.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Mutable base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= BLOOM_BATCH_PREFETCH`).
    /// - `&mut [(usize, u64); BLOOM_BATCH_PREFETCH]` - Pre-warmed prefetch ring buffer.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of items that mutated the filter.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn insert_batch_half_neon_aes(
        base_u8: *mut u8,
        units: usize,
        k: u32,
        items: &[&[u8]],
        ring: &mut [(usize, u64); BLOOM_BATCH_PREFETCH],
    ) -> usize {
        let len: usize = items.len();
        let main_end: usize = len - BLOOM_BATCH_PREFETCH;
        let units_u64: u64 = units as u64;
        let mut added: usize = 0;
        let mut i: usize = 0;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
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
                ]: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    items.get_unchecked(next),
                    items.get_unchecked(next + 1),
                    items.get_unchecked(next + 2),
                    items.get_unchecked(next + 3),
                );
                let nidx0: usize = (((nh1_0 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx1: usize = (((nh1_1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx2: usize = (((nh1_2 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx3: usize = (((nh1_3 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[s0] = (nidx0, nh2_0);
                ring[s0 + 1] = (nidx1, nh2_1);
                ring[s0 + 2] = (nidx2, nh2_2);
                ring[s0 + 3] = (nidx3, nh2_3);
                Self::prefetch_write(base_u8.add(nidx0).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx1).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx2).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx3).cast::<u64>());
                added += Self::insert_2_sub64_neon(base_u8, idx0, idx1, h2_0, h2_1, &consts);
                added += Self::insert_2_sub64_neon(base_u8, idx2, idx3, h2_2, h2_3, &consts);
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + BLOOM_BATCH_PREFETCH));
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[slot] = (nidx, nh2);
                Self::prefetch_write(base_u8.add(nidx).cast::<u64>());
                added += usize::from(Self::insert_sub64_at_ptr(base_u8.add(idx), k, h2));
                i += 1;
            }
            while i < len {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                added += usize::from(Self::insert_sub64_at_ptr(base_u8.add(idx), k, h2));
                i += 1;
            }
        }
        added
    }

    /// Cold out-of-line fallback for hashing four heterogeneous keys into NEON `uint64x2_t` registers on ARMv8 `aes`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - First key slice.
    /// - `&[u8]` - Second key slice.
    /// - `&[u8]` - Third key slice.
    /// - `&[u8]` - Fourth key slice.
    ///
    /// # Returns
    ///
    /// - `[uint64x2_t; 4]` - Four register-resident `(h1, h2)` digests.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[cold]
    #[inline(never)]
    unsafe fn hash_pair_4_regs_cold(k0: &[u8], k1: &[u8], k2: &[u8], k3: &[u8]) -> [uint64x2_t; 4] {
        unsafe { hash_pair_4_regs_aarch64_aes(k0, k1, k2, k3) }
    }

    /// Packs four NEON `(h1, h2)` hash registers into two packed 32-bit sub-block index pairs and two `h2` vectors.
    ///
    /// # Arguments
    ///
    /// - `[uint64x2_t; 4]` - Four 128-bit `(h1, h2)` hash registers.
    /// - `u64` - Total 64-bit sub-block count (`<= 65_536`).
    ///
    /// # Returns
    ///
    /// - `(u64, u64, uint64x2_t, uint64x2_t)` - Packed index pairs `(o01, o23)` and secondary hash vectors `(h2_01, h2_23)`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn pack_4_sub64_neon(
        regs: [uint64x2_t; 4],
        units_u64: u64,
    ) -> (u64, u64, uint64x2_t, uint64x2_t) {
        unsafe {
            let i0: u64 = (u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(regs[0]), 0))
                .wrapping_mul(units_u64))
                >> 32;
            let i1: u64 = (u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(regs[1]), 0))
                .wrapping_mul(units_u64))
                >> 32;
            let i2: u64 = (u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(regs[2]), 0))
                .wrapping_mul(units_u64))
                >> 32;
            let i3: u64 = (u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(regs[3]), 0))
                .wrapping_mul(units_u64))
                >> 32;
            let h2_01: uint64x2_t = vuzp2q_u64(regs[0], regs[1]);
            let h2_23: uint64x2_t = vuzp2q_u64(regs[2], regs[3]);
            (i0 | (i1 << 32), i2 | (i3 << 32), h2_01, h2_23)
        }
    }

    /// Loads the three NEON constant vectors used by fixed-lane 8-byte sub-window probing.
    ///
    /// # Arguments
    ///
    /// - `u32` - Configured probe count (`1..=8`).
    ///
    /// # Returns
    ///
    /// - `[uint8x16_t; 3]` - `[bit_tbl, mask_07, inactive_ff]`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn sub64_neon_consts(k: u32) -> [uint8x16_t; 3] {
        unsafe {
            [
                vld1q_u8(SUB64_BIT_TABLE_16.as_ptr()),
                vdupq_n_u8(7),
                vld1q_u8(
                    SUB64_INACTIVE_FF_16
                        .get_unchecked((k - 1) as usize)
                        .as_ptr(),
                ),
            ]
        }
    }

    /// Probes two fixed-lane 8-byte sub-windows directly in NEON with single-`tbl` mask generation.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `u64` - Packed `(idx0 | (idx1 << 32))` byte offsets.
    /// - `uint64x2_t` - Secondary hash vector `[h2_0, h2_1]`.
    /// - `&[uint8x16_t; 3]` - Preloaded NEON constants from [`Self::sub64_neon_consts`].
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Per-lane missing-bit masks (`0` iff all `k` probe bits are present).
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn probe_2_sub64_neon<const FULL_8: bool>(
        base_u8: *const u8,
        o01: u64,
        h2_01: uint64x2_t,
        consts: &[uint8x16_t; 3],
    ) -> uint64x2_t {
        unsafe {
            let w01: uint8x16_t = vcombine_u8(
                vld1_u8(base_u8.add((o01 & 0xFFFF_FFFF) as usize)),
                vld1_u8(base_u8.add((o01 >> 32) as usize)),
            );
            let nib: uint8x16_t = vandq_u8(vreinterpretq_u8_u64(h2_01), consts[1]);
            let masks: uint8x16_t = vqtbl1q_u8(consts[0], nib);
            if FULL_8 {
                vreinterpretq_u64_u8(vbicq_u8(masks, w01))
            } else {
                vreinterpretq_u64_u8(vbicq_u8(masks, vorrq_u8(w01, consts[2])))
            }
        }
    }

    /// Converts eight 2-lane missing-bit vectors into 16 contiguous `bool` bytes via one NEON store.
    ///
    /// # Arguments
    ///
    /// - `*mut bool` - Destination pointer for 16 `bool` bytes.
    /// - `[uint64x2_t; 8]` - Eight 2-lane missing-bit vectors (`0` means hit).
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn store_16_sub64_hits_neon(dst: *mut bool, miss: [uint64x2_t; 8]) {
        unsafe {
            let h03: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss[0])),
                vreinterpretq_u32_u64(vceqzq_u64(miss[1])),
            );
            let h47: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss[2])),
                vreinterpretq_u32_u64(vceqzq_u64(miss[3])),
            );
            let h8b: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss[4])),
                vreinterpretq_u32_u64(vceqzq_u64(miss[5])),
            );
            let hcf: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss[6])),
                vreinterpretq_u32_u64(vceqzq_u64(miss[7])),
            );
            let lo16: uint16x8_t =
                vuzp1q_u16(vreinterpretq_u16_u32(h03), vreinterpretq_u16_u32(h47));
            let hi16: uint16x8_t =
                vuzp1q_u16(vreinterpretq_u16_u32(h8b), vreinterpretq_u16_u32(hcf));
            let bytes: uint8x16_t = vandq_u8(
                vuzp1q_u8(vreinterpretq_u8_u16(lo16), vreinterpretq_u8_u16(hi16)),
                vdupq_n_u8(1),
            );
            vst1q_u8(dst.cast::<u8>(), bytes);
        }
    }

    /// Computes four ARMv8 `aes` hash pairs from four contiguous compile-time fixed-length `N`-byte keys (`17 <= N <= 32`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first of four contiguous `N`-byte keys.
    /// - `uint8x16_t` - Length-salted first-half AES round key.
    /// - `uint8x16_t` - Second-half AES round key.
    ///
    /// # Returns
    ///
    /// - `[uint64x2_t; 4]` - Four `(h1, h2)` hash pairs packed in 128-bit NEON vectors.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn hash_fixed_4_neon<const N: usize>(
        kp0: *const u8,
        spec_rk: uint8x16_t,
        key1: uint8x16_t,
    ) -> [uint64x2_t; 4] {
        let tail_off: usize = N - 16;
        unsafe {
            let kp1: *const u8 = kp0.add(N);
            let kp2: *const u8 = kp0.add(2 * N);
            let kp3: *const u8 = kp0.add(3 * N);
            let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp0), spec_rk));
            let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp0.add(tail_off)), key1));
            let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp1), spec_rk));
            let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp1.add(tail_off)), key1));
            let r0: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0)));
            let r1: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1)));
            let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp2), spec_rk));
            let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp2.add(tail_off)), key1));
            let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp3), spec_rk));
            let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp3.add(tail_off)), key1));
            let r2: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2)));
            let r3: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3)));
            [r0, r1, r2, r3]
        }
    }

    /// Computes four ARMv8 `aes` hash pairs from four contiguous runtime-stride keys (`17 <= stride <= 32`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first of four contiguous keys.
    /// - `usize` - Runtime byte stride per key (`17 <= stride <= 32`).
    /// - `uint8x16_t` - Length-salted first-half AES round key.
    /// - `uint8x16_t` - Second-half AES round key.
    ///
    /// # Returns
    ///
    /// - `[uint64x2_t; 4]` - Four `(h1, h2)` hash pairs packed in 128-bit NEON vectors.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn hash_stride_4_neon(
        kp0: *const u8,
        stride: usize,
        spec_rk: uint8x16_t,
        key1: uint8x16_t,
    ) -> [uint64x2_t; 4] {
        let tail_off: usize = stride - 16;
        unsafe {
            let kp1: *const u8 = kp0.add(stride);
            let kp2: *const u8 = kp0.add(stride * 2);
            let kp3: *const u8 = kp0.add(stride * 3);
            let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp0), spec_rk));
            let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp0.add(tail_off)), key1));
            let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp1), spec_rk));
            let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp1.add(tail_off)), key1));
            let r0: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0)));
            let r1: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1)));
            let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp2), spec_rk));
            let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp2.add(tail_off)), key1));
            let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp3), spec_rk));
            let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp3.add(tail_off)), key1));
            let r2: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2)));
            let r3: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3)));
            [r0, r1, r2, r3]
        }
    }

    /// Evaluates an L2-resident 16-way zero-spill ARMv8 `aes` + fixed-lane 8-byte NEON Bloom batch for `17..=32`-byte slices.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`, `<= 524_288`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= 16`, `items[0].len() in 17..=32`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_half_neon_aes_l2<const FULL_8: bool>(
        base_u8: *const u8,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let units_u64: u64 = units as u64;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let spec_len: usize = items.get_unchecked(0).len();
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(spec_len as u64, zero64, 0)));
            let spec_off: usize = spec_len - 16;
            let (mut o01, mut o23, mut h2_01, mut h2_23): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_pair_4_regs_cold(
                        items.get_unchecked(0),
                        items.get_unchecked(1),
                        items.get_unchecked(2),
                        items.get_unchecked(3),
                    ),
                    units_u64,
                );
            let (mut o45, mut o67, mut h2_45, mut h2_67): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_pair_4_regs_cold(
                        items.get_unchecked(4),
                        items.get_unchecked(5),
                        items.get_unchecked(6),
                        items.get_unchecked(7),
                    ),
                    units_u64,
                );
            let (mut o89, mut oab, mut h2_89, mut h2_ab): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_pair_4_regs_cold(
                        items.get_unchecked(8),
                        items.get_unchecked(9),
                        items.get_unchecked(10),
                        items.get_unchecked(11),
                    ),
                    units_u64,
                );
            let (mut ocd, mut oef, mut h2_cd, mut h2_ef): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_pair_4_regs_cold(
                        items.get_unchecked(12),
                        items.get_unchecked(13),
                        items.get_unchecked(14),
                        items.get_unchecked(15),
                    ),
                    units_u64,
                );
            let mut i: usize = 0;
            let mut cur_items: *const &[u8] = items.as_ptr().add(16);
            let mut cur_dst: *mut bool = dst;
            while i + 32 <= len {
                let win: &[&[u8]] = slice::from_raw_parts(cur_items, 16);
                let mut m0: usize = win[0].len() ^ spec_len;
                let mut m1: usize = win[1].len() ^ spec_len;
                let mut m2: usize = win[2].len() ^ spec_len;
                let mut m3: usize = win[3].len() ^ spec_len;
                m0 |= win[4].len() ^ spec_len;
                m1 |= win[5].len() ^ spec_len;
                m2 |= win[6].len() ^ spec_len;
                m3 |= win[7].len() ^ spec_len;
                m0 |= win[8].len() ^ spec_len;
                m1 |= win[9].len() ^ spec_len;
                m2 |= win[10].len() ^ spec_len;
                m3 |= win[11].len() ^ spec_len;
                m0 |= win[12].len() ^ spec_len;
                m1 |= win[13].len() ^ spec_len;
                m2 |= win[14].len() ^ spec_len;
                m3 |= win[15].len() ^ spec_len;
                if ((m0 | m1) | (m2 | m3)) != 0 {
                    break;
                }
                let kp0: *const u8 = (*cur_items).as_ptr();
                let kp1: *const u8 = (*cur_items.add(1)).as_ptr();
                let kp2: *const u8 = (*cur_items.add(2)).as_ptr();
                let kp3: *const u8 = (*cur_items.add(3)).as_ptr();
                let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp0), spec_rk));
                let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp0.add(spec_off)), key1));
                let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp1), spec_rk));
                let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp1.add(spec_off)), key1));
                let r0: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0)));
                let r1: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1)));
                let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp2), spec_rk));
                let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp2.add(spec_off)), key1));
                let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp3), spec_rk));
                let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp3.add(spec_off)), key1));
                let r2: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2)));
                let r3: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3)));
                let miss01: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o01, h2_01, &consts);
                let miss23: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o23, h2_23, &consts);
                (o01, o23, h2_01, h2_23) = Self::pack_4_sub64_neon([r0, r1, r2, r3], units_u64);
                let kp4: *const u8 = (*cur_items.add(4)).as_ptr();
                let kp5: *const u8 = (*cur_items.add(5)).as_ptr();
                let kp6: *const u8 = (*cur_items.add(6)).as_ptr();
                let kp7: *const u8 = (*cur_items.add(7)).as_ptr();
                let a4: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp4), spec_rk));
                let b4: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp4.add(spec_off)), key1));
                let a5: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp5), spec_rk));
                let b5: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp5.add(spec_off)), key1));
                let r4: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a4, b4)));
                let r5: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a5, b5)));
                let a6: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp6), spec_rk));
                let b6: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp6.add(spec_off)), key1));
                let a7: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp7), spec_rk));
                let b7: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp7.add(spec_off)), key1));
                let r6: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a6, b6)));
                let r7: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a7, b7)));
                let miss45: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o45, h2_45, &consts);
                let miss67: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o67, h2_67, &consts);
                (o45, o67, h2_45, h2_67) = Self::pack_4_sub64_neon([r4, r5, r6, r7], units_u64);
                let kp8: *const u8 = (*cur_items.add(8)).as_ptr();
                let kp9: *const u8 = (*cur_items.add(9)).as_ptr();
                let kpa: *const u8 = (*cur_items.add(10)).as_ptr();
                let kpb: *const u8 = (*cur_items.add(11)).as_ptr();
                let a8: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp8), spec_rk));
                let b8: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp8.add(spec_off)), key1));
                let a9: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp9), spec_rk));
                let b9: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kp9.add(spec_off)), key1));
                let r8: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a8, b8)));
                let r9: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a9, b9)));
                let aa: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpa), spec_rk));
                let ba: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpa.add(spec_off)), key1));
                let ab: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpb), spec_rk));
                let bb: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpb.add(spec_off)), key1));
                let ra: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(aa, ba)));
                let rb: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(ab, bb)));
                let miss89: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o89, h2_89, &consts);
                let missab: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oab, h2_ab, &consts);
                (o89, oab, h2_89, h2_ab) = Self::pack_4_sub64_neon([r8, r9, ra, rb], units_u64);
                let kpc: *const u8 = (*cur_items.add(12)).as_ptr();
                let kpd: *const u8 = (*cur_items.add(13)).as_ptr();
                let kpe: *const u8 = (*cur_items.add(14)).as_ptr();
                let kpf: *const u8 = (*cur_items.add(15)).as_ptr();
                cur_items = cur_items.add(16);
                let ac: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpc), spec_rk));
                let bc: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpc.add(spec_off)), key1));
                let ad: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpd), spec_rk));
                let bd: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpd.add(spec_off)), key1));
                let rc: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(ac, bc)));
                let rd: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(ad, bd)));
                let ae: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpe), spec_rk));
                let be: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpe.add(spec_off)), key1));
                let af: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpf), spec_rk));
                let bf: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(kpf.add(spec_off)), key1));
                let re: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(ae, be)));
                let rf: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(af, bf)));
                let misscd: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, ocd, h2_cd, &consts);
                let missef: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oef, h2_ef, &consts);
                (ocd, oef, h2_cd, h2_ef) = Self::pack_4_sub64_neon([rc, rd, re, rf], units_u64);
                Self::store_16_sub64_hits_neon(
                    cur_dst,
                    [
                        miss01, miss23, miss45, miss67, miss89, missab, misscd, missef,
                    ],
                );
                cur_dst = cur_dst.add(16);
                i += 16;
            }
            Self::store_16_sub64_hits_neon(
                cur_dst,
                [
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o01, h2_01, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o23, h2_23, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o45, h2_45, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o67, h2_67, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o89, h2_89, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oab, h2_ab, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, ocd, h2_cd, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oef, h2_ef, &consts),
                ],
            );
            i += 16;
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates an L2-resident 16-way zero-spill ARMv8 `aes` + fixed-lane 8-byte NEON Bloom batch for `8..=16`-byte keys.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`, `<= 524_288`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= 16`, `items[0].len() in 8..=16`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_half_neon_short_l2<const FULL_8: bool, const EXACT_8: bool>(
        base_u8: *const u8,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let units_u64: u64 = units as u64;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let zero8: uint8x8_t = vdup_n_u8(0);
            let spec_len: usize = if EXACT_8 {
                8
            } else {
                items.get_unchecked(0).len()
            };
            let spec_off: usize = if EXACT_8 { 0 } else { spec_len - 8 };
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(spec_len as u64, zero64, 0)));
            let (mut o01, mut o23, mut h2_01, mut h2_23): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_pair_4_regs_cold(
                        items.get_unchecked(0),
                        items.get_unchecked(1),
                        items.get_unchecked(2),
                        items.get_unchecked(3),
                    ),
                    units_u64,
                );
            let (mut o45, mut o67, mut h2_45, mut h2_67): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_pair_4_regs_cold(
                        items.get_unchecked(4),
                        items.get_unchecked(5),
                        items.get_unchecked(6),
                        items.get_unchecked(7),
                    ),
                    units_u64,
                );
            let (mut o89, mut oab, mut h2_89, mut h2_ab): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_pair_4_regs_cold(
                        items.get_unchecked(8),
                        items.get_unchecked(9),
                        items.get_unchecked(10),
                        items.get_unchecked(11),
                    ),
                    units_u64,
                );
            let (mut ocd, mut oef, mut h2_cd, mut h2_ef): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_pair_4_regs_cold(
                        items.get_unchecked(12),
                        items.get_unchecked(13),
                        items.get_unchecked(14),
                        items.get_unchecked(15),
                    ),
                    units_u64,
                );
            let mut i: usize = 0;
            let mut cur_items: *const &[u8] = items.as_ptr().add(16);
            let mut cur_dst: *mut bool = dst;
            while i + 32 <= len {
                let win: &[&[u8]] = slice::from_raw_parts(cur_items, 16);
                let mut m0: usize = win[0].len() ^ spec_len;
                let mut m1: usize = win[1].len() ^ spec_len;
                let mut m2: usize = win[2].len() ^ spec_len;
                let mut m3: usize = win[3].len() ^ spec_len;
                m0 |= win[4].len() ^ spec_len;
                m1 |= win[5].len() ^ spec_len;
                m2 |= win[6].len() ^ spec_len;
                m3 |= win[7].len() ^ spec_len;
                m0 |= win[8].len() ^ spec_len;
                m1 |= win[9].len() ^ spec_len;
                m2 |= win[10].len() ^ spec_len;
                m3 |= win[11].len() ^ spec_len;
                m0 |= win[12].len() ^ spec_len;
                m1 |= win[13].len() ^ spec_len;
                m2 |= win[14].len() ^ spec_len;
                m3 |= win[15].len() ^ spec_len;
                if ((m0 | m1) | (m2 | m3)) != 0 {
                    break;
                }
                let kp0: *const u8 = (*cur_items).as_ptr();
                let kp1: *const u8 = (*cur_items.add(1)).as_ptr();
                let kp2: *const u8 = (*cur_items.add(2)).as_ptr();
                let kp3: *const u8 = (*cur_items.add(3)).as_ptr();
                let i0: uint8x16_t = vcombine_u8(
                    vld1_u8(kp0),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp0.add(spec_off))
                    },
                );
                let i1: uint8x16_t = vcombine_u8(
                    vld1_u8(kp1),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp1.add(spec_off))
                    },
                );
                let i2: uint8x16_t = vcombine_u8(
                    vld1_u8(kp2),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp2.add(spec_off))
                    },
                );
                let i3: uint8x16_t = vcombine_u8(
                    vld1_u8(kp3),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp3.add(spec_off))
                    },
                );
                let r0: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i0, spec_rk)),
                    key1,
                )));
                let r1: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i1, spec_rk)),
                    key1,
                )));
                let r2: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i2, spec_rk)),
                    key1,
                )));
                let r3: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i3, spec_rk)),
                    key1,
                )));
                let miss01: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o01, h2_01, &consts);
                let miss23: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o23, h2_23, &consts);
                (o01, o23, h2_01, h2_23) = Self::pack_4_sub64_neon([r0, r1, r2, r3], units_u64);
                let kp4: *const u8 = (*cur_items.add(4)).as_ptr();
                let kp5: *const u8 = (*cur_items.add(5)).as_ptr();
                let kp6: *const u8 = (*cur_items.add(6)).as_ptr();
                let kp7: *const u8 = (*cur_items.add(7)).as_ptr();
                let i4: uint8x16_t = vcombine_u8(
                    vld1_u8(kp4),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp4.add(spec_off))
                    },
                );
                let i5: uint8x16_t = vcombine_u8(
                    vld1_u8(kp5),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp5.add(spec_off))
                    },
                );
                let i6: uint8x16_t = vcombine_u8(
                    vld1_u8(kp6),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp6.add(spec_off))
                    },
                );
                let i7: uint8x16_t = vcombine_u8(
                    vld1_u8(kp7),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp7.add(spec_off))
                    },
                );
                let r4: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i4, spec_rk)),
                    key1,
                )));
                let r5: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i5, spec_rk)),
                    key1,
                )));
                let r6: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i6, spec_rk)),
                    key1,
                )));
                let r7: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i7, spec_rk)),
                    key1,
                )));
                let miss45: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o45, h2_45, &consts);
                let miss67: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o67, h2_67, &consts);
                (o45, o67, h2_45, h2_67) = Self::pack_4_sub64_neon([r4, r5, r6, r7], units_u64);
                let kp8: *const u8 = (*cur_items.add(8)).as_ptr();
                let kp9: *const u8 = (*cur_items.add(9)).as_ptr();
                let kpa: *const u8 = (*cur_items.add(10)).as_ptr();
                let kpb: *const u8 = (*cur_items.add(11)).as_ptr();
                let i8: uint8x16_t = vcombine_u8(
                    vld1_u8(kp8),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp8.add(spec_off))
                    },
                );
                let i9: uint8x16_t = vcombine_u8(
                    vld1_u8(kp9),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kp9.add(spec_off))
                    },
                );
                let ia: uint8x16_t = vcombine_u8(
                    vld1_u8(kpa),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kpa.add(spec_off))
                    },
                );
                let ib: uint8x16_t = vcombine_u8(
                    vld1_u8(kpb),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kpb.add(spec_off))
                    },
                );
                let r8: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i8, spec_rk)),
                    key1,
                )));
                let r9: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(i9, spec_rk)),
                    key1,
                )));
                let ra: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(ia, spec_rk)),
                    key1,
                )));
                let rb: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(ib, spec_rk)),
                    key1,
                )));
                let miss89: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o89, h2_89, &consts);
                let missab: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oab, h2_ab, &consts);
                (o89, oab, h2_89, h2_ab) = Self::pack_4_sub64_neon([r8, r9, ra, rb], units_u64);
                let kpc: *const u8 = (*cur_items.add(12)).as_ptr();
                let kpd: *const u8 = (*cur_items.add(13)).as_ptr();
                let kpe: *const u8 = (*cur_items.add(14)).as_ptr();
                let kpf: *const u8 = (*cur_items.add(15)).as_ptr();
                cur_items = cur_items.add(16);
                let ic: uint8x16_t = vcombine_u8(
                    vld1_u8(kpc),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kpc.add(spec_off))
                    },
                );
                let id: uint8x16_t = vcombine_u8(
                    vld1_u8(kpd),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kpd.add(spec_off))
                    },
                );
                let ie: uint8x16_t = vcombine_u8(
                    vld1_u8(kpe),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kpe.add(spec_off))
                    },
                );
                let inf: uint8x16_t = vcombine_u8(
                    vld1_u8(kpf),
                    if EXACT_8 {
                        zero8
                    } else {
                        vld1_u8(kpf.add(spec_off))
                    },
                );
                let rc: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(ic, spec_rk)),
                    key1,
                )));
                let rd: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(id, spec_rk)),
                    key1,
                )));
                let re: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(ie, spec_rk)),
                    key1,
                )));
                let rf: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(
                    vaesmcq_u8(vaeseq_u8(inf, spec_rk)),
                    key1,
                )));
                let misscd: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, ocd, h2_cd, &consts);
                let missef: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oef, h2_ef, &consts);
                (ocd, oef, h2_cd, h2_ef) = Self::pack_4_sub64_neon([rc, rd, re, rf], units_u64);
                Self::store_16_sub64_hits_neon(
                    cur_dst,
                    [
                        miss01, miss23, miss45, miss67, miss89, missab, misscd, missef,
                    ],
                );
                cur_dst = cur_dst.add(16);
                i += 16;
            }
            Self::store_16_sub64_hits_neon(
                cur_dst,
                [
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o01, h2_01, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o23, h2_23, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o45, h2_45, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o67, h2_67, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o89, h2_89, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oab, h2_ab, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, ocd, h2_cd, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oef, h2_ef, &consts),
                ],
            );
            i += 16;
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates a contiguous fixed-length `N`-byte (`17 <= N <= 32`) membership batch with 16-way zero-spill ARMv8 `aes` + fixed-lane 8-byte NEON probing.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`, `<= 524_288`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[[u8; N]]` - Contiguous fixed-length keys (`len >= 16`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_fixed_neon_aes_l2<const N: usize, const FULL_8: bool>(
        base_u8: *const u8,
        units: usize,
        k: u32,
        items: &[[u8; N]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let items_base: *const u8 = items.as_ptr().cast::<u8>();
        let units_u64: u64 = units as u64;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(N as u64, zero64, 0)));
            let (mut o01, mut o23, mut h2_01, mut h2_23): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_fixed_4_neon::<N>(items_base, spec_rk, key1),
                    units_u64,
                );
            let (mut o45, mut o67, mut h2_45, mut h2_67): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_fixed_4_neon::<N>(items_base.add(4 * N), spec_rk, key1),
                    units_u64,
                );
            let (mut o89, mut oab, mut h2_89, mut h2_ab): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_fixed_4_neon::<N>(items_base.add(8 * N), spec_rk, key1),
                    units_u64,
                );
            let (mut ocd, mut oef, mut h2_cd, mut h2_ef): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_fixed_4_neon::<N>(items_base.add(12 * N), spec_rk, key1),
                    units_u64,
                );
            let mut i: usize = 0;
            let mut cur_kp: *const u8 = items_base.add(16 * N);
            let mut cur_dst: *mut bool = dst;
            while i + 32 <= len {
                let nxt0: [uint64x2_t; 4] = Self::hash_fixed_4_neon::<N>(cur_kp, spec_rk, key1);
                let miss01: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o01, h2_01, &consts);
                let miss23: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o23, h2_23, &consts);
                (o01, o23, h2_01, h2_23) = Self::pack_4_sub64_neon(nxt0, units_u64);
                let nxt1: [uint64x2_t; 4] =
                    Self::hash_fixed_4_neon::<N>(cur_kp.add(4 * N), spec_rk, key1);
                let miss45: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o45, h2_45, &consts);
                let miss67: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o67, h2_67, &consts);
                (o45, o67, h2_45, h2_67) = Self::pack_4_sub64_neon(nxt1, units_u64);
                let nxt2: [uint64x2_t; 4] =
                    Self::hash_fixed_4_neon::<N>(cur_kp.add(8 * N), spec_rk, key1);
                let miss89: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o89, h2_89, &consts);
                let missab: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oab, h2_ab, &consts);
                (o89, oab, h2_89, h2_ab) = Self::pack_4_sub64_neon(nxt2, units_u64);
                let nxt3: [uint64x2_t; 4] =
                    Self::hash_fixed_4_neon::<N>(cur_kp.add(12 * N), spec_rk, key1);
                cur_kp = cur_kp.add(16 * N);
                let misscd: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, ocd, h2_cd, &consts);
                let missef: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oef, h2_ef, &consts);
                (ocd, oef, h2_cd, h2_ef) = Self::pack_4_sub64_neon(nxt3, units_u64);
                Self::store_16_sub64_hits_neon(
                    cur_dst,
                    [
                        miss01, miss23, miss45, miss67, miss89, missab, misscd, missef,
                    ],
                );
                cur_dst = cur_dst.add(16);
                i += 16;
            }
            Self::store_16_sub64_hits_neon(
                cur_dst,
                [
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o01, h2_01, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o23, h2_23, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o45, h2_45, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o67, h2_67, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o89, h2_89, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oab, h2_ab, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, ocd, h2_cd, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oef, h2_ef, &consts),
                ],
            );
            i += 16;
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates a contiguous runtime-stride `17..=32`-byte membership batch with 16-way zero-spill ARMv8 `aes` + fixed-lane 8-byte NEON probing.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`, `<= 524_288`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `*const u8` - Pointer to the first byte of the contiguous uniform-stride key buffer.
    /// - `usize` - Runtime byte stride per key (`17..=32`).
    /// - `usize` - Number of keys (`>= 16`).
    /// - `*mut bool` - Destination buffer with capacity `>= len`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_stride_neon_aes_l2<const FULL_8: bool>(
        base_u8: *const u8,
        units: usize,
        k: u32,
        items_base: *const u8,
        stride: usize,
        len: usize,
        dst: *mut bool,
    ) {
        let units_u64: u64 = units as u64;
        let stride4: usize = stride * 4;
        let stride8: usize = stride * 8;
        let stride12: usize = stride * 12;
        let stride16: usize = stride * 16;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(stride as u64, zero64, 0)));
            let (mut o01, mut o23, mut h2_01, mut h2_23): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_stride_4_neon(items_base, stride, spec_rk, key1),
                    units_u64,
                );
            let (mut o45, mut o67, mut h2_45, mut h2_67): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_stride_4_neon(items_base.add(stride4), stride, spec_rk, key1),
                    units_u64,
                );
            let (mut o89, mut oab, mut h2_89, mut h2_ab): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_stride_4_neon(items_base.add(stride8), stride, spec_rk, key1),
                    units_u64,
                );
            let (mut ocd, mut oef, mut h2_cd, mut h2_ef): (u64, u64, uint64x2_t, uint64x2_t) =
                Self::pack_4_sub64_neon(
                    Self::hash_stride_4_neon(items_base.add(stride12), stride, spec_rk, key1),
                    units_u64,
                );
            let mut i: usize = 0;
            let mut cur_kp: *const u8 = items_base.add(stride16);
            let mut cur_dst: *mut bool = dst;
            while i + 32 <= len {
                let nxt0: [uint64x2_t; 4] = Self::hash_stride_4_neon(cur_kp, stride, spec_rk, key1);
                let miss01: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o01, h2_01, &consts);
                let miss23: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o23, h2_23, &consts);
                (o01, o23, h2_01, h2_23) = Self::pack_4_sub64_neon(nxt0, units_u64);
                let nxt1: [uint64x2_t; 4] =
                    Self::hash_stride_4_neon(cur_kp.add(stride4), stride, spec_rk, key1);
                let miss45: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o45, h2_45, &consts);
                let miss67: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o67, h2_67, &consts);
                (o45, o67, h2_45, h2_67) = Self::pack_4_sub64_neon(nxt1, units_u64);
                let nxt2: [uint64x2_t; 4] =
                    Self::hash_stride_4_neon(cur_kp.add(stride8), stride, spec_rk, key1);
                let miss89: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o89, h2_89, &consts);
                let missab: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oab, h2_ab, &consts);
                (o89, oab, h2_89, h2_ab) = Self::pack_4_sub64_neon(nxt2, units_u64);
                let nxt3: [uint64x2_t; 4] =
                    Self::hash_stride_4_neon(cur_kp.add(stride12), stride, spec_rk, key1);
                cur_kp = cur_kp.add(stride16);
                let misscd: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, ocd, h2_cd, &consts);
                let missef: uint64x2_t =
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oef, h2_ef, &consts);
                (ocd, oef, h2_cd, h2_ef) = Self::pack_4_sub64_neon(nxt3, units_u64);
                Self::store_16_sub64_hits_neon(
                    cur_dst,
                    [
                        miss01, miss23, miss45, miss67, miss89, missab, misscd, missef,
                    ],
                );
                cur_dst = cur_dst.add(16);
                i += 16;
            }
            Self::store_16_sub64_hits_neon(
                cur_dst,
                [
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o01, h2_01, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o23, h2_23, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o45, h2_45, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o67, h2_67, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, o89, h2_89, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oab, h2_ab, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, ocd, h2_cd, &consts),
                    Self::probe_2_sub64_neon::<FULL_8>(base_u8, oef, h2_ef, &consts),
                ],
            );
            i += 16;
            while i < len {
                let item: &[u8] = slice::from_raw_parts(items_base.add(i * stride), stride);
                let (h1, h2): (u64, u64) = hash_pair(item);
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates a 32-ahead software-prefetched ARMv8 `aes` + fixed-lane 8-byte Bloom membership batch.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= BLOOM_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline]
    unsafe fn contains_batch_half_neon_ring_aes(
        base_u8: *const u8,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let units_u64: u64 = units as u64;
        unsafe {
            if units <= 524_288 {
                let first_len: usize = items.get_unchecked(0).len();
                if first_len.wrapping_sub(17) < 16 {
                    if k == 8 {
                        Self::contains_batch_half_neon_aes_l2::<true>(
                            base_u8, units, k, items, dst,
                        );
                    } else {
                        Self::contains_batch_half_neon_aes_l2::<false>(
                            base_u8, units, k, items, dst,
                        );
                    }
                    return;
                }
                if first_len == 8 {
                    if k == 8 {
                        Self::contains_batch_half_neon_short_l2::<true, true>(
                            base_u8, units, k, items, dst,
                        );
                    } else {
                        Self::contains_batch_half_neon_short_l2::<false, true>(
                            base_u8, units, k, items, dst,
                        );
                    }
                    return;
                }
                if first_len.wrapping_sub(9) < 8 {
                    if k == 8 {
                        Self::contains_batch_half_neon_short_l2::<true, false>(
                            base_u8, units, k, items, dst,
                        );
                    } else {
                        Self::contains_batch_half_neon_short_l2::<false, false>(
                            base_u8, units, k, items, dst,
                        );
                    }
                    return;
                }
            }
            let mut ring: [(*const u8, u64); BLOOM_BATCH_PREFETCH] =
                [(base_u8, 0); BLOOM_BATCH_PREFETCH];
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
                    let ptr: *const u8 =
                        base_u8.add((((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                    ring[init + lane] = (ptr, Self::mask_sub64(k, h2));
                    Self::prefetch_read(ptr.cast::<u64>());
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - BLOOM_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (rp0, m0): (*const u8, u64) = ring[s0];
                let (rp1, m1): (*const u8, u64) = ring[s0 + 1];
                let (rp2, m2): (*const u8, u64) = ring[s0 + 2];
                let (rp3, m3): (*const u8, u64) = ring[s0 + 3];
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::probe_4_sub64_pack(
                        [rp0, rp1, rp2, rp3],
                        [m0, m1, m2, m3],
                    ));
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
                let np0: *const u8 =
                    base_u8.add((((nh1_0 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                let np1: *const u8 =
                    base_u8.add((((nh1_1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                let np2: *const u8 =
                    base_u8.add((((nh1_2 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                let np3: *const u8 =
                    base_u8.add((((nh1_3 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                ring[s0] = (np0, Self::mask_sub64(k, nh2_0));
                ring[s0 + 1] = (np1, Self::mask_sub64(k, nh2_1));
                ring[s0 + 2] = (np2, Self::mask_sub64(k, nh2_2));
                ring[s0 + 3] = (np3, Self::mask_sub64(k, nh2_3));
                Self::prefetch_read(np0.cast::<u64>());
                Self::prefetch_read(np1.cast::<u64>());
                Self::prefetch_read(np2.cast::<u64>());
                Self::prefetch_read(np3.cast::<u64>());
                i += 4;
            }
            while i < main_end {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, mask): (*const u8, u64) = ring[s];
                let word: u64 = u64::from_le(ptr.cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + BLOOM_BATCH_PREFETCH));
                let np: *const u8 =
                    base_u8.add((((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                ring[s] = (np, Self::mask_sub64(k, nh2));
                Self::prefetch_read(np.cast::<u64>());
                i += 1;
            }
            while i < len {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, mask): (*const u8, u64) = ring[s];
                let word: u64 = u64::from_le(ptr.cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Computes four x86_64 AES-NI hash pairs in raw `__m128i` registers from four contiguous fixed-length `N`-byte keys (`17 <= N <= 32`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first of four contiguous `N`-byte keys.
    /// - `__m128i` - Length-salted first-half AES round key.
    /// - `__m128i` - Second-half AES round key.
    ///
    /// # Returns
    ///
    /// - `[__m128i; 4]` - Four register-resident `(h1, h2)` 128-bit digests.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "aes,sse4.1")]
    #[inline]
    unsafe fn hash_fixed_4_regs_x86_aes<const N: usize>(
        kp0: *const u8,
        spec_rk: __m128i,
        key1: __m128i,
    ) -> [__m128i; 4] {
        let tail_off: usize = N - 16;
        unsafe {
            let zero: __m128i = _mm_setzero_si128();
            let kp1: *const u8 = kp0.add(N);
            let kp2: *const u8 = kp0.add(2 * N);
            let kp3: *const u8 = kp0.add(3 * N);
            let a0: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp0.cast::<__m128i>()), spec_rk),
                zero,
            );
            let b0: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp0.add(tail_off).cast::<__m128i>()), key1),
                zero,
            );
            let a1: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp1.cast::<__m128i>()), spec_rk),
                zero,
            );
            let b1: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp1.add(tail_off).cast::<__m128i>()), key1),
                zero,
            );
            let a2: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp2.cast::<__m128i>()), spec_rk),
                zero,
            );
            let b2: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp2.add(tail_off).cast::<__m128i>()), key1),
                zero,
            );
            let a3: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp3.cast::<__m128i>()), spec_rk),
                zero,
            );
            let b3: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp3.add(tail_off).cast::<__m128i>()), key1),
                zero,
            );
            [
                _mm_aesenc_si128(_mm_xor_si128(a0, b0), zero),
                _mm_aesenc_si128(_mm_xor_si128(a1, b1), zero),
                _mm_aesenc_si128(_mm_xor_si128(a2, b2), zero),
                _mm_aesenc_si128(_mm_xor_si128(a3, b3), zero),
            ]
        }
    }

    /// Computes four x86_64 AES-NI hash pairs from four contiguous runtime-stride keys (`17 <= stride <= 32`).
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first of four contiguous keys.
    /// - `usize` - Runtime byte stride per key (`17 <= stride <= 32`).
    /// - `__m128i` - Length-salted first-half AES round key.
    /// - `__m128i` - Second-half AES round key.
    ///
    /// # Returns
    ///
    /// - `[__m128i; 4]` - Four `(h1, h2)` hash pairs packed in 128-bit XMM registers.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "aes,sse4.1")]
    #[inline]
    unsafe fn hash_stride_4_regs_x86_aes(
        kp0: *const u8,
        stride: usize,
        spec_rk: __m128i,
        key1: __m128i,
    ) -> [__m128i; 4] {
        let tail_off: usize = stride - 16;
        unsafe {
            let zero: __m128i = _mm_setzero_si128();
            let kp1: *const u8 = kp0.add(stride);
            let kp2: *const u8 = kp0.add(stride * 2);
            let kp3: *const u8 = kp0.add(stride * 3);
            let a0: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp0.cast::<__m128i>()), spec_rk),
                zero,
            );
            let b0: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp0.add(tail_off).cast::<__m128i>()), key1),
                zero,
            );
            let a1: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp1.cast::<__m128i>()), spec_rk),
                zero,
            );
            let b1: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp1.add(tail_off).cast::<__m128i>()), key1),
                zero,
            );
            let a2: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp2.cast::<__m128i>()), spec_rk),
                zero,
            );
            let b2: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp2.add(tail_off).cast::<__m128i>()), key1),
                zero,
            );
            let a3: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp3.cast::<__m128i>()), spec_rk),
                zero,
            );
            let b3: __m128i = _mm_aesenc_si128(
                _mm_xor_si128(_mm_loadu_si128(kp3.add(tail_off).cast::<__m128i>()), key1),
                zero,
            );
            [
                _mm_aesenc_si128(_mm_xor_si128(a0, b0), zero),
                _mm_aesenc_si128(_mm_xor_si128(a1, b1), zero),
                _mm_aesenc_si128(_mm_xor_si128(a2, b2), zero),
                _mm_aesenc_si128(_mm_xor_si128(a3, b3), zero),
            ]
        }
    }

    /// Converts four x86_64 `__m128i` `(h1, h2)` digests into four byte-offset sub-window pointers and probe masks.
    ///
    /// # Arguments
    ///
    /// - `[__m128i; 4]` - Four 128-bit `(h1, h2)` digests.
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `u64` - Total byte-offset sub-window count.
    ///
    /// # Returns
    ///
    /// - `([*const u8; 4], [u64; 4])` - Four target byte pointers and four 64-bit masks.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "sse4.1")]
    #[inline]
    unsafe fn decode_4_sub64_x86(
        regs: [__m128i; 4],
        base_u8: *const u8,
        k: u32,
        units_u64: u64,
    ) -> ([*const u8; 4], [u64; 4]) {
        unsafe {
            let h1_0: u64 = (_mm_cvtsi128_si64(regs[0]) as u32) as u64;
            let h1_1: u64 = (_mm_cvtsi128_si64(regs[1]) as u32) as u64;
            let h1_2: u64 = (_mm_cvtsi128_si64(regs[2]) as u32) as u64;
            let h1_3: u64 = (_mm_cvtsi128_si64(regs[3]) as u32) as u64;
            let p0: *const u8 = base_u8.add(((h1_0.wrapping_mul(units_u64)) >> 32) as usize);
            let p1: *const u8 = base_u8.add(((h1_1.wrapping_mul(units_u64)) >> 32) as usize);
            let p2: *const u8 = base_u8.add(((h1_2.wrapping_mul(units_u64)) >> 32) as usize);
            let p3: *const u8 = base_u8.add(((h1_3.wrapping_mul(units_u64)) >> 32) as usize);
            let m0: u64 = Self::mask_sub64(k, _mm_extract_epi64::<1>(regs[0]) as u64);
            let m1: u64 = Self::mask_sub64(k, _mm_extract_epi64::<1>(regs[1]) as u64);
            let m2: u64 = Self::mask_sub64(k, _mm_extract_epi64::<1>(regs[2]) as u64);
            let m3: u64 = Self::mask_sub64(k, _mm_extract_epi64::<1>(regs[3]) as u64);
            ([p0, p1, p2, p3], [m0, m1, m2, m3])
        }
    }

    /// Evaluates a 32-ahead software-prefetched AES-NI + fixed-lane 8-byte Bloom membership batch on x86_64 release builds.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= BLOOM_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2,aes,sse4.1")]
    unsafe fn contains_batch_half_x86_aes_avx2(
        base_u8: *const u8,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let units_u64: u64 = units as u64;
        let mut ring: [(*const u8, u64); BLOOM_BATCH_PREFETCH] =
            [(base_u8, 0); BLOOM_BATCH_PREFETCH];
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
                    let ptr: *const u8 =
                        base_u8.add((((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                    ring[init + lane] = (ptr, Self::mask_sub64(k, h2));
                    Self::prefetch_read(ptr.cast::<u64>());
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - BLOOM_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (p0, m0): (*const u8, u64) = ring[s0];
                let (p1, m1): (*const u8, u64) = ring[s0 + 1];
                let (p2, m2): (*const u8, u64) = ring[s0 + 2];
                let (p3, m3): (*const u8, u64) = ring[s0 + 3];
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::probe_4_sub64_pack([p0, p1, p2, p3], [m0, m1, m2, m3]));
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
                let np0: *const u8 =
                    base_u8.add((((nh1_0 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                let np1: *const u8 =
                    base_u8.add((((nh1_1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                let np2: *const u8 =
                    base_u8.add((((nh1_2 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                let np3: *const u8 =
                    base_u8.add((((nh1_3 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                ring[s0] = (np0, Self::mask_sub64(k, nh2_0));
                ring[s0 + 1] = (np1, Self::mask_sub64(k, nh2_1));
                ring[s0 + 2] = (np2, Self::mask_sub64(k, nh2_2));
                ring[s0 + 3] = (np3, Self::mask_sub64(k, nh2_3));
                Self::prefetch_read(np0.cast::<u64>());
                Self::prefetch_read(np1.cast::<u64>());
                Self::prefetch_read(np2.cast::<u64>());
                Self::prefetch_read(np3.cast::<u64>());
                i += 4;
            }
            while i < main_end {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, mask): (*const u8, u64) = ring[s];
                let word: u64 = u64::from_le(ptr.cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + BLOOM_BATCH_PREFETCH));
                let np: *const u8 =
                    base_u8.add((((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize);
                ring[s] = (np, Self::mask_sub64(k, nh2));
                Self::prefetch_read(np.cast::<u64>());
                i += 1;
            }
            while i < len {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, mask): (*const u8, u64) = ring[s];
                let word: u64 = u64::from_le(ptr.cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates a contiguous fixed-length `N`-byte (`17 <= N <= 32`) membership batch on x86_64 release builds using 8-way AES-NI + fixed-lane 8-byte probing.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[[u8; N]]` - Contiguous fixed-length keys (`len >= 16`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2,aes,sse4.1")]
    unsafe fn contains_batch_fixed_x86_aes_avx2<const N: usize>(
        base_u8: *const u8,
        units: usize,
        k: u32,
        items: &[[u8; N]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let items_base: *const u8 = items.as_ptr().cast::<u8>();
        let units_u64: u64 = units as u64;
        unsafe {
            let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
            let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
            let spec_rk: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(N as i64));
            let init0: [__m128i; 4] =
                Self::hash_fixed_4_regs_x86_aes::<N>(items_base, spec_rk, key1);
            let (mut p_lo, mut m_lo): ([*const u8; 4], [u64; 4]) =
                Self::decode_4_sub64_x86(init0, base_u8, k, units_u64);
            let init1: [__m128i; 4] =
                Self::hash_fixed_4_regs_x86_aes::<N>(items_base.add(4 * N), spec_rk, key1);
            let (mut p_hi, mut m_hi): ([*const u8; 4], [u64; 4]) =
                Self::decode_4_sub64_x86(init1, base_u8, k, units_u64);
            let mut i: usize = 0;
            let mut cur_kp: *const u8 = items_base.add(8 * N);
            let mut cur_dst: *mut u32 = dst.cast::<u32>();
            while i + 16 <= len {
                let nxt0: [__m128i; 4] =
                    Self::hash_fixed_4_regs_x86_aes::<N>(cur_kp, spec_rk, key1);
                cur_dst.write_unaligned(Self::probe_4_sub64_pack(p_lo, m_lo));
                let (np_lo, nm_lo): ([*const u8; 4], [u64; 4]) =
                    Self::decode_4_sub64_x86(nxt0, base_u8, k, units_u64);
                p_lo = np_lo;
                m_lo = nm_lo;
                let nxt1: [__m128i; 4] =
                    Self::hash_fixed_4_regs_x86_aes::<N>(cur_kp.add(4 * N), spec_rk, key1);
                cur_kp = cur_kp.add(8 * N);
                cur_dst
                    .add(1)
                    .write_unaligned(Self::probe_4_sub64_pack(p_hi, m_hi));
                cur_dst = cur_dst.add(2);
                let (np_hi, nm_hi): ([*const u8; 4], [u64; 4]) =
                    Self::decode_4_sub64_x86(nxt1, base_u8, k, units_u64);
                p_hi = np_hi;
                m_hi = nm_hi;
                i += 8;
            }
            cur_dst.write_unaligned(Self::probe_4_sub64_pack(p_lo, m_lo));
            cur_dst
                .add(1)
                .write_unaligned(Self::probe_4_sub64_pack(p_hi, m_hi));
            i += 8;
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates a contiguous runtime-stride `17..=32`-byte membership batch on x86_64 release builds using 8-way AES-NI + fixed-lane 8-byte probing.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `*const u8` - Pointer to the first byte of the contiguous uniform-stride key buffer.
    /// - `usize` - Runtime byte stride per key (`17..=32`).
    /// - `usize` - Number of keys (`>= 16`).
    /// - `*mut bool` - Destination buffer with capacity `>= len`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2,aes,sse4.1")]
    unsafe fn contains_batch_stride_x86_aes_avx2_l2(
        base_u8: *const u8,
        units: usize,
        k: u32,
        items_base: *const u8,
        stride: usize,
        len: usize,
        dst: *mut bool,
    ) {
        let units_u64: u64 = units as u64;
        let stride4: usize = stride * 4;
        let stride8: usize = stride * 8;
        unsafe {
            let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
            let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
            let spec_rk: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(stride as i64));
            let init0: [__m128i; 4] =
                Self::hash_stride_4_regs_x86_aes(items_base, stride, spec_rk, key1);
            let (mut p_lo, mut m_lo): ([*const u8; 4], [u64; 4]) =
                Self::decode_4_sub64_x86(init0, base_u8, k, units_u64);
            let init1: [__m128i; 4] =
                Self::hash_stride_4_regs_x86_aes(items_base.add(stride4), stride, spec_rk, key1);
            let (mut p_hi, mut m_hi): ([*const u8; 4], [u64; 4]) =
                Self::decode_4_sub64_x86(init1, base_u8, k, units_u64);
            let mut i: usize = 0;
            let mut cur_kp: *const u8 = items_base.add(stride8);
            let mut cur_dst: *mut u32 = dst.cast::<u32>();
            while i + 16 <= len {
                let nxt0: [__m128i; 4] =
                    Self::hash_stride_4_regs_x86_aes(cur_kp, stride, spec_rk, key1);
                cur_dst.write_unaligned(Self::probe_4_sub64_pack(p_lo, m_lo));
                let (np_lo, nm_lo): ([*const u8; 4], [u64; 4]) =
                    Self::decode_4_sub64_x86(nxt0, base_u8, k, units_u64);
                p_lo = np_lo;
                m_lo = nm_lo;
                let nxt1: [__m128i; 4] =
                    Self::hash_stride_4_regs_x86_aes(cur_kp.add(stride4), stride, spec_rk, key1);
                cur_kp = cur_kp.add(stride8);
                cur_dst
                    .add(1)
                    .write_unaligned(Self::probe_4_sub64_pack(p_hi, m_hi));
                cur_dst = cur_dst.add(2);
                let (np_hi, nm_hi): ([*const u8; 4], [u64; 4]) =
                    Self::decode_4_sub64_x86(nxt1, base_u8, k, units_u64);
                p_hi = np_hi;
                m_hi = nm_hi;
                i += 8;
            }
            cur_dst.write_unaligned(Self::probe_4_sub64_pack(p_lo, m_lo));
            cur_dst
                .add(1)
                .write_unaligned(Self::probe_4_sub64_pack(p_hi, m_hi));
            i += 8;
            while i < len {
                let item: &[u8] = slice::from_raw_parts(items_base.add(i * stride), stride);
                let (h1, h2): (u64, u64) = hash_pair(item);
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Tests membership for a batch of elements into a reusable `out` buffer with software cache-line prefetching.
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
            (self.bit_len() >> 3) - 7
        } else {
            self.bit_len() >> 9
        };
        let Self { blocks, .. } = self;
        let base_u8: *const u8 = blocks.as_ptr().cast::<u8>();
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        if is_half {
            unsafe {
                Self::contains_batch_half_neon_ring_aes(
                    base_u8,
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
                    base_u8,
                    units,
                    self.hash_count(),
                    items,
                    dst,
                );
                out.set_len(len);
            }
            return;
        }
        let idx_shift: u32 = u32::from(!is_half) * 6;
        let mut ring: [(*const u8, u64); BLOOM_BATCH_PREFETCH] =
            [(base_u8, 0); BLOOM_BATCH_PREFETCH];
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
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize;
                let byte_off: usize = idx << idx_shift;
                let ptr: *const u8 = unsafe { base_u8.add(byte_off) };
                ring[init + lane] = (ptr, h2);
                unsafe {
                    Self::prefetch_read(ptr.cast::<u64>());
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
            let k: u32 = self.hash_count();
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (p0, h2_0): (*const u8, u64) = ring[s0];
                let (p1, h2_1): (*const u8, u64) = ring[s0 + 1];
                let (p2, h2_2): (*const u8, u64) = ring[s0 + 2];
                let (p3, h2_3): (*const u8, u64) = ring[s0 + 3];
                unsafe {
                    let ms: [u64; 4] = [
                        Self::mask_sub64(k, h2_0),
                        Self::mask_sub64(k, h2_1),
                        Self::mask_sub64(k, h2_2),
                        Self::mask_sub64(k, h2_3),
                    ];
                    dst.add(i)
                        .cast::<u32>()
                        .write_unaligned(Self::probe_4_sub64_pack([p0, p1, p2, p3], ms));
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
                let np0: *const u8 = unsafe {
                    base_u8.add((((nh1_0 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize)
                };
                let np1: *const u8 = unsafe {
                    base_u8.add((((nh1_1 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize)
                };
                let np2: *const u8 = unsafe {
                    base_u8.add((((nh1_2 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize)
                };
                let np3: *const u8 = unsafe {
                    base_u8.add((((nh1_3 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize)
                };
                ring[s0] = (np0, nh2_0);
                ring[s0 + 1] = (np1, nh2_1);
                ring[s0 + 2] = (np2, nh2_2);
                ring[s0 + 3] = (np3, nh2_3);
                unsafe {
                    Self::prefetch_read(np0.cast::<u64>());
                    Self::prefetch_read(np1.cast::<u64>());
                    Self::prefetch_read(np2.cast::<u64>());
                    Self::prefetch_read(np3.cast::<u64>());
                }
                i += 4;
            }
            while i < main_end {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u8, u64) = ring[s];
                unsafe {
                    let mask: u64 = Self::mask_sub64(k, h2);
                    let word: u64 = u64::from_le(ptr.cast::<u64>().read_unaligned());
                    dst.add(i).write((mask & !word) == 0);
                }
                let (nh1, nh2): (u64, u64) =
                    hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
                let np: *const u8 = unsafe {
                    base_u8.add((((nh1 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize)
                };
                ring[s] = (np, nh2);
                unsafe {
                    Self::prefetch_read(np.cast::<u64>());
                }
                i += 1;
            }
            while i < len {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u8, u64) = ring[s];
                unsafe {
                    let mask: u64 = Self::mask_sub64(k, h2);
                    let word: u64 = u64::from_le(ptr.cast::<u64>().read_unaligned());
                    dst.add(i).write((mask & !word) == 0);
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        while i < main_end {
            let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (ptr, h2): (*const u8, u64) = ring[s];
            let idx: usize = (unsafe { ptr.offset_from(base_u8) } as usize) >> 6;
            let hit: bool = self.contains_wide_at(idx, h2);
            unsafe {
                dst.add(i).write(hit);
            }
            let (nh1, nh2): (u64, u64) =
                hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
            let np: *const u8 = unsafe {
                base_u8
                    .add(((((nh1 as u32 as u64).wrapping_mul(units as u64)) >> 32) as usize) << 6)
            };
            ring[s] = (np, nh2);
            unsafe {
                Self::prefetch_read(np.cast::<u64>());
            }
            i += 1;
        }
        while i < len {
            let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (ptr, h2): (*const u8, u64) = ring[s];
            let idx: usize = (unsafe { ptr.offset_from(base_u8) } as usize) >> 6;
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

    /// Evaluates a contiguous fixed-length `N`-byte membership batch without heap-allocating `&[u8]` slice wrappers.
    ///
    /// # Arguments
    ///
    /// - `&[[u8; N]]` - Contiguous fixed-length keys (`len >= BLOOM_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[inline]
    unsafe fn contains_batch_fixed_generic<const N: usize>(
        &self,
        items: &[[u8; N]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let is_half: bool = self.hash_count() <= 8;
        let units: usize = if is_half {
            (self.bit_len() >> 3) - 7
        } else {
            self.bit_len() >> 9
        };
        let units_u64: u64 = units as u64;
        let idx_shift: u32 = u32::from(!is_half) * 6;
        let Self { blocks, .. } = self;
        let base_u8: *const u8 = blocks.as_ptr().cast::<u8>();
        let mut ring: [(*const u8, u64); BLOOM_BATCH_PREFETCH] =
            [(base_u8, 0); BLOOM_BATCH_PREFETCH];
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
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let ptr: *const u8 = unsafe { base_u8.add(idx << idx_shift) };
                ring[init + lane] = (ptr, h2);
                unsafe {
                    Self::prefetch_read(ptr.cast::<u64>());
                }
                lane += 1;
            }
            init += 4;
        }
        let main_end: usize = len - BLOOM_BATCH_PREFETCH;
        let mut i: usize = 0;
        if is_half {
            let k: u32 = self.hash_count();
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (p0, h2_0): (*const u8, u64) = ring[s0];
                let (p1, h2_1): (*const u8, u64) = ring[s0 + 1];
                let (p2, h2_2): (*const u8, u64) = ring[s0 + 2];
                let (p3, h2_3): (*const u8, u64) = ring[s0 + 3];
                unsafe {
                    let ms: [u64; 4] = [
                        Self::mask_sub64(k, h2_0),
                        Self::mask_sub64(k, h2_1),
                        Self::mask_sub64(k, h2_2),
                        Self::mask_sub64(k, h2_3),
                    ];
                    dst.add(i)
                        .cast::<u32>()
                        .write_unaligned(Self::probe_4_sub64_pack([p0, p1, p2, p3], ms));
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
                let np0: *const u8 = unsafe {
                    base_u8.add((((nh1_0 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize)
                };
                let np1: *const u8 = unsafe {
                    base_u8.add((((nh1_1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize)
                };
                let np2: *const u8 = unsafe {
                    base_u8.add((((nh1_2 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize)
                };
                let np3: *const u8 = unsafe {
                    base_u8.add((((nh1_3 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize)
                };
                ring[s0] = (np0, nh2_0);
                ring[s0 + 1] = (np1, nh2_1);
                ring[s0 + 2] = (np2, nh2_2);
                ring[s0 + 3] = (np3, nh2_3);
                unsafe {
                    Self::prefetch_read(np0.cast::<u64>());
                    Self::prefetch_read(np1.cast::<u64>());
                    Self::prefetch_read(np2.cast::<u64>());
                    Self::prefetch_read(np3.cast::<u64>());
                }
                i += 4;
            }
            while i < main_end {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u8, u64) = ring[s];
                unsafe {
                    let mask: u64 = Self::mask_sub64(k, h2);
                    let word: u64 = u64::from_le(ptr.cast::<u64>().read_unaligned());
                    dst.add(i).write((mask & !word) == 0);
                }
                let (nh1, nh2): (u64, u64) =
                    hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
                let np: *const u8 = unsafe {
                    base_u8.add((((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize)
                };
                ring[s] = (np, nh2);
                unsafe {
                    Self::prefetch_read(np.cast::<u64>());
                }
                i += 1;
            }
            while i < len {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u8, u64) = ring[s];
                unsafe {
                    let mask: u64 = Self::mask_sub64(k, h2);
                    let word: u64 = u64::from_le(ptr.cast::<u64>().read_unaligned());
                    dst.add(i).write((mask & !word) == 0);
                }
                i += 1;
            }
            return;
        }
        while i < main_end {
            let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (ptr, h2): (*const u8, u64) = ring[s];
            let idx: usize = (unsafe { ptr.offset_from(base_u8) } as usize) >> 6;
            let hit: bool = self.contains_wide_at(idx, h2);
            unsafe {
                dst.add(i).write(hit);
            }
            let (nh1, nh2): (u64, u64) =
                hash_pair(unsafe { items.get_unchecked(i + BLOOM_BATCH_PREFETCH) });
            let np: *const u8 = unsafe {
                base_u8.add(((((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize) << 6)
            };
            ring[s] = (np, nh2);
            unsafe {
                Self::prefetch_read(np.cast::<u64>());
            }
            i += 1;
        }
        while i < len {
            let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (ptr, h2): (*const u8, u64) = ring[s];
            let idx: usize = (unsafe { ptr.offset_from(base_u8) } as usize) >> 6;
            let hit: bool = self.contains_wide_at(idx, h2);
            unsafe {
                dst.add(i).write(hit);
            }
            i += 1;
        }
    }

    /// Tests membership for a contiguous slice of fixed-length `N`-byte keys (`&[[u8; N]]`) into reusable `out` without `&[u8]` pointer indirection.
    ///
    /// # Arguments
    ///
    /// - `&[[u8; N]]` - Contiguous fixed-length keys.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    pub fn contains_batch_fixed_len<const N: usize>(&self, items: &[[u8; N]], out: &mut Vec<bool>) {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            let k: u32 = self.hash_count();
            let units: usize = (self.bit_len() >> 3) - 7;
            if k <= 8 && len >= 16 && (17..=32).contains(&N) && units <= 524_288 {
                let Self { blocks, .. } = self;
                let base_u8: *const u8 = blocks.as_ptr().cast::<u8>();
                unsafe {
                    if k == 8 {
                        Self::contains_batch_fixed_neon_aes_l2::<N, true>(
                            base_u8, units, k, items, dst,
                        );
                    } else {
                        Self::contains_batch_fixed_neon_aes_l2::<N, false>(
                            base_u8, units, k, items, dst,
                        );
                    }
                    out.set_len(len);
                }
                return;
            }
            if k <= 8 && len >= BLOOM_BATCH_PREFETCH && (8..=32).contains(&N) {
                let Self { blocks, .. } = self;
                let base_u8: *const u8 = blocks.as_ptr().cast::<u8>();
                unsafe {
                    Self::contains_flat_batch_stride_neon_aes(
                        base_u8,
                        units,
                        k,
                        items.as_ptr().cast::<u8>(),
                        N,
                        len,
                        dst,
                    );
                    out.set_len(len);
                }
                return;
            }
        }
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        {
            let k: u32 = self.hash_count();
            let units: usize = (self.bit_len() >> 3) - 7;
            if k <= 8 && len >= BLOOM_BATCH_PREFETCH && (17..=32).contains(&N) && has_x86_aes_avx2()
            {
                let Self { blocks, .. } = self;
                let base_u8: *const u8 = blocks.as_ptr().cast::<u8>();
                unsafe {
                    Self::contains_batch_fixed_x86_aes_avx2::<N>(base_u8, units, k, items, dst);
                    out.set_len(len);
                }
                return;
            }
        }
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
        unsafe {
            self.contains_batch_fixed_generic(items, dst);
            out.set_len(len);
        }
    }

    /// Inserts two fixed-lane 8-byte sub-window masks built with a single NEON `vqtbl1q_u8` lookup.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Mutable base byte pointer to the backing blocks.
    /// - `usize` - Byte offset of the first target 8-byte sub-window.
    /// - `usize` - Byte offset of the second target 8-byte sub-window.
    /// - `u64` - Secondary 64-bit hash word for the first item.
    /// - `u64` - Secondary 64-bit hash word for the second item.
    /// - `&[uint8x16_t; 3]` - Preloaded NEON constants from [`Self::sub64_neon_consts`].
    ///
    /// # Returns
    ///
    /// - `usize` - Number of items (`0..=2`) that flipped at least one bit from `0` to `1`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn insert_2_sub64_neon(
        base_u8: *mut u8,
        idx0: usize,
        idx1: usize,
        h2_0: u64,
        h2_1: u64,
        consts: &[uint8x16_t; 3],
    ) -> usize {
        unsafe {
            let h2_01: uint64x2_t = vsetq_lane_u64(h2_1, vdupq_n_u64(h2_0), 1);
            let nib: uint8x16_t = vandq_u8(vreinterpretq_u8_u64(h2_01), consts[1]);
            let masks_u8: uint8x16_t = vbicq_u8(vqtbl1q_u8(consts[0], nib), consts[2]);
            let masks: uint64x2_t = vreinterpretq_u64_u8(masks_u8);
            let m0: u64 = vgetq_lane_u64(masks, 0);
            let m1: u64 = vgetq_lane_u64(masks, 1);
            let w0_ptr: *mut u64 = base_u8.add(idx0).cast::<u64>();
            let p0: u64 = u64::from_le(w0_ptr.read_unaligned());
            w0_ptr.write_unaligned((p0 | m0).to_le());
            let c0: usize = usize::from((m0 & !p0) != 0);
            let w1_ptr: *mut u64 = base_u8.add(idx1).cast::<u64>();
            let p1: u64 = u64::from_le(w1_ptr.read_unaligned());
            w1_ptr.write_unaligned((p1 | m1).to_le());
            c0 + usize::from((m1 & !p1) != 0)
        }
    }

    /// Inserts a uniform-stride flat batch (`8..=32` bytes) into byte-offset sub-windows using hoisted ARMv8 `aes` and NEON `vqtbl1q_u8` masks.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Mutable base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `*const u8` - Pointer to the first key (`len * stride` readable bytes).
    /// - `usize` - Uniform key stride in `8..=32`.
    /// - `usize` - Number of items (`>= BLOOM_BATCH_PREFETCH`).
    ///
    /// # Returns
    ///
    /// - `usize` - Count of items that mutated the filter.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn insert_flat_batch_stride_neon_aes(
        base_u8: *mut u8,
        units: usize,
        k: u32,
        start_ptr: *const u8,
        stride: usize,
        len: usize,
    ) -> usize {
        let units_u64: u64 = units as u64;
        let is_long: bool = stride >= 17;
        let step4: usize = stride * 4;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
                key0,
                vsetq_lane_u64(stride as u64, vdupq_n_u64(0), 0),
            ));
            let mut ring: [(usize, u64); BLOOM_BATCH_PREFETCH] = [(0, 0); BLOOM_BATCH_PREFETCH];
            let mut cur_ptr: *const u8 = start_ptr;
            let mut init: usize = 0;
            while init < BLOOM_BATCH_PREFETCH {
                let regs: [uint64x2_t; 4] = if is_long {
                    hash_pair_4_stride_17_32_aarch64(cur_ptr, stride, spec_rk, key1)
                } else {
                    hash_pair_4_stride_8_16_aarch64(cur_ptr, stride, spec_rk, key1)
                };
                cur_ptr = cur_ptr.add(step4);
                let mut lane: usize = 0;
                while lane < 4 {
                    let h1: u64 = vgetq_lane_u64(regs[lane], 0);
                    let h2: u64 = vgetq_lane_u64(regs[lane], 1);
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                    ring[init + lane] = (idx, h2);
                    Self::prefetch_write(base_u8.add(idx).cast::<u64>());
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - BLOOM_BATCH_PREFETCH;
            let mut added: usize = 0;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx0, h2_0): (usize, u64) = ring[s0];
                let (idx1, h2_1): (usize, u64) = ring[s0 + 1];
                let (idx2, h2_2): (usize, u64) = ring[s0 + 2];
                let (idx3, h2_3): (usize, u64) = ring[s0 + 3];
                let regs: [uint64x2_t; 4] = if is_long {
                    hash_pair_4_stride_17_32_aarch64(cur_ptr, stride, spec_rk, key1)
                } else {
                    hash_pair_4_stride_8_16_aarch64(cur_ptr, stride, spec_rk, key1)
                };
                cur_ptr = cur_ptr.add(step4);
                let nh1_0: u64 = vgetq_lane_u64(regs[0], 0);
                let nh2_0: u64 = vgetq_lane_u64(regs[0], 1);
                let nh1_1: u64 = vgetq_lane_u64(regs[1], 0);
                let nh2_1: u64 = vgetq_lane_u64(regs[1], 1);
                let nh1_2: u64 = vgetq_lane_u64(regs[2], 0);
                let nh2_2: u64 = vgetq_lane_u64(regs[2], 1);
                let nh1_3: u64 = vgetq_lane_u64(regs[3], 0);
                let nh2_3: u64 = vgetq_lane_u64(regs[3], 1);
                let nidx0: usize = (((nh1_0 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx1: usize = (((nh1_1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx2: usize = (((nh1_2 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx3: usize = (((nh1_3 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[s0] = (nidx0, nh2_0);
                ring[s0 + 1] = (nidx1, nh2_1);
                ring[s0 + 2] = (nidx2, nh2_2);
                ring[s0 + 3] = (nidx3, nh2_3);
                Self::prefetch_write(base_u8.add(nidx0).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx1).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx2).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx3).cast::<u64>());
                added += Self::insert_2_sub64_neon(base_u8, idx0, idx1, h2_0, h2_1, &consts);
                added += Self::insert_2_sub64_neon(base_u8, idx2, idx3, h2_2, h2_3, &consts);
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let (nh1, nh2): (u64, u64) = hash_pair(slice::from_raw_parts(cur_ptr, stride));
                cur_ptr = cur_ptr.add(stride);
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[slot] = (nidx, nh2);
                Self::prefetch_write(base_u8.add(nidx).cast::<u64>());
                added += usize::from(Self::insert_sub64_at_ptr(base_u8.add(idx), k, h2));
                i += 1;
            }
            while i < len {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                added += usize::from(Self::insert_sub64_at_ptr(base_u8.add(idx), k, h2));
                i += 1;
            }
            added
        }
    }

    /// Inserts a variable-length flat batch into byte-offset sub-windows using 4-way ARMv8 `aes` and NEON `vqtbl1q_u8` masks.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Mutable base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `*const u8` - Base pointer of the contiguous key buffer.
    /// - `*const u32` - Base pointer of validated monotonic offsets (`len + 1` entries).
    /// - `usize` - Number of items (`>= BLOOM_BATCH_PREFETCH`).
    ///
    /// # Returns
    ///
    /// - `usize` - Count of items that mutated the filter.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn insert_flat_batch_var_neon_aes(
        base_u8: *mut u8,
        units: usize,
        k: u32,
        data_ptr: *const u8,
        off_ptr: *const u32,
        len: usize,
    ) -> usize {
        let units_u64: u64 = units as u64;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
            let mut ring: [(usize, u64); BLOOM_BATCH_PREFETCH] = [(0, 0); BLOOM_BATCH_PREFETCH];
            let mut init: usize = 0;
            while init < BLOOM_BATCH_PREFETCH {
                let o0: usize = *off_ptr.add(init) as usize;
                let o1: usize = *off_ptr.add(init + 1) as usize;
                let o2: usize = *off_ptr.add(init + 2) as usize;
                let o3: usize = *off_ptr.add(init + 3) as usize;
                let o4: usize = *off_ptr.add(init + 4) as usize;
                let hashes: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                );
                let mut lane: usize = 0;
                while lane < 4 {
                    let (h1, h2): (u64, u64) = hashes[lane];
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                    ring[init + lane] = (idx, h2);
                    Self::prefetch_write(base_u8.add(idx).cast::<u64>());
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - BLOOM_BATCH_PREFETCH;
            let mut added: usize = 0;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx0, h2_0): (usize, u64) = ring[s0];
                let (idx1, h2_1): (usize, u64) = ring[s0 + 1];
                let (idx2, h2_2): (usize, u64) = ring[s0 + 2];
                let (idx3, h2_3): (usize, u64) = ring[s0 + 3];
                let next: usize = i + BLOOM_BATCH_PREFETCH;
                let o0: usize = *off_ptr.add(next) as usize;
                let o1: usize = *off_ptr.add(next + 1) as usize;
                let o2: usize = *off_ptr.add(next + 2) as usize;
                let o3: usize = *off_ptr.add(next + 3) as usize;
                let o4: usize = *off_ptr.add(next + 4) as usize;
                let [
                    (nh1_0, nh2_0),
                    (nh1_1, nh2_1),
                    (nh1_2, nh2_2),
                    (nh1_3, nh2_3),
                ]: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                );
                let nidx0: usize = (((nh1_0 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx1: usize = (((nh1_1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx2: usize = (((nh1_2 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx3: usize = (((nh1_3 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[s0] = (nidx0, nh2_0);
                ring[s0 + 1] = (nidx1, nh2_1);
                ring[s0 + 2] = (nidx2, nh2_2);
                ring[s0 + 3] = (nidx3, nh2_3);
                Self::prefetch_write(base_u8.add(nidx0).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx1).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx2).cast::<u64>());
                Self::prefetch_write(base_u8.add(nidx3).cast::<u64>());
                added += Self::insert_2_sub64_neon(base_u8, idx0, idx1, h2_0, h2_1, &consts);
                added += Self::insert_2_sub64_neon(base_u8, idx2, idx3, h2_2, h2_3, &consts);
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let next: usize = i + BLOOM_BATCH_PREFETCH;
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                let (nh1, nh2): (u64, u64) =
                    hash_pair(slice::from_raw_parts(data_ptr.add(s), e - s));
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[slot] = (nidx, nh2);
                Self::prefetch_write(base_u8.add(nidx).cast::<u64>());
                added += usize::from(Self::insert_sub64_at_ptr(base_u8.add(idx), k, h2));
                i += 1;
            }
            while i < len {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                added += usize::from(Self::insert_sub64_at_ptr(base_u8.add(idx), k, h2));
                i += 1;
            }
            added
        }
    }

    /// Inserts a contiguous flat-buffer batch of elements described by prefix-sum `offsets` (`offsets.len() == count + 1`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Contiguous backing byte buffer containing all elements.
    /// - `&[u32]` - Monotonic byte offsets into `data` (`item i = &data[offsets[i]..offsets[i + 1]]`).
    ///
    /// # Returns
    ///
    /// - `usize` - Count of items that mutated the filter.
    pub fn insert_flat_batch(&mut self, data: &[u8], offsets: &[u32]) -> usize {
        let (len, uniform_info): (usize, Option<(usize, usize)>) =
            validate_flat_offsets(data.len(), offsets);
        if len == 0 {
            return 0;
        }
        let data_ptr: *const u8 = data.as_ptr();
        let off_ptr: *const u32 = offsets.as_ptr();
        if len < BLOOM_BATCH_PREFETCH {
            let mut added: usize = 0;
            let mut i: usize = 0;
            while i < len {
                let item: &[u8] = unsafe {
                    let s: usize = *off_ptr.add(i) as usize;
                    let e: usize = *off_ptr.add(i + 1) as usize;
                    slice::from_raw_parts(data_ptr.add(s), e - s)
                };
                added += usize::from(self.insert(item));
                i += 1;
            }
            return added;
        }
        let is_half: bool = self.hash_count() <= 8;
        let units: usize = if is_half {
            (self.bit_len() >> 3) - 7
        } else {
            self.bit_len() >> 9
        };
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        if is_half {
            let k: u32 = self.hash_count();
            let Self { blocks, .. } = self;
            let base_u8: *mut u8 = blocks.as_mut_ptr().cast::<u8>();
            if let Some((first_start, stride)) = uniform_info
                && (8..=32).contains(&stride)
            {
                return unsafe {
                    Self::insert_flat_batch_stride_neon_aes(
                        base_u8,
                        units,
                        k,
                        data_ptr.add(first_start),
                        stride,
                        len,
                    )
                };
            }
            return unsafe {
                Self::insert_flat_batch_var_neon_aes(base_u8, units, k, data_ptr, off_ptr, len)
            };
        }
        let _: Option<(usize, usize)> = uniform_info;
        let units_u64: u64 = units as u64;
        let mut ring: [(usize, u64); BLOOM_BATCH_PREFETCH] = [(0, 0); BLOOM_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < BLOOM_BATCH_PREFETCH {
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
            let Self { blocks, .. } = self;
            let pf_base: *const u8 = blocks.as_ptr().cast::<u8>();
            let mut lane: usize = 0;
            while lane < 4 {
                let (h1, h2): (u64, u64) = hashes[lane];
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[init + lane] = (idx, h2);
                let byte_off: usize = if is_half { idx } else { idx << 6 };
                unsafe {
                    Self::prefetch_write(pf_base.add(byte_off).cast::<u64>());
                }
                lane += 1;
            }
            init += 4;
        }
        let mut added: usize = 0;
        let main_end: usize = len - BLOOM_BATCH_PREFETCH;
        let mut i: usize = 0;
        while i + 4 <= main_end {
            let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let r0: (usize, u64) = ring[s0];
            let r1: (usize, u64) = ring[s0 + 1];
            let r2: (usize, u64) = ring[s0 + 2];
            let r3: (usize, u64) = ring[s0 + 3];
            let next: usize = i + BLOOM_BATCH_PREFETCH;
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
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[s0 + lane] = (nidx, nh2);
                let Self { blocks, .. } = self;
                let byte_off: usize = if is_half { nidx } else { nidx << 6 };
                unsafe {
                    Self::prefetch_write(blocks.as_ptr().cast::<u8>().add(byte_off).cast::<u64>());
                }
                lane += 1;
            }
            for (idx, h2) in [r0, r1, r2, r3] {
                if is_half {
                    added += usize::from(self.insert_half_at(idx, h2));
                } else {
                    added += usize::from(self.insert_wide_at(idx, h2));
                }
            }
            i += 4;
        }
        while i < main_end {
            let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            let next: usize = i + BLOOM_BATCH_PREFETCH;
            let item: &[u8] = unsafe {
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                slice::from_raw_parts(data_ptr.add(s), e - s)
            };
            let (nh1, nh2): (u64, u64) = hash_pair(item);
            let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
            ring[slot] = (nidx, nh2);
            let Self { blocks, .. } = self;
            let byte_off: usize = if is_half { nidx } else { nidx << 6 };
            unsafe {
                Self::prefetch_write(blocks.as_ptr().cast::<u8>().add(byte_off).cast::<u64>());
            }
            if is_half {
                added += usize::from(self.insert_half_at(idx, h2));
            } else {
                added += usize::from(self.insert_wide_at(idx, h2));
            }
            i += 1;
        }
        while i < len {
            let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            if is_half {
                added += usize::from(self.insert_half_at(idx, h2));
            } else {
                added += usize::from(self.insert_wide_at(idx, h2));
            }
            i += 1;
        }
        added
    }

    /// Probes four fixed-lane 8-byte sub-windows using paired NEON `vqtbl1q_u8` masks and packs four booleans into a little-endian `u32`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `[usize; 4]` - Four byte offsets into `base_u8`.
    /// - `[u64; 4]` - Four secondary 64-bit hash words.
    /// - `&[uint8x16_t; 3]` - Preloaded NEON constants from [`Self::sub64_neon_consts`].
    ///
    /// # Returns
    ///
    /// - `u32` - Four little-endian boolean bytes (`0` or `1`) ready for a single unaligned `u32` store.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn probe_4_sub64_neon(
        base_u8: *const u8,
        idxs: [usize; 4],
        h2s: [u64; 4],
        consts: &[uint8x16_t; 3],
    ) -> u32 {
        unsafe {
            let h2_01: uint64x2_t = vsetq_lane_u64(h2s[1], vdupq_n_u64(h2s[0]), 1);
            let h2_23: uint64x2_t = vsetq_lane_u64(h2s[3], vdupq_n_u64(h2s[2]), 1);
            let nib01: uint8x16_t = vandq_u8(vreinterpretq_u8_u64(h2_01), consts[1]);
            let nib23: uint8x16_t = vandq_u8(vreinterpretq_u8_u64(h2_23), consts[1]);
            let masks01: uint64x2_t =
                vreinterpretq_u64_u8(vbicq_u8(vqtbl1q_u8(consts[0], nib01), consts[2]));
            let masks23: uint64x2_t =
                vreinterpretq_u64_u8(vbicq_u8(vqtbl1q_u8(consts[0], nib23), consts[2]));
            let m0: u64 = vgetq_lane_u64(masks01, 0);
            let m1: u64 = vgetq_lane_u64(masks01, 1);
            let m2: u64 = vgetq_lane_u64(masks23, 0);
            let m3: u64 = vgetq_lane_u64(masks23, 1);
            let w0: u64 = u64::from_le(base_u8.add(idxs[0]).cast::<u64>().read_unaligned());
            let w1: u64 = u64::from_le(base_u8.add(idxs[1]).cast::<u64>().read_unaligned());
            let w2: u64 = u64::from_le(base_u8.add(idxs[2]).cast::<u64>().read_unaligned());
            let w3: u64 = u64::from_le(base_u8.add(idxs[3]).cast::<u64>().read_unaligned());
            let b0: u32 = u32::from((m0 & !w0) == 0);
            let b1: u32 = u32::from((m1 & !w1) == 0);
            let b2: u32 = u32::from((m2 & !w2) == 0);
            let b3: u32 = u32::from((m3 & !w3) == 0);
            (b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)).to_le()
        }
    }

    /// Probes a uniform-stride flat batch (`8..=32` bytes) against byte-offset sub-windows using hoisted ARMv8 `aes` and NEON `vqtbl1q_u8` masks.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `*const u8` - Pointer to the first key (`len * stride` readable bytes).
    /// - `usize` - Uniform key stride in `8..=32`.
    /// - `usize` - Number of items (`>= BLOOM_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= len`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_flat_batch_stride_neon_aes(
        base_u8: *const u8,
        units: usize,
        k: u32,
        start_ptr: *const u8,
        stride: usize,
        len: usize,
        dst: *mut bool,
    ) {
        let units_u64: u64 = units as u64;
        let is_long: bool = stride >= 17;
        let step4: usize = stride * 4;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
                key0,
                vsetq_lane_u64(stride as u64, vdupq_n_u64(0), 0),
            ));
            let mut ring: [(usize, u64); BLOOM_BATCH_PREFETCH] = [(0, 0); BLOOM_BATCH_PREFETCH];
            let mut cur_ptr: *const u8 = start_ptr;
            let mut init: usize = 0;
            while init < BLOOM_BATCH_PREFETCH {
                let regs: [uint64x2_t; 4] = if is_long {
                    hash_pair_4_stride_17_32_aarch64(cur_ptr, stride, spec_rk, key1)
                } else {
                    hash_pair_4_stride_8_16_aarch64(cur_ptr, stride, spec_rk, key1)
                };
                cur_ptr = cur_ptr.add(step4);
                let mut lane: usize = 0;
                while lane < 4 {
                    let h1: u64 = vgetq_lane_u64(regs[lane], 0);
                    let h2: u64 = vgetq_lane_u64(regs[lane], 1);
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                    ring[init + lane] = (idx, h2);
                    Self::prefetch_read(base_u8.add(idx).cast::<u64>());
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - BLOOM_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx0, h2_0): (usize, u64) = ring[s0];
                let (idx1, h2_1): (usize, u64) = ring[s0 + 1];
                let (idx2, h2_2): (usize, u64) = ring[s0 + 2];
                let (idx3, h2_3): (usize, u64) = ring[s0 + 3];
                let regs: [uint64x2_t; 4] = if is_long {
                    hash_pair_4_stride_17_32_aarch64(cur_ptr, stride, spec_rk, key1)
                } else {
                    hash_pair_4_stride_8_16_aarch64(cur_ptr, stride, spec_rk, key1)
                };
                cur_ptr = cur_ptr.add(step4);
                let nh1_0: u64 = vgetq_lane_u64(regs[0], 0);
                let nh2_0: u64 = vgetq_lane_u64(regs[0], 1);
                let nh1_1: u64 = vgetq_lane_u64(regs[1], 0);
                let nh2_1: u64 = vgetq_lane_u64(regs[1], 1);
                let nh1_2: u64 = vgetq_lane_u64(regs[2], 0);
                let nh2_2: u64 = vgetq_lane_u64(regs[2], 1);
                let nh1_3: u64 = vgetq_lane_u64(regs[3], 0);
                let nh2_3: u64 = vgetq_lane_u64(regs[3], 1);
                let nidx0: usize = (((nh1_0 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx1: usize = (((nh1_1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx2: usize = (((nh1_2 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx3: usize = (((nh1_3 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[s0] = (nidx0, nh2_0);
                ring[s0 + 1] = (nidx1, nh2_1);
                ring[s0 + 2] = (nidx2, nh2_2);
                ring[s0 + 3] = (nidx3, nh2_3);
                Self::prefetch_read(base_u8.add(nidx0).cast::<u64>());
                Self::prefetch_read(base_u8.add(nidx1).cast::<u64>());
                Self::prefetch_read(base_u8.add(nidx2).cast::<u64>());
                Self::prefetch_read(base_u8.add(nidx3).cast::<u64>());
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::probe_4_sub64_neon(
                        base_u8,
                        [idx0, idx1, idx2, idx3],
                        [h2_0, h2_1, h2_2, h2_3],
                        &consts,
                    ));
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let (nh1, nh2): (u64, u64) = hash_pair(slice::from_raw_parts(cur_ptr, stride));
                cur_ptr = cur_ptr.add(stride);
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[slot] = (nidx, nh2);
                Self::prefetch_read(base_u8.add(nidx).cast::<u64>());
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
            while i < len {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
        }
    }

    /// Probes a variable-length flat batch against byte-offset sub-windows using 4-way ARMv8 `aes` and NEON `vqtbl1q_u8` masks.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base byte pointer to the backing blocks.
    /// - `usize` - Total byte-offset sub-window count (`(bit_len >> 3) - 7`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `*const u8` - Base pointer of the contiguous key buffer.
    /// - `*const u32` - Base pointer of validated monotonic offsets (`len + 1` entries).
    /// - `usize` - Number of items (`>= BLOOM_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= len`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_flat_batch_var_neon_aes(
        base_u8: *const u8,
        units: usize,
        k: u32,
        data_ptr: *const u8,
        off_ptr: *const u32,
        len: usize,
        dst: *mut bool,
    ) {
        let units_u64: u64 = units as u64;
        unsafe {
            let consts: [uint8x16_t; 3] = Self::sub64_neon_consts(k);
            let mut ring: [(usize, u64); BLOOM_BATCH_PREFETCH] = [(0, 0); BLOOM_BATCH_PREFETCH];
            let mut init: usize = 0;
            while init < BLOOM_BATCH_PREFETCH {
                let o0: usize = *off_ptr.add(init) as usize;
                let o1: usize = *off_ptr.add(init + 1) as usize;
                let o2: usize = *off_ptr.add(init + 2) as usize;
                let o3: usize = *off_ptr.add(init + 3) as usize;
                let o4: usize = *off_ptr.add(init + 4) as usize;
                let hashes: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                );
                let mut lane: usize = 0;
                while lane < 4 {
                    let (h1, h2): (u64, u64) = hashes[lane];
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                    ring[init + lane] = (idx, h2);
                    Self::prefetch_read(base_u8.add(idx).cast::<u64>());
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - BLOOM_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx0, h2_0): (usize, u64) = ring[s0];
                let (idx1, h2_1): (usize, u64) = ring[s0 + 1];
                let (idx2, h2_2): (usize, u64) = ring[s0 + 2];
                let (idx3, h2_3): (usize, u64) = ring[s0 + 3];
                let next: usize = i + BLOOM_BATCH_PREFETCH;
                let o0: usize = *off_ptr.add(next) as usize;
                let o1: usize = *off_ptr.add(next + 1) as usize;
                let o2: usize = *off_ptr.add(next + 2) as usize;
                let o3: usize = *off_ptr.add(next + 3) as usize;
                let o4: usize = *off_ptr.add(next + 4) as usize;
                let [
                    (nh1_0, nh2_0),
                    (nh1_1, nh2_1),
                    (nh1_2, nh2_2),
                    (nh1_3, nh2_3),
                ]: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                );
                let nidx0: usize = (((nh1_0 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx1: usize = (((nh1_1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx2: usize = (((nh1_2 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                let nidx3: usize = (((nh1_3 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[s0] = (nidx0, nh2_0);
                ring[s0 + 1] = (nidx1, nh2_1);
                ring[s0 + 2] = (nidx2, nh2_2);
                ring[s0 + 3] = (nidx3, nh2_3);
                Self::prefetch_read(base_u8.add(nidx0).cast::<u64>());
                Self::prefetch_read(base_u8.add(nidx1).cast::<u64>());
                Self::prefetch_read(base_u8.add(nidx2).cast::<u64>());
                Self::prefetch_read(base_u8.add(nidx3).cast::<u64>());
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::probe_4_sub64_neon(
                        base_u8,
                        [idx0, idx1, idx2, idx3],
                        [h2_0, h2_1, h2_2, h2_3],
                        &consts,
                    ));
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let next: usize = i + BLOOM_BATCH_PREFETCH;
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                let (nh1, nh2): (u64, u64) =
                    hash_pair(slice::from_raw_parts(data_ptr.add(s), e - s));
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[slot] = (nidx, nh2);
                Self::prefetch_read(base_u8.add(nidx).cast::<u64>());
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
            while i < len {
                let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (idx, h2): (usize, u64) = ring[slot];
                let mask: u64 = Self::mask_sub64(k, h2);
                let word: u64 = u64::from_le(base_u8.add(idx).cast::<u64>().read_unaligned());
                dst.add(i).write((mask & !word) == 0);
                i += 1;
            }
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
        let (len, uniform_info): (usize, Option<(usize, usize)>) =
            validate_flat_offsets(data.len(), offsets);
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let data_ptr: *const u8 = data.as_ptr();
        let off_ptr: *const u32 = offsets.as_ptr();
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            let k: u32 = self.hash_count();
            if k <= 8 && len >= BLOOM_BATCH_PREFETCH {
                let units: usize = (self.bit_len() >> 3) - 7;
                let Self { blocks, .. } = self;
                let base_u8: *const u8 = blocks.as_ptr().cast::<u8>();
                if let Some((first_start, stride)) = uniform_info {
                    if (17..=32).contains(&stride) && units <= 524_288 {
                        unsafe {
                            let start_ptr: *const u8 = data_ptr.add(first_start);
                            if stride == 28 {
                                let fixed: &[[u8; 28]] =
                                    slice::from_raw_parts(start_ptr.cast::<[u8; 28]>(), len);
                                if k == 8 {
                                    Self::contains_batch_fixed_neon_aes_l2::<28, true>(
                                        base_u8, units, k, fixed, dst,
                                    );
                                } else {
                                    Self::contains_batch_fixed_neon_aes_l2::<28, false>(
                                        base_u8, units, k, fixed, dst,
                                    );
                                }
                            } else if stride == 32 {
                                let fixed: &[[u8; 32]] =
                                    slice::from_raw_parts(start_ptr.cast::<[u8; 32]>(), len);
                                if k == 8 {
                                    Self::contains_batch_fixed_neon_aes_l2::<32, true>(
                                        base_u8, units, k, fixed, dst,
                                    );
                                } else {
                                    Self::contains_batch_fixed_neon_aes_l2::<32, false>(
                                        base_u8, units, k, fixed, dst,
                                    );
                                }
                            } else if k == 8 {
                                Self::contains_batch_stride_neon_aes_l2::<true>(
                                    base_u8, units, k, start_ptr, stride, len, dst,
                                );
                            } else {
                                Self::contains_batch_stride_neon_aes_l2::<false>(
                                    base_u8, units, k, start_ptr, stride, len, dst,
                                );
                            }
                            out.set_len(len);
                        }
                        return;
                    }
                    if (8..=32).contains(&stride) {
                        unsafe {
                            Self::contains_flat_batch_stride_neon_aes(
                                base_u8,
                                units,
                                k,
                                data_ptr.add(first_start),
                                stride,
                                len,
                                dst,
                            );
                            out.set_len(len);
                        }
                        return;
                    }
                }
                unsafe {
                    Self::contains_flat_batch_var_neon_aes(
                        base_u8, units, k, data_ptr, off_ptr, len, dst,
                    );
                    out.set_len(len);
                }
                return;
            }
        }
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if let Some((first_start, stride)) = uniform_info {
            let k: u32 = self.hash_count();
            let units: usize = (self.bit_len() >> 3) - 7;
            if k <= 8
                && len >= 16
                && (17..=32).contains(&stride)
                && units <= 524_288
                && has_x86_aes_avx2()
            {
                let Self { blocks, .. } = self;
                let base_u8: *const u8 = blocks.as_ptr().cast::<u8>();
                unsafe {
                    Self::contains_batch_stride_x86_aes_avx2_l2(
                        base_u8,
                        units,
                        k,
                        data_ptr.add(first_start),
                        stride,
                        len,
                        dst,
                    );
                    out.set_len(len);
                }
                return;
            }
        }
        let _: Option<(usize, usize)> = uniform_info;
        if len < BLOOM_BATCH_PREFETCH {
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
        let is_half: bool = self.hash_count() <= 8;
        let units: usize = if is_half {
            (self.bit_len() >> 3) - 7
        } else {
            self.bit_len() >> 9
        };
        let units_u64: u64 = units as u64;
        let Self { blocks, .. } = self;
        let base_u8: *const u8 = blocks.as_ptr().cast::<u8>();
        let mut ring: [(usize, u64); BLOOM_BATCH_PREFETCH] = [(0, 0); BLOOM_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < BLOOM_BATCH_PREFETCH {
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
                let idx: usize = (((h1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[init + lane] = (idx, h2);
                let byte_off: usize = if is_half { idx } else { idx << 6 };
                unsafe {
                    Self::prefetch_read(base_u8.add(byte_off).cast::<u64>());
                }
                lane += 1;
            }
            init += 4;
        }
        let main_end: usize = len - BLOOM_BATCH_PREFETCH;
        let mut i: usize = 0;
        while i + 4 <= main_end {
            let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let r0: (usize, u64) = ring[s0];
            let r1: (usize, u64) = ring[s0 + 1];
            let r2: (usize, u64) = ring[s0 + 2];
            let r3: (usize, u64) = ring[s0 + 3];
            let next: usize = i + BLOOM_BATCH_PREFETCH;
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
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
                ring[s0 + lane] = (nidx, nh2);
                let byte_off: usize = if is_half { nidx } else { nidx << 6 };
                unsafe {
                    Self::prefetch_read(base_u8.add(byte_off).cast::<u64>());
                }
                lane += 1;
            }
            for (k_off, (idx, h2)) in [r0, r1, r2, r3].into_iter().enumerate() {
                let hit: bool = if is_half {
                    self.contains_half_at(idx, h2)
                } else {
                    self.contains_wide_at(idx, h2)
                };
                unsafe {
                    dst.add(i + k_off).write(hit);
                }
            }
            i += 4;
        }
        while i < main_end {
            let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            let next: usize = i + BLOOM_BATCH_PREFETCH;
            let item: &[u8] = unsafe {
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                slice::from_raw_parts(data_ptr.add(s), e - s)
            };
            let (nh1, nh2): (u64, u64) = hash_pair(item);
            let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(units_u64)) >> 32) as usize;
            ring[slot] = (nidx, nh2);
            let byte_off: usize = if is_half { nidx } else { nidx << 6 };
            unsafe {
                Self::prefetch_read(base_u8.add(byte_off).cast::<u64>());
                let hit: bool = if is_half {
                    self.contains_half_at(idx, h2)
                } else {
                    self.contains_wide_at(idx, h2)
                };
                dst.add(i).write(hit);
            }
            i += 1;
        }
        while i < len {
            let slot: usize = i & (BLOOM_BATCH_PREFETCH - 1);
            let (idx, h2): (usize, u64) = ring[slot];
            let hit: bool = if is_half {
                self.contains_half_at(idx, h2)
            } else {
                self.contains_wide_at(idx, h2)
            };
            unsafe {
                dst.add(i).write(hit);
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
    /// - `Vec<bool>` - Per-item membership indicators aligned with the encoded keys.
    pub fn contains_flat_batch(&self, data: &[u8], offsets: &[u32]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(offsets.len().saturating_sub(1));
        self.contains_flat_batch_into(data, offsets, &mut out);
        out
    }

    /// Tests membership for a batch of elements with software cache-line prefetching.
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
        let payload_bytes: usize = block_count * BLOCK_WORDS * 8;
        let mut out: Vec<u8> = Vec::with_capacity(8 + payload_bytes);
        out.extend_from_slice(&hash_count.to_le_bytes());
        out.extend_from_slice(&(block_count as u32).to_le_bytes());
        #[cfg(target_endian = "little")]
        {
            const { assert!(size_of::<BloomBlock>() == BLOCK_WORDS * 8) };
            // SAFETY: `BloomBlock` is a single `[u64; 8]` array (64 bytes, no padding) and `out` has capacity `8 + payload_bytes`.
            unsafe {
                copy_nonoverlapping(
                    blocks.as_ptr().cast::<u8>(),
                    out.as_mut_ptr().add(8),
                    payload_bytes,
                );
                out.set_len(8 + payload_bytes);
            }
        }
        #[cfg(not(target_endian = "little"))]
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
        let payload_bytes: usize = block_count.checked_mul(BLOCK_WORDS * 8)?;
        let expected_len: usize = 8usize.checked_add(payload_bytes)?;
        if bytes.len() != expected_len {
            return None;
        }
        let mut blocks: Vec<BloomBlock> = Vec::with_capacity(block_count);
        #[cfg(target_endian = "little")]
        {
            const { assert!(size_of::<BloomBlock>() == BLOCK_WORDS * 8) };
            // SAFETY: `BloomBlock` is a single `[u64; 8]` array (all bit patterns valid, no padding) and `bytes.len() == 8 + payload_bytes`.
            unsafe {
                copy_nonoverlapping(
                    bytes.as_ptr().add(8),
                    blocks.as_mut_ptr().cast::<u8>(),
                    payload_bytes,
                );
                blocks.set_len(block_count);
            }
        }
        #[cfg(not(target_endian = "little"))]
        {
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
        }
        Some(Self { blocks, hash_count })
    }
}
