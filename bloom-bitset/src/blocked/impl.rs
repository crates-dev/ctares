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

    /// Derives eight 5-bit intra-lane shift amounts (`0..=31`) from the eight bytes of `h2` using zero-multiply byte unpacking.
    ///
    /// # Arguments
    ///
    /// - `u64` - Secondary 64-bit hash word.
    ///
    /// # Returns
    ///
    /// - `[int32x4_t; 2]` - Shift amounts for lanes `0..4` and `4..8`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn half_shifts_neon(h2: u64) -> [int32x4_t; 2] {
        unsafe {
            let b: uint8x8_t = vreinterpret_u8_u64(vdup_n_u64(h2));
            let sh: uint8x8_t =
                vorr_u8(vshl_n_u8::<3>(vshr_n_u8::<6>(b)), vand_u8(b, vdup_n_u8(7)));
            let sh16: uint16x8_t = vmovl_u8(sh);
            [
                vreinterpretq_s32_u32(vmovl_u16(vget_low_u16(sh16))),
                vreinterpretq_s32_u32(vmovl_u16(vget_high_u16(sh16))),
            ]
        }
    }

    /// Builds the six NEON constant vectors used by [`Self::probe_half_pair_neon`].
    ///
    /// # Arguments
    ///
    /// - `u32` - Configured probe count (`1..=8`).
    ///
    /// # Returns
    ///
    /// - `[uint8x16_t; 6]` - `[base_off, bit_tbl, mask7, dup_0_8, lane_or_p1_sh3, vk_or_mask38]`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn half_probe_consts_neon<const K_MODE: u8>(k: u32) -> [uint8x16_t; 6] {
        unsafe {
            let lane_vec: uint8x16_t = if K_MODE == 7 {
                vld1q_u8(HALF_LANE_P1_SH3_16.as_ptr())
            } else {
                vld1q_u8(HALF_LANE_0_7_16.as_ptr())
            };
            let k_vec: uint8x16_t = if K_MODE == 7 {
                vdupq_n_u8(0x38)
            } else {
                vdupq_n_u8(k as u8)
            };
            [
                vld1q_u8(HALF_BYTE_BASE_16.as_ptr()),
                vld1q_u8(HALF_BIT_TABLE_16.as_ptr()),
                vdupq_n_u8(7),
                vld1q_u8(HALF_DUP_0_8_16.as_ptr()),
                lane_vec,
                k_vec,
            ]
        }
    }

    /// Probes two 256-bit half-blocks simultaneously using zero-multiply NEON `vqtbl2_u8` byte gather.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first 32-byte half-block.
    /// - `*const u8` - Pointer to the second 32-byte half-block.
    /// - `uint8x16_t` - Concatenated secondary hash bytes `[h2_0 (8B), h2_1 (8B)]`.
    /// - `&[uint8x16_t; 6]` - Constant tables produced by [`Self::half_probe_consts_neon`].
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Per-key miss masks (`0` indicates a membership hit).
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn probe_half_pair_neon<const K_MODE: u8>(
        p0: *const u8,
        p1: *const u8,
        h2_01: uint8x16_t,
        consts: &[uint8x16_t; 6],
    ) -> uint64x2_t {
        unsafe {
            let byte_idx: uint8x16_t = vsriq_n_u8::<6>(consts[0], h2_01);
            let raw_bits: uint8x16_t = vqtbl1q_u8(consts[1], vandq_u8(h2_01, consts[2]));
            let active_bits: uint8x16_t = if K_MODE == 8 {
                raw_bits
            } else if K_MODE == 7 {
                let rot_sh3: uint8x16_t = vandq_u8(vqtbl1q_u8(h2_01, consts[3]), consts[5]);
                let inactive: uint8x16_t = vceqq_u8(rot_sh3, consts[4]);
                vbicq_u8(raw_bits, inactive)
            } else {
                let b0_dup: uint8x16_t = vqtbl1q_u8(h2_01, consts[3]);
                let dist: uint8x16_t =
                    vandq_u8(vsubq_u8(consts[4], vshrq_n_u8::<3>(b0_dup)), consts[2]);
                vandq_u8(raw_bits, vcltq_u8(dist, consts[5]))
            };
            let blk0: uint8x16x2_t = vld1q_u8_x2(p0);
            let blk1: uint8x16x2_t = vld1q_u8_x2(p1);
            let f0: uint8x8_t = vqtbl2_u8(blk0, vget_low_u8(byte_idx));
            let f1: uint8x8_t = vqtbl2_u8(blk1, vget_high_u8(byte_idx));
            vreinterpretq_u64_u8(vbicq_u8(active_bits, vcombine_u8(f0, f1)))
        }
    }

    /// Packs eight 64-bit miss masks into eight consecutive little-endian `bool` bytes inside a `u64`.
    ///
    /// # Arguments
    ///
    /// - `uint64x2_t` - Miss masks for keys 0 and 1.
    /// - `uint64x2_t` - Miss masks for keys 2 and 3.
    /// - `uint64x2_t` - Miss masks for keys 4 and 5.
    /// - `uint64x2_t` - Miss masks for keys 6 and 7.
    ///
    /// # Returns
    ///
    /// - `u64` - Eight packed `0`/`1` membership bytes ready for unaligned 8-byte store.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn pack_8_hits_neon(
        miss_01: uint64x2_t,
        miss_23: uint64x2_t,
        miss_45: uint64x2_t,
        miss_67: uint64x2_t,
    ) -> u64 {
        unsafe {
            let h0123: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss_01)),
                vreinterpretq_u32_u64(vceqzq_u64(miss_23)),
            );
            let h4567: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss_45)),
                vreinterpretq_u32_u64(vceqzq_u64(miss_67)),
            );
            let p16: uint16x8_t =
                vuzp1q_u16(vreinterpretq_u16_u32(h0123), vreinterpretq_u16_u32(h4567));
            let p8: uint8x16_t = vshrq_n_u8::<7>(vuzp1q_u8(
                vreinterpretq_u8_u16(p16),
                vreinterpretq_u8_u16(p16),
            ));
            vgetq_lane_u64(vreinterpretq_u64_u8(p8), 0)
        }
    }

    /// Packs four 64-bit miss masks into four consecutive little-endian `bool` bytes inside a `u32`.
    ///
    /// # Arguments
    ///
    /// - `uint64x2_t` - Miss masks for keys 0 and 1.
    /// - `uint64x2_t` - Miss masks for keys 2 and 3.
    ///
    /// # Returns
    ///
    /// - `u32` - Four packed `0`/`1` membership bytes ready for unaligned 4-byte store.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[inline(always)]
    unsafe fn pack_4_hits_neon(miss_01: uint64x2_t, miss_23: uint64x2_t) -> u32 {
        unsafe {
            let h0123: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss_01)),
                vreinterpretq_u32_u64(vceqzq_u64(miss_23)),
            );
            let p16: uint16x8_t =
                vuzp1q_u16(vreinterpretq_u16_u32(h0123), vreinterpretq_u16_u32(h0123));
            let p8: uint8x16_t = vshrq_n_u8::<7>(vuzp1q_u8(
                vreinterpretq_u8_u16(p16),
                vreinterpretq_u8_u16(p16),
            ));
            vgetq_lane_u32(vreinterpretq_u32_u8(p8), 0)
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
            let v: __m256i = _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(h2 as i64));
            let rot: usize = ((h2 >> 3) as usize) & 7;
            let ones: __m256i = _mm256_loadu_si256(
                ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let shifts: __m256i = _mm256_or_si256(
                _mm256_and_si256(_mm256_srli_epi32(v, 3), _mm256_set1_epi32(0x18)),
                _mm256_and_si256(v, _mm256_set1_epi32(7)),
            );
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
            let v: __m256i = _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(h2 as i64));
            let rot: usize = ((h2 >> 3) as usize) & 7;
            let ones: __m256i = _mm256_loadu_si256(
                ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr()
                    .cast::<__m256i>(),
            );
            let shifts: __m256i = _mm256_or_si256(
                _mm256_and_si256(_mm256_srli_epi32(v, 3), _mm256_set1_epi32(0x18)),
                _mm256_and_si256(v, _mm256_set1_epi32(7)),
            );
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
                let rot: usize = ((h2 >> 3) as usize) & 7;
                let one_ptr: *const u32 = ACTIVE_ONE_8
                    .get_unchecked((k - 1) as usize)
                    .get_unchecked(rot)
                    .as_ptr();
                let [s0, s1]: [int32x4_t; 2] = Self::half_shifts_neon(h2);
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
            let rot: usize = ((h2 >> 3) as usize) & 7;
            let mut changed: bool = false;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 7;
                let byte: u32 = ((h2 >> (lane << 3)) & 0xff) as u32;
                let shift: u32 = ((byte >> 3) & 0x18) | (byte & 7);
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
                let ptr: *const u8 = blocks.as_ptr().cast::<u8>().add(half_idx << 5);
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let consts: [uint8x16_t; 6] = Self::half_probe_consts_neon::<0>(k);
                let miss: uint64x2_t = Self::probe_half_pair_neon::<0>(ptr, ptr, h2_v, &consts);
                vgetq_lane_u64(miss, 0) == 0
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
            let rot: usize = ((h2 >> 3) as usize) & 7;
            let mut step: usize = 0;
            while step < k as usize {
                let lane: usize = (rot + step) & 7;
                let byte: u32 = ((h2 >> (lane << 3)) & 0xff) as u32;
                let shift: u32 = ((byte >> 3) & 0x18) | (byte & 7);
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
            #[cfg(target_arch = "aarch64")]
            #[cfg(any(target_feature = "aes", target_os = "macos"))]
            {
                let k: u32 = *hash_count;
                return unsafe {
                    Self::insert_batch_half_neon_aes(base_ptr, units, k, items, &mut ring)
                };
            }
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            #[cfg(not(any(target_feature = "aes", target_os = "macos")))]
            {
                let k: u32 = *hash_count;
                unsafe {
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
                            let rot: usize = ((h2 >> 3) as usize) & 7;
                            let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                            let [sh0, sh1]: [int32x4_t; 2] = Self::half_shifts_neon(h2);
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
                        let rot: usize = ((h2 >> 3) as usize) & 7;
                        let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                        let [sh0, sh1]: [int32x4_t; 2] = Self::half_shifts_neon(h2);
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
                        let rot: usize = ((h2 >> 3) as usize) & 7;
                        let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                        let [sh0, sh1]: [int32x4_t; 2] = Self::half_shifts_neon(h2);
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

    /// Inserts a batch of elements into 256-bit half-blocks with inlined 4-way ARMv8 `aes` hashing and write prefetching.
    ///
    /// # Arguments
    ///
    /// - `*mut u32` - Mutable base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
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
        base_ptr: *mut u32,
        units: usize,
        k: u32,
        items: &[&[u8]],
        ring: &mut [(usize, u64); BLOOM_BATCH_PREFETCH],
    ) -> usize {
        let len: usize = items.len();
        let main_end: usize = len - BLOOM_BATCH_PREFETCH;
        let units_u128: u128 = units as u128;
        let mut added: usize = 0;
        let mut i: usize = 0;
        unsafe {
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
                ]: [(u64, u64); 4] = hash_pair_4_aarch64_aes(
                    items.get_unchecked(next),
                    items.get_unchecked(next + 1),
                    items.get_unchecked(next + 2),
                    items.get_unchecked(next + 3),
                );
                let nidx0: usize = (((nh1_0 as u128).wrapping_mul(units_u128)) >> 64) as usize;
                let nidx1: usize = (((nh1_1 as u128).wrapping_mul(units_u128)) >> 64) as usize;
                let nidx2: usize = (((nh1_2 as u128).wrapping_mul(units_u128)) >> 64) as usize;
                let nidx3: usize = (((nh1_3 as u128).wrapping_mul(units_u128)) >> 64) as usize;
                ring[s0] = (nidx0, nh2_0);
                ring[s0 + 1] = (nidx1, nh2_1);
                ring[s0 + 2] = (nidx2, nh2_2);
                ring[s0 + 3] = (nidx3, nh2_3);
                Self::prefetch_write(base_ptr.add(nidx0 << 3));
                Self::prefetch_write(base_ptr.add(nidx1 << 3));
                Self::prefetch_write(base_ptr.add(nidx2 << 3));
                Self::prefetch_write(base_ptr.add(nidx3 << 3));
                for (idx, h2) in [(idx0, h2_0), (idx1, h2_1), (idx2, h2_2), (idx3, h2_3)] {
                    let rot: usize = ((h2 >> 3) as usize) & 7;
                    let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                    let [sh0, sh1]: [int32x4_t; 2] = Self::half_shifts_neon(h2);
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
                let nidx: usize = (((nh1 as u128).wrapping_mul(units_u128)) >> 64) as usize;
                ring[slot] = (nidx, nh2);
                Self::prefetch_write(base_ptr.add(nidx << 3));
                let rot: usize = ((h2 >> 3) as usize) & 7;
                let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                let [sh0, sh1]: [int32x4_t; 2] = Self::half_shifts_neon(h2);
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
                let rot: usize = ((h2 >> 3) as usize) & 7;
                let one_ptr: *const u32 = k_table.get_unchecked(rot).as_ptr();
                let [sh0, sh1]: [int32x4_t; 2] = Self::half_shifts_neon(h2);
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

    /// Evaluates an L2-resident 8-way double-pumped register-only NEON + ARMv8 `aes` membership batch using zero-multiply `vqtbl2_u8` byte gather.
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
    unsafe fn contains_batch_half_neon_aes_l2<const K_MODE: u8>(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let base_u8: *const u8 = base_ptr.cast::<u8>();
        let units_u128: u128 = units as u128;
        unsafe {
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let consts: [uint8x16_t; 6] = Self::half_probe_consts_neon::<K_MODE>(k);
            let spec_len: usize = items.get_unchecked(0).len();
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(spec_len as u64, zero64, 0)));
            let spec_off: usize = spec_len - 16;
            let [init0, init1, init2, init3]: [uint64x2_t; 4] = Self::hash_pair_4_regs_cold(
                items.get_unchecked(0),
                items.get_unchecked(1),
                items.get_unchecked(2),
                items.get_unchecked(3),
            );
            let mut h2_01: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init0, init1));
            let mut h2_23: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init2, init3));
            let mut p0: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init0, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                    << 5,
            );
            let mut p1: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init1, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                    << 5,
            );
            let mut p2: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init2, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                    << 5,
            );
            let mut p3: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init3, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                    << 5,
            );
            let [init4, init5, init6, init7]: [uint64x2_t; 4] = Self::hash_pair_4_regs_cold(
                items.get_unchecked(4),
                items.get_unchecked(5),
                items.get_unchecked(6),
                items.get_unchecked(7),
            );
            let mut h2_45: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init4, init5));
            let mut h2_67: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init6, init7));
            let mut mp0: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init4, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                    << 5,
            );
            let mut mp1: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init5, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                    << 5,
            );
            let mut mp2: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init6, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                    << 5,
            );
            let mut mp3: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init7, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                    << 5,
            );
            let mut i: usize = 0;
            let mut cur_items: *const &[u8] = items.as_ptr().add(8);
            let mut cur_dst: *mut u64 = dst.cast::<u64>();
            while i + 16 <= len {
                let miss_01: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p0, p1, h2_01, &consts);
                let miss_23: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p2, p3, h2_23, &consts);
                let s0_slice: &[u8] = *cur_items;
                let s1_slice: &[u8] = *cur_items.add(1);
                let s2_slice: &[u8] = *cur_items.add(2);
                let s3_slice: &[u8] = *cur_items.add(3);
                let [cur0, cur1, cur2, cur3]: [uint64x2_t; 4] = if ((s0_slice.len() ^ spec_len)
                    | (s1_slice.len() ^ spec_len)
                    | (s2_slice.len() ^ spec_len)
                    | (s3_slice.len() ^ spec_len))
                    == 0
                {
                    let kp0: *const u8 = s0_slice.as_ptr();
                    let kp1: *const u8 = s1_slice.as_ptr();
                    let kp2: *const u8 = s2_slice.as_ptr();
                    let kp3: *const u8 = s3_slice.as_ptr();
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
                    [r0, r1, r2, r3]
                } else {
                    Self::hash_pair_4_regs_cold(s0_slice, s1_slice, s2_slice, s3_slice)
                };
                h2_01 = vreinterpretq_u8_u64(vuzp2q_u64(cur0, cur1));
                h2_23 = vreinterpretq_u8_u64(vuzp2q_u64(cur2, cur3));
                p0 = base_u8.add(
                    ((((vgetq_lane_u64(cur0, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                p1 = base_u8.add(
                    ((((vgetq_lane_u64(cur1, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                p2 = base_u8.add(
                    ((((vgetq_lane_u64(cur2, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                p3 = base_u8.add(
                    ((((vgetq_lane_u64(cur3, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                let mmiss_01: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(mp0, mp1, h2_45, &consts);
                let mmiss_23: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(mp2, mp3, h2_67, &consts);
                cur_dst
                    .write_unaligned(Self::pack_8_hits_neon(miss_01, miss_23, mmiss_01, mmiss_23));
                let s4_slice: &[u8] = *cur_items.add(4);
                let s5_slice: &[u8] = *cur_items.add(5);
                let s6_slice: &[u8] = *cur_items.add(6);
                let s7_slice: &[u8] = *cur_items.add(7);
                cur_items = cur_items.add(8);
                cur_dst = cur_dst.add(1);
                let [mid0, mid1, mid2, mid3]: [uint64x2_t; 4] = if ((s4_slice.len() ^ spec_len)
                    | (s5_slice.len() ^ spec_len)
                    | (s6_slice.len() ^ spec_len)
                    | (s7_slice.len() ^ spec_len))
                    == 0
                {
                    let kp4: *const u8 = s4_slice.as_ptr();
                    let kp5: *const u8 = s5_slice.as_ptr();
                    let kp6: *const u8 = s6_slice.as_ptr();
                    let kp7: *const u8 = s7_slice.as_ptr();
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
                    [r4, r5, r6, r7]
                } else {
                    Self::hash_pair_4_regs_cold(s4_slice, s5_slice, s6_slice, s7_slice)
                };
                h2_45 = vreinterpretq_u8_u64(vuzp2q_u64(mid0, mid1));
                h2_67 = vreinterpretq_u8_u64(vuzp2q_u64(mid2, mid3));
                mp0 = base_u8.add(
                    ((((vgetq_lane_u64(mid0, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                mp1 = base_u8.add(
                    ((((vgetq_lane_u64(mid1, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                mp2 = base_u8.add(
                    ((((vgetq_lane_u64(mid2, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                mp3 = base_u8.add(
                    ((((vgetq_lane_u64(mid3, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                i += 8;
            }
            let miss_01: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p0, p1, h2_01, &consts);
            let miss_23: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p2, p3, h2_23, &consts);
            let miss_45: uint64x2_t =
                Self::probe_half_pair_neon::<K_MODE>(mp0, mp1, h2_45, &consts);
            let miss_67: uint64x2_t =
                Self::probe_half_pair_neon::<K_MODE>(mp2, mp3, h2_67, &consts);
            cur_dst.write_unaligned(Self::pack_8_hits_neon(miss_01, miss_23, miss_45, miss_67));
            i += 8;
            while i + 4 <= len {
                let [r0, r1, r2, r3]: [uint64x2_t; 4] = Self::hash_pair_4_regs_cold(
                    items.get_unchecked(i),
                    items.get_unchecked(i + 1),
                    items.get_unchecked(i + 2),
                    items.get_unchecked(i + 3),
                );
                let q0: *const u8 = base_u8.add(
                    ((((vgetq_lane_u64(r0, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                let q1: *const u8 = base_u8.add(
                    ((((vgetq_lane_u64(r1, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                let q2: *const u8 = base_u8.add(
                    ((((vgetq_lane_u64(r2, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                let q3: *const u8 = base_u8.add(
                    ((((vgetq_lane_u64(r3, 0) as u128).wrapping_mul(units_u128)) >> 64) as usize)
                        << 5,
                );
                let m01: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(
                    q0,
                    q1,
                    vreinterpretq_u8_u64(vuzp2q_u64(r0, r1)),
                    &consts,
                );
                let m23: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(
                    q2,
                    q3,
                    vreinterpretq_u8_u64(vuzp2q_u64(r2, r3)),
                    &consts,
                );
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::pack_4_hits_neon(m01, m23));
                i += 4;
            }
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let ptr: *const u8 =
                    base_u8.add(((((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates an L2-resident 8-way interleaved register-only NEON membership batch for `8..=16`-byte keys using `K_MODE`-specialized probing.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= 16`, `items[0].len() in 8..=16`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_half_neon_short_l2<const K_MODE: u8, const EXACT_8: bool>(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let base_u8: *const u8 = base_ptr.cast::<u8>();
        let units_u128: u128 = units as u128;
        unsafe {
            let consts: [uint8x16_t; 6] = Self::half_probe_consts_neon::<K_MODE>(k);
            let spec_len: usize = if EXACT_8 {
                8
            } else {
                items.get_unchecked(0).len()
            };
            let spec_off: usize = if EXACT_8 { 0 } else { spec_len - 8 };
            let spec_seed: u64 = FNV_OFFSET ^ (spec_len as u64);
            let [(h1_0, h2_0), (h1_1, h2_1), (h1_2, h2_2), (h1_3, h2_3)]: [(u64, u64); 4] =
                hash_pair_4(
                    items.get_unchecked(0),
                    items.get_unchecked(1),
                    items.get_unchecked(2),
                    items.get_unchecked(3),
                );
            let mut h2_01: uint8x16_t =
                vreinterpretq_u8_u64(vsetq_lane_u64(h2_1, vdupq_n_u64(h2_0), 1));
            let mut h2_23: uint8x16_t =
                vreinterpretq_u8_u64(vsetq_lane_u64(h2_3, vdupq_n_u64(h2_2), 1));
            let mut p0: *const u8 =
                base_u8.add(((((h1_0 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
            let mut p1: *const u8 =
                base_u8.add(((((h1_1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
            let mut p2: *const u8 =
                base_u8.add(((((h1_2 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
            let mut p3: *const u8 =
                base_u8.add(((((h1_3 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
            let [(h1_4, h2_4), (h1_5, h2_5), (h1_6, h2_6), (h1_7, h2_7)]: [(u64, u64); 4] =
                hash_pair_4(
                    items.get_unchecked(4),
                    items.get_unchecked(5),
                    items.get_unchecked(6),
                    items.get_unchecked(7),
                );
            let mut h2_45: uint8x16_t =
                vreinterpretq_u8_u64(vsetq_lane_u64(h2_5, vdupq_n_u64(h2_4), 1));
            let mut h2_67: uint8x16_t =
                vreinterpretq_u8_u64(vsetq_lane_u64(h2_7, vdupq_n_u64(h2_6), 1));
            let mut mp0: *const u8 =
                base_u8.add(((((h1_4 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
            let mut mp1: *const u8 =
                base_u8.add(((((h1_5 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
            let mut mp2: *const u8 =
                base_u8.add(((((h1_6 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
            let mut mp3: *const u8 =
                base_u8.add(((((h1_7 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
            let mut i: usize = 0;
            let mut cur_items: *const &[u8] = items.as_ptr().add(8);
            let mut cur_dst: *mut u64 = dst.cast::<u64>();
            while i + 16 <= len {
                let s0_slice: &[u8] = *cur_items;
                let s1_slice: &[u8] = *cur_items.add(1);
                let s2_slice: &[u8] = *cur_items.add(2);
                let s3_slice: &[u8] = *cur_items.add(3);
                let s4_slice: &[u8] = *cur_items.add(4);
                let s5_slice: &[u8] = *cur_items.add(5);
                let s6_slice: &[u8] = *cur_items.add(6);
                let s7_slice: &[u8] = *cur_items.add(7);
                if ((s0_slice.len() ^ spec_len)
                    | (s1_slice.len() ^ spec_len)
                    | (s2_slice.len() ^ spec_len)
                    | (s3_slice.len() ^ spec_len)
                    | (s4_slice.len() ^ spec_len)
                    | (s5_slice.len() ^ spec_len)
                    | (s6_slice.len() ^ spec_len)
                    | (s7_slice.len() ^ spec_len))
                    != 0
                {
                    break;
                }
                let miss_01: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p0, p1, h2_01, &consts);
                let miss_23: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p2, p3, h2_23, &consts);
                let kp0: *const u8 = s0_slice.as_ptr();
                let kp1: *const u8 = s1_slice.as_ptr();
                let kp2: *const u8 = s2_slice.as_ptr();
                let kp3: *const u8 = s3_slice.as_ptr();
                let w0a: u64 = u64::from_le(kp0.cast::<u64>().read_unaligned());
                let w1a: u64 = u64::from_le(kp1.cast::<u64>().read_unaligned());
                let w2a: u64 = u64::from_le(kp2.cast::<u64>().read_unaligned());
                let w3a: u64 = u64::from_le(kp3.cast::<u64>().read_unaligned());
                let (w0b, w1b, w2b, w3b): (u64, u64, u64, u64) = if EXACT_8 {
                    (w0a, w1a, w2a, w3a)
                } else {
                    (
                        u64::from_le(kp0.add(spec_off).cast::<u64>().read_unaligned()),
                        u64::from_le(kp1.add(spec_off).cast::<u64>().read_unaligned()),
                        u64::from_le(kp2.add(spec_off).cast::<u64>().read_unaligned()),
                        u64::from_le(kp3.add(spec_off).cast::<u64>().read_unaligned()),
                    )
                };
                let r0: u128 = ((w0a ^ MIX_M2) as u128).wrapping_mul((w0b ^ spec_seed) as u128);
                let r1: u128 = ((w1a ^ MIX_M2) as u128).wrapping_mul((w1b ^ spec_seed) as u128);
                let r2: u128 = ((w2a ^ MIX_M2) as u128).wrapping_mul((w2b ^ spec_seed) as u128);
                let r3: u128 = ((w3a ^ MIX_M2) as u128).wrapping_mul((w3b ^ spec_seed) as u128);
                let lo0: u64 = r0 as u64;
                let hi0: u64 = (r0 >> 64) as u64;
                let lo1: u64 = r1 as u64;
                let hi1: u64 = (r1 >> 64) as u64;
                let lo2: u64 = r2 as u64;
                let hi2: u64 = (r2 >> 64) as u64;
                let lo3: u64 = r3 as u64;
                let hi3: u64 = (r3 >> 64) as u64;
                let nh1_0: u64 = lo0 ^ hi0;
                let nh2_0: u64 = hi0 ^ lo0.rotate_left(32);
                let nh1_1: u64 = lo1 ^ hi1;
                let nh2_1: u64 = hi1 ^ lo1.rotate_left(32);
                let nh1_2: u64 = lo2 ^ hi2;
                let nh2_2: u64 = hi2 ^ lo2.rotate_left(32);
                let nh1_3: u64 = lo3 ^ hi3;
                let nh2_3: u64 = hi3 ^ lo3.rotate_left(32);
                h2_01 = vreinterpretq_u8_u64(vsetq_lane_u64(nh2_1, vdupq_n_u64(nh2_0), 1));
                h2_23 = vreinterpretq_u8_u64(vsetq_lane_u64(nh2_3, vdupq_n_u64(nh2_2), 1));
                p0 =
                    base_u8.add(((((nh1_0 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                p1 =
                    base_u8.add(((((nh1_1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                p2 =
                    base_u8.add(((((nh1_2 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                p3 =
                    base_u8.add(((((nh1_3 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let mmiss_01: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(mp0, mp1, h2_45, &consts);
                let mmiss_23: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(mp2, mp3, h2_67, &consts);
                cur_dst
                    .write_unaligned(Self::pack_8_hits_neon(miss_01, miss_23, mmiss_01, mmiss_23));
                let kp4: *const u8 = (*cur_items.add(4)).as_ptr();
                let kp5: *const u8 = (*cur_items.add(5)).as_ptr();
                let kp6: *const u8 = (*cur_items.add(6)).as_ptr();
                let kp7: *const u8 = (*cur_items.add(7)).as_ptr();
                cur_items = cur_items.add(8);
                cur_dst = cur_dst.add(1);
                let w4a: u64 = u64::from_le(kp4.cast::<u64>().read_unaligned());
                let w5a: u64 = u64::from_le(kp5.cast::<u64>().read_unaligned());
                let w6a: u64 = u64::from_le(kp6.cast::<u64>().read_unaligned());
                let w7a: u64 = u64::from_le(kp7.cast::<u64>().read_unaligned());
                let (w4b, w5b, w6b, w7b): (u64, u64, u64, u64) = if EXACT_8 {
                    (w4a, w5a, w6a, w7a)
                } else {
                    (
                        u64::from_le(kp4.add(spec_off).cast::<u64>().read_unaligned()),
                        u64::from_le(kp5.add(spec_off).cast::<u64>().read_unaligned()),
                        u64::from_le(kp6.add(spec_off).cast::<u64>().read_unaligned()),
                        u64::from_le(kp7.add(spec_off).cast::<u64>().read_unaligned()),
                    )
                };
                let r4: u128 = ((w4a ^ MIX_M2) as u128).wrapping_mul((w4b ^ spec_seed) as u128);
                let r5: u128 = ((w5a ^ MIX_M2) as u128).wrapping_mul((w5b ^ spec_seed) as u128);
                let r6: u128 = ((w6a ^ MIX_M2) as u128).wrapping_mul((w6b ^ spec_seed) as u128);
                let r7: u128 = ((w7a ^ MIX_M2) as u128).wrapping_mul((w7b ^ spec_seed) as u128);
                let lo4: u64 = r4 as u64;
                let hi4: u64 = (r4 >> 64) as u64;
                let lo5: u64 = r5 as u64;
                let hi5: u64 = (r5 >> 64) as u64;
                let lo6: u64 = r6 as u64;
                let hi6: u64 = (r6 >> 64) as u64;
                let lo7: u64 = r7 as u64;
                let hi7: u64 = (r7 >> 64) as u64;
                let mh1_0: u64 = lo4 ^ hi4;
                let mh2_0: u64 = hi4 ^ lo4.rotate_left(32);
                let mh1_1: u64 = lo5 ^ hi5;
                let mh2_1: u64 = hi5 ^ lo5.rotate_left(32);
                let mh1_2: u64 = lo6 ^ hi6;
                let mh2_2: u64 = hi6 ^ lo6.rotate_left(32);
                let mh1_3: u64 = lo7 ^ hi7;
                let mh2_3: u64 = hi7 ^ lo7.rotate_left(32);
                h2_45 = vreinterpretq_u8_u64(vsetq_lane_u64(mh2_1, vdupq_n_u64(mh2_0), 1));
                h2_67 = vreinterpretq_u8_u64(vsetq_lane_u64(mh2_3, vdupq_n_u64(mh2_2), 1));
                mp0 =
                    base_u8.add(((((mh1_0 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                mp1 =
                    base_u8.add(((((mh1_1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                mp2 =
                    base_u8.add(((((mh1_2 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                mp3 =
                    base_u8.add(((((mh1_3 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                i += 8;
            }
            let miss_01: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p0, p1, h2_01, &consts);
            let miss_23: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p2, p3, h2_23, &consts);
            let miss_45: uint64x2_t =
                Self::probe_half_pair_neon::<K_MODE>(mp0, mp1, h2_45, &consts);
            let miss_67: uint64x2_t =
                Self::probe_half_pair_neon::<K_MODE>(mp2, mp3, h2_67, &consts);
            cur_dst.write_unaligned(Self::pack_8_hits_neon(miss_01, miss_23, miss_45, miss_67));
            i += 8;
            while i + 4 <= len {
                let [(h1_0, h2_0), (h1_1, h2_1), (h1_2, h2_2), (h1_3, h2_3)]: [(u64, u64); 4] =
                    hash_pair_4(
                        items.get_unchecked(i),
                        items.get_unchecked(i + 1),
                        items.get_unchecked(i + 2),
                        items.get_unchecked(i + 3),
                    );
                let q0: *const u8 =
                    base_u8.add(((((h1_0 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let q1: *const u8 =
                    base_u8.add(((((h1_1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let q2: *const u8 =
                    base_u8.add(((((h1_2 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let q3: *const u8 =
                    base_u8.add(((((h1_3 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let m01: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(
                    q0,
                    q1,
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_1, vdupq_n_u64(h2_0), 1)),
                    &consts,
                );
                let m23: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(
                    q2,
                    q3,
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_3, vdupq_n_u64(h2_2), 1)),
                    &consts,
                );
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::pack_4_hits_neon(m01, m23));
                i += 4;
            }
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let ptr: *const u8 =
                    base_u8.add(((((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
                i += 1;
            }
        }
    }

    /// Computes four ARMv8 `aes` hash pairs from four contiguous fixed-length `N`-byte keys (`17 <= N <= 32`) with low NEON register pressure.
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
    #[inline(always)]
    unsafe fn hash_fixed_4_neon<const N: usize>(
        kp0: *const u8,
        spec_rk: uint8x16_t,
        key1: uint8x16_t,
    ) -> [uint64x2_t; 4] {
        let tail_off: usize = N - 16;
        // SAFETY: Caller guarantees `4 * N` readable bytes starting at `kp0` and `17 <= N <= 32`.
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

    /// Evaluates a contiguous fixed-length `17..=32`-byte membership batch with interleaved 4-probe + 4-hash ARMv8 `aes` + NEON and single 64-bit stores.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[[u8; N]]` - Contiguous fixed-length key array (`N in 17..=32`, `len >= 16`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_fixed_neon_aes_l2<const N: usize, const K_MODE: u8>(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items: &[[u8; N]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let base_u8: *const u8 = base_ptr.cast::<u8>();
        let units_u128: u128 = units as u128;
        let items_base: *const u8 = items.as_ptr().cast::<u8>();
        unsafe {
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let consts: [uint8x16_t; 6] = Self::half_probe_consts_neon::<K_MODE>(k);
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(N as u64, zero64, 0)));
            let init_lo: [uint64x2_t; 4] = Self::hash_fixed_4_neon::<N>(items_base, spec_rk, key1);
            let mut h2_01: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init_lo[0], init_lo[1]));
            let mut h2_23: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init_lo[2], init_lo[3]));
            let mut p0: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_lo[0], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p1: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_lo[1], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p2: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_lo[2], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p3: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_lo[3], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let init_hi: [uint64x2_t; 4] =
                Self::hash_fixed_4_neon::<N>(items_base.add(4 * N), spec_rk, key1);
            let mut h2_45: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init_hi[0], init_hi[1]));
            let mut h2_67: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init_hi[2], init_hi[3]));
            let mut p4: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_hi[0], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p5: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_hi[1], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p6: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_hi[2], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p7: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_hi[3], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut i: usize = 0;
            let mut cur_kp: *const u8 = items_base.add(8 * N);
            let mut cur_dst: *mut u64 = dst.cast::<u64>();
            while i + 16 <= len {
                let miss_01: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p0, p1, h2_01, &consts);
                let miss_23: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p2, p3, h2_23, &consts);
                let nxt_lo: [uint64x2_t; 4] = Self::hash_fixed_4_neon::<N>(cur_kp, spec_rk, key1);
                h2_01 = vreinterpretq_u8_u64(vuzp2q_u64(nxt_lo[0], nxt_lo[1]));
                h2_23 = vreinterpretq_u8_u64(vuzp2q_u64(nxt_lo[2], nxt_lo[3]));
                p0 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_lo[0], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p1 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_lo[1], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p2 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_lo[2], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p3 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_lo[3], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                let miss_45: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p4, p5, h2_45, &consts);
                let miss_67: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p6, p7, h2_67, &consts);
                cur_dst.write_unaligned(Self::pack_8_hits_neon(miss_01, miss_23, miss_45, miss_67));
                let nxt_hi: [uint64x2_t; 4] =
                    Self::hash_fixed_4_neon::<N>(cur_kp.add(4 * N), spec_rk, key1);
                cur_kp = cur_kp.add(8 * N);
                cur_dst = cur_dst.add(1);
                h2_45 = vreinterpretq_u8_u64(vuzp2q_u64(nxt_hi[0], nxt_hi[1]));
                h2_67 = vreinterpretq_u8_u64(vuzp2q_u64(nxt_hi[2], nxt_hi[3]));
                p4 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_hi[0], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p5 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_hi[1], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p6 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_hi[2], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p7 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_hi[3], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                i += 8;
            }
            let miss_01: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p0, p1, h2_01, &consts);
            let miss_23: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p2, p3, h2_23, &consts);
            let miss_45: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p4, p5, h2_45, &consts);
            let miss_67: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p6, p7, h2_67, &consts);
            cur_dst.write_unaligned(Self::pack_8_hits_neon(miss_01, miss_23, miss_45, miss_67));
            i += 8;
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let ptr: *const u8 =
                    base_u8.add(((((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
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
            if units <= 16_384 {
                let first_len: usize = items.get_unchecked(0).len();
                if first_len.wrapping_sub(17) < 16 {
                    if k == 8 {
                        Self::contains_batch_half_neon_aes_l2::<8>(base_ptr, units, k, items, dst);
                    } else if k == 7 {
                        Self::contains_batch_half_neon_aes_l2::<7>(base_ptr, units, k, items, dst);
                    } else {
                        Self::contains_batch_half_neon_aes_l2::<0>(base_ptr, units, k, items, dst);
                    }
                    return;
                }
                if first_len == 8 {
                    if k == 8 {
                        Self::contains_batch_half_neon_short_l2::<8, true>(
                            base_ptr, units, k, items, dst,
                        );
                    } else if k == 7 {
                        Self::contains_batch_half_neon_short_l2::<7, true>(
                            base_ptr, units, k, items, dst,
                        );
                    } else {
                        Self::contains_batch_half_neon_short_l2::<0, true>(
                            base_ptr, units, k, items, dst,
                        );
                    }
                    return;
                }
                if first_len.wrapping_sub(9) < 8 {
                    if k == 8 {
                        Self::contains_batch_half_neon_short_l2::<8, false>(
                            base_ptr, units, k, items, dst,
                        );
                    } else if k == 7 {
                        Self::contains_batch_half_neon_short_l2::<7, false>(
                            base_ptr, units, k, items, dst,
                        );
                    } else {
                        Self::contains_batch_half_neon_short_l2::<0, false>(
                            base_ptr, units, k, items, dst,
                        );
                    }
                    return;
                }
            }
            let consts: [uint8x16_t; 6] = Self::half_probe_consts_neon::<0>(k);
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
                let h2_01: uint8x16_t =
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_1, vdupq_n_u64(h2_0), 1));
                let h2_23: uint8x16_t =
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_3, vdupq_n_u64(h2_2), 1));
                let miss_01: uint64x2_t = Self::probe_half_pair_neon::<0>(
                    rp0.cast::<u8>(),
                    rp1.cast::<u8>(),
                    h2_01,
                    &consts,
                );
                let miss_23: uint64x2_t = Self::probe_half_pair_neon::<0>(
                    rp2.cast::<u8>(),
                    rp3.cast::<u8>(),
                    h2_23,
                    &consts,
                );
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::pack_4_hits_neon(miss_01, miss_23));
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
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t = Self::probe_half_pair_neon::<0>(
                    ptr.cast::<u8>(),
                    ptr.cast::<u8>(),
                    h2_v,
                    &consts,
                );
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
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
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t = Self::probe_half_pair_neon::<0>(
                    ptr.cast::<u8>(),
                    ptr.cast::<u8>(),
                    h2_v,
                    &consts,
                );
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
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
            let mask_hi: __m256i = _mm256_set1_epi32(0x18);
            let mask_lo: __m256i = _mm256_set1_epi32(7);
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
                        .get_unchecked(((h2_0 >> 3) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let o1: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2_1 >> 3) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let o2: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2_2 >> 3) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let o3: __m256i = _mm256_loadu_si256(
                    k_table
                        .get_unchecked(((h2_3 >> 3) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let v0: __m256i = _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(h2_0 as i64));
                let v1: __m256i = _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(h2_1 as i64));
                let v2: __m256i = _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(h2_2 as i64));
                let v3: __m256i = _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(h2_3 as i64));
                let m0: __m256i = _mm256_sllv_epi32(
                    o0,
                    _mm256_or_si256(
                        _mm256_and_si256(_mm256_srli_epi32(v0, 3), mask_hi),
                        _mm256_and_si256(v0, mask_lo),
                    ),
                );
                let m1: __m256i = _mm256_sllv_epi32(
                    o1,
                    _mm256_or_si256(
                        _mm256_and_si256(_mm256_srli_epi32(v1, 3), mask_hi),
                        _mm256_and_si256(v1, mask_lo),
                    ),
                );
                let m2: __m256i = _mm256_sllv_epi32(
                    o2,
                    _mm256_or_si256(
                        _mm256_and_si256(_mm256_srli_epi32(v2, 3), mask_hi),
                        _mm256_and_si256(v2, mask_lo),
                    ),
                );
                let m3: __m256i = _mm256_sllv_epi32(
                    o3,
                    _mm256_or_si256(
                        _mm256_and_si256(_mm256_srli_epi32(v3, 3), mask_hi),
                        _mm256_and_si256(v3, mask_lo),
                    ),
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
                        .get_unchecked(((h2 >> 3) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let v: __m256i = _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(h2 as i64));
                let mask: __m256i = _mm256_sllv_epi32(
                    ones,
                    _mm256_or_si256(
                        _mm256_and_si256(_mm256_srli_epi32(v, 3), mask_hi),
                        _mm256_and_si256(v, mask_lo),
                    ),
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
                        .get_unchecked(((h2 >> 3) as usize) & 7)
                        .as_ptr()
                        .cast::<__m256i>(),
                );
                let v: __m256i = _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(h2 as i64));
                let mask: __m256i = _mm256_sllv_epi32(
                    ones,
                    _mm256_or_si256(
                        _mm256_and_si256(_mm256_srli_epi32(v, 3), mask_hi),
                        _mm256_and_si256(v, mask_lo),
                    ),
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
                    let vone_u8: uint8x16_t = vdupq_n_u8(1);
                    let consts: [uint8x16_t; 6] = Self::half_probe_consts_neon::<0>(k);
                    while i + 4 <= main_end {
                        let s0: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                        let (p0, h2_0): (*const u32, u64) = ring[s0];
                        let (p1, h2_1): (*const u32, u64) = ring[s0 + 1];
                        let (p2, h2_2): (*const u32, u64) = ring[s0 + 2];
                        let (p3, h2_3): (*const u32, u64) = ring[s0 + 3];
                        let h2_01: uint8x16_t =
                            vreinterpretq_u8_u64(vld1q_u64([h2_0, h2_1].as_ptr()));
                        let h2_23: uint8x16_t =
                            vreinterpretq_u8_u64(vld1q_u64([h2_2, h2_3].as_ptr()));
                        let miss_01: uint64x2_t = Self::probe_half_pair_neon::<0>(
                            p0.cast::<u8>(),
                            p1.cast::<u8>(),
                            h2_01,
                            &consts,
                        );
                        let miss_23: uint64x2_t = Self::probe_half_pair_neon::<0>(
                            p2.cast::<u8>(),
                            p3.cast::<u8>(),
                            h2_23,
                            &consts,
                        );
                        dst.add(i)
                            .cast::<u32>()
                            .write_unaligned(Self::pack_4_hits_neon(miss_01, miss_23));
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
                            ((((nh1_0 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        );
                        let np1: *const u32 = base_ptr.add(
                            ((((nh1_1 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        );
                        let np2: *const u32 = base_ptr.add(
                            ((((nh1_2 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
                        );
                        let np3: *const u32 = base_ptr.add(
                            ((((nh1_3 as u128).wrapping_mul(units as u128)) >> 64) as usize) << 3,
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
                    while i < main_end {
                        let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                        let (ptr, h2): (*const u32, u64) = ring[s];
                        let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                        let miss: uint64x2_t = Self::probe_half_pair_neon::<0>(
                            ptr.cast::<u8>(),
                            ptr.cast::<u8>(),
                            h2_v,
                            &consts,
                        );
                        dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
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
                        let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                        let miss: uint64x2_t = Self::probe_half_pair_neon::<0>(
                            ptr.cast::<u8>(),
                            ptr.cast::<u8>(),
                            h2_v,
                            &consts,
                        );
                        dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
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

    /// Computes four x86_64 AES-NI hash pairs in raw `__m128i` registers from four contiguous fixed-length `N`-byte keys (`17 <= N <= 32`).
    ///
    /// Pre-XORs every input state before `_mm_aesenc_si128(state, zero)` so output is bit-for-bit identical to ARMv8 `vaeseq_u8` + `vaesmcq_u8`.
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
        // SAFETY: Caller guarantees `4 * N` readable bytes starting at `kp0` and `17 <= N <= 32`.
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

    /// Probes two 256-bit half-blocks in lockstep on x86_64 AVX2 from one packed `[h2_0, h2_1]` register and returns 2 packed little-endian `bool` bytes.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Pointer to the first 32-byte half-block.
    /// - `*const u32` - Pointer to the second 32-byte half-block.
    /// - `__m128i` - Packed `[h2_0 (lo 64), h2_1 (hi 64)]` secondary hash register.
    /// - `(__m256i, __m256i, __m256i)` - Preloaded `(mask_hi = 0x18, mask_lo = 7, ones_all = 1)` AVX2 constants.
    /// - `&[[u32; 8]; 8]` - Active-lane one-mask table for `k < 8`.
    ///
    /// # Returns
    ///
    /// - `u16` - Two packed `0`/`1` membership bytes (`hit0 | (hit1 << 8)`).
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2,sse4.1")]
    #[inline]
    unsafe fn probe_half_pair_avx2<const ALL_8: bool>(
        p0: *const u32,
        p1: *const u32,
        h2_01: __m128i,
        consts: (__m256i, __m256i, __m256i),
        k_table: &[[u32; 8]; 8],
    ) -> u16 {
        let (mask_hi, mask_lo, ones_all): (__m256i, __m256i, __m256i) = consts;
        unsafe {
            let h2_hi: __m128i = _mm_srli_si128::<8>(h2_01);
            let (o0, o1): (__m256i, __m256i) = if ALL_8 {
                (ones_all, ones_all)
            } else {
                let r0: usize = ((_mm_cvtsi128_si64(h2_01) as u64 >> 3) as usize) & 7;
                let r1: usize = ((_mm_cvtsi128_si64(h2_hi) as u64 >> 3) as usize) & 7;
                (
                    _mm256_loadu_si256(k_table.get_unchecked(r0).as_ptr().cast::<__m256i>()),
                    _mm256_loadu_si256(k_table.get_unchecked(r1).as_ptr().cast::<__m256i>()),
                )
            };
            let v0: __m256i = _mm256_cvtepu8_epi32(h2_01);
            let v1: __m256i = _mm256_cvtepu8_epi32(h2_hi);
            let m0: __m256i = _mm256_sllv_epi32(
                o0,
                _mm256_or_si256(
                    _mm256_and_si256(_mm256_srli_epi32(v0, 3), mask_hi),
                    _mm256_and_si256(v0, mask_lo),
                ),
            );
            let m1: __m256i = _mm256_sllv_epi32(
                o1,
                _mm256_or_si256(
                    _mm256_and_si256(_mm256_srli_epi32(v1, 3), mask_hi),
                    _mm256_and_si256(v1, mask_lo),
                ),
            );
            let hit0: u16 =
                u16::from(_mm256_testc_si256(_mm256_loadu_si256(p0.cast::<__m256i>()), m0) != 0);
            let hit1: u16 =
                u16::from(_mm256_testc_si256(_mm256_loadu_si256(p1.cast::<__m256i>()), m1) != 0);
            hit0 | (hit1 << 8)
        }
    }

    /// Evaluates a contiguous fixed-length `17..=32`-byte membership batch on x86_64 release builds using 2-block-per-probe AES-NI + AVX2 with an L2 register-only 8-way pipeline.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `&[[u8; N]]` - Contiguous fixed-length key array (`N in 17..=32`, `len >= BLOOM_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2,aes,sse4.1")]
    unsafe fn contains_batch_fixed_x86_aes_avx2<const N: usize, const ALL_8: bool>(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items: &[[u8; N]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let items_base: *const u8 = items.as_ptr().cast::<u8>();
        let units_u128: u128 = units as u128;
        unsafe {
            let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
            let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
            let spec_rk: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(N as i64));
            let consts: (__m256i, __m256i, __m256i) = (
                _mm256_set1_epi32(0x18),
                _mm256_set1_epi32(7),
                _mm256_set1_epi32(1),
            );
            let k_table: &[[u32; 8]; 8] = ACTIVE_ONE_8.get_unchecked((k - 1) as usize);
            if units <= 16_384 {
                let init_lo: [__m128i; 4] =
                    Self::hash_fixed_4_regs_x86_aes::<N>(items_base, spec_rk, key1);
                let mut h2_01: __m128i = _mm_unpackhi_epi64(init_lo[0], init_lo[1]);
                let mut h2_23: __m128i = _mm_unpackhi_epi64(init_lo[2], init_lo[3]);
                let mut p0: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(init_lo[0]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let mut p1: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(init_lo[1]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let mut p2: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(init_lo[2]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let mut p3: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(init_lo[3]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let init_hi: [__m128i; 4] =
                    Self::hash_fixed_4_regs_x86_aes::<N>(items_base.add(4 * N), spec_rk, key1);
                let mut h2_45: __m128i = _mm_unpackhi_epi64(init_hi[0], init_hi[1]);
                let mut h2_67: __m128i = _mm_unpackhi_epi64(init_hi[2], init_hi[3]);
                let mut p4: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(init_hi[0]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let mut p5: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(init_hi[1]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let mut p6: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(init_hi[2]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let mut p7: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(init_hi[3]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let mut i: usize = 0;
                let mut cur_kp: *const u8 = items_base.add(8 * N);
                let mut cur_dst: *mut u64 = dst.cast::<u64>();
                while i + 16 <= len {
                    let h01: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                        p0, p1, h2_01, consts, k_table,
                    ));
                    let h23: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                        p2, p3, h2_23, consts, k_table,
                    ));
                    let nxt_lo: [__m128i; 4] =
                        Self::hash_fixed_4_regs_x86_aes::<N>(cur_kp, spec_rk, key1);
                    h2_01 = _mm_unpackhi_epi64(nxt_lo[0], nxt_lo[1]);
                    h2_23 = _mm_unpackhi_epi64(nxt_lo[2], nxt_lo[3]);
                    p0 = base_ptr.add(
                        ((((_mm_cvtsi128_si64(nxt_lo[0]) as u64 as u128).wrapping_mul(units_u128))
                            >> 64) as usize)
                            << 3,
                    );
                    p1 = base_ptr.add(
                        ((((_mm_cvtsi128_si64(nxt_lo[1]) as u64 as u128).wrapping_mul(units_u128))
                            >> 64) as usize)
                            << 3,
                    );
                    p2 = base_ptr.add(
                        ((((_mm_cvtsi128_si64(nxt_lo[2]) as u64 as u128).wrapping_mul(units_u128))
                            >> 64) as usize)
                            << 3,
                    );
                    p3 = base_ptr.add(
                        ((((_mm_cvtsi128_si64(nxt_lo[3]) as u64 as u128).wrapping_mul(units_u128))
                            >> 64) as usize)
                            << 3,
                    );
                    let h45: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                        p4, p5, h2_45, consts, k_table,
                    ));
                    let h67: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                        p6, p7, h2_67, consts, k_table,
                    ));
                    cur_dst.write_unaligned(h01 | (h23 << 16) | (h45 << 32) | (h67 << 48));
                    let nxt_hi: [__m128i; 4] =
                        Self::hash_fixed_4_regs_x86_aes::<N>(cur_kp.add(4 * N), spec_rk, key1);
                    cur_kp = cur_kp.add(8 * N);
                    cur_dst = cur_dst.add(1);
                    h2_45 = _mm_unpackhi_epi64(nxt_hi[0], nxt_hi[1]);
                    h2_67 = _mm_unpackhi_epi64(nxt_hi[2], nxt_hi[3]);
                    p4 = base_ptr.add(
                        ((((_mm_cvtsi128_si64(nxt_hi[0]) as u64 as u128).wrapping_mul(units_u128))
                            >> 64) as usize)
                            << 3,
                    );
                    p5 = base_ptr.add(
                        ((((_mm_cvtsi128_si64(nxt_hi[1]) as u64 as u128).wrapping_mul(units_u128))
                            >> 64) as usize)
                            << 3,
                    );
                    p6 = base_ptr.add(
                        ((((_mm_cvtsi128_si64(nxt_hi[2]) as u64 as u128).wrapping_mul(units_u128))
                            >> 64) as usize)
                            << 3,
                    );
                    p7 = base_ptr.add(
                        ((((_mm_cvtsi128_si64(nxt_hi[3]) as u64 as u128).wrapping_mul(units_u128))
                            >> 64) as usize)
                            << 3,
                    );
                    i += 8;
                }
                let h01: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p0, p1, h2_01, consts, k_table,
                ));
                let h23: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p2, p3, h2_23, consts, k_table,
                ));
                let h45: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p4, p5, h2_45, consts, k_table,
                ));
                let h67: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p6, p7, h2_67, consts, k_table,
                ));
                cur_dst.write_unaligned(h01 | (h23 << 16) | (h45 << 32) | (h67 << 48));
                i += 8;
                while i < len {
                    let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                    let ptr: *const u32 = base_ptr
                        .add(((((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 3);
                    let pair: u16 = Self::probe_half_pair_avx2::<ALL_8>(
                        ptr,
                        ptr,
                        _mm_cvtsi64_si128(h2 as i64),
                        consts,
                        k_table,
                    );
                    dst.add(i).write((pair & 1) != 0);
                    i += 1;
                }
                return;
            }
            let mut ring: [(*const u32, u64); BLOOM_BATCH_PREFETCH] =
                [(base_ptr, 0); BLOOM_BATCH_PREFETCH];
            let mut init: usize = 0;
            while init < BLOOM_BATCH_PREFETCH {
                let regs: [__m128i; 4] =
                    Self::hash_fixed_4_regs_x86_aes::<N>(items_base.add(init * N), spec_rk, key1);
                let mut lane: usize = 0;
                while lane < 4 {
                    let h1: u64 = _mm_cvtsi128_si64(regs[lane]) as u64;
                    let h2: u64 = _mm_extract_epi64::<1>(regs[lane]) as u64;
                    let ptr: *const u32 = base_ptr
                        .add(((((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 3);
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
                let (p0, h2_0): (*const u32, u64) = ring[s0];
                let (p1, h2_1): (*const u32, u64) = ring[s0 + 1];
                let (p2, h2_2): (*const u32, u64) = ring[s0 + 2];
                let (p3, h2_3): (*const u32, u64) = ring[s0 + 3];
                let h2_01: __m128i = _mm_unpackhi_epi64(_mm_cvtsi64_si128(0), _mm_cvtsi64_si128(0));
                let _: __m128i = h2_01;
                let pair01: u32 = u32::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p0,
                    p1,
                    _mm_loadu_si128([h2_0, h2_1].as_ptr().cast::<__m128i>()),
                    consts,
                    k_table,
                ));
                let pair23: u32 = u32::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p2,
                    p3,
                    _mm_loadu_si128([h2_2, h2_3].as_ptr().cast::<__m128i>()),
                    consts,
                    k_table,
                ));
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(pair01 | (pair23 << 16));
                let next: usize = i + BLOOM_BATCH_PREFETCH;
                let regs: [__m128i; 4] =
                    Self::hash_fixed_4_regs_x86_aes::<N>(items_base.add(next * N), spec_rk, key1);
                let np0: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(regs[0]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 3,
                );
                let np1: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(regs[1]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 3,
                );
                let np2: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(regs[2]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 3,
                );
                let np3: *const u32 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(regs[3]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 3,
                );
                ring[s0] = (np0, _mm_extract_epi64::<1>(regs[0]) as u64);
                ring[s0 + 1] = (np1, _mm_extract_epi64::<1>(regs[1]) as u64);
                ring[s0 + 2] = (np2, _mm_extract_epi64::<1>(regs[2]) as u64);
                ring[s0 + 3] = (np3, _mm_extract_epi64::<1>(regs[3]) as u64);
                Self::prefetch_read(np0);
                Self::prefetch_read(np1);
                Self::prefetch_read(np2);
                Self::prefetch_read(np3);
                i += 4;
            }
            while i < main_end {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u32, u64) = ring[s];
                let pair: u16 = Self::probe_half_pair_avx2::<ALL_8>(
                    ptr,
                    ptr,
                    _mm_cvtsi64_si128(h2 as i64),
                    consts,
                    k_table,
                );
                dst.add(i).write((pair & 1) != 0);
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + BLOOM_BATCH_PREFETCH));
                let np: *const u32 =
                    base_ptr.add(((((nh1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 3);
                ring[s] = (np, nh2);
                Self::prefetch_read(np);
                i += 1;
            }
            while i < len {
                let s: usize = i & (BLOOM_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u32, u64) = ring[s];
                let pair: u16 = Self::probe_half_pair_avx2::<ALL_8>(
                    ptr,
                    ptr,
                    _mm_cvtsi64_si128(h2 as i64),
                    consts,
                    k_table,
                );
                dst.add(i).write((pair & 1) != 0);
                i += 1;
            }
        }
    }

    /// Tests membership for a contiguous batch of fixed-length `[u8; N]` keys into `out` with zero length branching.
    ///
    /// # Arguments
    ///
    /// - `&[[u8; N]]` - Contiguous slice of fixed-size keys to query.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    pub fn contains_batch_fixed_len<const N: usize>(&self, items: &[[u8; N]], out: &mut Vec<bool>) {
        let len: usize = items.len();
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            let k: u32 = self.hash_count();
            let units: usize = self.bit_len() >> 8;
            if k <= 8 && len >= 16 && (17..=32).contains(&N) && units <= 16_384 {
                out.clear();
                out.reserve(len);
                let Self { blocks, .. } = self;
                let base_ptr: *const u32 = blocks.as_ptr().cast::<u32>();
                let dst: *mut bool = out.as_mut_ptr();
                unsafe {
                    if k == 8 {
                        Self::contains_batch_fixed_neon_aes_l2::<N, 8>(
                            base_ptr, units, k, items, dst,
                        );
                    } else if k == 7 {
                        Self::contains_batch_fixed_neon_aes_l2::<N, 7>(
                            base_ptr, units, k, items, dst,
                        );
                    } else {
                        Self::contains_batch_fixed_neon_aes_l2::<N, 0>(
                            base_ptr, units, k, items, dst,
                        );
                    }
                    out.set_len(len);
                }
                return;
            }
        }
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        {
            let k: u32 = self.hash_count();
            let units: usize = self.bit_len() >> 8;
            if k <= 8 && len >= BLOOM_BATCH_PREFETCH && (17..=32).contains(&N) && has_x86_aes_avx2()
            {
                out.clear();
                out.reserve(len);
                let Self { blocks, .. } = self;
                let base_ptr: *const u32 = blocks.as_ptr().cast::<u32>();
                let dst: *mut bool = out.as_mut_ptr();
                unsafe {
                    if k == 8 {
                        Self::contains_batch_fixed_x86_aes_avx2::<N, true>(
                            base_ptr, units, k, items, dst,
                        );
                    } else {
                        Self::contains_batch_fixed_x86_aes_avx2::<N, false>(
                            base_ptr, units, k, items, dst,
                        );
                    }
                    out.set_len(len);
                }
                return;
            }
        }
        let mut refs: Vec<&[u8]> = Vec::with_capacity(len);
        for item in items {
            refs.push(item.as_slice());
        }
        self.contains_batch_into(&refs, out);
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
    #[inline(always)]
    unsafe fn hash_stride_4_neon(
        kp0: *const u8,
        stride: usize,
        spec_rk: uint8x16_t,
        key1: uint8x16_t,
    ) -> [uint64x2_t; 4] {
        let tail_off: usize = stride - 16;
        // SAFETY: Caller guarantees `4 * stride` readable bytes starting at `kp0` and `17 <= stride <= 32`.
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

    /// Evaluates a contiguous runtime-stride `17..=32`-byte membership batch with interleaved 4-probe + 4-hash ARMv8 `aes` + NEON and 64-bit stores.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `*const u8` - Pointer to the first byte of the contiguous uniform-stride key buffer.
    /// - `usize` - Runtime byte stride per key (`17..=32`).
    /// - `usize` - Number of keys (`>= 16`).
    /// - `*mut bool` - Destination buffer with capacity `>= len`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_stride_neon_aes_l2<const K_MODE: u8>(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items_base: *const u8,
        stride: usize,
        len: usize,
        dst: *mut bool,
    ) {
        let base_u8: *const u8 = base_ptr.cast::<u8>();
        let units_u128: u128 = units as u128;
        let stride4: usize = stride * 4;
        let stride8: usize = stride * 8;
        unsafe {
            let zero64: uint64x2_t = vdupq_n_u64(0);
            let consts: [uint8x16_t; 6] = Self::half_probe_consts_neon::<K_MODE>(k);
            let key0: uint64x2_t = vld1q_u64(AES_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_KEY1.as_ptr());
            let spec_rk: uint8x16_t =
                vreinterpretq_u8_u64(veorq_u64(key0, vsetq_lane_u64(stride as u64, zero64, 0)));
            let init_lo: [uint64x2_t; 4] =
                Self::hash_stride_4_neon(items_base, stride, spec_rk, key1);
            let mut h2_01: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init_lo[0], init_lo[1]));
            let mut h2_23: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init_lo[2], init_lo[3]));
            let mut p0: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_lo[0], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p1: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_lo[1], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p2: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_lo[2], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p3: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_lo[3], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let init_hi: [uint64x2_t; 4] =
                Self::hash_stride_4_neon(items_base.add(stride4), stride, spec_rk, key1);
            let mut h2_45: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init_hi[0], init_hi[1]));
            let mut h2_67: uint8x16_t = vreinterpretq_u8_u64(vuzp2q_u64(init_hi[2], init_hi[3]));
            let mut p4: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_hi[0], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p5: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_hi[1], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p6: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_hi[2], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut p7: *const u8 = base_u8.add(
                ((((vgetq_lane_u64(init_hi[3], 0) as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 5,
            );
            let mut i: usize = 0;
            let mut cur_kp: *const u8 = items_base.add(stride8);
            let mut cur_dst: *mut u64 = dst.cast::<u64>();
            while i + 16 <= len {
                let miss_01: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p0, p1, h2_01, &consts);
                let miss_23: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p2, p3, h2_23, &consts);
                let nxt_lo: [uint64x2_t; 4] =
                    Self::hash_stride_4_neon(cur_kp, stride, spec_rk, key1);
                h2_01 = vreinterpretq_u8_u64(vuzp2q_u64(nxt_lo[0], nxt_lo[1]));
                h2_23 = vreinterpretq_u8_u64(vuzp2q_u64(nxt_lo[2], nxt_lo[3]));
                p0 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_lo[0], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p1 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_lo[1], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p2 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_lo[2], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p3 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_lo[3], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                let miss_45: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p4, p5, h2_45, &consts);
                let miss_67: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(p6, p7, h2_67, &consts);
                cur_dst.write_unaligned(Self::pack_8_hits_neon(miss_01, miss_23, miss_45, miss_67));
                let nxt_hi: [uint64x2_t; 4] =
                    Self::hash_stride_4_neon(cur_kp.add(stride4), stride, spec_rk, key1);
                cur_kp = cur_kp.add(stride8);
                cur_dst = cur_dst.add(1);
                h2_45 = vreinterpretq_u8_u64(vuzp2q_u64(nxt_hi[0], nxt_hi[1]));
                h2_67 = vreinterpretq_u8_u64(vuzp2q_u64(nxt_hi[2], nxt_hi[3]));
                p4 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_hi[0], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p5 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_hi[1], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p6 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_hi[2], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                p7 = base_u8.add(
                    ((((vgetq_lane_u64(nxt_hi[3], 0) as u128).wrapping_mul(units_u128)) >> 64)
                        as usize)
                        << 5,
                );
                i += 8;
            }
            let miss_01: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p0, p1, h2_01, &consts);
            let miss_23: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p2, p3, h2_23, &consts);
            let miss_45: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p4, p5, h2_45, &consts);
            let miss_67: uint64x2_t = Self::probe_half_pair_neon::<K_MODE>(p6, p7, h2_67, &consts);
            cur_dst.write_unaligned(Self::pack_8_hits_neon(miss_01, miss_23, miss_45, miss_67));
            i += 8;
            while i < len {
                let item: &[u8] = slice::from_raw_parts(items_base.add(i * stride), stride);
                let (h1, h2): (u64, u64) = hash_pair(item);
                let ptr: *const u8 =
                    base_u8.add(((((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 5);
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t =
                    Self::probe_half_pair_neon::<K_MODE>(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
                i += 1;
            }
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

    /// Evaluates a contiguous runtime-stride `17..=32`-byte membership batch on x86_64 release builds using 8-way register-pipelined AES-NI + AVX2.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to the Bloom block words.
    /// - `usize` - Total 256-bit half-block count (`bit_len >> 8`).
    /// - `u32` - Configured hash count (`1..=8`).
    /// - `*const u8` - Pointer to the first byte of the contiguous uniform-stride key buffer.
    /// - `usize` - Runtime byte stride per key (`17..=32`).
    /// - `usize` - Number of keys (`>= 16`).
    /// - `*mut bool` - Destination buffer with capacity `>= len`.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2,aes,sse4.1")]
    unsafe fn contains_batch_stride_x86_aes_avx2_l2<const ALL_8: bool>(
        base_ptr: *const u32,
        units: usize,
        k: u32,
        items_base: *const u8,
        stride: usize,
        len: usize,
        dst: *mut bool,
    ) {
        let units_u128: u128 = units as u128;
        let stride4: usize = stride * 4;
        let stride8: usize = stride * 8;
        unsafe {
            let key0: __m128i = _mm_loadu_si128(AES_KEY0.as_ptr().cast::<__m128i>());
            let key1: __m128i = _mm_loadu_si128(AES_KEY1.as_ptr().cast::<__m128i>());
            let spec_rk: __m128i = _mm_xor_si128(key0, _mm_cvtsi64_si128(stride as i64));
            let consts: (__m256i, __m256i, __m256i) = (
                _mm256_set1_epi32(0x18),
                _mm256_set1_epi32(7),
                _mm256_set1_epi32(1),
            );
            let k_table: &[[u32; 8]; 8] = ACTIVE_ONE_8.get_unchecked((k - 1) as usize);
            let init_lo: [__m128i; 4] =
                Self::hash_stride_4_regs_x86_aes(items_base, stride, spec_rk, key1);
            let mut h2_01: __m128i = _mm_unpackhi_epi64(init_lo[0], init_lo[1]);
            let mut h2_23: __m128i = _mm_unpackhi_epi64(init_lo[2], init_lo[3]);
            let mut p0: *const u32 = base_ptr.add(
                ((((_mm_cvtsi128_si64(init_lo[0]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 3,
            );
            let mut p1: *const u32 = base_ptr.add(
                ((((_mm_cvtsi128_si64(init_lo[1]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 3,
            );
            let mut p2: *const u32 = base_ptr.add(
                ((((_mm_cvtsi128_si64(init_lo[2]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 3,
            );
            let mut p3: *const u32 = base_ptr.add(
                ((((_mm_cvtsi128_si64(init_lo[3]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 3,
            );
            let init_hi: [__m128i; 4] =
                Self::hash_stride_4_regs_x86_aes(items_base.add(stride4), stride, spec_rk, key1);
            let mut h2_45: __m128i = _mm_unpackhi_epi64(init_hi[0], init_hi[1]);
            let mut h2_67: __m128i = _mm_unpackhi_epi64(init_hi[2], init_hi[3]);
            let mut p4: *const u32 = base_ptr.add(
                ((((_mm_cvtsi128_si64(init_hi[0]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 3,
            );
            let mut p5: *const u32 = base_ptr.add(
                ((((_mm_cvtsi128_si64(init_hi[1]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 3,
            );
            let mut p6: *const u32 = base_ptr.add(
                ((((_mm_cvtsi128_si64(init_hi[2]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 3,
            );
            let mut p7: *const u32 = base_ptr.add(
                ((((_mm_cvtsi128_si64(init_hi[3]) as u64 as u128).wrapping_mul(units_u128)) >> 64)
                    as usize)
                    << 3,
            );
            let mut i: usize = 0;
            let mut cur_kp: *const u8 = items_base.add(stride8);
            let mut cur_dst: *mut u64 = dst.cast::<u64>();
            while i + 16 <= len {
                let h01: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p0, p1, h2_01, consts, k_table,
                ));
                let h23: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p2, p3, h2_23, consts, k_table,
                ));
                let nxt_lo: [__m128i; 4] =
                    Self::hash_stride_4_regs_x86_aes(cur_kp, stride, spec_rk, key1);
                h2_01 = _mm_unpackhi_epi64(nxt_lo[0], nxt_lo[1]);
                h2_23 = _mm_unpackhi_epi64(nxt_lo[2], nxt_lo[3]);
                p0 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(nxt_lo[0]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                p1 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(nxt_lo[1]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                p2 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(nxt_lo[2]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                p3 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(nxt_lo[3]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                let h45: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p4, p5, h2_45, consts, k_table,
                ));
                let h67: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                    p6, p7, h2_67, consts, k_table,
                ));
                cur_dst.write_unaligned(h01 | (h23 << 16) | (h45 << 32) | (h67 << 48));
                let nxt_hi: [__m128i; 4] =
                    Self::hash_stride_4_regs_x86_aes(cur_kp.add(stride4), stride, spec_rk, key1);
                cur_kp = cur_kp.add(stride8);
                cur_dst = cur_dst.add(1);
                h2_45 = _mm_unpackhi_epi64(nxt_hi[0], nxt_hi[1]);
                h2_67 = _mm_unpackhi_epi64(nxt_hi[2], nxt_hi[3]);
                p4 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(nxt_hi[0]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                p5 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(nxt_hi[1]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                p6 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(nxt_hi[2]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                p7 = base_ptr.add(
                    ((((_mm_cvtsi128_si64(nxt_hi[3]) as u64 as u128).wrapping_mul(units_u128))
                        >> 64) as usize)
                        << 3,
                );
                i += 8;
            }
            let h01: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                p0, p1, h2_01, consts, k_table,
            ));
            let h23: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                p2, p3, h2_23, consts, k_table,
            ));
            let h45: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                p4, p5, h2_45, consts, k_table,
            ));
            let h67: u64 = u64::from(Self::probe_half_pair_avx2::<ALL_8>(
                p6, p7, h2_67, consts, k_table,
            ));
            cur_dst.write_unaligned(h01 | (h23 << 16) | (h45 << 32) | (h67 << 48));
            i += 8;
            while i < len {
                let item: &[u8] = slice::from_raw_parts(items_base.add(i * stride), stride);
                let (h1, h2): (u64, u64) = hash_pair(item);
                let ptr: *const u32 =
                    base_ptr.add(((((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize) << 3);
                let pair: u16 = Self::probe_half_pair_avx2::<ALL_8>(
                    ptr,
                    ptr,
                    _mm_cvtsi64_si128(h2 as i64),
                    consts,
                    k_table,
                );
                dst.add(i).write((pair & 1) != 0);
                i += 1;
            }
        }
    }

    /// Inserts a contiguous flat-buffer batch of elements described by prefix-sum `offsets` (`offsets.len() == count + 1`).
    ///
    /// Eliminates scattered `&[&[u8]]` pointer chasing by slicing directly from `data` with 4-way hashing and write prefetching.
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
        let (len, _): (usize, Option<(usize, usize)>) = validate_flat_offsets(data.len(), offsets);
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
            self.bit_len() >> 8
        } else {
            self.bit_len() >> 9
        };
        let shift: usize = if is_half { 3 } else { 4 };
        let units_u128: u128 = units as u128;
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
            let pf_base: *const u32 = blocks.as_ptr().cast::<u32>();
            let mut lane: usize = 0;
            while lane < 4 {
                let (h1, h2): (u64, u64) = hashes[lane];
                let idx: usize = (((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize;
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
                let nidx: usize = (((nh1 as u128).wrapping_mul(units_u128)) >> 64) as usize;
                ring[s0 + lane] = (nidx, nh2);
                let Self { blocks, .. } = self;
                unsafe {
                    Self::prefetch_write(blocks.as_ptr().cast::<u32>().add(nidx << shift));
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
            let nidx: usize = (((nh1 as u128).wrapping_mul(units_u128)) >> 64) as usize;
            ring[slot] = (nidx, nh2);
            let Self { blocks, .. } = self;
            unsafe {
                Self::prefetch_write(blocks.as_ptr().cast::<u32>().add(nidx << shift));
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

    /// Tests membership for a contiguous flat-buffer batch into reusable `out` without scattered `&[u8]` pointer chasing.
    ///
    /// Automatically dispatches uniform `17..=32`-byte batches fitting in L2 onto the zero-offset-load register-pipelined NEON AES kernel.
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
        if let Some((first_start, stride)) = uniform_info {
            let k: u32 = self.hash_count();
            let units: usize = self.bit_len() >> 8;
            if k <= 8 && len >= 16 && (17..=32).contains(&stride) && units <= 16_384 {
                let Self { blocks, .. } = self;
                let base_ptr: *const u32 = blocks.as_ptr().cast::<u32>();
                unsafe {
                    let start_ptr: *const u8 = data_ptr.add(first_start);
                    if stride == 28 && k == 7 {
                        let fixed: &[[u8; 28]] =
                            slice::from_raw_parts(start_ptr.cast::<[u8; 28]>(), len);
                        Self::contains_batch_fixed_neon_aes_l2::<28, 7>(
                            base_ptr, units, k, fixed, dst,
                        );
                    } else if stride == 32 && k == 7 {
                        let fixed: &[[u8; 32]] =
                            slice::from_raw_parts(start_ptr.cast::<[u8; 32]>(), len);
                        Self::contains_batch_fixed_neon_aes_l2::<32, 7>(
                            base_ptr, units, k, fixed, dst,
                        );
                    } else if k == 8 {
                        Self::contains_batch_stride_neon_aes_l2::<8>(
                            base_ptr, units, k, start_ptr, stride, len, dst,
                        );
                    } else if k == 7 {
                        Self::contains_batch_stride_neon_aes_l2::<7>(
                            base_ptr, units, k, start_ptr, stride, len, dst,
                        );
                    } else {
                        Self::contains_batch_stride_neon_aes_l2::<0>(
                            base_ptr, units, k, start_ptr, stride, len, dst,
                        );
                    }
                    out.set_len(len);
                }
                return;
            }
        }
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if let Some((first_start, stride)) = uniform_info {
            let k: u32 = self.hash_count();
            let units: usize = self.bit_len() >> 8;
            if k <= 8
                && len >= 16
                && (17..=32).contains(&stride)
                && units <= 16_384
                && has_x86_aes_avx2()
            {
                let Self { blocks, .. } = self;
                let base_ptr: *const u32 = blocks.as_ptr().cast::<u32>();
                unsafe {
                    if k == 8 {
                        Self::contains_batch_stride_x86_aes_avx2_l2::<true>(
                            base_ptr,
                            units,
                            k,
                            data_ptr.add(first_start),
                            stride,
                            len,
                            dst,
                        );
                    } else {
                        Self::contains_batch_stride_x86_aes_avx2_l2::<false>(
                            base_ptr,
                            units,
                            k,
                            data_ptr.add(first_start),
                            stride,
                            len,
                            dst,
                        );
                    }
                    out.set_len(len);
                }
                return;
            }
        }
        #[cfg(not(any(
            all(
                target_arch = "aarch64",
                any(target_feature = "aes", target_os = "macos")
            ),
            all(target_arch = "x86_64", not(debug_assertions))
        )))]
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
            self.bit_len() >> 8
        } else {
            self.bit_len() >> 9
        };
        let shift: usize = if is_half { 3 } else { 4 };
        let units_u128: u128 = units as u128;
        let Self { blocks, .. } = self;
        let base_ptr: *const u32 = blocks.as_ptr().cast::<u32>();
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
                let idx: usize = (((h1 as u128).wrapping_mul(units_u128)) >> 64) as usize;
                ring[init + lane] = (idx, h2);
                unsafe {
                    Self::prefetch_read(base_ptr.add(idx << shift));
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
                let nidx: usize = (((nh1 as u128).wrapping_mul(units_u128)) >> 64) as usize;
                ring[s0 + lane] = (nidx, nh2);
                unsafe {
                    Self::prefetch_read(base_ptr.add(nidx << shift));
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
            let nidx: usize = (((nh1 as u128).wrapping_mul(units_u128)) >> 64) as usize;
            ring[slot] = (nidx, nh2);
            unsafe {
                Self::prefetch_read(base_ptr.add(nidx << shift));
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
            unsafe {
                let hit: bool = if is_half {
                    self.contains_half_at(idx, h2)
                } else {
                    self.contains_wide_at(idx, h2)
                };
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
