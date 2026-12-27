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

    /// Builds the five NEON constant vectors used by [`Self::probe_half_pair_neon`] for 256-bit 8-lane counting probes.
    ///
    /// # Arguments
    ///
    /// - `u32` - Active probe count (`1..=8`).
    ///
    /// # Returns
    ///
    /// - `[uint8x16_t; 5]` - `[lane_base, mask3, bit4, nib_lo_0f, active_mask]`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn half_probe_consts_neon(k: u32) -> [uint8x16_t; 5] {
        unsafe {
            [
                vld1q_u8(CBF_LANE_BASE_16.as_ptr()),
                vdupq_n_u8(3),
                vdupq_n_u8(4),
                vdupq_n_u8(0x0f),
                vld1q_u8(
                    SUB128_ACTIVE_MASK_16
                        .get_unchecked((k - 1) as usize)
                        .as_ptr(),
                ),
            ]
        }
    }

    /// Probes two 256-bit 8-lane counting half-blocks simultaneously via 64-bit NEON `vqtbl2_u8` and `vtstq_u8`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first 32-byte half-block.
    /// - `*const u8` - Pointer to the second 32-byte half-block.
    /// - `uint8x16_t` - Concatenated secondary hash bytes `[h2_0 (8B), h2_1 (8B)]`.
    /// - `&[uint8x16_t; 5]` - Constant tables produced by [`Self::half_probe_consts_neon`].
    ///
    /// # Returns
    ///
    /// - `uint64x2_t` - Per-key miss masks (`0` indicates every active counter is non-zero).
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn probe_half_pair_neon(
        p0: *const u8,
        p1: *const u8,
        h2_01: uint8x16_t,
        consts: &[uint8x16_t; 5],
    ) -> uint64x2_t {
        unsafe {
            let byte_idx: uint8x16_t = vorrq_u8(vandq_u8(h2_01, consts[1]), consts[0]);
            let nib_mask: uint8x16_t = veorq_u8(vtstq_u8(h2_01, consts[2]), consts[3]);
            let blk0: uint8x16x2_t = uint8x16x2_t(vld1q_u8(p0), vld1q_u8(p0.add(16)));
            let blk1: uint8x16x2_t = uint8x16x2_t(vld1q_u8(p1), vld1q_u8(p1.add(16)));
            let f0: uint8x8_t = vqtbl2_u8(blk0, vget_low_u8(byte_idx));
            let f1: uint8x8_t = vqtbl2_u8(blk1, vget_high_u8(byte_idx));
            let fetched: uint8x16_t = vcombine_u8(f0, f1);
            let hit: uint8x16_t = vtstq_u8(fetched, nib_mask);
            vreinterpretq_u64_u8(vbicq_u8(consts[4], hit))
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
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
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

    /// Reduces eight 64-bit miss masks into eight `0x0000`/`0xFFFF` lanes inside one `uint16x8_t`.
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
    /// - `uint16x8_t` - Eight 16-bit hit masks ready for [`Self::store_16_hits_neon`].
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn pack_8_hits_u16_neon(
        miss_01: uint64x2_t,
        miss_23: uint64x2_t,
        miss_45: uint64x2_t,
        miss_67: uint64x2_t,
    ) -> uint16x8_t {
        unsafe {
            let h0123: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss_01)),
                vreinterpretq_u32_u64(vceqzq_u64(miss_23)),
            );
            let h4567: uint32x4_t = vuzp1q_u32(
                vreinterpretq_u32_u64(vceqzq_u64(miss_45)),
                vreinterpretq_u32_u64(vceqzq_u64(miss_67)),
            );
            vuzp1q_u16(vreinterpretq_u16_u32(h0123), vreinterpretq_u16_u32(h4567))
        }
    }

    /// Packs two 8-lane `uint16x8_t` hit masks into 16 `bool` bytes and writes them with a single 128-bit `vst1q_u8` store.
    ///
    /// # Arguments
    ///
    /// - `*mut u8` - Destination pointer with capacity for 16 bytes.
    /// - `uint16x8_t` - Hit masks for keys `0..8`.
    /// - `uint16x8_t` - Hit masks for keys `8..16`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn store_16_hits_neon(dst: *mut u8, lo: uint16x8_t, hi: uint16x8_t) {
        unsafe {
            let p8: uint8x16_t = vshrq_n_u8::<7>(vuzp1q_u8(
                vreinterpretq_u8_u16(lo),
                vreinterpretq_u8_u16(hi),
            ));
            vst1q_u8(dst, p8);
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

    /// Increments up to 8 counters in a 256-bit half-block using NEON 32-bit lane saturating nibble adds.
    ///
    /// # Arguments
    ///
    /// - `*mut u32` - Pointer to the 8-word (32-byte) half-block.
    /// - `u64` - Secondary 64-bit hash deriving intra-block nibble positions.
    /// - `uint8x8_t` - 8-byte nibble-bit-shift lookup table (`CBF_INSERT_SHIFT_LUT_8`).
    /// - `uint32x4_t` - Active lane ones for lanes `0..4`.
    /// - `uint32x4_t` - Active lane ones for lanes `4..8`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn insert_half_ptr_neon(
        ptr: *mut u32,
        h2: u64,
        shift_lut: uint8x8_t,
        active0: uint32x4_t,
        active1: uint32x4_t,
    ) {
        unsafe {
            let h2_idx: uint8x8_t = vand_u8(vreinterpret_u8_u64(vdup_n_u64(h2)), vdup_n_u8(7));
            let shifts_u16: uint16x8_t = vmovl_u8(vtbl1_u8(shift_lut, h2_idx));
            let s0: int32x4_t = vreinterpretq_s32_u32(vmovl_u16(vget_low_u16(shifts_u16)));
            let s1: int32x4_t = vreinterpretq_s32_u32(vmovl_u16(vget_high_u16(shifts_u16)));
            let v15: uint32x4_t = vdupq_n_u32(u32::from(MAX_NIBBLE));
            let w0: uint32x4_t = vld1q_u32(ptr);
            let w1: uint32x4_t = vld1q_u32(ptr.add(4));
            let m0: uint32x4_t = vshlq_u32(v15, s0);
            let m1: uint32x4_t = vshlq_u32(v15, s1);
            let sat0: uint32x4_t = vceqq_u32(vandq_u32(w0, m0), m0);
            let sat1: uint32x4_t = vceqq_u32(vandq_u32(w1, m1), m1);
            let inc0: uint32x4_t = vbicq_u32(vshlq_u32(active0, s0), sat0);
            let inc1: uint32x4_t = vbicq_u32(vshlq_u32(active1, s1), sat1);
            vst1q_u32(ptr, vaddq_u32(w0, inc0));
            vst1q_u32(ptr.add(4), vaddq_u32(w1, inc1));
        }
    }

    /// Increments up to 8 counters in a precomputed 256-bit half-block without recomputing fast-range reduction.
    ///
    /// # Arguments
    ///
    /// - `usize` - Precomputed 256-bit half-block index.
    /// - `u64` - Secondary 64-bit hash deriving intra-block nibble positions.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn insert_half_at(&mut self, half_idx: usize, h2: u64) {
        let Self {
            nibbles,
            hash_count,
            ..
        } = self;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let k_idx: usize = (*hash_count - 1) as usize;
            unsafe {
                let ptr: *mut u32 = nibbles.as_mut_ptr().add(half_idx << 3);
                let shift_lut: uint8x8_t = vld1_u8(CBF_INSERT_SHIFT_LUT_8.as_ptr());
                let act_ptr: *const u32 = CBF_INSERT_ACTIVE_U32.get_unchecked(k_idx).as_ptr();
                let active0: uint32x4_t = vld1q_u32(act_ptr);
                let active1: uint32x4_t = vld1q_u32(act_ptr.add(4));
                Self::insert_half_ptr_neon(ptr, h2, shift_lut, active0, active1);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let k: usize = *hash_count as usize;
            let ptr: *mut u8 = unsafe { nibbles.as_mut_ptr().add(half_idx << 3).cast::<u8>() };
            let mut h: u64 = h2;
            let mut lane: usize = 0;
            while lane < k {
                let b: usize = (h as usize) & 7;
                let shift: u32 = (b & 4) as u32;
                unsafe {
                    let bp: *mut u8 = ptr.add((lane << 2) | (b & 3));
                    let cur: u8 = *bp;
                    let inc: u8 = u8::from(((cur >> shift) & MAX_NIBBLE) < MAX_NIBBLE) << shift;
                    *bp = cur + inc;
                }
                h >>= 8;
                lane += 1;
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
            let half_idx: usize =
                (((h1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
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
            let half_idx: usize =
                (((h1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
            let ptr: *mut u8 = unsafe { nibbles.as_mut_ptr().add(half_idx << 3).cast::<u8>() };
            #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
            {
                unsafe {
                    let h2_v: uint8x8_t = vreinterpret_u8_u64(vdup_n_u64(h2));
                    let byte_idx: uint8x8_t = vorr_u8(
                        vand_u8(h2_v, vdup_n_u8(3)),
                        vld1_u8(CBF_LANE_BASE_16.as_ptr()),
                    );
                    let blk: uint8x16x2_t = uint8x16x2_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)));
                    let fetched: uint8x8_t = vqtbl2_u8(blk, byte_idx);
                    let is_hi: uint8x8_t = vtst_u8(h2_v, vdup_n_u8(4));
                    let nib_mask: uint8x8_t = veor_u8(is_hi, vdup_n_u8(MAX_NIBBLE));
                    let active: uint8x8_t = vld1_u8(
                        SUB128_ACTIVE_MASK_16
                            .get_unchecked((k - 1) as usize)
                            .as_ptr(),
                    );
                    let hit: uint8x8_t = vtst_u8(fetched, nib_mask);
                    let miss: uint8x8_t = vbic_u8(active, hit);
                    if vget_lane_u64::<0>(vreinterpret_u64_u8(miss)) != 0 {
                        return false;
                    }
                    let lo_nib: uint8x8_t = vand_u8(fetched, vdup_n_u8(MAX_NIBBLE));
                    let hi_nib: uint8x8_t = vshr_n_u8::<4>(fetched);
                    let vals: uint8x8_t = vbsl_u8(is_hi, hi_nib, lo_nib);
                    let can_dec: uint8x8_t = vmvn_u8(vceq_u8(vals, vdup_n_u8(MAX_NIBBLE)));
                    let step_vec: uint8x8_t = vbsl_u8(is_hi, vdup_n_u8(0x10), vdup_n_u8(0x01));
                    let updated: uint8x8_t = vsub_u8(fetched, vand_u8(can_dec, step_vec));
                    let mut upd_bits: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(updated));
                    let mut idx_bits: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(byte_idx));
                    let mut dlane: usize = 0;
                    while dlane < k as usize {
                        *ptr.add((idx_bits & 0xFF) as usize) = upd_bits as u8;
                        upd_bits >>= 8;
                        idx_bits >>= 8;
                        dlane += 1;
                    }
                }
                return true;
            }
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            {
                let mut h: u64 = h2;
                let mut lane: usize = 0;
                while lane < k as usize {
                    let b: usize = (h as usize) & 7;
                    let shift: u32 = (b & 4) as u32;
                    let cur: u8 = unsafe { *ptr.add((lane << 2) | (b & 3)) };
                    if ((cur >> shift) & MAX_NIBBLE) == 0 {
                        return false;
                    }
                    h >>= 8;
                    lane += 1;
                }
                let mut dh: u64 = h2;
                let mut dlane: usize = 0;
                while dlane < k as usize {
                    let b: usize = (dh as usize) & 7;
                    let shift: u32 = (b & 4) as u32;
                    unsafe {
                        let bp: *mut u8 = ptr.add((dlane << 2) | (b & 3));
                        let cur: u8 = *bp;
                        let dec: u8 = u8::from(((cur >> shift) & MAX_NIBBLE) < MAX_NIBBLE) << shift;
                        *bp = cur - dec;
                    }
                    dh >>= 8;
                    dlane += 1;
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
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn contains_half_at(&self, half_idx: usize, h2: u64) -> bool {
        let Self {
            nibbles,
            hash_count,
            ..
        } = self;
        let k: u32 = *hash_count;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            unsafe {
                let ptr: *const u8 = nibbles.as_ptr().add(half_idx << 3).cast::<u8>();
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let consts: [uint8x16_t; 5] = Self::half_probe_consts_neon(k);
                let miss: uint64x2_t = Self::probe_half_pair_neon(ptr, ptr, h2_v, &consts);
                vgetq_lane_u64(miss, 0) == 0
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            let ptr: *const u8 = unsafe { nibbles.as_ptr().add(half_idx << 3).cast::<u8>() };
            let mut h: u64 = h2;
            let mut lane: usize = 0;
            while lane < k as usize {
                let b: usize = (h as usize) & 7;
                let shift: u32 = (b & 4) as u32;
                let cur: u8 = unsafe { *ptr.add((lane << 2) | (b & 3)) };
                if ((cur >> shift) & MAX_NIBBLE) == 0 {
                    return false;
                }
                h >>= 8;
                lane += 1;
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
            let half_idx: usize =
                (((h1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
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
                    (((h1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
                let ptr: *const u8 = unsafe { nibbles.as_ptr().add(half_idx << 3).cast::<u8>() };
                #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                {
                    return unsafe {
                        let h2_v: uint8x8_t = vreinterpret_u8_u64(vdup_n_u64(h2));
                        let byte_idx: uint8x8_t = vorr_u8(
                            vand_u8(h2_v, vdup_n_u8(3)),
                            vld1_u8(CBF_LANE_BASE_16.as_ptr()),
                        );
                        let blk: uint8x16x2_t = uint8x16x2_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)));
                        let fetched: uint8x8_t = vqtbl2_u8(blk, byte_idx);
                        let is_hi: uint8x8_t = vtst_u8(h2_v, vdup_n_u8(4));
                        let lo_nib: uint8x8_t = vand_u8(fetched, vdup_n_u8(MAX_NIBBLE));
                        let hi_nib: uint8x8_t = vshr_n_u8::<4>(fetched);
                        let vals: uint8x8_t = vbsl_u8(is_hi, hi_nib, lo_nib);
                        let active: uint8x8_t = vld1_u8(
                            SUB128_ACTIVE_MASK_16
                                .get_unchecked((k - 1) as usize)
                                .as_ptr(),
                        );
                        let masked: uint8x8_t = vbsl_u8(active, vals, vdup_n_u8(MAX_NIBBLE));
                        vminv_u8(masked)
                    };
                }
                #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
                {
                    let mut min_val: u8 = MAX_NIBBLE;
                    let mut h: u64 = h2;
                    let mut lane: usize = 0;
                    while lane < k as usize {
                        let b: usize = (h as usize) & 7;
                        let shift: u32 = (b & 4) as u32;
                        let cur: u8 = unsafe { *ptr.add((lane << 2) | (b & 3)) };
                        min_val = min_val.min((cur >> shift) & MAX_NIBBLE);
                        h >>= 8;
                        lane += 1;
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

    /// Inserts a batch of elements using AArch64 AES 4-way hashing, 8-ahead write prefetching, and hoisted NEON saturating nibble adds.
    ///
    /// # Arguments
    ///
    /// - `usize` - Total 256-bit half-block count (`blocks << 1`).
    /// - `&[&[u8]]` - Slice of element byte slices (`len >= COUNTING_BATCH_PREFETCH`).
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline]
    unsafe fn insert_batch_half_neon_aes(&mut self, half_count: usize, items: &[&[u8]]) {
        let len: usize = items.len();
        let hc_u64: u64 = half_count as u64;
        let Self {
            nibbles,
            hash_count,
            ..
        } = self;
        let base_ptr: *mut u32 = nibbles.as_mut_ptr();
        let k_idx: usize = (*hash_count - 1) as usize;
        unsafe {
            let shift_lut: uint8x8_t = vld1_u8(CBF_INSERT_SHIFT_LUT_8.as_ptr());
            let act_ptr: *const u32 = CBF_INSERT_ACTIVE_U32.get_unchecked(k_idx).as_ptr();
            let active0: uint32x4_t = vld1q_u32(act_ptr);
            let active1: uint32x4_t = vld1q_u32(act_ptr.add(4));
            let mut ring: [(*mut u32, u64); COUNTING_BATCH_PREFETCH] =
                [(base_ptr, 0); COUNTING_BATCH_PREFETCH];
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
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
                    let ptr: *mut u32 = base_ptr.add(idx << 3);
                    ring[init + lane] = (ptr, h2);
                    Self::prefetch_write(ptr);
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - COUNTING_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (p0, h2_0): (*mut u32, u64) = ring[s0];
                let (p1, h2_1): (*mut u32, u64) = ring[s0 + 1];
                let (p2, h2_2): (*mut u32, u64) = ring[s0 + 2];
                let (p3, h2_3): (*mut u32, u64) = ring[s0 + 3];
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
                let np0: *mut u32 = base_ptr
                    .add(((((nh1_0 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                let np1: *mut u32 = base_ptr
                    .add(((((nh1_1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                let np2: *mut u32 = base_ptr
                    .add(((((nh1_2 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                let np3: *mut u32 = base_ptr
                    .add(((((nh1_3 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                ring[s0] = (np0, nh2_0);
                ring[s0 + 1] = (np1, nh2_1);
                ring[s0 + 2] = (np2, nh2_2);
                ring[s0 + 3] = (np3, nh2_3);
                Self::prefetch_write(np0);
                Self::prefetch_write(np1);
                Self::prefetch_write(np2);
                Self::prefetch_write(np3);
                Self::insert_half_ptr_neon(p0, h2_0, shift_lut, active0, active1);
                Self::insert_half_ptr_neon(p1, h2_1, shift_lut, active0, active1);
                Self::insert_half_ptr_neon(p2, h2_2, shift_lut, active0, active1);
                Self::insert_half_ptr_neon(p3, h2_3, shift_lut, active0, active1);
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (ptr, h2): (*mut u32, u64) = ring[slot];
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + COUNTING_BATCH_PREFETCH));
                let np: *mut u32 = base_ptr
                    .add(((((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                ring[slot] = (np, nh2);
                Self::prefetch_write(np);
                Self::insert_half_ptr_neon(ptr, h2, shift_lut, active0, active1);
                i += 1;
            }
            while i < len {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (ptr, h2): (*mut u32, u64) = ring[slot];
                Self::insert_half_ptr_neon(ptr, h2, shift_lut, active0, active1);
                i += 1;
            }
        }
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
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            unsafe {
                self.insert_batch_half_neon_aes(half_count, items);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        {
            let hc_u64: u64 = half_count as u64;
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
                let Self { nibbles, .. } = self;
                let nib_ptr: *const u32 = nibbles.as_ptr();
                let mut lane: usize = 0;
                while lane < 4 {
                    let (h1, h2): (u64, u64) = hashes[lane];
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
                    ring[init + lane] = (idx, h2);
                    unsafe {
                        Self::prefetch_write(nib_ptr.add(idx << 3));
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
                    hash_pair_4(
                        items.get_unchecked(next),
                        items.get_unchecked(next + 1),
                        items.get_unchecked(next + 2),
                        items.get_unchecked(next + 3),
                    )
                };
                let mut lane: usize = 0;
                while lane < 4 {
                    let (nh1, nh2): (u64, u64) = hashes[lane];
                    let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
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
                let (nh1, nh2): (u64, u64) = hash_pair(unsafe { items.get_unchecked(next) });
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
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
    }

    /// Evaluates an L2-resident 16-way interleaved leaf NEON counting-Bloom membership batch for `8..=16`-byte keys.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base pointer to the 32-byte half-blocks.
    /// - `usize` - Total 256-bit half-block count (`blocks << 1`).
    /// - `u32` - Active probe count (`1..=8`).
    /// - `&[&[u8]]` - Input key slices (`len >= 16`, `items[0].len() in 8..=16`).
    /// - `*mut bool` - Destination buffer with capacity `>= items.len()`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn contains_batch_half_neon_short_l2<const EXACT_8: bool>(
        base_u8: *const u8,
        half_count: usize,
        k: u32,
        items: &[&[u8]],
        dst: *mut bool,
    ) {
        let len: usize = items.len();
        let hc_u64: u64 = half_count as u64;
        unsafe {
            let consts: [uint8x16_t; 5] = Self::half_probe_consts_neon(k);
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
            let mut h2_s: [uint8x16_t; 8] = [vdupq_n_u8(0); 8];
            let mut off_p: [u64; 8] = [0u64; 8];
            let mut init_g: usize = 0;
            while init_g < 4 {
                let base_idx: usize = init_g * 4;
                let [(h1_0, h2_0), (h1_1, h2_1), (h1_2, h2_2), (h1_3, h2_3)]: [(u64, u64); 4] =
                    hash_pair_4(
                        items.get_unchecked(base_idx),
                        items.get_unchecked(base_idx + 1),
                        items.get_unchecked(base_idx + 2),
                        items.get_unchecked(base_idx + 3),
                    );
                h2_s[init_g * 2] = vreinterpretq_u8_u64(vsetq_lane_u64(h2_1, vdupq_n_u64(h2_0), 1));
                h2_s[init_g * 2 + 1] =
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_3, vdupq_n_u64(h2_2), 1));
                let a0: u64 = (((h1_0 as u32 as u64).wrapping_mul(hc_u64)) >> 32) << 5;
                let a1: u64 = (((h1_1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) << 5;
                let a2: u64 = (((h1_2 as u32 as u64).wrapping_mul(hc_u64)) >> 32) << 5;
                let a3: u64 = (((h1_3 as u32 as u64).wrapping_mul(hc_u64)) >> 32) << 5;
                off_p[init_g * 2] = a0 | (a1 << 32);
                off_p[init_g * 2 + 1] = a2 | (a3 << 32);
                init_g += 1;
            }
            let mut h2_01: uint8x16_t = h2_s[0];
            let mut h2_23: uint8x16_t = h2_s[1];
            let mut h2_45: uint8x16_t = h2_s[2];
            let mut h2_67: uint8x16_t = h2_s[3];
            let mut h2_89: uint8x16_t = h2_s[4];
            let mut h2_ab: uint8x16_t = h2_s[5];
            let mut h2_cd: uint8x16_t = h2_s[6];
            let mut h2_ef: uint8x16_t = h2_s[7];
            let mut o01: u64 = off_p[0];
            let mut o23: u64 = off_p[1];
            let mut o45: u64 = off_p[2];
            let mut o67: u64 = off_p[3];
            let mut o89: u64 = off_p[4];
            let mut oab: u64 = off_p[5];
            let mut ocd: u64 = off_p[6];
            let mut oef: u64 = off_p[7];
            let mut i: usize = 0;
            let mut cur_items: *const &[u8] = items.as_ptr().add(16);
            let mut cur_dst: *mut u8 = dst.cast::<u8>();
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
                let m01: uint64x2_t = Self::probe_half_pair_neon(
                    base_u8.add((o01 & 0xFFFF_FFFF) as usize),
                    base_u8.add((o01 >> 32) as usize),
                    h2_01,
                    &consts,
                );
                let m23: uint64x2_t = Self::probe_half_pair_neon(
                    base_u8.add((o23 & 0xFFFF_FFFF) as usize),
                    base_u8.add((o23 >> 32) as usize),
                    h2_23,
                    &consts,
                );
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
                h2_01 = vreinterpretq_u8_u64(vuzp2q_u64(r0, r1));
                h2_23 = vreinterpretq_u8_u64(vuzp2q_u64(r2, r3));
                let a0: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r0), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let a1: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r1), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let a2: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r2), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let a3: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r3), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                o01 = a0 | (a1 << 32);
                o23 = a2 | (a3 << 32);
                let m45: uint64x2_t = Self::probe_half_pair_neon(
                    base_u8.add((o45 & 0xFFFF_FFFF) as usize),
                    base_u8.add((o45 >> 32) as usize),
                    h2_45,
                    &consts,
                );
                let m67: uint64x2_t = Self::probe_half_pair_neon(
                    base_u8.add((o67 & 0xFFFF_FFFF) as usize),
                    base_u8.add((o67 >> 32) as usize),
                    h2_67,
                    &consts,
                );
                let p16_lo: uint16x8_t = Self::pack_8_hits_u16_neon(m01, m23, m45, m67);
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
                h2_45 = vreinterpretq_u8_u64(vuzp2q_u64(r4, r5));
                h2_67 = vreinterpretq_u8_u64(vuzp2q_u64(r6, r7));
                let a4: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r4), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let a5: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r5), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let a6: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r6), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let a7: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r7), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                o45 = a4 | (a5 << 32);
                o67 = a6 | (a7 << 32);
                let m89: uint64x2_t = Self::probe_half_pair_neon(
                    base_u8.add((o89 & 0xFFFF_FFFF) as usize),
                    base_u8.add((o89 >> 32) as usize),
                    h2_89,
                    &consts,
                );
                let mab: uint64x2_t = Self::probe_half_pair_neon(
                    base_u8.add((oab & 0xFFFF_FFFF) as usize),
                    base_u8.add((oab >> 32) as usize),
                    h2_ab,
                    &consts,
                );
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
                h2_89 = vreinterpretq_u8_u64(vuzp2q_u64(r8, r9));
                h2_ab = vreinterpretq_u8_u64(vuzp2q_u64(ra, rb));
                let a8: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r8), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let a9: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(r9), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let aa: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(ra), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let ab: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(rb), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                o89 = a8 | (a9 << 32);
                oab = aa | (ab << 32);
                let mcd: uint64x2_t = Self::probe_half_pair_neon(
                    base_u8.add((ocd & 0xFFFF_FFFF) as usize),
                    base_u8.add((ocd >> 32) as usize),
                    h2_cd,
                    &consts,
                );
                let mef: uint64x2_t = Self::probe_half_pair_neon(
                    base_u8.add((oef & 0xFFFF_FFFF) as usize),
                    base_u8.add((oef >> 32) as usize),
                    h2_ef,
                    &consts,
                );
                Self::store_16_hits_neon(
                    cur_dst,
                    p16_lo,
                    Self::pack_8_hits_u16_neon(m89, mab, mcd, mef),
                );
                let kpc: *const u8 = (*cur_items.add(12)).as_ptr();
                let kpd: *const u8 = (*cur_items.add(13)).as_ptr();
                let kpe: *const u8 = (*cur_items.add(14)).as_ptr();
                let kpf: *const u8 = (*cur_items.add(15)).as_ptr();
                cur_items = cur_items.add(16);
                cur_dst = cur_dst.add(16);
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
                h2_cd = vreinterpretq_u8_u64(vuzp2q_u64(rc, rd));
                h2_ef = vreinterpretq_u8_u64(vuzp2q_u64(re, rf));
                let ac: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(rc), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let ad: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(rd), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let ae: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(re), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                let af: u64 = ((u64::from(vgetq_lane_u32(vreinterpretq_u32_u64(rf), 0))
                    .wrapping_mul(hc_u64))
                    >> 32)
                    << 5;
                ocd = ac | (ad << 32);
                oef = ae | (af << 32);
                i += 16;
            }
            let m01: uint64x2_t = Self::probe_half_pair_neon(
                base_u8.add((o01 & 0xFFFF_FFFF) as usize),
                base_u8.add((o01 >> 32) as usize),
                h2_01,
                &consts,
            );
            let m23: uint64x2_t = Self::probe_half_pair_neon(
                base_u8.add((o23 & 0xFFFF_FFFF) as usize),
                base_u8.add((o23 >> 32) as usize),
                h2_23,
                &consts,
            );
            let m45: uint64x2_t = Self::probe_half_pair_neon(
                base_u8.add((o45 & 0xFFFF_FFFF) as usize),
                base_u8.add((o45 >> 32) as usize),
                h2_45,
                &consts,
            );
            let m67: uint64x2_t = Self::probe_half_pair_neon(
                base_u8.add((o67 & 0xFFFF_FFFF) as usize),
                base_u8.add((o67 >> 32) as usize),
                h2_67,
                &consts,
            );
            let p16_lo: uint16x8_t = Self::pack_8_hits_u16_neon(m01, m23, m45, m67);
            let m89: uint64x2_t = Self::probe_half_pair_neon(
                base_u8.add((o89 & 0xFFFF_FFFF) as usize),
                base_u8.add((o89 >> 32) as usize),
                h2_89,
                &consts,
            );
            let mab: uint64x2_t = Self::probe_half_pair_neon(
                base_u8.add((oab & 0xFFFF_FFFF) as usize),
                base_u8.add((oab >> 32) as usize),
                h2_ab,
                &consts,
            );
            let mcd: uint64x2_t = Self::probe_half_pair_neon(
                base_u8.add((ocd & 0xFFFF_FFFF) as usize),
                base_u8.add((ocd >> 32) as usize),
                h2_cd,
                &consts,
            );
            let mef: uint64x2_t = Self::probe_half_pair_neon(
                base_u8.add((oef & 0xFFFF_FFFF) as usize),
                base_u8.add((oef >> 32) as usize),
                h2_ef,
                &consts,
            );
            Self::store_16_hits_neon(
                cur_dst,
                p16_lo,
                Self::pack_8_hits_u16_neon(m89, mab, mcd, mef),
            );
            i += 16;
            while i + 4 <= len {
                let [(h1_0, h2_0), (h1_1, h2_1), (h1_2, h2_2), (h1_3, h2_3)]: [(u64, u64); 4] =
                    hash_pair_4(
                        items.get_unchecked(i),
                        items.get_unchecked(i + 1),
                        items.get_unchecked(i + 2),
                        items.get_unchecked(i + 3),
                    );
                let q0: *const u8 = base_u8
                    .add(((((h1_0 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                let q1: *const u8 = base_u8
                    .add(((((h1_1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                let q2: *const u8 = base_u8
                    .add(((((h1_2 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                let q3: *const u8 = base_u8
                    .add(((((h1_3 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                let pm01: uint64x2_t = Self::probe_half_pair_neon(
                    q0,
                    q1,
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_1, vdupq_n_u64(h2_0), 1)),
                    &consts,
                );
                let pm23: uint64x2_t = Self::probe_half_pair_neon(
                    q2,
                    q3,
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_3, vdupq_n_u64(h2_2), 1)),
                    &consts,
                );
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::pack_4_hits_neon(pm01, pm23));
                i += 4;
            }
            while i < len {
                let (h1, h2): (u64, u64) = hash_pair(items.get_unchecked(i));
                let ptr: *const u8 =
                    base_u8.add(((((h1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t = Self::probe_half_pair_neon(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
                i += 1;
            }
        }
    }

    /// Evaluates a prefetched counting-Bloom membership batch with paired NEON `vqtbl2q_u8` probing and ARMv8 `aes` 4-way hashing.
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
        let Self {
            nibbles,
            hash_count,
            ..
        } = self;
        let k: u32 = *hash_count;
        let base_ptr: *const u32 = nibbles.as_ptr();
        let base_u8: *const u8 = base_ptr.cast::<u8>();
        unsafe {
            if len >= 16 && half_count <= 32_768 {
                let first_len: usize = items.get_unchecked(0).len();
                if first_len == 8 {
                    Self::contains_batch_half_neon_short_l2::<true>(
                        base_u8, half_count, k, items, dst,
                    );
                    return;
                }
                if first_len.wrapping_sub(9) < 8 {
                    Self::contains_batch_half_neon_short_l2::<false>(
                        base_u8, half_count, k, items, dst,
                    );
                    return;
                }
            }
            let consts: [uint8x16_t; 5] = Self::half_probe_consts_neon(k);
            let mut ring: [(*const u8, u64); COUNTING_BATCH_PREFETCH] =
                [(base_u8, 0); COUNTING_BATCH_PREFETCH];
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
                        (((h1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
                    let ptr: *const u8 = base_u8.add(idx << 5);
                    ring[init + lane] = (ptr, h2);
                    Self::prefetch_read(ptr.cast::<u32>());
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - COUNTING_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (p0, h2_0): (*const u8, u64) = ring[s0];
                let (p1, h2_1): (*const u8, u64) = ring[s0 + 1];
                let (p2, h2_2): (*const u8, u64) = ring[s0 + 2];
                let (p3, h2_3): (*const u8, u64) = ring[s0 + 3];
                let miss_01: uint64x2_t = Self::probe_half_pair_neon(
                    p0,
                    p1,
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_1, vdupq_n_u64(h2_0), 1)),
                    &consts,
                );
                let miss_23: uint64x2_t = Self::probe_half_pair_neon(
                    p2,
                    p3,
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_3, vdupq_n_u64(h2_2), 1)),
                    &consts,
                );
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::pack_4_hits_neon(miss_01, miss_23));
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
                let np0: *const u8 = base_u8.add(
                    ((((nh1_0 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize) << 5,
                );
                let np1: *const u8 = base_u8.add(
                    ((((nh1_1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize) << 5,
                );
                let np2: *const u8 = base_u8.add(
                    ((((nh1_2 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize) << 5,
                );
                let np3: *const u8 = base_u8.add(
                    ((((nh1_3 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize) << 5,
                );
                ring[s0] = (np0, nh2_0);
                ring[s0 + 1] = (np1, nh2_1);
                ring[s0 + 2] = (np2, nh2_2);
                ring[s0 + 3] = (np3, nh2_3);
                Self::prefetch_read(np0.cast::<u32>());
                Self::prefetch_read(np1.cast::<u32>());
                Self::prefetch_read(np2.cast::<u32>());
                Self::prefetch_read(np3.cast::<u32>());
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u8, u64) = ring[slot];
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t = Self::probe_half_pair_neon(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
                let (nh1, nh2): (u64, u64) =
                    hash_pair(items.get_unchecked(i + COUNTING_BATCH_PREFETCH));
                let np: *const u8 = base_u8.add(
                    ((((nh1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize) << 5,
                );
                ring[slot] = (np, nh2);
                Self::prefetch_read(np.cast::<u32>());
                i += 1;
            }
            while i < len {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u8, u64) = ring[slot];
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t = Self::probe_half_pair_neon(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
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
                        (((h1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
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
                    (((nh1_0 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
                let nidx1: usize =
                    (((nh1_1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
                let nidx2: usize =
                    (((nh1_2 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
                let nidx3: usize =
                    (((nh1_3 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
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
                let nidx: usize =
                    (((nh1 as u32 as u64).wrapping_mul(half_count as u64)) >> 32) as usize;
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

    /// Inserts a contiguous flat-buffer batch using AArch64 AES 4-way hashing and hoisted NEON saturating nibble adds.
    ///
    /// # Arguments
    ///
    /// - `usize` - Total 256-bit half-block count (`blocks << 1`).
    /// - `*const u8` - Base pointer of the backing byte buffer.
    /// - `*const u32` - Base pointer of validated monotonic offsets (`len + 1` entries).
    /// - `usize` - Number of items (`>= COUNTING_BATCH_PREFETCH`).
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline]
    unsafe fn insert_flat_batch_half_neon_aes(
        &mut self,
        half_count: usize,
        data_ptr: *const u8,
        off_ptr: *const u32,
        len: usize,
    ) {
        let hc_u64: u64 = half_count as u64;
        let Self {
            nibbles,
            hash_count,
            ..
        } = self;
        let base_ptr: *mut u32 = nibbles.as_mut_ptr();
        let k_idx: usize = (*hash_count - 1) as usize;
        unsafe {
            let shift_lut: uint8x8_t = vld1_u8(CBF_INSERT_SHIFT_LUT_8.as_ptr());
            let act_ptr: *const u32 = CBF_INSERT_ACTIVE_U32.get_unchecked(k_idx).as_ptr();
            let active0: uint32x4_t = vld1q_u32(act_ptr);
            let active1: uint32x4_t = vld1q_u32(act_ptr.add(4));
            let mut ring: [(*mut u32, u64); COUNTING_BATCH_PREFETCH] =
                [(base_ptr, 0); COUNTING_BATCH_PREFETCH];
            let mut init: usize = 0;
            while init < COUNTING_BATCH_PREFETCH {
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
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
                    let ptr: *mut u32 = base_ptr.add(idx << 3);
                    ring[init + lane] = (ptr, h2);
                    Self::prefetch_write(ptr);
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - COUNTING_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (p0, h2_0): (*mut u32, u64) = ring[s0];
                let (p1, h2_1): (*mut u32, u64) = ring[s0 + 1];
                let (p2, h2_2): (*mut u32, u64) = ring[s0 + 2];
                let (p3, h2_3): (*mut u32, u64) = ring[s0 + 3];
                let next: usize = i + COUNTING_BATCH_PREFETCH;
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
                let np0: *mut u32 = base_ptr
                    .add(((((nh1_0 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                let np1: *mut u32 = base_ptr
                    .add(((((nh1_1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                let np2: *mut u32 = base_ptr
                    .add(((((nh1_2 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                let np3: *mut u32 = base_ptr
                    .add(((((nh1_3 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                ring[s0] = (np0, nh2_0);
                ring[s0 + 1] = (np1, nh2_1);
                ring[s0 + 2] = (np2, nh2_2);
                ring[s0 + 3] = (np3, nh2_3);
                Self::prefetch_write(np0);
                Self::prefetch_write(np1);
                Self::prefetch_write(np2);
                Self::prefetch_write(np3);
                Self::insert_half_ptr_neon(p0, h2_0, shift_lut, active0, active1);
                Self::insert_half_ptr_neon(p1, h2_1, shift_lut, active0, active1);
                Self::insert_half_ptr_neon(p2, h2_2, shift_lut, active0, active1);
                Self::insert_half_ptr_neon(p3, h2_3, shift_lut, active0, active1);
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (ptr, h2): (*mut u32, u64) = ring[slot];
                let next: usize = i + COUNTING_BATCH_PREFETCH;
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                let (nh1, nh2): (u64, u64) =
                    hash_pair(slice::from_raw_parts(data_ptr.add(s), e - s));
                let np: *mut u32 = base_ptr
                    .add(((((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 3);
                ring[slot] = (np, nh2);
                Self::prefetch_write(np);
                Self::insert_half_ptr_neon(ptr, h2, shift_lut, active0, active1);
                i += 1;
            }
            while i < len {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (ptr, h2): (*mut u32, u64) = ring[slot];
                Self::insert_half_ptr_neon(ptr, h2, shift_lut, active0, active1);
                i += 1;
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
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            unsafe {
                self.insert_flat_batch_half_neon_aes(half_count, data_ptr, off_ptr, len);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        {
            let hc_u64: u64 = half_count as u64;
            let mut ring: [(usize, u64); COUNTING_BATCH_PREFETCH] =
                [(0, 0); COUNTING_BATCH_PREFETCH];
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
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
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
                    let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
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
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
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
    }

    /// Tests membership for a flat-buffer batch using AArch64 AES 4-way hashing and paired NEON half-block probing.
    ///
    /// # Arguments
    ///
    /// - `usize` - Total 256-bit half-block count (`blocks << 1`).
    /// - `*const u8` - Base pointer of the backing byte buffer.
    /// - `*const u32` - Base pointer of validated monotonic offsets (`len + 1` entries).
    /// - `usize` - Number of items (`>= COUNTING_BATCH_PREFETCH`).
    /// - `*mut bool` - Destination buffer with capacity `>= len`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline]
    unsafe fn contains_flat_batch_half_neon_aes(
        &self,
        half_count: usize,
        data_ptr: *const u8,
        off_ptr: *const u32,
        len: usize,
        dst: *mut bool,
    ) {
        let hc_u64: u64 = half_count as u64;
        let Self {
            nibbles,
            hash_count,
            ..
        } = self;
        let base_u8: *const u8 = nibbles.as_ptr().cast::<u8>();
        unsafe {
            let consts: [uint8x16_t; 5] = Self::half_probe_consts_neon(*hash_count);
            let mut ring: [(*const u8, u64); COUNTING_BATCH_PREFETCH] =
                [(base_u8, 0); COUNTING_BATCH_PREFETCH];
            let mut init: usize = 0;
            while init < COUNTING_BATCH_PREFETCH {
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
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
                    let ptr: *const u8 = base_u8.add(idx << 5);
                    ring[init + lane] = (ptr, h2);
                    Self::prefetch_read(ptr.cast::<u32>());
                    lane += 1;
                }
                init += 4;
            }
            let main_end: usize = len - COUNTING_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let s0: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (p0, h2_0): (*const u8, u64) = ring[s0];
                let (p1, h2_1): (*const u8, u64) = ring[s0 + 1];
                let (p2, h2_2): (*const u8, u64) = ring[s0 + 2];
                let (p3, h2_3): (*const u8, u64) = ring[s0 + 3];
                let miss_01: uint64x2_t = Self::probe_half_pair_neon(
                    p0,
                    p1,
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_1, vdupq_n_u64(h2_0), 1)),
                    &consts,
                );
                let miss_23: uint64x2_t = Self::probe_half_pair_neon(
                    p2,
                    p3,
                    vreinterpretq_u8_u64(vsetq_lane_u64(h2_3, vdupq_n_u64(h2_2), 1)),
                    &consts,
                );
                dst.add(i)
                    .cast::<u32>()
                    .write_unaligned(Self::pack_4_hits_neon(miss_01, miss_23));
                let next: usize = i + COUNTING_BATCH_PREFETCH;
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
                let np0: *const u8 = base_u8
                    .add(((((nh1_0 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                let np1: *const u8 = base_u8
                    .add(((((nh1_1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                let np2: *const u8 = base_u8
                    .add(((((nh1_2 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                let np3: *const u8 = base_u8
                    .add(((((nh1_3 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                ring[s0] = (np0, nh2_0);
                ring[s0 + 1] = (np1, nh2_1);
                ring[s0 + 2] = (np2, nh2_2);
                ring[s0 + 3] = (np3, nh2_3);
                Self::prefetch_read(np0.cast::<u32>());
                Self::prefetch_read(np1.cast::<u32>());
                Self::prefetch_read(np2.cast::<u32>());
                Self::prefetch_read(np3.cast::<u32>());
                i += 4;
            }
            while i < main_end {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u8, u64) = ring[slot];
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t = Self::probe_half_pair_neon(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
                let next: usize = i + COUNTING_BATCH_PREFETCH;
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                let (nh1, nh2): (u64, u64) =
                    hash_pair(slice::from_raw_parts(data_ptr.add(s), e - s));
                let np: *const u8 =
                    base_u8.add(((((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize) << 5);
                ring[slot] = (np, nh2);
                Self::prefetch_read(np.cast::<u32>());
                i += 1;
            }
            while i < len {
                let slot: usize = i & (COUNTING_BATCH_PREFETCH - 1);
                let (ptr, h2): (*const u8, u64) = ring[slot];
                let h2_v: uint8x16_t = vreinterpretq_u8_u64(vdupq_n_u64(h2));
                let miss: uint64x2_t = Self::probe_half_pair_neon(ptr, ptr, h2_v, &consts);
                dst.add(i).write(vgetq_lane_u64(miss, 0) == 0);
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
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            unsafe {
                self.contains_flat_batch_half_neon_aes(half_count, data_ptr, off_ptr, len, dst);
                out.set_len(len);
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        {
            let hc_u64: u64 = half_count as u64;
            let Self { nibbles, .. } = self;
            let base_ptr: *const u32 = nibbles.as_ptr();
            let mut ring: [(usize, u64); COUNTING_BATCH_PREFETCH] =
                [(0, 0); COUNTING_BATCH_PREFETCH];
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
                    let idx: usize = (((h1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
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
                    let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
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
                let nidx: usize = (((nh1 as u32 as u64).wrapping_mul(hc_u64)) >> 32) as usize;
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
