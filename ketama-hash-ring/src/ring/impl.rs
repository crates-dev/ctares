use super::*;

/// Default construction for [`ConsistentHashRing`].
impl<N> Default for ConsistentHashRing<N> {
    /// Creates an empty ring with [`DEFAULT_VIRTUAL_NODES`] virtual nodes per unit weight.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty consistent hash ring.
    fn default() -> Self {
        Self::new(DEFAULT_VIRTUAL_NODES)
    }
}

/// Core ring management and lookup operations for [`ConsistentHashRing`].
impl<N> ConsistentHashRing<N> {
    /// Creates an empty consistent hash ring with `virtual_nodes` virtual slots per unit weight.
    ///
    /// # Arguments
    ///
    /// - `usize` - Virtual nodes per weight unit (clamped to `>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Empty ring.
    pub fn new(virtual_nodes: usize) -> Self {
        Self {
            virtual_nodes: virtual_nodes.max(1),
            node_meta: Vec::new(),
            node_index: HashMap::new(),
            values: Vec::new(),
            ring_hashes: Vec::new(),
            ring_nodes: Vec::new(),
            ring_packed: Vec::new(),
            ring_packed32: Vec::new(),
            radix_inline: Vec::new(),
            eytzinger_keys: Vec::new(),
            eytzinger_nodes: Vec::new(),
            eytzinger_slots: Vec::new(),
            radix_offsets: Vec::new(),
            radix_shift: RADIX_SHIFT,
        }
    }

    /// Returns the number of physical nodes currently in the ring.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of physical nodes.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self { values, .. } = self;
        values.len()
    }

    /// Returns whether the ring has zero physical nodes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the total number of virtual points on the hash ring.
    ///
    /// # Returns
    ///
    /// - `usize` - Virtual ring entry count.
    #[inline(always)]
    pub fn virtual_len(&self) -> usize {
        let Self { ring_hashes, .. } = self;
        ring_hashes.len()
    }

    /// Populates a 1-indexed Eytzinger (BFS) layout for one sorted radix bucket `[lo..lo + m)`.
    ///
    /// When `packed` is `true` (`values.len() <= 4096`), each 64-bit entry embeds `(hash << 12) | node_idx`,
    /// eliminating secondary `eytzinger_nodes` cache misses on `get` / `get_by_hash`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Bucket start index in `self.ring_hashes`.
    /// - `usize` - Number of elements in this bucket.
    /// - `usize` - Current 1-based Eytzinger node index.
    /// - `&mut usize` - In-order cursor offset within `0..m`.
    /// - `bool` - Whether to pack `node_idx` into the low 12 bits of each Eytzinger key.
    fn fill_eytzinger(&mut self, lo: usize, m: usize, k: usize, cursor: &mut usize, packed: bool) {
        if k <= m {
            self.fill_eytzinger(lo, m, k << 1, cursor, packed);
            let src_slot: usize = lo + *cursor;
            let dst: usize = lo + k;
            {
                let Self {
                    ring_hashes,
                    ring_nodes,
                    eytzinger_keys,
                    eytzinger_nodes,
                    eytzinger_slots,
                    ..
                } = self;
                let h: u64 = ring_hashes[src_slot];
                let n: u32 = ring_nodes[src_slot];
                if packed {
                    eytzinger_keys[dst] = (h << RADIX_BITS) | u64::from(n);
                } else {
                    eytzinger_keys[dst] = h;
                    eytzinger_nodes[dst] = n;
                }
                eytzinger_slots[dst] = src_slot as u32;
            }
            *cursor += 1;
            self.fill_eytzinger(lo, m, (k << 1) + 1, cursor, packed);
        }
    }

    /// Rebuilds the adaptive L1-resident radix prefix table (`12`-bit or `14`-bit) and per-bucket packed Eytzinger BFS arrays.
    fn rebuild_radix_index(&mut self) {
        let (any_large, packed, num_buckets): (bool, bool, usize) = {
            let Self {
                values,
                ring_hashes,
                ring_nodes,
                ring_packed,
                ring_packed32,
                radix_inline,
                eytzinger_keys,
                eytzinger_nodes,
                eytzinger_slots,
                radix_offsets,
                radix_shift,
                ..
            } = self;
            let n: usize = ring_hashes.len();
            if n == 0 {
                radix_offsets.clear();
                *radix_shift = RADIX_SHIFT;
                ring_packed.clear();
                ring_packed32.clear();
                radix_inline.clear();
                eytzinger_keys.clear();
                eytzinger_nodes.clear();
                eytzinger_slots.clear();
                return;
            }
            let (buckets, shift): (usize, u32) = if n >= RADIX_XLARGE_MIN_VNODES {
                (RADIX_BUCKETS_XLARGE, RADIX_SHIFT_XLARGE)
            } else if n >= RADIX_LARGE_MIN_VNODES {
                (RADIX_BUCKETS_LARGE, RADIX_SHIFT_LARGE)
            } else if n >= RADIX_MED_MIN_VNODES {
                (RADIX_BUCKETS_MED, RADIX_SHIFT_MED)
            } else {
                (RADIX_BUCKETS, RADIX_SHIFT)
            };
            *radix_shift = shift;
            let can_pack: bool = values.len() <= PACKED_NODE_LIMIT;
            let rh_ptr: *const u64 = ring_hashes.as_ptr();
            let rn_ptr: *const u32 = ring_nodes.as_ptr();
            radix_offsets.clear();
            radix_offsets.reserve(buckets + 1);
            let off_ptr: *mut u32 = radix_offsets.as_mut_ptr();
            let mut max_cnt: usize = 0;
            if can_pack {
                let key6_shift: u32 = shift - INLINE32_KEY_BITS;
                let first_node: u32 = unsafe { *rn_ptr };
                radix_inline.clear();
                radix_inline.reserve(buckets);
                let inl_ptr: *mut u32 = radix_inline.as_mut_ptr();
                let mut cur_b: usize = 0;
                let mut i: usize = 0;
                while i < n {
                    let h0: u64 = unsafe { *rh_ptr.add(i) };
                    let b: usize = (h0 >> shift) as usize;
                    let lo: usize = i;
                    if cur_b < b {
                        let nxt0: u32 = unsafe { *rn_ptr.add(lo) };
                        let empty_entry: u32 = (INLINE32_EMPTY_KEY << INLINE32_KEY_SHIFT)
                            | (nxt0 << RADIX_BITS)
                            | nxt0;
                        while cur_b < b {
                            unsafe {
                                off_ptr.add(cur_b).write(lo as u32);
                                inl_ptr.add(cur_b).write(empty_entry);
                            }
                            cur_b += 1;
                        }
                    }
                    unsafe {
                        off_ptr.add(b).write(lo as u32);
                    }
                    i += 1;
                    while i < n && ((unsafe { *rh_ptr.add(i) } >> shift) as usize) == b {
                        i += 1;
                    }
                    let cnt: usize = i - lo;
                    max_cnt = max_cnt.max(cnt);
                    let entry: u32 = if cnt == 1 {
                        let key6: u32 = ((h0 >> key6_shift) as u32) & INLINE32_KEY_MASK;
                        let n_le: u32 = unsafe { *rn_ptr.add(lo) };
                        let n_gt: u32 = if i < n {
                            unsafe { *rn_ptr.add(i) }
                        } else {
                            first_node
                        };
                        (key6 << INLINE32_KEY_SHIFT) | (n_gt << RADIX_BITS) | n_le
                    } else {
                        INLINE32_OVERFLOW_TAG | ((cnt as u32) << INLINE32_CNT_SHIFT) | (lo as u32)
                    };
                    unsafe {
                        inl_ptr.add(b).write(entry);
                    }
                    cur_b = b + 1;
                }
                let empty_entry: u32 = (INLINE32_EMPTY_KEY << INLINE32_KEY_SHIFT)
                    | (first_node << RADIX_BITS)
                    | first_node;
                while cur_b < buckets {
                    unsafe {
                        off_ptr.add(cur_b).write(n as u32);
                        inl_ptr.add(cur_b).write(empty_entry);
                    }
                    cur_b += 1;
                }
                unsafe {
                    off_ptr.add(buckets).write(n as u32);
                    radix_offsets.set_len(buckets + 1);
                    radix_inline.set_len(buckets);
                }
            } else {
                let mut cur_b: usize = 0;
                let mut i: usize = 0;
                while i < n {
                    let b: usize = (unsafe { *rh_ptr.add(i) } >> shift) as usize;
                    let lo: usize = i;
                    while cur_b <= b {
                        unsafe {
                            off_ptr.add(cur_b).write(lo as u32);
                        }
                        cur_b += 1;
                    }
                    i += 1;
                    while i < n && ((unsafe { *rh_ptr.add(i) } >> shift) as usize) == b {
                        i += 1;
                    }
                    max_cnt = max_cnt.max(i - lo);
                }
                while cur_b <= buckets {
                    unsafe {
                        off_ptr.add(cur_b).write(n as u32);
                    }
                    cur_b += 1;
                }
                unsafe {
                    radix_offsets.set_len(buckets + 1);
                }
                radix_inline.clear();
            }
            let large: bool = max_cnt > EYTZINGER_MIN_BUCKET;
            if can_pack {
                if !large {
                    ring_packed.clear();
                    let key20_shift: u32 = shift - PACKED32_KEY_BITS;
                    ring_packed32.clear();
                    ring_packed32.reserve(n + PACKED_PAD_WORDS);
                    let p32_ptr: *mut u32 = ring_packed32.as_mut_ptr();
                    let mut i: usize = 0;
                    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
                    unsafe {
                        let v_neg_shift: int64x2_t = vdupq_n_s64(-(key20_shift as i64));
                        while i + 8 <= n {
                            let s01: uint64x2_t = vshlq_u64(vld1q_u64(rh_ptr.add(i)), v_neg_shift);
                            let s23: uint64x2_t =
                                vshlq_u64(vld1q_u64(rh_ptr.add(i + 2)), v_neg_shift);
                            let s45: uint64x2_t =
                                vshlq_u64(vld1q_u64(rh_ptr.add(i + 4)), v_neg_shift);
                            let s67: uint64x2_t =
                                vshlq_u64(vld1q_u64(rh_ptr.add(i + 6)), v_neg_shift);
                            let k03: uint32x4_t = vshlq_n_u32::<12>(vuzp1q_u32(
                                vreinterpretq_u32_u64(s01),
                                vreinterpretq_u32_u64(s23),
                            ));
                            let k47: uint32x4_t = vshlq_n_u32::<12>(vuzp1q_u32(
                                vreinterpretq_u32_u64(s45),
                                vreinterpretq_u32_u64(s67),
                            ));
                            vst1q_u32(p32_ptr.add(i), vorrq_u32(k03, vld1q_u32(rn_ptr.add(i))));
                            vst1q_u32(
                                p32_ptr.add(i + 4),
                                vorrq_u32(k47, vld1q_u32(rn_ptr.add(i + 4))),
                            );
                            i += 8;
                        }
                    }
                    #[cfg(target_arch = "x86_64")]
                    unsafe {
                        let v_shift: __m128i = _mm_cvtsi64_si128(key20_shift as i64);
                        while i + 4 <= n {
                            let s01: __m128i = _mm_srl_epi64(
                                _mm_loadu_si128(rh_ptr.add(i).cast::<__m128i>()),
                                v_shift,
                            );
                            let s23: __m128i = _mm_srl_epi64(
                                _mm_loadu_si128(rh_ptr.add(i + 2).cast::<__m128i>()),
                                v_shift,
                            );
                            let p01: __m128i = _mm_shuffle_epi32::<0x08>(s01);
                            let p23: __m128i = _mm_shuffle_epi32::<0x80>(s23);
                            let k03: __m128i = _mm_slli_epi32::<12>(_mm_or_si128(
                                _mm_and_si128(p01, _mm_cvtsi64_si128(-1i64)),
                                _mm_andnot_si128(_mm_cvtsi64_si128(-1i64), p23),
                            ));
                            let nodes: __m128i = _mm_loadu_si128(rn_ptr.add(i).cast::<__m128i>());
                            _mm_storeu_si128(
                                p32_ptr.add(i).cast::<__m128i>(),
                                _mm_or_si128(k03, nodes),
                            );
                            i += 4;
                        }
                    }
                    while i < n {
                        unsafe {
                            p32_ptr.add(i).write(
                                (((*rh_ptr.add(i) >> key20_shift) as u32) << RADIX_BITS)
                                    | *rn_ptr.add(i),
                            );
                        }
                        i += 1;
                    }
                    unsafe {
                        p32_ptr.add(n).write(*p32_ptr);
                        let mut pad: usize = 1;
                        while pad < PACKED_PAD_WORDS {
                            p32_ptr.add(n + pad).write(0);
                            pad += 1;
                        }
                        ring_packed32.set_len(n + PACKED_PAD_WORDS);
                    }
                } else {
                    ring_packed32.clear();
                    radix_inline.clear();
                    ring_packed.clear();
                    ring_packed.reserve(n + PACKED_PAD_WORDS);
                    let p64_ptr: *mut u64 = ring_packed.as_mut_ptr();
                    let mut i: usize = 0;
                    while i + 4 <= n {
                        unsafe {
                            p64_ptr
                                .add(i)
                                .write((*rh_ptr.add(i) << RADIX_BITS) | u64::from(*rn_ptr.add(i)));
                            p64_ptr.add(i + 1).write(
                                (*rh_ptr.add(i + 1) << RADIX_BITS) | u64::from(*rn_ptr.add(i + 1)),
                            );
                            p64_ptr.add(i + 2).write(
                                (*rh_ptr.add(i + 2) << RADIX_BITS) | u64::from(*rn_ptr.add(i + 2)),
                            );
                            p64_ptr.add(i + 3).write(
                                (*rh_ptr.add(i + 3) << RADIX_BITS) | u64::from(*rn_ptr.add(i + 3)),
                            );
                        }
                        i += 4;
                    }
                    while i < n {
                        unsafe {
                            p64_ptr
                                .add(i)
                                .write((*rh_ptr.add(i) << RADIX_BITS) | u64::from(*rn_ptr.add(i)));
                        }
                        i += 1;
                    }
                    unsafe {
                        p64_ptr.add(n).write(*p64_ptr);
                        let mut pad: usize = 1;
                        while pad < PACKED_PAD_WORDS {
                            p64_ptr.add(n + pad).write(0);
                            pad += 1;
                        }
                        ring_packed.set_len(n + PACKED_PAD_WORDS);
                    }
                }
            } else {
                ring_packed.clear();
                ring_packed32.clear();
            }
            if !large {
                eytzinger_keys.clear();
                eytzinger_nodes.clear();
                eytzinger_slots.clear();
            } else {
                eytzinger_keys.resize(n + 1, 0);
                if can_pack {
                    eytzinger_nodes.clear();
                } else {
                    eytzinger_nodes.resize(n + 1, 0);
                }
                eytzinger_slots.resize(n + 1, 0);
            }
            (large, can_pack, buckets)
        };
        if !any_large {
            return;
        }
        let mut bucket: usize = 0;
        while bucket < num_buckets {
            let (lo, m): (usize, usize) = {
                let Self { radix_offsets, .. } = self;
                let s: usize = radix_offsets[bucket] as usize;
                let e: usize = radix_offsets[bucket + 1] as usize;
                (s, e - s)
            };
            if m > EYTZINGER_MIN_BUCKET {
                let mut in_order: usize = 0;
                self.fill_eytzinger(lo, m, 1, &mut in_order, packed);
            }
            bucket += 1;
        }
    }

    /// Issues a non-faulting L1 cache read prefetch hint for `ptr`.
    ///
    /// # Arguments
    ///
    /// - `*const T` - Address of the future cache line to prefetch.
    #[inline(always)]
    unsafe fn prefetch_l1<T>(ptr: *const T) {
        #[cfg(target_arch = "aarch64")]
        // SAFETY: `prfm pldl1keep` is an architectural non-faulting prefetch hint on ARMv8.
        unsafe {
            asm!(
                "prfm pldl1keep, [{ptr}]",
                ptr = in(reg) ptr,
                options(nostack, preserves_flags, readonly),
            );
        }
        #[cfg(target_arch = "x86_64")]
        // SAFETY: `prefetcht0` is an architectural non-faulting prefetch hint on x86_64.
        unsafe {
            _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            let _: *const T = ptr;
        }
    }

    /// Resolves radix bucket bounds `(lo, hi)` for `hash` and issues L1 cache prefetch hints for its backing data.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `(u32, u32)` - Inclusive start `lo` and exclusive end `hi` of the radix bucket.
    #[inline(always)]
    fn prefetch_and_resolve_bucket(&self, hash: u64) -> (u32, u32) {
        let Self {
            ring_hashes,
            ring_packed,
            eytzinger_keys,
            radix_offsets,
            radix_shift,
            ..
        } = self;
        let b: usize = (hash >> *radix_shift) as usize;
        let lo_u32: u32 = unsafe { *radix_offsets.get_unchecked(b) };
        let hi_u32: u32 = unsafe { *radix_offsets.get_unchecked(b + 1) };
        let lo: usize = lo_u32 as usize;
        let hi: usize = hi_u32 as usize;
        let m: usize = hi - lo;
        if m <= EYTZINGER_MIN_BUCKET {
            let base: *const u64 = if !ring_packed.is_empty() {
                ring_packed.as_ptr()
            } else {
                ring_hashes.as_ptr()
            };
            unsafe {
                Self::prefetch_l1(base.add(lo));
                if m > 8 {
                    Self::prefetch_l1(base.add(hi - 1));
                }
            }
        } else {
            let base_ptr: *const u64 = unsafe { eytzinger_keys.as_ptr().add(lo) };
            unsafe {
                Self::prefetch_l1(base_ptr.add(1));
                Self::prefetch_l1(base_ptr.add(16));
            }
        }
        (lo_u32, hi_u32)
    }

    /// Scans a small sorted bucket `[lo..hi)` branchlessly using AVX2 64-bit vector comparisons.
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Base pointer to `self.ring_hashes` or `self.ring_packed`.
    /// - `usize` - Inclusive bucket start index.
    /// - `usize` - Exclusive bucket end index.
    /// - `u64` - Target comparison key.
    ///
    /// # Returns
    ///
    /// - `usize` - Index in `lo..=hi` (`hi` when `target` exceeds every element in `[lo..hi)`).
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn linear_lower_bound_avx2(
        hashes_ptr: *const u64,
        lo: usize,
        hi: usize,
        target: u64,
    ) -> usize {
        let sign: __m256i = _mm256_set1_epi64x(i64::MIN);
        let vt: __m256i = _mm256_set1_epi64x((target ^ (1u64 << 63)) as i64);
        let mut acc: __m256i = _mm256_set1_epi64x(0);
        let mut cur: usize = lo;
        while cur + 8 <= hi {
            let p: *const __m256i = unsafe { hashes_ptr.add(cur).cast::<__m256i>() };
            let v0: __m256i = _mm256_xor_si256(unsafe { _mm256_loadu_si256(p) }, sign);
            let v1: __m256i = _mm256_xor_si256(unsafe { _mm256_loadu_si256(p.add(1)) }, sign);
            acc = _mm256_add_epi64(
                acc,
                _mm256_add_epi64(_mm256_cmpgt_epi64(vt, v0), _mm256_cmpgt_epi64(vt, v1)),
            );
            cur += 8;
        }
        while cur + 4 <= hi {
            let p: *const __m256i = unsafe { hashes_ptr.add(cur).cast::<__m256i>() };
            let v0: __m256i = _mm256_xor_si256(unsafe { _mm256_loadu_si256(p) }, sign);
            acc = _mm256_add_epi64(acc, _mm256_cmpgt_epi64(vt, v0));
            cur += 4;
        }
        let mut lanes: [u64; 4] = [0u64; 4];
        unsafe {
            _mm256_storeu_si256(lanes.as_mut_ptr().cast::<__m256i>(), acc);
        }
        let mut lt_count: usize = lanes[0]
            .wrapping_add(lanes[1])
            .wrapping_add(lanes[2])
            .wrapping_add(lanes[3])
            .wrapping_neg() as usize;
        while cur < hi {
            lt_count += usize::from(unsafe { *hashes_ptr.add(cur) } < target);
            cur += 1;
        }
        lo + lt_count
    }

    /// Scans a small sorted bucket `[lo..hi)` branchlessly via SIMD (`vcltq_u64` / `_mm256_cmpgt_epi64`) or unrolled 4-way GPR comparison count.
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Base pointer to `self.ring_hashes` or `self.ring_packed`.
    /// - `usize` - Inclusive bucket start index.
    /// - `usize` - Exclusive bucket end index.
    /// - `u64` - Target key hash.
    ///
    /// # Returns
    ///
    /// - `usize` - Index in `lo..=hi` (`hi` when `target` exceeds every element in `[lo..hi)`).
    #[inline(always)]
    unsafe fn linear_lower_bound_branchless<const PADDED_16: bool>(
        hashes_ptr: *const u64,
        lo: usize,
        hi: usize,
        target: u64,
    ) -> usize {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let m: usize = hi - lo;
            if PADDED_16 && m <= 4 {
                let p: *const u64 = unsafe { hashes_ptr.add(lo) };
                let c0: usize = usize::from(unsafe { *p } < target) & usize::from(m > 0);
                let c1: usize = usize::from(unsafe { *p.add(1) } < target) & usize::from(m > 1);
                let c2: usize = usize::from(unsafe { *p.add(2) } < target) & usize::from(m > 2);
                let c3: usize = usize::from(unsafe { *p.add(3) } < target) & usize::from(m > 3);
                return lo + (c0 + c1) + (c2 + c3);
            }
            let vt: uint64x2_t = unsafe { vdupq_n_u64(target) };
            if PADDED_16 && m <= 8 {
                let p: *const u64 = unsafe { hashes_ptr.add(lo) };
                let c0: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p), vt) };
                let c1: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(2)), vt) };
                let c2: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(4)), vt) };
                let c3: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(6)), vt) };
                let w01: uint32x4_t =
                    unsafe { vuzp1q_u32(vreinterpretq_u32_u64(c0), vreinterpretq_u32_u64(c1)) };
                let w23: uint32x4_t =
                    unsafe { vuzp1q_u32(vreinterpretq_u32_u64(c2), vreinterpretq_u32_u64(c3)) };
                let h03: uint16x8_t =
                    unsafe { vuzp1q_u16(vreinterpretq_u16_u32(w01), vreinterpretq_u16_u32(w23)) };
                let ones: uint16x8_t =
                    unsafe { vld1q_u16(LANE_ONES_U16_8.get_unchecked(m).as_ptr()) };
                let lt_count: usize = unsafe { vaddvq_u16(vandq_u16(h03, ones)) } as usize;
                return lo + lt_count;
            }
            if PADDED_16 && m <= 16 {
                let p: *const u64 = unsafe { hashes_ptr.add(lo) };
                let c0: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p), vt) };
                let c1: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(2)), vt) };
                let c2: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(4)), vt) };
                let c3: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(6)), vt) };
                let c4: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(8)), vt) };
                let c5: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(10)), vt) };
                let c6: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(12)), vt) };
                let c7: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(14)), vt) };
                let w01: uint32x4_t =
                    unsafe { vuzp1q_u32(vreinterpretq_u32_u64(c0), vreinterpretq_u32_u64(c1)) };
                let w23: uint32x4_t =
                    unsafe { vuzp1q_u32(vreinterpretq_u32_u64(c2), vreinterpretq_u32_u64(c3)) };
                let w45: uint32x4_t =
                    unsafe { vuzp1q_u32(vreinterpretq_u32_u64(c4), vreinterpretq_u32_u64(c5)) };
                let w67: uint32x4_t =
                    unsafe { vuzp1q_u32(vreinterpretq_u32_u64(c6), vreinterpretq_u32_u64(c7)) };
                let h03: uint16x8_t =
                    unsafe { vuzp1q_u16(vreinterpretq_u16_u32(w01), vreinterpretq_u16_u32(w23)) };
                let h47: uint16x8_t =
                    unsafe { vuzp1q_u16(vreinterpretq_u16_u32(w45), vreinterpretq_u16_u32(w67)) };
                let b015: uint8x16_t =
                    unsafe { vuzp1q_u8(vreinterpretq_u8_u16(h03), vreinterpretq_u8_u16(h47)) };
                let ones: uint8x16_t = unsafe { vld1q_u8(LANE_ONES_16.get_unchecked(m).as_ptr()) };
                let lt_count: usize = unsafe { vaddvq_u8(vandq_u8(b015, ones)) } as usize;
                return lo + lt_count;
            }
            let mut acc0: uint64x2_t = unsafe { vdupq_n_u64(0) };
            let mut acc1: uint64x2_t = unsafe { vdupq_n_u64(0) };
            let mut cur: usize = lo;
            while cur + 8 <= hi {
                let p: *const u64 = unsafe { hashes_ptr.add(cur) };
                let c0: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p), vt) };
                let c1: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(2)), vt) };
                let c2: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(4)), vt) };
                let c3: uint64x2_t = unsafe { vcltq_u64(vld1q_u64(p.add(6)), vt) };
                acc0 = unsafe { vaddq_u64(acc0, vaddq_u64(c0, c1)) };
                acc1 = unsafe { vaddq_u64(acc1, vaddq_u64(c2, c3)) };
                cur += 8;
            }
            let mut sum: uint64x2_t = unsafe { vaddq_u64(acc0, acc1) };
            while cur + 2 <= hi {
                let p: *const u64 = unsafe { hashes_ptr.add(cur) };
                sum = unsafe { vaddq_u64(sum, vcltq_u64(vld1q_u64(p), vt)) };
                cur += 2;
            }
            let mut lt_count: usize = unsafe {
                vgetq_lane_u64(sum, 0)
                    .wrapping_add(vgetq_lane_u64(sum, 1))
                    .wrapping_neg()
            } as usize;
            if cur < hi {
                lt_count += usize::from(unsafe { *hashes_ptr.add(cur) } < target);
            }
            lo + lt_count
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
            {
                return unsafe { Self::linear_lower_bound_avx2(hashes_ptr, lo, hi, target) };
            }
            #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
            {
                #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
                if hi - lo >= 8 && is_x86_feature_detected!("avx2") {
                    return unsafe { Self::linear_lower_bound_avx2(hashes_ptr, lo, hi, target) };
                }
                let mut cur: usize = lo;
                let mut lt_count: usize = 0;
                while cur + 4 <= hi {
                    let p: *const u64 = unsafe { hashes_ptr.add(cur) };
                    let c0: usize = usize::from(unsafe { *p } < target);
                    let c1: usize = usize::from(unsafe { *p.add(1) } < target);
                    let c2: usize = usize::from(unsafe { *p.add(2) } < target);
                    let c3: usize = usize::from(unsafe { *p.add(3) } < target);
                    lt_count += (c0 + c1) + (c2 + c3);
                    cur += 4;
                }
                while cur < hi {
                    lt_count += usize::from(unsafe { *hashes_ptr.add(cur) } < target);
                    cur += 1;
                }
                lo + lt_count
            }
        }
    }

    /// Runs unrolled branchless Eytzinger BFS lower-bound search with 4-level software prefetch on `[lo..lo + m)` (`m > 16`).
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Base pointer to `eytzinger_keys[lo]` (`m > EYTZINGER_MIN_BUCKET`).
    /// - `usize` - Number of elements in the bucket (`> EYTZINGER_MIN_BUCKET`).
    /// - `u64` - Target comparison key (`target << 12` when packed, else raw `target`).
    ///
    /// # Returns
    ///
    /// - `usize` - 1-based Eytzinger position of first key `>= target_key`, or `0` if `target_key` exceeds all entries.
    #[inline(always)]
    unsafe fn eytzinger_lower_bound(base_ptr: *const u64, m: usize, target_key: u64) -> usize {
        unsafe {
            Self::prefetch_l1(base_ptr.add(16));
        }
        let mut k: usize = 1;
        k = (k << 1) + usize::from(unsafe { *base_ptr.add(k) } < target_key);
        unsafe {
            Self::prefetch_l1(base_ptr.add(k << 4));
        }
        k = (k << 1) + usize::from(unsafe { *base_ptr.add(k) } < target_key);
        k = (k << 1) + usize::from(unsafe { *base_ptr.add(k) } < target_key);
        k = (k << 1) + usize::from(unsafe { *base_ptr.add(k) } < target_key);
        while k <= m {
            unsafe {
                Self::prefetch_l1(base_ptr.add(k << 4));
            }
            let h: u64 = unsafe { *base_ptr.add(k) };
            k = (k << 1) + usize::from(h < target_key);
        }
        k >> ((!k).trailing_zeros() + 1)
    }

    /// Resolves the first ring index `>= target` via 12-bit radix + branchless linear / packed Eytzinger BFS search.
    ///
    /// # Arguments
    ///
    /// - `u64` - Target key hash.
    ///
    /// # Returns
    ///
    /// - `usize` - Ring slot index in `0..ring_hashes.len()`.
    #[inline(always)]
    fn locate_slot(&self, target: u64) -> usize {
        let Self {
            ring_hashes,
            eytzinger_keys,
            eytzinger_nodes,
            eytzinger_slots,
            radix_offsets,
            radix_shift,
            ..
        } = self;
        let ring_len: usize = ring_hashes.len();
        let b: usize = (target >> *radix_shift) as usize;
        let lo: usize = unsafe { *radix_offsets.get_unchecked(b) as usize };
        let hi: usize = unsafe { *radix_offsets.get_unchecked(b + 1) as usize };
        let m: usize = hi - lo;
        if m == 0 {
            return if hi == ring_len { 0 } else { hi };
        }
        if m <= EYTZINGER_MIN_BUCKET {
            let pos: usize = if lo + EYTZINGER_MIN_BUCKET <= ring_len {
                unsafe {
                    Self::linear_lower_bound_branchless::<true>(
                        ring_hashes.as_ptr(),
                        lo,
                        hi,
                        target,
                    )
                }
            } else {
                unsafe {
                    Self::linear_lower_bound_branchless::<false>(
                        ring_hashes.as_ptr(),
                        lo,
                        hi,
                        target,
                    )
                }
            };
            return if pos < hi {
                pos
            } else if hi == ring_len {
                0
            } else {
                hi
            };
        }
        let target_key: u64 = if eytzinger_nodes.is_empty() {
            target << RADIX_BITS
        } else {
            target
        };
        let idx: usize =
            unsafe { Self::eytzinger_lower_bound(eytzinger_keys.as_ptr().add(lo), m, target_key) };
        if idx != 0 {
            return unsafe { *eytzinger_slots.get_unchecked(lo + idx) as usize };
        }
        if hi == ring_len { 0 } else { hi }
    }

    /// Inserts or replaces a physical node with unit weight (`1`).
    ///
    /// # Arguments
    ///
    /// - `S` - Stable node identifier string.
    /// - `N` - Node payload value.
    pub fn add_node<S>(&mut self, id: S, value: N)
    where
        S: Into<String>,
    {
        self.add_weighted_node(id, value, 1);
    }

    /// Inserts or replaces a physical node with an explicit relative `weight` (`>= 1`).
    ///
    /// # Arguments
    ///
    /// - `S` - Stable node identifier string.
    /// - `N` - Node payload value.
    /// - `usize` - Positive weight scaling virtual node count.
    pub fn add_weighted_node<S>(&mut self, id: S, value: N, weight: usize)
    where
        S: Into<String>,
    {
        let id_str: String = id.into();
        let effective_weight: usize = weight.max(1);
        let Self {
            node_meta,
            node_index,
            values,
            ..
        } = self;
        if let Some(&pos) = node_index.get(&id_str) {
            let same_weight: bool = node_meta[pos].weight == effective_weight;
            values[pos] = value;
            node_meta[pos].weight = effective_weight;
            if !same_weight {
                self.rebuild_ring();
            }
            return;
        }
        let node_idx: usize = node_meta.len();
        let _: Option<usize> = node_index.insert(id_str.clone(), node_idx);
        node_meta.push(RingNodeMeta {
            id: id_str,
            weight: effective_weight,
        });
        values.push(value);
        self.merge_new_node(node_idx);
    }

    /// Removes the physical node matching `id` if present.
    ///
    /// # Arguments
    ///
    /// - `&str` - Node identifier to remove.
    ///
    /// # Returns
    ///
    /// - `Option<N>` - The removed node payload, or `None` if absent.
    pub fn remove_node(&mut self, id: &str) -> Option<N> {
        let Self {
            node_meta,
            node_index,
            values,
            ..
        } = self;
        let pos: usize = node_index.remove(id)?;
        let _: RingNodeMeta = node_meta.swap_remove(pos);
        let removed: N = values.swap_remove(pos);
        let moved_from: u32 = node_meta.len() as u32;
        if pos < node_meta.len() {
            let _: Option<usize> = node_index.insert(node_meta[pos].id.clone(), pos);
        }
        self.compact_after_swap_remove(pos as u32, moved_from);
        Some(removed)
    }

    /// Compacts sorted ring arrays in-place after `swap_remove(removed_idx)` without rehashing or resorting.
    ///
    /// # Arguments
    ///
    /// - `u32` - Removed node index that now holds the formerly last node (if `removed_idx < moved_from`).
    /// - `u32` - Former index of the last node prior to `swap_remove`.
    fn compact_after_swap_remove(&mut self, removed_idx: u32, moved_from: u32) {
        let Self {
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let old_len: usize = ring_hashes.len();
        let h_ptr: *mut u64 = ring_hashes.as_mut_ptr();
        let n_ptr: *mut u32 = ring_nodes.as_mut_ptr();
        let mut write: usize = 0;
        let mut read: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let v_rem: uint32x4_t = vdupq_n_u32(removed_idx);
            let v_mov: uint32x4_t = vdupq_n_u32(moved_from);
            while read + 8 <= old_len {
                let n0: uint32x4_t = vld1q_u32(n_ptr.add(read));
                let n1: uint32x4_t = vld1q_u32(n_ptr.add(read + 4));
                let hit_rem: uint32x4_t = vorrq_u32(vceqq_u32(n0, v_rem), vceqq_u32(n1, v_rem));
                if vmaxvq_u32(hit_rem) == 0 {
                    let r0: uint32x4_t = vbslq_u32(vceqq_u32(n0, v_mov), v_rem, n0);
                    let r1: uint32x4_t = vbslq_u32(vceqq_u32(n1, v_mov), v_rem, n1);
                    vst1q_u32(n_ptr.add(write), r0);
                    vst1q_u32(n_ptr.add(write + 4), r1);
                    if write != read {
                        let h0: uint64x2_t = vld1q_u64(h_ptr.add(read));
                        let h1: uint64x2_t = vld1q_u64(h_ptr.add(read + 2));
                        let h2: uint64x2_t = vld1q_u64(h_ptr.add(read + 4));
                        let h3: uint64x2_t = vld1q_u64(h_ptr.add(read + 6));
                        vst1q_u64(h_ptr.add(write), h0);
                        vst1q_u64(h_ptr.add(write + 2), h1);
                        vst1q_u64(h_ptr.add(write + 4), h2);
                        vst1q_u64(h_ptr.add(write + 6), h3);
                    }
                    write += 8;
                    read += 8;
                } else {
                    let block_end: usize = read + 8;
                    while read < block_end {
                        let node: u32 = *n_ptr.add(read);
                        if node != removed_idx {
                            let remapped: u32 = if node == moved_from {
                                removed_idx
                            } else {
                                node
                            };
                            *h_ptr.add(write) = *h_ptr.add(read);
                            *n_ptr.add(write) = remapped;
                            write += 1;
                        }
                        read += 1;
                    }
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let v_rem: __m128i = _mm_set1_epi32(removed_idx as i32);
            let v_mov: __m128i = _mm_set1_epi32(moved_from as i32);
            while read + 4 <= old_len {
                let n0: __m128i = _mm_loadu_si128(n_ptr.add(read).cast::<__m128i>());
                if _mm_movemask_epi8(_mm_cmpeq_epi32(n0, v_rem)) == 0 {
                    let m: __m128i = _mm_cmpeq_epi32(n0, v_mov);
                    let remapped: __m128i =
                        _mm_or_si128(_mm_and_si128(m, v_rem), _mm_andnot_si128(m, n0));
                    _mm_storeu_si128(n_ptr.add(write).cast::<__m128i>(), remapped);
                    if write != read {
                        let h0: __m128i = _mm_loadu_si128(h_ptr.add(read).cast::<__m128i>());
                        let h1: __m128i = _mm_loadu_si128(h_ptr.add(read + 2).cast::<__m128i>());
                        _mm_storeu_si128(h_ptr.add(write).cast::<__m128i>(), h0);
                        _mm_storeu_si128(h_ptr.add(write + 2).cast::<__m128i>(), h1);
                    }
                    write += 4;
                    read += 4;
                } else {
                    let block_end: usize = read + 4;
                    while read < block_end {
                        let node: u32 = *n_ptr.add(read);
                        if node != removed_idx {
                            let remapped: u32 = if node == moved_from {
                                removed_idx
                            } else {
                                node
                            };
                            *h_ptr.add(write) = *h_ptr.add(read);
                            *n_ptr.add(write) = remapped;
                            write += 1;
                        }
                        read += 1;
                    }
                }
            }
        }
        while read < old_len {
            let node: u32 = unsafe { *n_ptr.add(read) };
            if node != removed_idx {
                let remapped: u32 = if node == moved_from {
                    removed_idx
                } else {
                    node
                };
                unsafe {
                    *h_ptr.add(write) = *h_ptr.add(read);
                    *n_ptr.add(write) = remapped;
                }
                write += 1;
            }
            read += 1;
        }
        ring_hashes.truncate(write);
        ring_nodes.truncate(write);
        self.rebuild_radix_index();
    }

    /// Builds a consistent hash ring from an iterator of `(id, value, weight)` entries in a single `O(N*V log(N*V))` sort.
    ///
    /// # Arguments
    ///
    /// - `usize` - Virtual nodes per weight unit (clamped to `>= 1`).
    /// - `I` - Iterator yielding `(id, value, weight)` tuples.
    ///
    /// # Returns
    ///
    /// - `Self` - Populated consistent hash ring.
    pub fn from_nodes<I, S>(virtual_nodes: usize, nodes: I) -> Self
    where
        I: IntoIterator<Item = (S, N, usize)>,
        S: Into<String>,
    {
        let mut ring: Self = Self::new(virtual_nodes);
        ring.add_nodes_batch(nodes);
        ring
    }

    /// Inserts or replaces a batch of `(id, value, weight)` entries and rebuilds the ring once.
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding `(id, value, weight)` tuples.
    pub fn add_nodes_batch<I, S>(&mut self, nodes: I)
    where
        I: IntoIterator<Item = (S, N, usize)>,
        S: Into<String>,
    {
        let mut changed: bool = false;
        let Self {
            node_meta,
            node_index,
            values,
            ..
        } = self;
        for (id, value, weight) in nodes {
            let id_str: String = id.into();
            let effective_weight: usize = weight.max(1);
            if let Some(&pos) = node_index.get(&id_str) {
                if node_meta[pos].weight != effective_weight {
                    node_meta[pos].weight = effective_weight;
                    changed = true;
                }
                values[pos] = value;
            } else {
                let node_idx: usize = node_meta.len();
                let _: Option<usize> = node_index.insert(id_str.clone(), node_idx);
                node_meta.push(RingNodeMeta {
                    id: id_str,
                    weight: effective_weight,
                });
                values.push(value);
                changed = true;
            }
        }
        if changed {
            self.rebuild_ring();
        }
    }

    /// Returns whether a physical node with identifier `id` is present in the ring.
    ///
    /// # Arguments
    ///
    /// - `&str` - Node identifier to check.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `id` exists.
    pub fn contains_node(&self, id: &str) -> bool {
        let Self { node_index, .. } = self;
        node_index.contains_key(id)
    }

    /// Returns a borrowed reference to the payload of physical node `id`, if present.
    ///
    /// # Arguments
    ///
    /// - `&str` - Node identifier to look up.
    ///
    /// # Returns
    ///
    /// - `Option<&N>` - Borrowed node payload, or `None` if absent.
    pub fn get_node(&self, id: &str) -> Option<&N> {
        let Self {
            node_index, values, ..
        } = self;
        let &pos: &usize = node_index.get(id)?;
        Some(&values[pos])
    }

    /// Iterates over all physical nodes currently in the ring as `(id, value, weight)`.
    ///
    /// # Returns
    ///
    /// - `impl Iterator<Item = (&str, &N, usize)>` - Iterator over physical node metadata and payloads.
    pub fn iter_nodes(&self) -> impl Iterator<Item = (&str, &N, usize)> {
        let Self {
            node_meta, values, ..
        } = self;
        node_meta
            .iter()
            .zip(values.iter())
            .map(|(meta, val): (&RingNodeMeta, &N)| (meta.id.as_str(), val, meta.weight))
    }

    /// Resolves the primary physical node responsible for `hash` via exact 64-bit radix + Eytzinger lookup.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `&N` - Borrowed reference to the owning physical node.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn get_by_hash_exact(&self, hash: u64) -> &N {
        let Self {
            values,
            ring_hashes,
            ring_nodes,
            ring_packed,
            eytzinger_keys,
            eytzinger_nodes,
            radix_offsets,
            radix_shift,
            ..
        } = self;
        let ring_len: usize = ring_hashes.len();
        let b: usize = (hash >> *radix_shift) as usize;
        let lo: usize = unsafe { *radix_offsets.get_unchecked(b) as usize };
        let hi: usize = unsafe { *radix_offsets.get_unchecked(b + 1) as usize };
        let m: usize = hi - lo;
        let node_idx: usize = if m <= EYTZINGER_MIN_BUCKET {
            if !ring_packed.is_empty() {
                let packed_ptr: *const u64 = ring_packed.as_ptr();
                let pos: usize = unsafe {
                    Self::linear_lower_bound_branchless::<true>(
                        packed_ptr,
                        lo,
                        hi,
                        hash << RADIX_BITS,
                    )
                };
                (unsafe { *packed_ptr.add(pos) } & PACKED_NODE_MASK) as usize
            } else {
                let pos: usize = unsafe {
                    Self::linear_lower_bound_branchless::<false>(ring_hashes.as_ptr(), lo, hi, hash)
                };
                let target_slot: usize = if pos < hi {
                    pos
                } else if hi == ring_len {
                    0
                } else {
                    hi
                };
                unsafe { *ring_nodes.get_unchecked(target_slot) as usize }
            }
        } else if eytzinger_nodes.is_empty() {
            let base_ptr: *const u64 = unsafe { eytzinger_keys.as_ptr().add(lo) };
            let idx: usize =
                unsafe { Self::eytzinger_lower_bound(base_ptr, m, hash << RADIX_BITS) };
            if idx != 0 {
                (unsafe { *base_ptr.add(idx) } & PACKED_NODE_MASK) as usize
            } else {
                (unsafe { *ring_packed.get_unchecked(hi) } & PACKED_NODE_MASK) as usize
            }
        } else {
            let idx: usize =
                unsafe { Self::eytzinger_lower_bound(eytzinger_keys.as_ptr().add(lo), m, hash) };
            if idx != 0 {
                unsafe { *eytzinger_nodes.get_unchecked(lo + idx) as usize }
            } else {
                let next_slot: usize = if hi == ring_len { 0 } else { hi };
                unsafe { *ring_nodes.get_unchecked(next_slot) as usize }
            }
        };
        unsafe { values.get_unchecked(node_idx) }
    }

    /// Resolves the primary physical node responsible for `hash` assuming the ring is non-empty.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `&N` - Borrowed reference to the owning physical node.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn get_by_hash_nonempty(&self, hash: u64) -> &N {
        let Self {
            values,
            ring_packed32,
            radix_inline,
            radix_shift,
            ..
        } = self;
        if !radix_inline.is_empty() {
            let rshift: u32 = *radix_shift;
            let entry: u32 = unsafe { *radix_inline.get_unchecked((hash >> rshift) as usize) };
            return unsafe {
                self.resolve_inline_entry(
                    hash,
                    entry,
                    rshift - INLINE32_KEY_BITS,
                    rshift - PACKED32_KEY_BITS,
                    ring_packed32.as_ptr(),
                    values.as_ptr(),
                )
            };
        }
        self.get_by_hash_exact(hash)
    }

    /// Resolves the primary physical node responsible for a precomputed 64-bit `hash`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    ///
    /// # Returns
    ///
    /// - `Option<&N>` - Borrowed reference to the owning node, or `None` if empty.
    #[inline(always)]
    pub fn get_by_hash(&self, hash: u64) -> Option<&N> {
        if self.is_empty() {
            return None;
        }
        Some(self.get_by_hash_nonempty(hash))
    }

    /// Resolves the primary physical node responsible for `key`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Key bytes to route.
    ///
    /// # Returns
    ///
    /// - `Option<&N>` - Borrowed reference to the owning node, or `None` if empty.
    #[inline(always)]
    pub fn get(&self, key: &[u8]) -> Option<&N> {
        self.get_by_hash(KetamaHasher::hash_bytes(key))
    }

    /// Runs unrolled branchless Eytzinger BFS lower-bound search assuming level 4 (`base_ptr + 16`) was already prefetched.
    ///
    /// # Arguments
    ///
    /// - `*const u64` - Base pointer to `eytzinger_keys[lo]` (`m > EYTZINGER_MIN_BUCKET`).
    /// - `usize` - Number of elements in the bucket (`> EYTZINGER_MIN_BUCKET`).
    /// - `u64` - Target comparison key (`target << 12` when packed, else raw `target`).
    ///
    /// # Returns
    ///
    /// - `usize` - 1-based Eytzinger position of first key `>= target_key`, or `0` if `target_key` exceeds all entries.
    #[inline(always)]
    unsafe fn eytzinger_lower_bound_prefetched(
        base_ptr: *const u64,
        m: usize,
        target_key: u64,
    ) -> usize {
        let mut k: usize = 1;
        k = (k << 1) + usize::from(unsafe { *base_ptr.add(k) } < target_key);
        unsafe {
            Self::prefetch_l1(base_ptr.add(k << 4));
        }
        k = (k << 1) + usize::from(unsafe { *base_ptr.add(k) } < target_key);
        k = (k << 1) + usize::from(unsafe { *base_ptr.add(k) } < target_key);
        k = (k << 1) + usize::from(unsafe { *base_ptr.add(k) } < target_key);
        while k <= m {
            unsafe {
                Self::prefetch_l1(base_ptr.add(k << 4));
            }
            let h: u64 = unsafe { *base_ptr.add(k) };
            k = (k << 1) + usize::from(h < target_key);
        }
        k >> ((!k).trailing_zeros() + 1)
    }

    /// Executes levels 1..4 of four lockstep Eytzinger BFS searches and prefetches level-6 subtrees.
    ///
    /// # Arguments
    ///
    /// - `[*const u64; 4]` - Base pointers to `eytzinger_keys[lo]` for each lane.
    /// - `[u64; 4]` - Shifted target keys `hash << RADIX_BITS` for each lane.
    ///
    /// # Returns
    ///
    /// - `[usize; 4]` - Level-5 starting indices `k in 16..=31` for each lane.
    #[inline(always)]
    unsafe fn eytzinger_4_top_half(bases: [*const u64; 4], targets: [u64; 4]) -> [usize; 4] {
        let [b0, b1, b2, b3]: [*const u64; 4] = bases;
        let [t0, t1, t2, t3]: [u64; 4] = targets;
        let mut k0: usize = 2 + usize::from(unsafe { *b0.add(1) } < t0);
        let mut k1: usize = 2 + usize::from(unsafe { *b1.add(1) } < t1);
        let mut k2: usize = 2 + usize::from(unsafe { *b2.add(1) } < t2);
        let mut k3: usize = 2 + usize::from(unsafe { *b3.add(1) } < t3);
        unsafe {
            Self::prefetch_l1(b0.wrapping_add(k0 << 4));
            Self::prefetch_l1(b1.wrapping_add(k1 << 4));
            Self::prefetch_l1(b2.wrapping_add(k2 << 4));
            Self::prefetch_l1(b3.wrapping_add(k3 << 4));
        }
        k0 = (k0 << 1) + usize::from(unsafe { *b0.add(k0) } < t0);
        k1 = (k1 << 1) + usize::from(unsafe { *b1.add(k1) } < t1);
        k2 = (k2 << 1) + usize::from(unsafe { *b2.add(k2) } < t2);
        k3 = (k3 << 1) + usize::from(unsafe { *b3.add(k3) } < t3);
        k0 = (k0 << 1) + usize::from(unsafe { *b0.add(k0) } < t0);
        k1 = (k1 << 1) + usize::from(unsafe { *b1.add(k1) } < t1);
        k2 = (k2 << 1) + usize::from(unsafe { *b2.add(k2) } < t2);
        k3 = (k3 << 1) + usize::from(unsafe { *b3.add(k3) } < t3);
        k0 = (k0 << 1) + usize::from(unsafe { *b0.add(k0) } < t0);
        k1 = (k1 << 1) + usize::from(unsafe { *b1.add(k1) } < t1);
        k2 = (k2 << 1) + usize::from(unsafe { *b2.add(k2) } < t2);
        k3 = (k3 << 1) + usize::from(unsafe { *b3.add(k3) } < t3);
        [k0, k1, k2, k3]
    }

    /// Completes levels 5+ of four lockstep Eytzinger BFS searches and writes the resolved physical nodes.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty packed consistent hash ring.
    /// - `[*const u64; 4]` - Base pointers to `eytzinger_keys[lo]` for each lane.
    /// - `[usize; 4]` - Bucket sizes `m > EYTZINGER_MIN_BUCKET` for each lane.
    /// - `[u32; 4]` - Exclusive bucket upper bounds `hi` for wrap-around fallback.
    /// - `[u64; 4]` - Shifted target keys `hash << RADIX_BITS` for each lane.
    /// - `[usize; 4]` - Level-5 starting indices from [`Self::eytzinger_4_top_half`].
    /// - `*mut Option<&'a N>` - Output slice pointer for the four resolved references.
    #[inline(always)]
    unsafe fn eytzinger_4_finish_write<'a>(
        &'a self,
        bases: [*const u64; 4],
        ms: [usize; 4],
        his: [u32; 4],
        targets: [u64; 4],
        ks: [usize; 4],
        dst: *mut Option<&'a N>,
    ) {
        let Self {
            values,
            ring_packed,
            ..
        } = self;
        let packed_ptr: *const u64 = ring_packed.as_ptr();
        let val_ptr: *const N = values.as_ptr();
        let [b0, b1, b2, b3]: [*const u64; 4] = bases;
        let [m0, m1, m2, m3]: [usize; 4] = ms;
        let [t0, t1, t2, t3]: [u64; 4] = targets;
        let [mut k0, mut k1, mut k2, mut k3]: [usize; 4] = ks;
        let min_m: usize = m0.min(m1).min(m2).min(m3);
        if min_m >= 31 {
            k0 = (k0 << 1) + usize::from(unsafe { *b0.add(k0) } < t0);
            k1 = (k1 << 1) + usize::from(unsafe { *b1.add(k1) } < t1);
            k2 = (k2 << 1) + usize::from(unsafe { *b2.add(k2) } < t2);
            k3 = (k3 << 1) + usize::from(unsafe { *b3.add(k3) } < t3);
        }
        while k0 <= m0 {
            k0 = (k0 << 1) + usize::from(unsafe { *b0.add(k0) } < t0);
        }
        while k1 <= m1 {
            k1 = (k1 << 1) + usize::from(unsafe { *b1.add(k1) } < t1);
        }
        while k2 <= m2 {
            k2 = (k2 << 1) + usize::from(unsafe { *b2.add(k2) } < t2);
        }
        while k3 <= m3 {
            k3 = (k3 << 1) + usize::from(unsafe { *b3.add(k3) } < t3);
        }
        let i0: usize = k0 >> ((!k0).trailing_zeros() + 1);
        let i1: usize = k1 >> ((!k1).trailing_zeros() + 1);
        let i2: usize = k2 >> ((!k2).trailing_zeros() + 1);
        let i3: usize = k3 >> ((!k3).trailing_zeros() + 1);
        unsafe {
            let n0: usize = (if i0 != 0 {
                *b0.add(i0)
            } else {
                *packed_ptr.add(his[0] as usize)
            } & PACKED_NODE_MASK) as usize;
            let n1: usize = (if i1 != 0 {
                *b1.add(i1)
            } else {
                *packed_ptr.add(his[1] as usize)
            } & PACKED_NODE_MASK) as usize;
            let n2: usize = (if i2 != 0 {
                *b2.add(i2)
            } else {
                *packed_ptr.add(his[2] as usize)
            } & PACKED_NODE_MASK) as usize;
            let n3: usize = (if i3 != 0 {
                *b3.add(i3)
            } else {
                *packed_ptr.add(his[3] as usize)
            } & PACKED_NODE_MASK) as usize;
            dst.write(Some(&*val_ptr.add(n0)));
            dst.add(1).write(Some(&*val_ptr.add(n1)));
            dst.add(2).write(Some(&*val_ptr.add(n2)));
            dst.add(3).write(Some(&*val_ptr.add(n3)));
        }
    }

    /// Resolves four packed nodes in parallel using 4-way lockstep Eytzinger BFS when all four buckets exceed `EYTZINGER_MIN_BUCKET`.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty consistent hash ring.
    /// - `[u64; 4]` - Four 64-bit hashes.
    /// - `[(u32, u32); 4]` - Pre-resolved `(lo, hi)` radix bucket bounds for each lane.
    /// - `bool` - Whether `ring_packed` is active.
    /// - `*mut Option<&'a N>` - Output slice pointer for the four resolved references.
    #[inline(always)]
    unsafe fn write_quad_resolved<'a>(
        &'a self,
        hs: [u64; 4],
        bnds: [(u32, u32); 4],
        is_packed: bool,
        dst: *mut Option<&'a N>,
    ) {
        let [(lo0, hi0), (lo1, hi1), (lo2, hi2), (lo3, hi3)]: [(u32, u32); 4] = bnds;
        let m0: usize = (hi0 - lo0) as usize;
        let m1: usize = (hi1 - lo1) as usize;
        let m2: usize = (hi2 - lo2) as usize;
        let m3: usize = (hi3 - lo3) as usize;
        if is_packed && m0.min(m1).min(m2).min(m3) > EYTZINGER_MIN_BUCKET {
            let Self { eytzinger_keys, .. } = self;
            let eytz_ptr: *const u64 = eytzinger_keys.as_ptr();
            let bases: [*const u64; 4] = unsafe {
                [
                    eytz_ptr.add(lo0 as usize),
                    eytz_ptr.add(lo1 as usize),
                    eytz_ptr.add(lo2 as usize),
                    eytz_ptr.add(lo3 as usize),
                ]
            };
            let targets: [u64; 4] = [
                hs[0] << RADIX_BITS,
                hs[1] << RADIX_BITS,
                hs[2] << RADIX_BITS,
                hs[3] << RADIX_BITS,
            ];
            let ks: [usize; 4] = unsafe { Self::eytzinger_4_top_half(bases, targets) };
            unsafe {
                self.eytzinger_4_finish_write(
                    bases,
                    [m0, m1, m2, m3],
                    [hi0, hi1, hi2, hi3],
                    targets,
                    ks,
                    dst,
                );
            }
            return;
        }
        unsafe {
            dst.write(Some(self.get_by_hash_resolved(
                hs[0],
                lo0 as usize,
                hi0 as usize,
                is_packed,
            )));
            dst.add(1).write(Some(self.get_by_hash_resolved(
                hs[1],
                lo1 as usize,
                hi1 as usize,
                is_packed,
            )));
            dst.add(2).write(Some(self.get_by_hash_resolved(
                hs[2],
                lo2 as usize,
                hi2 as usize,
                is_packed,
            )));
            dst.add(3).write(Some(self.get_by_hash_resolved(
                hs[3],
                lo3 as usize,
                hi3 as usize,
                is_packed,
            )));
        }
    }

    /// Resolves eight packed nodes via two staggered 4-way Eytzinger BFS halves so level-6 prefetches overlap across quads.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty consistent hash ring.
    /// - `[u64; 8]` - Eight 64-bit hashes.
    /// - `[(u32, u32); 8]` - Pre-resolved `(lo, hi)` radix bucket bounds for each lane.
    /// - `bool` - Whether `ring_packed` is active.
    /// - `*mut Option<&'a N>` - Output slice pointer for the eight resolved references.
    #[inline(always)]
    unsafe fn write_oct_resolved<'a>(
        &'a self,
        hs: [u64; 8],
        bnds: [(u32, u32); 8],
        is_packed: bool,
        dst: *mut Option<&'a N>,
    ) {
        let ma: [usize; 4] = [
            (bnds[0].1 - bnds[0].0) as usize,
            (bnds[1].1 - bnds[1].0) as usize,
            (bnds[2].1 - bnds[2].0) as usize,
            (bnds[3].1 - bnds[3].0) as usize,
        ];
        let mb: [usize; 4] = [
            (bnds[4].1 - bnds[4].0) as usize,
            (bnds[5].1 - bnds[5].0) as usize,
            (bnds[6].1 - bnds[6].0) as usize,
            (bnds[7].1 - bnds[7].0) as usize,
        ];
        let min_a: usize = ma[0].min(ma[1]).min(ma[2]).min(ma[3]);
        let min_b: usize = mb[0].min(mb[1]).min(mb[2]).min(mb[3]);
        if is_packed && min_a.min(min_b) > EYTZINGER_MIN_BUCKET {
            let Self { eytzinger_keys, .. } = self;
            let eytz_ptr: *const u64 = eytzinger_keys.as_ptr();
            let ba: [*const u64; 4] = unsafe {
                [
                    eytz_ptr.add(bnds[0].0 as usize),
                    eytz_ptr.add(bnds[1].0 as usize),
                    eytz_ptr.add(bnds[2].0 as usize),
                    eytz_ptr.add(bnds[3].0 as usize),
                ]
            };
            let bb: [*const u64; 4] = unsafe {
                [
                    eytz_ptr.add(bnds[4].0 as usize),
                    eytz_ptr.add(bnds[5].0 as usize),
                    eytz_ptr.add(bnds[6].0 as usize),
                    eytz_ptr.add(bnds[7].0 as usize),
                ]
            };
            let ta: [u64; 4] = [
                hs[0] << RADIX_BITS,
                hs[1] << RADIX_BITS,
                hs[2] << RADIX_BITS,
                hs[3] << RADIX_BITS,
            ];
            let tb: [u64; 4] = [
                hs[4] << RADIX_BITS,
                hs[5] << RADIX_BITS,
                hs[6] << RADIX_BITS,
                hs[7] << RADIX_BITS,
            ];
            let ka: [usize; 4] = unsafe { Self::eytzinger_4_top_half(ba, ta) };
            let kb: [usize; 4] = unsafe { Self::eytzinger_4_top_half(bb, tb) };
            unsafe {
                self.eytzinger_4_finish_write(
                    ba,
                    ma,
                    [bnds[0].1, bnds[1].1, bnds[2].1, bnds[3].1],
                    ta,
                    ka,
                    dst,
                );
                self.eytzinger_4_finish_write(
                    bb,
                    mb,
                    [bnds[4].1, bnds[5].1, bnds[6].1, bnds[7].1],
                    tb,
                    kb,
                    dst.add(4),
                );
            }
            return;
        }
        unsafe {
            self.write_quad_resolved(
                [hs[0], hs[1], hs[2], hs[3]],
                [bnds[0], bnds[1], bnds[2], bnds[3]],
                is_packed,
                dst,
            );
            self.write_quad_resolved(
                [hs[4], hs[5], hs[6], hs[7]],
                [bnds[4], bnds[5], bnds[6], bnds[7]],
                is_packed,
                dst.add(4),
            );
        }
    }

    /// Resolves the primary physical node using pre-resolved radix bucket bounds `(lo, hi)` without re-reading `radix_offsets`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Precomputed 64-bit key hash.
    /// - `usize` - Inclusive radix bucket start index.
    /// - `usize` - Exclusive radix bucket end index.
    /// - `bool` - Whether Eytzinger keys pack node indices inline.
    ///
    /// # Returns
    ///
    /// - `&N` - Borrowed reference to the owning physical node.
    #[inline(always)]
    fn get_by_hash_resolved(&self, hash: u64, lo: usize, hi: usize, is_packed: bool) -> &N {
        let Self {
            values,
            ring_hashes,
            ring_nodes,
            ring_packed,
            eytzinger_keys,
            eytzinger_nodes,
            ..
        } = self;
        let ring_len: usize = ring_hashes.len();
        let m: usize = hi - lo;
        let node_idx: usize = if m <= EYTZINGER_MIN_BUCKET {
            if is_packed {
                let packed_ptr: *const u64 = ring_packed.as_ptr();
                let pos: usize = unsafe {
                    Self::linear_lower_bound_branchless::<true>(
                        packed_ptr,
                        lo,
                        hi,
                        hash << RADIX_BITS,
                    )
                };
                (unsafe { *packed_ptr.add(pos) } & PACKED_NODE_MASK) as usize
            } else {
                let pos: usize = unsafe {
                    Self::linear_lower_bound_branchless::<false>(ring_hashes.as_ptr(), lo, hi, hash)
                };
                let target_slot: usize = if pos < hi {
                    pos
                } else if hi == ring_len {
                    0
                } else {
                    hi
                };
                unsafe { *ring_nodes.get_unchecked(target_slot) as usize }
            }
        } else if is_packed {
            let base_ptr: *const u64 = unsafe { eytzinger_keys.as_ptr().add(lo) };
            let idx: usize =
                unsafe { Self::eytzinger_lower_bound_prefetched(base_ptr, m, hash << RADIX_BITS) };
            if idx != 0 {
                (unsafe { *base_ptr.add(idx) } & PACKED_NODE_MASK) as usize
            } else {
                (unsafe { *ring_packed.get_unchecked(hi) } & PACKED_NODE_MASK) as usize
            }
        } else {
            let idx: usize = unsafe {
                Self::eytzinger_lower_bound_prefetched(eytzinger_keys.as_ptr().add(lo), m, hash)
            };
            if idx != 0 {
                unsafe { *eytzinger_nodes.get_unchecked(lo + idx) as usize }
            } else {
                let next_slot: usize = if hi == ring_len { 0 } else { hi };
                unsafe { *ring_nodes.get_unchecked(next_slot) as usize }
            }
        };
        unsafe { values.get_unchecked(node_idx) }
    }

    /// Scans one padded `ring_packed32` bucket `[lo..hi)` branchlessly for the first entry with `entry >= tk32`.
    ///
    /// # Arguments
    ///
    /// - `*const u32` - Base pointer to `self.ring_packed32`.
    /// - `usize` - Inclusive bucket start index.
    /// - `usize` - Exclusive bucket end index.
    /// - `u32` - Shifted 20-bit target key `((hash >> (radix_shift - 20)) as u32) << 12`.
    ///
    /// # Returns
    ///
    /// - `usize` - Index in `lo..=hi`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn linear_lower_bound_packed32(
        p32_ptr: *const u32,
        lo: usize,
        hi: usize,
        tk32: u32,
    ) -> usize {
        let m: usize = hi - lo;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let p: *const u32 = unsafe { p32_ptr.add(lo) };
            let vt: uint32x4_t = unsafe { vdupq_n_u32(tk32) };
            if m <= 4 {
                let c: uint32x4_t = unsafe {
                    vandq_u32(
                        vcltq_u32(vld1q_u32(p), vt),
                        vld1q_u32(LANE_ONES_U32_4.get_unchecked(m).as_ptr()),
                    )
                };
                let s: uint32x4_t = unsafe { vpaddq_u32(c, c) };
                let s2: uint32x4_t = unsafe { vpaddq_u32(s, s) };
                return lo + unsafe { vgetq_lane_u32(s2, 0) } as usize;
            }
            if m <= 8 {
                let c0: uint32x4_t = unsafe { vcltq_u32(vld1q_u32(p), vt) };
                let c1: uint32x4_t = unsafe { vcltq_u32(vld1q_u32(p.add(4)), vt) };
                let h01: uint16x8_t =
                    unsafe { vuzp1q_u16(vreinterpretq_u16_u32(c0), vreinterpretq_u16_u32(c1)) };
                let ones: uint16x8_t =
                    unsafe { vld1q_u16(LANE_ONES_U16_8.get_unchecked(m).as_ptr()) };
                return lo + unsafe { vaddvq_u16(vandq_u16(h01, ones)) } as usize;
            }
            let mut cur: usize = lo;
            let mut rem: usize = m;
            let mut lt: usize = 0;
            loop {
                let cp: *const u32 = unsafe { p32_ptr.add(cur) };
                let c0: uint32x4_t = unsafe { vcltq_u32(vld1q_u32(cp), vt) };
                let c1: uint32x4_t = unsafe { vcltq_u32(vld1q_u32(cp.add(4)), vt) };
                let c2: uint32x4_t = unsafe { vcltq_u32(vld1q_u32(cp.add(8)), vt) };
                let c3: uint32x4_t = unsafe { vcltq_u32(vld1q_u32(cp.add(12)), vt) };
                let h01: uint16x8_t =
                    unsafe { vuzp1q_u16(vreinterpretq_u16_u32(c0), vreinterpretq_u16_u32(c1)) };
                let h23: uint16x8_t =
                    unsafe { vuzp1q_u16(vreinterpretq_u16_u32(c2), vreinterpretq_u16_u32(c3)) };
                let b015: uint8x16_t =
                    unsafe { vuzp1q_u8(vreinterpretq_u8_u16(h01), vreinterpretq_u8_u16(h23)) };
                let take: usize = rem.min(16);
                let ones: uint8x16_t =
                    unsafe { vld1q_u8(LANE_ONES_16.get_unchecked(take).as_ptr()) };
                lt += unsafe { vaddvq_u8(vandq_u8(b015, ones)) } as usize;
                if rem <= 16 {
                    return lo + lt;
                }
                cur += 16;
                rem -= 16;
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        {
            if m <= 4 {
                let p: *const u32 = unsafe { p32_ptr.add(lo) };
                let c0: usize = usize::from(unsafe { *p } < tk32) & usize::from(m > 0);
                let c1: usize = usize::from(unsafe { *p.add(1) } < tk32) & usize::from(m > 1);
                let c2: usize = usize::from(unsafe { *p.add(2) } < tk32) & usize::from(m > 2);
                let c3: usize = usize::from(unsafe { *p.add(3) } < tk32) & usize::from(m > 3);
                return lo + (c0 + c1) + (c2 + c3);
            }
            let mut cur: usize = lo;
            let mut lt: usize = 0;
            while cur + 4 <= hi {
                let p: *const u32 = unsafe { p32_ptr.add(cur) };
                let c0: usize = usize::from(unsafe { *p } < tk32);
                let c1: usize = usize::from(unsafe { *p.add(1) } < tk32);
                let c2: usize = usize::from(unsafe { *p.add(2) } < tk32);
                let c3: usize = usize::from(unsafe { *p.add(3) } < tk32);
                lt += (c0 + c1) + (c2 + c3);
                cur += 4;
            }
            while cur < hi {
                lt += usize::from(unsafe { *p32_ptr.add(cur) } < tk32);
                cur += 1;
            }
            lo + lt
        }
    }

    /// Resolves an overflow `radix_inline` bucket (`m >= 2`) via `ring_packed32` with exact 64-bit tie-breaking.
    ///
    /// # Arguments
    ///
    /// - `u64` - Query 64-bit hash.
    /// - `u32` - Overflow `radix_inline` entry (`(entry as i32) < 0`).
    /// - `u32` - Shift `radix_shift - PACKED32_KEY_BITS`.
    /// - `*const u32` - Base pointer to `self.ring_packed32`.
    /// - `*const N` - Base pointer to `self.values`.
    ///
    /// # Returns
    ///
    /// - `&N` - Exact owning physical node reference.
    #[cold]
    #[inline(never)]
    unsafe fn resolve_overflow_packed32_cold(
        &self,
        qh: u64,
        entry: u32,
        k20_shift: u32,
        p32_ptr: *const u32,
        val_ptr: *const N,
    ) -> &N {
        let lo: usize = (entry & INLINE32_LO_MASK) as usize;
        let hi: usize = lo + (((entry >> INLINE32_CNT_SHIFT) & INLINE32_CNT_MASK) as usize);
        let tk: u32 = ((qh >> k20_shift) as u32) << RADIX_BITS;
        let pos: usize = unsafe { Self::linear_lower_bound_packed32(p32_ptr, lo, hi, tk) };
        let e: u32 = unsafe { *p32_ptr.add(pos) };
        if ((e ^ tk) & PACKED32_KEY_MASK) == 0 {
            self.get_by_hash_exact(qh)
        } else {
            unsafe { &*val_ptr.add((e & PACKED32_NODE_MASK) as usize) }
        }
    }

    /// Resolves an inline key tie via exact 64-bit lookup on the cold path.
    ///
    /// # Arguments
    ///
    /// - `u64` - Query 64-bit hash.
    ///
    /// # Returns
    ///
    /// - `&N` - Exact owning physical node reference.
    #[cold]
    #[inline(never)]
    fn resolve_tie_exact_cold(&self, qh: u64) -> &N {
        self.get_by_hash_exact(qh)
    }

    /// Resolves one 32-bit `radix_inline` entry (`e >= 0` single-access inline or `e < 0` overflow into `ring_packed32`).
    ///
    /// # Arguments
    ///
    /// - `u64` - Query 64-bit hash.
    /// - `u32` - Entry loaded from `self.radix_inline`.
    /// - `u32` - Shift `radix_shift - INLINE32_KEY_BITS`.
    /// - `u32` - Shift `radix_shift - PACKED32_KEY_BITS`.
    /// - `*const u32` - Base pointer to `self.ring_packed32`.
    /// - `*const N` - Base pointer to `self.values`.
    ///
    /// # Returns
    ///
    /// - `&N` - Exact owning physical node reference.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn resolve_inline_entry(
        &self,
        qh: u64,
        entry: u32,
        k6_shift: u32,
        k20_shift: u32,
        p32_ptr: *const u32,
        val_ptr: *const N,
    ) -> &N {
        if (entry as i32) >= 0 {
            let key7: u32 = entry >> INLINE32_KEY_SHIFT;
            let tk6: u32 = ((qh >> k6_shift) as u32) & INLINE32_KEY_MASK;
            if tk6 == key7 {
                return self.resolve_tie_exact_cold(qh);
            }
            let idx: usize = if tk6 < key7 {
                (entry & PACKED32_NODE_MASK) as usize
            } else {
                ((entry >> RADIX_BITS) & PACKED32_NODE_MASK) as usize
            };
            return unsafe { &*val_ptr.add(idx) };
        }
        unsafe { self.resolve_overflow_packed32_cold(qh, entry, k20_shift, p32_ptr, val_ptr) }
    }

    /// Resolves four `radix_inline` entries directly into `dst`, handling inline lanes branchlessly and dispatching only individual overflowing or tying lanes to cold resolvers.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty consistent hash ring.
    /// - `[u64; 4]` - Four query hashes.
    /// - `[u32; 4]` - Four loaded `radix_inline` entries.
    /// - `(u32, u32)` - `(k6_shift, k20_shift)` bit shifts.
    /// - `*const u32` - Base pointer to `self.ring_packed32`.
    /// - `*const N` - Base pointer to `self.values`.
    /// - `*mut Option<&'a N>` - Destination pointer for four output slots.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn write_quad_inline<'a>(
        &'a self,
        qhs: [u64; 4],
        es: [u32; 4],
        shifts: (u32, u32),
        p32_ptr: *const u32,
        val_ptr: *const N,
        dst: *mut Option<&'a N>,
    ) {
        let (k6_shift, k20_shift): (u32, u32) = shifts;
        let e0: u32 = es[0];
        let e1: u32 = es[1];
        let e2: u32 = es[2];
        let e3: u32 = es[3];
        let k0: u32 = e0 >> INLINE32_KEY_SHIFT;
        let k1: u32 = e1 >> INLINE32_KEY_SHIFT;
        let k2: u32 = e2 >> INLINE32_KEY_SHIFT;
        let k3: u32 = e3 >> INLINE32_KEY_SHIFT;
        let tk0: u32 = ((qhs[0] >> k6_shift) as u32) & INLINE32_KEY_MASK;
        let tk1: u32 = ((qhs[1] >> k6_shift) as u32) & INLINE32_KEY_MASK;
        let tk2: u32 = ((qhs[2] >> k6_shift) as u32) & INLINE32_KEY_MASK;
        let tk3: u32 = ((qhs[3] >> k6_shift) as u32) & INLINE32_KEY_MASK;
        let e_lo: u32 = e0 | e1;
        let e_hi: u32 = e2 | e3;
        let ov_neg: bool = ((e_lo | e_hi) as i32) < 0;
        let tie_lo: bool = (tk0 == k0) | (tk1 == k1);
        let tie_hi: bool = (tk2 == k2) | (tk3 == k3);
        let tie_any: bool = tie_lo | tie_hi;
        unsafe {
            if ov_neg | tie_any {
                let tks: [u32; 4] = [tk0, tk1, tk2, tk3];
                let ks: [u32; 4] = [k0, k1, k2, k3];
                let mut lane: usize = 0;
                while lane < 4 {
                    let e: u32 = es[lane];
                    let tk: u32 = tks[lane];
                    let k: u32 = ks[lane];
                    let node: &N = if (e as i32) >= 0 && tk != k {
                        let idx: usize = if tk < k {
                            (e & PACKED32_NODE_MASK) as usize
                        } else {
                            ((e >> RADIX_BITS) & PACKED32_NODE_MASK) as usize
                        };
                        &*val_ptr.add(idx)
                    } else if (e as i32) < 0 {
                        self.resolve_overflow_packed32_cold(
                            qhs[lane], e, k20_shift, p32_ptr, val_ptr,
                        )
                    } else {
                        self.resolve_tie_exact_cold(qhs[lane])
                    };
                    dst.add(lane).write(Some(node));
                    lane += 1;
                }
            } else {
                let n0: usize = if tk0 < k0 {
                    (e0 & PACKED32_NODE_MASK) as usize
                } else {
                    ((e0 >> RADIX_BITS) & PACKED32_NODE_MASK) as usize
                };
                let n1: usize = if tk1 < k1 {
                    (e1 & PACKED32_NODE_MASK) as usize
                } else {
                    ((e1 >> RADIX_BITS) & PACKED32_NODE_MASK) as usize
                };
                let n2: usize = if tk2 < k2 {
                    (e2 & PACKED32_NODE_MASK) as usize
                } else {
                    ((e2 >> RADIX_BITS) & PACKED32_NODE_MASK) as usize
                };
                let n3: usize = if tk3 < k3 {
                    (e3 & PACKED32_NODE_MASK) as usize
                } else {
                    ((e3 >> RADIX_BITS) & PACKED32_NODE_MASK) as usize
                };
                dst.write(Some(&*val_ptr.add(n0)));
                dst.add(1).write(Some(&*val_ptr.add(n1)));
                dst.add(2).write(Some(&*val_ptr.add(n2)));
                dst.add(3).write(Some(&*val_ptr.add(n3)));
            }
        }
    }

    /// Fuses 4-way ARMv8 `aes` hashing, 32-ahead `radix_inline` prefetching, and direct resolution for uniform-length `17..=32`-byte key slices.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty ring with populated `radix_inline`.
    /// - `&[K]` - Slice of byte-key references (`len >= 4`, `keys[0].len() in 17..=32`).
    /// - `usize` - Expected uniform key length (`17..=32`).
    /// - `*mut Option<&'a N>` - Destination pointer with capacity `>= keys.len()`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of leading keys resolved into `dst` (all `keys.len()` when uniform).
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn resolve_inline_keys_aes_aarch64<'a, K>(
        &'a self,
        keys: &[K],
        spec_len: usize,
        dst: *mut Option<&'a N>,
    ) -> usize
    where
        K: AsRef<[u8]>,
    {
        let Self {
            values,
            ring_packed32,
            radix_inline,
            radix_shift,
            ..
        } = self;
        let len: usize = keys.len();
        let inl_ptr: *const u32 = radix_inline.as_ptr();
        let p32_ptr: *const u32 = ring_packed32.as_ptr();
        let val_ptr: *const N = values.as_ptr();
        let rshift: u32 = *radix_shift;
        let k6_shift: u32 = rshift - INLINE32_KEY_BITS;
        let k20_shift: u32 = rshift - PACKED32_KEY_BITS;
        let tail_off: usize = spec_len - 16;
        let pf_dist: usize = RING_BATCH_BUCKET_PREFETCH;
        let mut ring_h: [u64; RING_BATCH_BUCKET_PREFETCH] = [0u64; RING_BATCH_BUCKET_PREFETCH];
        unsafe {
            let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
            let rk0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
                key0,
                vsetq_lane_u64(0, vdupq_n_u64(spec_len as u64), 1),
            ));
            let warm_target: usize = len.min(pf_dist);
            let mut hashed: usize = 0;
            while hashed + 4 <= warm_target {
                let k0: &[u8] = keys.get_unchecked(hashed).as_ref();
                let k1: &[u8] = keys.get_unchecked(hashed + 1).as_ref();
                let k2: &[u8] = keys.get_unchecked(hashed + 2).as_ref();
                let k3: &[u8] = keys.get_unchecked(hashed + 3).as_ref();
                let diff_lo: usize = (k0.len() ^ spec_len) | (k1.len() ^ spec_len);
                let diff_hi: usize = (k2.len() ^ spec_len) | (k3.len() ^ spec_len);
                if (diff_lo | diff_hi) != 0 {
                    break;
                }
                let p0: *const u8 = k0.as_ptr();
                let p1: *const u8 = k1.as_ptr();
                let p2: *const u8 = k2.as_ptr();
                let p3: *const u8 = k3.as_ptr();
                let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0), rk0));
                let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0.add(tail_off)), key1));
                let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1), rk0));
                let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1.add(tail_off)), key1));
                let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2), rk0));
                let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2.add(tail_off)), key1));
                let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3), rk0));
                let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3.add(tail_off)), key1));
                let h0: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))), 0);
                let h1: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))), 0);
                let h2: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))), 0);
                let h3: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))), 0);
                Self::prefetch_l1(inl_ptr.add((h0 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h1 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h2 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h3 >> rshift) as usize));
                *ring_h.get_unchecked_mut(hashed) = h0;
                *ring_h.get_unchecked_mut(hashed + 1) = h1;
                *ring_h.get_unchecked_mut(hashed + 2) = h2;
                *ring_h.get_unchecked_mut(hashed + 3) = h3;
                hashed += 4;
            }
            let mut i: usize = 0;
            if hashed == pf_dist {
                let main_end: usize = len - pf_dist;
                while i + 4 <= main_end {
                    let pn: usize = i + pf_dist;
                    let k0: &[u8] = keys.get_unchecked(pn).as_ref();
                    let k1: &[u8] = keys.get_unchecked(pn + 1).as_ref();
                    let k2: &[u8] = keys.get_unchecked(pn + 2).as_ref();
                    let k3: &[u8] = keys.get_unchecked(pn + 3).as_ref();
                    let diff_lo: usize = (k0.len() ^ spec_len) | (k1.len() ^ spec_len);
                    let diff_hi: usize = (k2.len() ^ spec_len) | (k3.len() ^ spec_len);
                    if (diff_lo | diff_hi) != 0 {
                        break;
                    }
                    let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                    let qh0: u64 = *ring_h.get_unchecked(slot);
                    let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                    let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                    let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                    let p0: *const u8 = k0.as_ptr();
                    let p1: *const u8 = k1.as_ptr();
                    let p2: *const u8 = k2.as_ptr();
                    let p3: *const u8 = k3.as_ptr();
                    let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0), rk0));
                    let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0.add(tail_off)), key1));
                    let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1), rk0));
                    let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1.add(tail_off)), key1));
                    let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2), rk0));
                    let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2.add(tail_off)), key1));
                    let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3), rk0));
                    let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3.add(tail_off)), key1));
                    let nh0: u64 =
                        vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))), 0);
                    let nh1: u64 =
                        vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))), 0);
                    let nh2: u64 =
                        vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))), 0);
                    let nh3: u64 =
                        vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))), 0);
                    Self::prefetch_l1(inl_ptr.add((nh0 >> rshift) as usize));
                    Self::prefetch_l1(inl_ptr.add((nh1 >> rshift) as usize));
                    Self::prefetch_l1(inl_ptr.add((nh2 >> rshift) as usize));
                    Self::prefetch_l1(inl_ptr.add((nh3 >> rshift) as usize));
                    *ring_h.get_unchecked_mut(slot) = nh0;
                    *ring_h.get_unchecked_mut(slot + 1) = nh1;
                    *ring_h.get_unchecked_mut(slot + 2) = nh2;
                    *ring_h.get_unchecked_mut(slot + 3) = nh3;
                    let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                    let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                    let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                    let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                    self.write_quad_inline(
                        [qh0, qh1, qh2, qh3],
                        [e0, e1, e2, e3],
                        (k6_shift, k20_shift),
                        p32_ptr,
                        val_ptr,
                        dst.add(i),
                    );
                    i += 4;
                    hashed += 4;
                }
            }
            while i + 4 <= hashed {
                let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                let qh0: u64 = *ring_h.get_unchecked(slot);
                let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                self.write_quad_inline(
                    [qh0, qh1, qh2, qh3],
                    [e0, e1, e2, e3],
                    (k6_shift, k20_shift),
                    p32_ptr,
                    val_ptr,
                    dst.add(i),
                );
                i += 4;
            }
            hashed
        }
    }

    /// Fuses 4-way ARMv8 `aes` hashing, 32-ahead `radix_inline` prefetching, and direct resolution for contiguous uniform-stride `17..=32`-byte flat buffers.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty ring with populated `radix_inline`.
    /// - `*const u8` - Pointer to the first key byte in the contiguous buffer.
    /// - `usize` - Uniform key byte stride (`17..=32`).
    /// - `usize` - Number of keys to resolve.
    /// - `*mut Option<&'a N>` - Destination pointer with capacity `>= len`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn resolve_inline_flat_aes_aarch64<'a>(
        &'a self,
        mut cur_p: *const u8,
        stride: usize,
        len: usize,
        dst: *mut Option<&'a N>,
    ) {
        let Self {
            values,
            ring_packed32,
            radix_inline,
            radix_shift,
            ..
        } = self;
        let inl_ptr: *const u32 = radix_inline.as_ptr();
        let p32_ptr: *const u32 = ring_packed32.as_ptr();
        let val_ptr: *const N = values.as_ptr();
        let rshift: u32 = *radix_shift;
        let k6_shift: u32 = rshift - INLINE32_KEY_BITS;
        let k20_shift: u32 = rshift - PACKED32_KEY_BITS;
        let tail_off: usize = stride - 16;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let pf_dist: usize = RING_BATCH_BUCKET_PREFETCH;
        let mut ring_h: [u64; RING_BATCH_BUCKET_PREFETCH] = [0u64; RING_BATCH_BUCKET_PREFETCH];
        unsafe {
            let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
            let rk0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
                key0,
                vsetq_lane_u64(0, vdupq_n_u64(stride as u64), 1),
            ));
            let warm_target: usize = len.min(pf_dist);
            let mut hashed: usize = 0;
            while hashed + 4 <= warm_target {
                let p0: *const u8 = cur_p;
                let p1: *const u8 = cur_p.add(stride);
                let p2: *const u8 = cur_p.add(stride2);
                let p3: *const u8 = cur_p.add(stride3);
                cur_p = cur_p.add(stride4);
                let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0), rk0));
                let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0.add(tail_off)), key1));
                let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1), rk0));
                let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1.add(tail_off)), key1));
                let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2), rk0));
                let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2.add(tail_off)), key1));
                let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3), rk0));
                let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3.add(tail_off)), key1));
                let h0: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))), 0);
                let h1: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))), 0);
                let h2: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))), 0);
                let h3: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))), 0);
                Self::prefetch_l1(inl_ptr.add((h0 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h1 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h2 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h3 >> rshift) as usize));
                *ring_h.get_unchecked_mut(hashed) = h0;
                *ring_h.get_unchecked_mut(hashed + 1) = h1;
                *ring_h.get_unchecked_mut(hashed + 2) = h2;
                *ring_h.get_unchecked_mut(hashed + 3) = h3;
                hashed += 4;
            }
            let mut i: usize = 0;
            let main_end: usize = len.saturating_sub(pf_dist);
            while i + 4 <= main_end {
                let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                let qh0: u64 = *ring_h.get_unchecked(slot);
                let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                let p0: *const u8 = cur_p;
                let p1: *const u8 = cur_p.add(stride);
                let p2: *const u8 = cur_p.add(stride2);
                let p3: *const u8 = cur_p.add(stride3);
                cur_p = cur_p.add(stride4);
                let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0), rk0));
                let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0.add(tail_off)), key1));
                let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1), rk0));
                let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1.add(tail_off)), key1));
                let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2), rk0));
                let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2.add(tail_off)), key1));
                let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3), rk0));
                let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3.add(tail_off)), key1));
                let nh0: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))), 0);
                let nh1: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))), 0);
                let nh2: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))), 0);
                let nh3: u64 =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))), 0);
                Self::prefetch_l1(inl_ptr.add((nh0 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh1 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh2 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh3 >> rshift) as usize));
                *ring_h.get_unchecked_mut(slot) = nh0;
                *ring_h.get_unchecked_mut(slot + 1) = nh1;
                *ring_h.get_unchecked_mut(slot + 2) = nh2;
                *ring_h.get_unchecked_mut(slot + 3) = nh3;
                let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                self.write_quad_inline(
                    [qh0, qh1, qh2, qh3],
                    [e0, e1, e2, e3],
                    (k6_shift, k20_shift),
                    p32_ptr,
                    val_ptr,
                    dst.add(i),
                );
                i += 4;
                hashed += 4;
            }
            while i + 4 <= hashed {
                let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                let qh0: u64 = *ring_h.get_unchecked(slot);
                let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                self.write_quad_inline(
                    [qh0, qh1, qh2, qh3],
                    [e0, e1, e2, e3],
                    (k6_shift, k20_shift),
                    p32_ptr,
                    val_ptr,
                    dst.add(i),
                );
                i += 4;
            }
            while i < len {
                let a: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(cur_p), rk0));
                let b: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(cur_p.add(tail_off)), key1));
                cur_p = cur_p.add(stride);
                let qh: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a, b))), 0);
                let e: u32 = *inl_ptr.add((qh >> rshift) as usize);
                dst.add(i).write(Some(
                    self.resolve_inline_entry(qh, e, k6_shift, k20_shift, p32_ptr, val_ptr),
                ));
                i += 1;
            }
        }
    }

    /// Fuses 4-way x86_64 AES-NI hashing, 32-ahead `radix_inline` prefetching, and direct resolution for uniform-length `17..=32`-byte key slices.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty ring with populated `radix_inline`.
    /// - `&[K]` - Slice of byte-key references (`len >= 4`, `keys[0].len() in 17..=32`).
    /// - `usize` - Expected uniform key length (`17..=32`).
    /// - `*mut Option<&'a N>` - Destination pointer with capacity `>= keys.len()`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of leading keys resolved into `dst` (all `keys.len()` when uniform).
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "aes", not(debug_assertions)))]
    #[target_feature(enable = "aes")]
    #[inline(never)]
    unsafe fn resolve_inline_keys_aes_x86<'a, K>(
        &'a self,
        keys: &[K],
        spec_len: usize,
        dst: *mut Option<&'a N>,
    ) -> usize
    where
        K: AsRef<[u8]>,
    {
        let Self {
            values,
            ring_packed32,
            radix_inline,
            radix_shift,
            ..
        } = self;
        let len: usize = keys.len();
        let inl_ptr: *const u32 = radix_inline.as_ptr();
        let p32_ptr: *const u32 = ring_packed32.as_ptr();
        let val_ptr: *const N = values.as_ptr();
        let rshift: u32 = *radix_shift;
        let k6_shift: u32 = rshift - INLINE32_KEY_BITS;
        let k20_shift: u32 = rshift - PACKED32_KEY_BITS;
        let tail_off: usize = spec_len - 16;
        let pf_dist: usize = RING_BATCH_BUCKET_PREFETCH;
        let mut ring_h: [u64; RING_BATCH_BUCKET_PREFETCH] = [0u64; RING_BATCH_BUCKET_PREFETCH];
        unsafe {
            let zero: __m128i = _mm_setzero_si128();
            let key0: __m128i = _mm_loadu_si128(AES_HASH_KEY0.as_ptr().cast::<__m128i>());
            let key1: __m128i = _mm_loadu_si128(AES_HASH_KEY1.as_ptr().cast::<__m128i>());
            let rk0: __m128i = _mm_xor_si128(key0, _mm_set_epi64x(0, spec_len as i64));
            let warm_target: usize = len.min(pf_dist);
            let mut hashed: usize = 0;
            while hashed + 4 <= warm_target {
                let k0: &[u8] = keys.get_unchecked(hashed).as_ref();
                let k1: &[u8] = keys.get_unchecked(hashed + 1).as_ref();
                let k2: &[u8] = keys.get_unchecked(hashed + 2).as_ref();
                let k3: &[u8] = keys.get_unchecked(hashed + 3).as_ref();
                let diff_lo: usize = (k0.len() ^ spec_len) | (k1.len() ^ spec_len);
                let diff_hi: usize = (k2.len() ^ spec_len) | (k3.len() ^ spec_len);
                if (diff_lo | diff_hi) != 0 {
                    break;
                }
                let p0: *const u8 = k0.as_ptr();
                let p1: *const u8 = k1.as_ptr();
                let p2: *const u8 = k2.as_ptr();
                let p3: *const u8 = k3.as_ptr();
                let a0: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p0.cast::<__m128i>()), rk0),
                    zero,
                );
                let b0: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p0.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a1: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p1.cast::<__m128i>()), rk0),
                    zero,
                );
                let b1: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p1.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a2: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p2.cast::<__m128i>()), rk0),
                    zero,
                );
                let b2: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p2.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a3: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p3.cast::<__m128i>()), rk0),
                    zero,
                );
                let b3: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p3.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let h0: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a0, b0), zero)) as u64;
                let h1: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a1, b1), zero)) as u64;
                let h2: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a2, b2), zero)) as u64;
                let h3: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a3, b3), zero)) as u64;
                Self::prefetch_l1(inl_ptr.add((h0 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h1 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h2 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h3 >> rshift) as usize));
                *ring_h.get_unchecked_mut(hashed) = h0;
                *ring_h.get_unchecked_mut(hashed + 1) = h1;
                *ring_h.get_unchecked_mut(hashed + 2) = h2;
                *ring_h.get_unchecked_mut(hashed + 3) = h3;
                hashed += 4;
            }
            let mut i: usize = 0;
            if hashed == pf_dist {
                let main_end: usize = len - pf_dist;
                while i + 4 <= main_end {
                    let pn: usize = i + pf_dist;
                    let k0: &[u8] = keys.get_unchecked(pn).as_ref();
                    let k1: &[u8] = keys.get_unchecked(pn + 1).as_ref();
                    let k2: &[u8] = keys.get_unchecked(pn + 2).as_ref();
                    let k3: &[u8] = keys.get_unchecked(pn + 3).as_ref();
                    let diff_lo: usize = (k0.len() ^ spec_len) | (k1.len() ^ spec_len);
                    let diff_hi: usize = (k2.len() ^ spec_len) | (k3.len() ^ spec_len);
                    if (diff_lo | diff_hi) != 0 {
                        break;
                    }
                    let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                    let qh0: u64 = *ring_h.get_unchecked(slot);
                    let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                    let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                    let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                    let p0: *const u8 = k0.as_ptr();
                    let p1: *const u8 = k1.as_ptr();
                    let p2: *const u8 = k2.as_ptr();
                    let p3: *const u8 = k3.as_ptr();
                    let a0: __m128i = _mm_aesenc_si128(
                        _mm_xor_si128(_mm_loadu_si128(p0.cast::<__m128i>()), rk0),
                        zero,
                    );
                    let b0: __m128i = _mm_aesenc_si128(
                        _mm_xor_si128(_mm_loadu_si128(p0.add(tail_off).cast::<__m128i>()), key1),
                        zero,
                    );
                    let a1: __m128i = _mm_aesenc_si128(
                        _mm_xor_si128(_mm_loadu_si128(p1.cast::<__m128i>()), rk0),
                        zero,
                    );
                    let b1: __m128i = _mm_aesenc_si128(
                        _mm_xor_si128(_mm_loadu_si128(p1.add(tail_off).cast::<__m128i>()), key1),
                        zero,
                    );
                    let a2: __m128i = _mm_aesenc_si128(
                        _mm_xor_si128(_mm_loadu_si128(p2.cast::<__m128i>()), rk0),
                        zero,
                    );
                    let b2: __m128i = _mm_aesenc_si128(
                        _mm_xor_si128(_mm_loadu_si128(p2.add(tail_off).cast::<__m128i>()), key1),
                        zero,
                    );
                    let a3: __m128i = _mm_aesenc_si128(
                        _mm_xor_si128(_mm_loadu_si128(p3.cast::<__m128i>()), rk0),
                        zero,
                    );
                    let b3: __m128i = _mm_aesenc_si128(
                        _mm_xor_si128(_mm_loadu_si128(p3.add(tail_off).cast::<__m128i>()), key1),
                        zero,
                    );
                    let nh0: u64 =
                        _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a0, b0), zero)) as u64;
                    let nh1: u64 =
                        _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a1, b1), zero)) as u64;
                    let nh2: u64 =
                        _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a2, b2), zero)) as u64;
                    let nh3: u64 =
                        _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a3, b3), zero)) as u64;
                    Self::prefetch_l1(inl_ptr.add((nh0 >> rshift) as usize));
                    Self::prefetch_l1(inl_ptr.add((nh1 >> rshift) as usize));
                    Self::prefetch_l1(inl_ptr.add((nh2 >> rshift) as usize));
                    Self::prefetch_l1(inl_ptr.add((nh3 >> rshift) as usize));
                    *ring_h.get_unchecked_mut(slot) = nh0;
                    *ring_h.get_unchecked_mut(slot + 1) = nh1;
                    *ring_h.get_unchecked_mut(slot + 2) = nh2;
                    *ring_h.get_unchecked_mut(slot + 3) = nh3;
                    let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                    let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                    let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                    let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                    self.write_quad_inline(
                        [qh0, qh1, qh2, qh3],
                        [e0, e1, e2, e3],
                        (k6_shift, k20_shift),
                        p32_ptr,
                        val_ptr,
                        dst.add(i),
                    );
                    i += 4;
                    hashed += 4;
                }
            }
            while i + 4 <= hashed {
                let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                let qh0: u64 = *ring_h.get_unchecked(slot);
                let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                self.write_quad_inline(
                    [qh0, qh1, qh2, qh3],
                    [e0, e1, e2, e3],
                    (k6_shift, k20_shift),
                    p32_ptr,
                    val_ptr,
                    dst.add(i),
                );
                i += 4;
            }
            hashed
        }
    }

    /// Fuses 4-way x86_64 AES-NI hashing, 32-ahead `radix_inline` prefetching, and direct resolution for uniform-stride `17..=32`-byte flat buffers.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty ring with populated `radix_inline`.
    /// - `*const u8` - Pointer to the first key byte in the contiguous buffer.
    /// - `usize` - Uniform key byte stride (`17..=32`).
    /// - `usize` - Number of keys to resolve.
    /// - `*mut Option<&'a N>` - Destination pointer with capacity `>= len`.
    #[cfg(target_arch = "x86_64")]
    #[cfg(any(target_feature = "aes", not(debug_assertions)))]
    #[target_feature(enable = "aes")]
    #[inline(never)]
    unsafe fn resolve_inline_flat_aes_x86<'a>(
        &'a self,
        mut cur_p: *const u8,
        stride: usize,
        len: usize,
        dst: *mut Option<&'a N>,
    ) {
        let Self {
            values,
            ring_packed32,
            radix_inline,
            radix_shift,
            ..
        } = self;
        let inl_ptr: *const u32 = radix_inline.as_ptr();
        let p32_ptr: *const u32 = ring_packed32.as_ptr();
        let val_ptr: *const N = values.as_ptr();
        let rshift: u32 = *radix_shift;
        let k6_shift: u32 = rshift - INLINE32_KEY_BITS;
        let k20_shift: u32 = rshift - PACKED32_KEY_BITS;
        let tail_off: usize = stride - 16;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let pf_dist: usize = RING_BATCH_BUCKET_PREFETCH;
        let mut ring_h: [u64; RING_BATCH_BUCKET_PREFETCH] = [0u64; RING_BATCH_BUCKET_PREFETCH];
        unsafe {
            let zero: __m128i = _mm_setzero_si128();
            let key0: __m128i = _mm_loadu_si128(AES_HASH_KEY0.as_ptr().cast::<__m128i>());
            let key1: __m128i = _mm_loadu_si128(AES_HASH_KEY1.as_ptr().cast::<__m128i>());
            let rk0: __m128i = _mm_xor_si128(key0, _mm_set_epi64x(0, stride as i64));
            let warm_target: usize = len.min(pf_dist);
            let mut hashed: usize = 0;
            while hashed + 4 <= warm_target {
                let p0: *const u8 = cur_p;
                let p1: *const u8 = cur_p.add(stride);
                let p2: *const u8 = cur_p.add(stride2);
                let p3: *const u8 = cur_p.add(stride3);
                cur_p = cur_p.add(stride4);
                let a0: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p0.cast::<__m128i>()), rk0),
                    zero,
                );
                let b0: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p0.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a1: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p1.cast::<__m128i>()), rk0),
                    zero,
                );
                let b1: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p1.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a2: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p2.cast::<__m128i>()), rk0),
                    zero,
                );
                let b2: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p2.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a3: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p3.cast::<__m128i>()), rk0),
                    zero,
                );
                let b3: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p3.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let h0: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a0, b0), zero)) as u64;
                let h1: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a1, b1), zero)) as u64;
                let h2: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a2, b2), zero)) as u64;
                let h3: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a3, b3), zero)) as u64;
                Self::prefetch_l1(inl_ptr.add((h0 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h1 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h2 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h3 >> rshift) as usize));
                *ring_h.get_unchecked_mut(hashed) = h0;
                *ring_h.get_unchecked_mut(hashed + 1) = h1;
                *ring_h.get_unchecked_mut(hashed + 2) = h2;
                *ring_h.get_unchecked_mut(hashed + 3) = h3;
                hashed += 4;
            }
            let mut i: usize = 0;
            let main_end: usize = len.saturating_sub(pf_dist);
            while i + 4 <= main_end {
                let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                let qh0: u64 = *ring_h.get_unchecked(slot);
                let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                let p0: *const u8 = cur_p;
                let p1: *const u8 = cur_p.add(stride);
                let p2: *const u8 = cur_p.add(stride2);
                let p3: *const u8 = cur_p.add(stride3);
                cur_p = cur_p.add(stride4);
                let a0: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p0.cast::<__m128i>()), rk0),
                    zero,
                );
                let b0: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p0.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a1: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p1.cast::<__m128i>()), rk0),
                    zero,
                );
                let b1: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p1.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a2: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p2.cast::<__m128i>()), rk0),
                    zero,
                );
                let b2: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p2.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let a3: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p3.cast::<__m128i>()), rk0),
                    zero,
                );
                let b3: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(p3.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                let nh0: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a0, b0), zero)) as u64;
                let nh1: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a1, b1), zero)) as u64;
                let nh2: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a2, b2), zero)) as u64;
                let nh3: u64 =
                    _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a3, b3), zero)) as u64;
                Self::prefetch_l1(inl_ptr.add((nh0 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh1 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh2 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh3 >> rshift) as usize));
                *ring_h.get_unchecked_mut(slot) = nh0;
                *ring_h.get_unchecked_mut(slot + 1) = nh1;
                *ring_h.get_unchecked_mut(slot + 2) = nh2;
                *ring_h.get_unchecked_mut(slot + 3) = nh3;
                let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                self.write_quad_inline(
                    [qh0, qh1, qh2, qh3],
                    [e0, e1, e2, e3],
                    (k6_shift, k20_shift),
                    p32_ptr,
                    val_ptr,
                    dst.add(i),
                );
                i += 4;
                hashed += 4;
            }
            while i + 4 <= hashed {
                let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                let qh0: u64 = *ring_h.get_unchecked(slot);
                let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                self.write_quad_inline(
                    [qh0, qh1, qh2, qh3],
                    [e0, e1, e2, e3],
                    (k6_shift, k20_shift),
                    p32_ptr,
                    val_ptr,
                    dst.add(i),
                );
                i += 4;
            }
            while i < len {
                let a: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(cur_p.cast::<__m128i>()), rk0),
                    zero,
                );
                let b: __m128i = _mm_aesenc_si128(
                    _mm_xor_si128(_mm_loadu_si128(cur_p.add(tail_off).cast::<__m128i>()), key1),
                    zero,
                );
                cur_p = cur_p.add(stride);
                let qh: u64 = _mm_cvtsi128_si64(_mm_aesenc_si128(_mm_xor_si128(a, b), zero)) as u64;
                let e: u32 = *inl_ptr.add((qh >> rshift) as usize);
                dst.add(i).write(Some(
                    self.resolve_inline_entry(qh, e, k6_shift, k20_shift, p32_ptr, val_ptr),
                ));
                i += 1;
            }
        }
    }

    /// Appends resolved node references for a non-empty ring across `hashes` using 4-way unrolled 32-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty consistent hash ring.
    /// - `&[u64]` - Slice of precomputed 64-bit hashes.
    /// - `&mut Vec<Option<&'a N>>` - Destination buffer with reserved capacity.
    #[inline(always)]
    fn append_by_hash_batch<'a>(&'a self, hashes: &[u64], out: &mut Vec<Option<&'a N>>) {
        let len: usize = hashes.len();
        let base_len: usize = out.len();
        let dst: *mut Option<&'a N> = unsafe { out.as_mut_ptr().add(base_len) };
        let Self {
            values,
            ring_packed,
            ring_packed32,
            radix_inline,
            radix_shift,
            ..
        } = self;
        let rshift: u32 = *radix_shift;
        let is_packed: bool = !ring_packed.is_empty();
        if !radix_inline.is_empty() {
            let inl_ptr: *const u32 = radix_inline.as_ptr();
            let p32_ptr: *const u32 = ring_packed32.as_ptr();
            let val_ptr: *const N = values.as_ptr();
            let k6_shift: u32 = rshift - INLINE32_KEY_BITS;
            let k20_shift: u32 = rshift - PACKED32_KEY_BITS;
            let pf_dist: usize = RING_BATCH_BUCKET_PREFETCH;
            let warm: usize = len.min(pf_dist);
            let mut init: usize = 0;
            while init < warm {
                let b: usize = (unsafe { *hashes.get_unchecked(init) } >> rshift) as usize;
                unsafe {
                    Self::prefetch_l1(inl_ptr.add(b));
                }
                init += 1;
            }
            let main_end: usize = len.saturating_sub(pf_dist);
            let mut i: usize = 0;
            while i + 8 <= main_end {
                unsafe {
                    let pn: usize = i + pf_dist;
                    Self::prefetch_l1(inl_ptr.add((*hashes.get_unchecked(pn) >> rshift) as usize));
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 1) >> rshift) as usize),
                    );
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 2) >> rshift) as usize),
                    );
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 3) >> rshift) as usize),
                    );
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 4) >> rshift) as usize),
                    );
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 5) >> rshift) as usize),
                    );
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 6) >> rshift) as usize),
                    );
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 7) >> rshift) as usize),
                    );
                    let qh0: u64 = *hashes.get_unchecked(i);
                    let qh1: u64 = *hashes.get_unchecked(i + 1);
                    let qh2: u64 = *hashes.get_unchecked(i + 2);
                    let qh3: u64 = *hashes.get_unchecked(i + 3);
                    let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                    let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                    let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                    let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                    self.write_quad_inline(
                        [qh0, qh1, qh2, qh3],
                        [e0, e1, e2, e3],
                        (k6_shift, k20_shift),
                        p32_ptr,
                        val_ptr,
                        dst.add(i),
                    );
                    let qh4: u64 = *hashes.get_unchecked(i + 4);
                    let qh5: u64 = *hashes.get_unchecked(i + 5);
                    let qh6: u64 = *hashes.get_unchecked(i + 6);
                    let qh7: u64 = *hashes.get_unchecked(i + 7);
                    let e4: u32 = *inl_ptr.add((qh4 >> rshift) as usize);
                    let e5: u32 = *inl_ptr.add((qh5 >> rshift) as usize);
                    let e6: u32 = *inl_ptr.add((qh6 >> rshift) as usize);
                    let e7: u32 = *inl_ptr.add((qh7 >> rshift) as usize);
                    self.write_quad_inline(
                        [qh4, qh5, qh6, qh7],
                        [e4, e5, e6, e7],
                        (k6_shift, k20_shift),
                        p32_ptr,
                        val_ptr,
                        dst.add(i + 4),
                    );
                }
                i += 8;
            }
            while i + 4 <= main_end {
                unsafe {
                    let pn: usize = i + pf_dist;
                    Self::prefetch_l1(inl_ptr.add((*hashes.get_unchecked(pn) >> rshift) as usize));
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 1) >> rshift) as usize),
                    );
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 2) >> rshift) as usize),
                    );
                    Self::prefetch_l1(
                        inl_ptr.add((*hashes.get_unchecked(pn + 3) >> rshift) as usize),
                    );
                    let qh0: u64 = *hashes.get_unchecked(i);
                    let qh1: u64 = *hashes.get_unchecked(i + 1);
                    let qh2: u64 = *hashes.get_unchecked(i + 2);
                    let qh3: u64 = *hashes.get_unchecked(i + 3);
                    let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                    let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                    let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                    let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                    self.write_quad_inline(
                        [qh0, qh1, qh2, qh3],
                        [e0, e1, e2, e3],
                        (k6_shift, k20_shift),
                        p32_ptr,
                        val_ptr,
                        dst.add(i),
                    );
                }
                i += 4;
            }
            while i < len {
                unsafe {
                    let qh: u64 = *hashes.get_unchecked(i);
                    let e: u32 = *inl_ptr.add((qh >> rshift) as usize);
                    dst.add(i).write(Some(
                        self.resolve_inline_entry(qh, e, k6_shift, k20_shift, p32_ptr, val_ptr),
                    ));
                }
                i += 1;
            }
            unsafe {
                out.set_len(base_len + len);
            }
            return;
        }
        let warm: usize = len.min(RING_BATCH_BUCKET_PREFETCH);
        let mut bounds: [(u32, u32); RING_BATCH_BUCKET_PREFETCH] =
            [(0u32, 0u32); RING_BATCH_BUCKET_PREFETCH];
        let mut init: usize = 0;
        while init < warm {
            let h: u64 = unsafe { *hashes.get_unchecked(init) };
            bounds[init] = self.prefetch_and_resolve_bucket(h);
            init += 1;
        }
        let main_end: usize = len.saturating_sub(RING_BATCH_BUCKET_PREFETCH);
        let mut i: usize = 0;
        while i + 8 <= main_end {
            let s0: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
            let b0: (u32, u32) = bounds[s0];
            let b1: (u32, u32) = bounds[s0 + 1];
            let b2: (u32, u32) = bounds[s0 + 2];
            let b3: (u32, u32) = bounds[s0 + 3];
            let b4: (u32, u32) = bounds[s0 + 4];
            let b5: (u32, u32) = bounds[s0 + 5];
            let b6: (u32, u32) = bounds[s0 + 6];
            let b7: (u32, u32) = bounds[s0 + 7];
            let next: usize = i + RING_BATCH_BUCKET_PREFETCH;
            let mut k: usize = 0;
            while k < 8 {
                let hn: u64 = unsafe { *hashes.get_unchecked(next + k) };
                bounds[s0 + k] = self.prefetch_and_resolve_bucket(hn);
                k += 1;
            }
            let hs: [u64; 8] = unsafe {
                [
                    *hashes.get_unchecked(i),
                    *hashes.get_unchecked(i + 1),
                    *hashes.get_unchecked(i + 2),
                    *hashes.get_unchecked(i + 3),
                    *hashes.get_unchecked(i + 4),
                    *hashes.get_unchecked(i + 5),
                    *hashes.get_unchecked(i + 6),
                    *hashes.get_unchecked(i + 7),
                ]
            };
            unsafe {
                self.write_oct_resolved(
                    hs,
                    [b0, b1, b2, b3, b4, b5, b6, b7],
                    is_packed,
                    dst.add(i),
                );
            }
            i += 8;
        }
        while i + 4 <= main_end {
            let s0: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
            let (lo0, hi0): (u32, u32) = bounds[s0];
            let (lo1, hi1): (u32, u32) = bounds[s0 + 1];
            let (lo2, hi2): (u32, u32) = bounds[s0 + 2];
            let (lo3, hi3): (u32, u32) = bounds[s0 + 3];
            let next: usize = i + RING_BATCH_BUCKET_PREFETCH;
            let hn0: u64 = unsafe { *hashes.get_unchecked(next) };
            let hn1: u64 = unsafe { *hashes.get_unchecked(next + 1) };
            let hn2: u64 = unsafe { *hashes.get_unchecked(next + 2) };
            let hn3: u64 = unsafe { *hashes.get_unchecked(next + 3) };
            bounds[s0] = self.prefetch_and_resolve_bucket(hn0);
            bounds[s0 + 1] = self.prefetch_and_resolve_bucket(hn1);
            bounds[s0 + 2] = self.prefetch_and_resolve_bucket(hn2);
            bounds[s0 + 3] = self.prefetch_and_resolve_bucket(hn3);
            let h0: u64 = unsafe { *hashes.get_unchecked(i) };
            let h1: u64 = unsafe { *hashes.get_unchecked(i + 1) };
            let h2: u64 = unsafe { *hashes.get_unchecked(i + 2) };
            let h3: u64 = unsafe { *hashes.get_unchecked(i + 3) };
            unsafe {
                self.write_quad_resolved(
                    [h0, h1, h2, h3],
                    [(lo0, hi0), (lo1, hi1), (lo2, hi2), (lo3, hi3)],
                    is_packed,
                    dst.add(i),
                );
            }
            i += 4;
        }
        while i < main_end {
            let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
            let (lo, hi): (u32, u32) = bounds[slot];
            let h_next: u64 = unsafe { *hashes.get_unchecked(i + RING_BATCH_BUCKET_PREFETCH) };
            bounds[slot] = self.prefetch_and_resolve_bucket(h_next);
            let h: u64 = unsafe { *hashes.get_unchecked(i) };
            unsafe {
                dst.add(i).write(Some(self.get_by_hash_resolved(
                    h,
                    lo as usize,
                    hi as usize,
                    is_packed,
                )));
            }
            i += 1;
        }
        while i < len {
            let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
            let (lo, hi): (u32, u32) = bounds[slot];
            let h: u64 = unsafe { *hashes.get_unchecked(i) };
            unsafe {
                dst.add(i).write(Some(self.get_by_hash_resolved(
                    h,
                    lo as usize,
                    hi as usize,
                    is_packed,
                )));
            }
            i += 1;
        }
        unsafe {
            out.set_len(base_len + len);
        }
    }

    /// Resolves primary physical nodes for a batch of precomputed 64-bit `hashes` into reusable `out`.
    ///
    /// Uses 4-ahead software cache prefetching on the radix offset table and Eytzinger bucket roots
    /// to hide L2/L3 cache miss latency on large virtual-node rings.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Consistent hash ring instance.
    /// - `&[u64]` - Slice of precomputed 64-bit key hashes.
    /// - `&mut Vec<Option<&'a N>>` - Reusable output buffer cleared and populated in input order.
    #[inline]
    pub fn get_by_hash_batch_into<'a>(&'a self, hashes: &[u64], out: &mut Vec<Option<&'a N>>) {
        out.clear();
        let len: usize = hashes.len();
        if len == 0 {
            return;
        }
        if self.is_empty() {
            out.resize(len, None);
            return;
        }
        out.reserve(len);
        self.append_by_hash_batch(hashes, out);
    }

    /// Resolves primary physical nodes for a batch of precomputed 64-bit `hashes`.
    ///
    /// # Arguments
    ///
    /// - `&[u64]` - Slice of precomputed 64-bit key hashes.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&N>>` - Resolved node references aligned with `hashes`.
    #[inline]
    pub fn get_by_hash_batch(&self, hashes: &[u64]) -> Vec<Option<&N>> {
        let mut out: Vec<Option<&N>> = Vec::with_capacity(hashes.len());
        self.get_by_hash_batch_into(hashes, &mut out);
        out
    }

    /// Resolves primary physical nodes for a batch of keys into reusable `out` using fused 4-way hashing and 16-ahead software prefetching.
    ///
    /// Fuses [`KetamaHasher::hash_bytes_4`] directly with radix-bucket resolution and L1 prefetching inside
    /// a single 16-slot ring buffer, eliminating intermediate hash-staging passes and chunk-boundary stalls.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Consistent hash ring instance.
    /// - `&[K]` - Slice of byte-key references.
    /// - `&mut Vec<Option<&'a N>>` - Reusable output buffer cleared and populated in key order.
    #[inline]
    pub fn get_batch_into<'a, K>(&'a self, keys: &[K], out: &mut Vec<Option<&'a N>>)
    where
        K: AsRef<[u8]>,
    {
        out.clear();
        let len: usize = keys.len();
        if len == 0 {
            return;
        }
        if self.is_empty() {
            out.resize(len, None);
            return;
        }
        out.reserve(len);
        let dst: *mut Option<&'a N> = out.as_mut_ptr();
        let Self {
            ring_packed,
            radix_inline,
            radix_shift,
            ..
        } = self;
        let rshift: u32 = *radix_shift;
        let is_packed: bool = !ring_packed.is_empty();
        let warm: usize = len.min(RING_BATCH_BUCKET_PREFETCH);
        let main_end: usize = len.saturating_sub(RING_BATCH_BUCKET_PREFETCH);
        if !radix_inline.is_empty() {
            let inl_ptr: *const u32 = radix_inline.as_ptr();
            let spec_len: usize = unsafe { keys.get_unchecked(0) }.as_ref().len();
            let spec_17_32: bool = spec_len.wrapping_sub(17) < 16;
            let mut base: usize = 0;
            #[cfg(target_arch = "aarch64")]
            #[cfg(any(target_feature = "aes", target_os = "macos"))]
            if spec_17_32 && len >= 4 {
                base = unsafe { self.resolve_inline_keys_aes_aarch64(keys, spec_len, dst) };
                unsafe {
                    out.set_len(base);
                }
                if base == len {
                    return;
                }
            }
            #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
            if spec_17_32 && len >= 4 {
                base = unsafe { self.resolve_inline_keys_aes_x86(keys, spec_len, dst) };
                unsafe {
                    out.set_len(base);
                }
                if base == len {
                    return;
                }
            }
            #[cfg(target_arch = "x86_64")]
            #[cfg(not(target_feature = "aes"))]
            #[cfg(not(debug_assertions))]
            if spec_17_32 && len >= 4 && has_x86_aes() {
                base = unsafe { self.resolve_inline_keys_aes_x86(keys, spec_len, dst) };
                unsafe {
                    out.set_len(base);
                }
                if base == len {
                    return;
                }
            }
            let mut chunk_h: [u64; 1024] = [0u64; 1024];
            while base < len {
                let take: usize = (len - base).min(1024);
                let mut k: usize = 0;
                #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
                if spec_17_32 {
                    while k + 4 <= take {
                        let k0: &[u8] = unsafe { keys.get_unchecked(base + k) }.as_ref();
                        let k1: &[u8] = unsafe { keys.get_unchecked(base + k + 1) }.as_ref();
                        let k2: &[u8] = unsafe { keys.get_unchecked(base + k + 2) }.as_ref();
                        let k3: &[u8] = unsafe { keys.get_unchecked(base + k + 3) }.as_ref();
                        let diff_lo: usize = (k0.len() ^ spec_len) | (k1.len() ^ spec_len);
                        let diff_hi: usize = (k2.len() ^ spec_len) | (k3.len() ^ spec_len);
                        if (diff_lo | diff_hi) != 0 {
                            break;
                        }
                        let hs: [u64; 4] = [
                            hash_aes_17_32(k0, 0),
                            hash_aes_17_32(k1, 0),
                            hash_aes_17_32(k2, 0),
                            hash_aes_17_32(k3, 0),
                        ];
                        unsafe {
                            *chunk_h.get_unchecked_mut(k) = hs[0];
                            *chunk_h.get_unchecked_mut(k + 1) = hs[1];
                            *chunk_h.get_unchecked_mut(k + 2) = hs[2];
                            *chunk_h.get_unchecked_mut(k + 3) = hs[3];
                        }
                        k += 4;
                    }
                }
                while k + 4 <= take {
                    let hs: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                        [
                            keys.get_unchecked(base + k).as_ref(),
                            keys.get_unchecked(base + k + 1).as_ref(),
                            keys.get_unchecked(base + k + 2).as_ref(),
                            keys.get_unchecked(base + k + 3).as_ref(),
                        ]
                    });
                    chunk_h[k] = hs[0];
                    chunk_h[k + 1] = hs[1];
                    chunk_h[k + 2] = hs[2];
                    chunk_h[k + 3] = hs[3];
                    k += 4;
                }
                while k < take {
                    let h: u64 =
                        KetamaHasher::hash_bytes(unsafe { keys.get_unchecked(base + k) }.as_ref());
                    chunk_h[k] = h;
                    k += 1;
                }
                let pf_end: usize = take.min(RING_BATCH_STAGE_PREFETCH);
                let mut pk: usize = 0;
                while pk < pf_end {
                    unsafe {
                        Self::prefetch_l1(
                            inl_ptr.add((*chunk_h.get_unchecked(pk) >> rshift) as usize),
                        );
                    }
                    pk += 1;
                }
                self.append_by_hash_batch(&chunk_h[..take], out);
                base += take;
            }
            return;
        }
        let mut ring_h: [u64; RING_BATCH_BUCKET_PREFETCH] = [0u64; RING_BATCH_BUCKET_PREFETCH];
        let mut bounds: [(u32, u32); RING_BATCH_BUCKET_PREFETCH] =
            [(0u32, 0u32); RING_BATCH_BUCKET_PREFETCH];
        let mut init: usize = 0;
        while init + 4 <= warm {
            let hs: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                [
                    keys.get_unchecked(init).as_ref(),
                    keys.get_unchecked(init + 1).as_ref(),
                    keys.get_unchecked(init + 2).as_ref(),
                    keys.get_unchecked(init + 3).as_ref(),
                ]
            });
            ring_h[init] = hs[0];
            ring_h[init + 1] = hs[1];
            ring_h[init + 2] = hs[2];
            ring_h[init + 3] = hs[3];
            bounds[init] = self.prefetch_and_resolve_bucket(hs[0]);
            bounds[init + 1] = self.prefetch_and_resolve_bucket(hs[1]);
            bounds[init + 2] = self.prefetch_and_resolve_bucket(hs[2]);
            bounds[init + 3] = self.prefetch_and_resolve_bucket(hs[3]);
            init += 4;
        }
        while init < warm {
            let h: u64 = KetamaHasher::hash_bytes(unsafe { keys.get_unchecked(init) }.as_ref());
            ring_h[init] = h;
            bounds[init] = self.prefetch_and_resolve_bucket(h);
            init += 1;
        }
        let mut i: usize = 0;
        while i + 8 <= main_end {
            let s0: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
            let hs: [u64; 8] = [
                ring_h[s0],
                ring_h[s0 + 1],
                ring_h[s0 + 2],
                ring_h[s0 + 3],
                ring_h[s0 + 4],
                ring_h[s0 + 5],
                ring_h[s0 + 6],
                ring_h[s0 + 7],
            ];
            let bs: [(u32, u32); 8] = [
                bounds[s0],
                bounds[s0 + 1],
                bounds[s0 + 2],
                bounds[s0 + 3],
                bounds[s0 + 4],
                bounds[s0 + 5],
                bounds[s0 + 6],
                bounds[s0 + 7],
            ];
            let next: usize = i + RING_BATCH_BUCKET_PREFETCH;
            let [hn0, hn1, hn2, hn3]: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                [
                    keys.get_unchecked(next).as_ref(),
                    keys.get_unchecked(next + 1).as_ref(),
                    keys.get_unchecked(next + 2).as_ref(),
                    keys.get_unchecked(next + 3).as_ref(),
                ]
            });
            let [hn4, hn5, hn6, hn7]: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                [
                    keys.get_unchecked(next + 4).as_ref(),
                    keys.get_unchecked(next + 5).as_ref(),
                    keys.get_unchecked(next + 6).as_ref(),
                    keys.get_unchecked(next + 7).as_ref(),
                ]
            });
            let nhs: [u64; 8] = [hn0, hn1, hn2, hn3, hn4, hn5, hn6, hn7];
            let mut k: usize = 0;
            while k < 8 {
                ring_h[s0 + k] = nhs[k];
                bounds[s0 + k] = self.prefetch_and_resolve_bucket(nhs[k]);
                k += 1;
            }
            unsafe {
                self.write_oct_resolved(hs, bs, is_packed, dst.add(i));
            }
            i += 8;
        }
        while i + 4 <= main_end {
            let s0: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
            let h0: u64 = ring_h[s0];
            let h1: u64 = ring_h[s0 + 1];
            let h2: u64 = ring_h[s0 + 2];
            let h3: u64 = ring_h[s0 + 3];
            let b0: (u32, u32) = bounds[s0];
            let b1: (u32, u32) = bounds[s0 + 1];
            let b2: (u32, u32) = bounds[s0 + 2];
            let b3: (u32, u32) = bounds[s0 + 3];
            let next: usize = i + RING_BATCH_BUCKET_PREFETCH;
            let [hn0, hn1, hn2, hn3]: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                [
                    keys.get_unchecked(next).as_ref(),
                    keys.get_unchecked(next + 1).as_ref(),
                    keys.get_unchecked(next + 2).as_ref(),
                    keys.get_unchecked(next + 3).as_ref(),
                ]
            });
            ring_h[s0] = hn0;
            ring_h[s0 + 1] = hn1;
            ring_h[s0 + 2] = hn2;
            ring_h[s0 + 3] = hn3;
            bounds[s0] = self.prefetch_and_resolve_bucket(hn0);
            bounds[s0 + 1] = self.prefetch_and_resolve_bucket(hn1);
            bounds[s0 + 2] = self.prefetch_and_resolve_bucket(hn2);
            bounds[s0 + 3] = self.prefetch_and_resolve_bucket(hn3);
            unsafe {
                self.write_quad_resolved([h0, h1, h2, h3], [b0, b1, b2, b3], is_packed, dst.add(i));
            }
            i += 4;
        }
        while i < main_end {
            let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
            let h: u64 = ring_h[slot];
            let (lo, hi): (u32, u32) = bounds[slot];
            let hn: u64 = KetamaHasher::hash_bytes(
                unsafe { keys.get_unchecked(i + RING_BATCH_BUCKET_PREFETCH) }.as_ref(),
            );
            ring_h[slot] = hn;
            bounds[slot] = self.prefetch_and_resolve_bucket(hn);
            unsafe {
                dst.add(i).write(Some(self.get_by_hash_resolved(
                    h,
                    lo as usize,
                    hi as usize,
                    is_packed,
                )));
            }
            i += 1;
        }
        while i < len {
            let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
            let h: u64 = ring_h[slot];
            let (lo, hi): (u32, u32) = bounds[slot];
            unsafe {
                dst.add(i).write(Some(self.get_by_hash_resolved(
                    h,
                    lo as usize,
                    hi as usize,
                    is_packed,
                )));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Resolves primary physical nodes for a batch of keys with 4-ahead software prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[K]` - Slice of byte-key references.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&N>>` - Resolved node references aligned with `keys`.
    #[inline]
    pub fn get_batch<K>(&self, keys: &[K]) -> Vec<Option<&N>>
    where
        K: AsRef<[u8]>,
    {
        let mut out: Vec<Option<&N>> = Vec::with_capacity(keys.len());
        self.get_batch_into(keys, &mut out);
        out
    }

    /// Resolves primary physical nodes for a batch of keys into reusable `out` using 4-way software-prefetched packed ring lookups.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Consistent hash ring instance.
    /// - `&[K]` - Slice of byte-key references.
    /// - `&mut Vec<Option<&'a N>>` - Reusable output buffer cleared and populated in key order.
    #[inline]
    pub fn get_nodes_batch_into<'a, K>(&'a self, keys: &[K], out: &mut Vec<Option<&'a N>>)
    where
        K: AsRef<[u8]>,
    {
        self.get_batch_into(keys, out);
    }

    /// Resolves primary physical nodes for a batch of keys using 4-way software-prefetched packed ring lookups.
    ///
    /// # Arguments
    ///
    /// - `&[K]` - Slice of byte-key references.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&N>>` - Resolved node references aligned with `keys`.
    #[inline]
    pub fn get_nodes_batch<K>(&self, keys: &[K]) -> Vec<Option<&N>>
    where
        K: AsRef<[u8]>,
    {
        self.get_batch(keys)
    }

    /// Hashes a uniform-stride `17..=32`-byte flat chunk into `chunk_h` using 8-way ARMv8 `aes`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first key byte in the contiguous chunk.
    /// - `usize` - Uniform key byte stride (`17..=32`).
    /// - `&mut [u64]` - Destination hash slice receiving `take & !7` hashes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of hashes written (`take & !7`).
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn hash_flat_uniform_aes_aarch64(
        mut cur_p: *const u8,
        stride: usize,
        chunk_h: &mut [u64],
    ) -> usize {
        let take: usize = chunk_h.len();
        let tail_off: usize = stride - 16;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let mut k: usize = 0;
        unsafe {
            let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
            let rk0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
                key0,
                vsetq_lane_u64(0, vdupq_n_u64(stride as u64), 1),
            ));
            while k + 8 <= take {
                let p0: *const u8 = cur_p;
                let p1: *const u8 = cur_p.add(stride);
                let p2: *const u8 = cur_p.add(stride2);
                let p3: *const u8 = cur_p.add(stride3);
                let q0: *const u8 = cur_p.add(stride4);
                let q1: *const u8 = q0.add(stride);
                let q2: *const u8 = q0.add(stride2);
                let q3: *const u8 = q0.add(stride3);
                cur_p = q0.add(stride4);
                let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0), rk0));
                let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0.add(tail_off)), key1));
                let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1), rk0));
                let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1.add(tail_off)), key1));
                let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2), rk0));
                let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2.add(tail_off)), key1));
                let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3), rk0));
                let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3.add(tail_off)), key1));
                *chunk_h.get_unchecked_mut(k) =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0))), 0);
                *chunk_h.get_unchecked_mut(k + 1) =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1))), 0);
                *chunk_h.get_unchecked_mut(k + 2) =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2))), 0);
                *chunk_h.get_unchecked_mut(k + 3) =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3))), 0);
                let a4: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(q0), rk0));
                let b4: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(q0.add(tail_off)), key1));
                let a5: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(q1), rk0));
                let b5: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(q1.add(tail_off)), key1));
                let a6: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(q2), rk0));
                let b6: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(q2.add(tail_off)), key1));
                let a7: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(q3), rk0));
                let b7: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(q3.add(tail_off)), key1));
                *chunk_h.get_unchecked_mut(k + 4) =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a4, b4))), 0);
                *chunk_h.get_unchecked_mut(k + 5) =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a5, b5))), 0);
                *chunk_h.get_unchecked_mut(k + 6) =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a6, b6))), 0);
                *chunk_h.get_unchecked_mut(k + 7) =
                    vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a7, b7))), 0);
                k += 8;
            }
        }
        k
    }

    /// Fuses 4-way portable WyHash hashing, 32-ahead `radix_inline` prefetching, and direct resolution for uniform-stride `8..=16`-byte flat buffers.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Non-empty ring with populated `radix_inline`.
    /// - `*const u8` - Pointer to the first key byte in the contiguous buffer.
    /// - `usize` - Uniform key byte stride (`8..=16`).
    /// - `usize` - Number of keys to resolve.
    /// - `*mut Option<&'a N>` - Destination pointer with capacity `>= len`.
    #[inline(never)]
    unsafe fn resolve_inline_flat_wyhash_8_16<'a>(
        &'a self,
        mut cur_p: *const u8,
        stride: usize,
        len: usize,
        dst: *mut Option<&'a N>,
    ) {
        let Self {
            values,
            ring_packed32,
            radix_inline,
            radix_shift,
            ..
        } = self;
        let inl_ptr: *const u32 = radix_inline.as_ptr();
        let p32_ptr: *const u32 = ring_packed32.as_ptr();
        let val_ptr: *const N = values.as_ptr();
        let rshift: u32 = *radix_shift;
        let k6_shift: u32 = rshift - INLINE32_KEY_BITS;
        let k20_shift: u32 = rshift - PACKED32_KEY_BITS;
        let tail_off: usize = stride - 8;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let len_x: u64 = WYHASH_S0 ^ (stride as u64);
        let b_mask: u64 = WYHASH_S0 ^ WYHASH_S2;
        let pf_dist: usize = RING_BATCH_BUCKET_PREFETCH;
        let mut ring_h: [u64; RING_BATCH_BUCKET_PREFETCH] = [0u64; RING_BATCH_BUCKET_PREFETCH];
        unsafe {
            let warm_target: usize = len.min(pf_dist);
            let mut hashed: usize = 0;
            while hashed + 4 <= warm_target {
                let p0: *const u8 = cur_p;
                let p1: *const u8 = cur_p.add(stride);
                let p2: *const u8 = cur_p.add(stride2);
                let p3: *const u8 = cur_p.add(stride3);
                cur_p = cur_p.add(stride4);
                let h0: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(p0) ^ WYHASH_S1,
                        read_u64_le(p0.add(tail_off)) ^ b_mask,
                    ),
                );
                let h1: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(p1) ^ WYHASH_S1,
                        read_u64_le(p1.add(tail_off)) ^ b_mask,
                    ),
                );
                let h2: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(p2) ^ WYHASH_S1,
                        read_u64_le(p2.add(tail_off)) ^ b_mask,
                    ),
                );
                let h3: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(p3) ^ WYHASH_S1,
                        read_u64_le(p3.add(tail_off)) ^ b_mask,
                    ),
                );
                Self::prefetch_l1(inl_ptr.add((h0 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h1 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h2 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((h3 >> rshift) as usize));
                *ring_h.get_unchecked_mut(hashed) = h0;
                *ring_h.get_unchecked_mut(hashed + 1) = h1;
                *ring_h.get_unchecked_mut(hashed + 2) = h2;
                *ring_h.get_unchecked_mut(hashed + 3) = h3;
                hashed += 4;
            }
            let mut i: usize = 0;
            let main_end: usize = len.saturating_sub(pf_dist);
            while i + 4 <= main_end {
                let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                let qh0: u64 = *ring_h.get_unchecked(slot);
                let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                let p0: *const u8 = cur_p;
                let p1: *const u8 = cur_p.add(stride);
                let p2: *const u8 = cur_p.add(stride2);
                let p3: *const u8 = cur_p.add(stride3);
                cur_p = cur_p.add(stride4);
                let nh0: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(p0) ^ WYHASH_S1,
                        read_u64_le(p0.add(tail_off)) ^ b_mask,
                    ),
                );
                let nh1: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(p1) ^ WYHASH_S1,
                        read_u64_le(p1.add(tail_off)) ^ b_mask,
                    ),
                );
                let nh2: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(p2) ^ WYHASH_S1,
                        read_u64_le(p2.add(tail_off)) ^ b_mask,
                    ),
                );
                let nh3: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(p3) ^ WYHASH_S1,
                        read_u64_le(p3.add(tail_off)) ^ b_mask,
                    ),
                );
                Self::prefetch_l1(inl_ptr.add((nh0 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh1 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh2 >> rshift) as usize));
                Self::prefetch_l1(inl_ptr.add((nh3 >> rshift) as usize));
                *ring_h.get_unchecked_mut(slot) = nh0;
                *ring_h.get_unchecked_mut(slot + 1) = nh1;
                *ring_h.get_unchecked_mut(slot + 2) = nh2;
                *ring_h.get_unchecked_mut(slot + 3) = nh3;
                let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                self.write_quad_inline(
                    [qh0, qh1, qh2, qh3],
                    [e0, e1, e2, e3],
                    (k6_shift, k20_shift),
                    p32_ptr,
                    val_ptr,
                    dst.add(i),
                );
                i += 4;
                hashed += 4;
            }
            while i + 4 <= hashed {
                let slot: usize = i & (RING_BATCH_BUCKET_PREFETCH - 1);
                let qh0: u64 = *ring_h.get_unchecked(slot);
                let qh1: u64 = *ring_h.get_unchecked(slot + 1);
                let qh2: u64 = *ring_h.get_unchecked(slot + 2);
                let qh3: u64 = *ring_h.get_unchecked(slot + 3);
                let e0: u32 = *inl_ptr.add((qh0 >> rshift) as usize);
                let e1: u32 = *inl_ptr.add((qh1 >> rshift) as usize);
                let e2: u32 = *inl_ptr.add((qh2 >> rshift) as usize);
                let e3: u32 = *inl_ptr.add((qh3 >> rshift) as usize);
                self.write_quad_inline(
                    [qh0, qh1, qh2, qh3],
                    [e0, e1, e2, e3],
                    (k6_shift, k20_shift),
                    p32_ptr,
                    val_ptr,
                    dst.add(i),
                );
                i += 4;
            }
            while i < len {
                let qh: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(cur_p) ^ WYHASH_S1,
                        read_u64_le(cur_p.add(tail_off)) ^ b_mask,
                    ),
                );
                cur_p = cur_p.add(stride);
                let e: u32 = *inl_ptr.add((qh >> rshift) as usize);
                dst.add(i).write(Some(
                    self.resolve_inline_entry(qh, e, k6_shift, k20_shift, p32_ptr, val_ptr),
                ));
                i += 1;
            }
        }
    }

    /// Resolves primary physical nodes for a contiguous flat-buffer batch of keys into reusable `out` without scattered `&[u8]` pointer chasing.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Consistent hash ring instance.
    /// - `&[u8]` - Contiguous backing byte buffer containing all keys.
    /// - `&[u32]` - Monotonic byte offsets into `data` (`offsets.len() == count + 1`).
    /// - `&mut Vec<Option<&'a N>>` - Reusable output buffer cleared and populated in key order.
    #[inline]
    pub fn get_nodes_flat_batch_into<'a>(
        &'a self,
        data: &[u8],
        offsets: &[u32],
        out: &mut Vec<Option<&'a N>>,
    ) {
        out.clear();
        let (len, uniform_info): (usize, Option<(usize, usize)>) =
            validate_flat_offsets(data.len(), offsets);
        if len == 0 {
            return;
        }
        if self.is_empty() {
            out.resize(len, None);
            return;
        }
        out.reserve(len);
        let Self {
            radix_inline,
            radix_offsets,
            radix_shift,
            ..
        } = self;
        let inl_ptr: *const u32 = radix_inline.as_ptr();
        let has_inline: bool = !radix_inline.is_empty();
        let rad_ptr: *const u32 = radix_offsets.as_ptr();
        let rshift: u32 = *radix_shift;
        let data_ptr: *const u8 = data.as_ptr();
        let off_ptr: *const u32 = offsets.as_ptr();
        if has_inline
            && let Some((first_start, stride)) = uniform_info
            && (8..=16).contains(&stride)
        {
            unsafe {
                self.resolve_inline_flat_wyhash_8_16(
                    data_ptr.add(first_start),
                    stride,
                    len,
                    out.as_mut_ptr(),
                );
                out.set_len(len);
            }
            return;
        }
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        if has_inline
            && let Some((first_start, stride)) = uniform_info
            && (17..=32).contains(&stride)
        {
            unsafe {
                self.resolve_inline_flat_aes_aarch64(
                    data_ptr.add(first_start),
                    stride,
                    len,
                    out.as_mut_ptr(),
                );
                out.set_len(len);
            }
            return;
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "aes"))]
        if has_inline
            && let Some((first_start, stride)) = uniform_info
            && (17..=32).contains(&stride)
        {
            unsafe {
                self.resolve_inline_flat_aes_x86(
                    data_ptr.add(first_start),
                    stride,
                    len,
                    out.as_mut_ptr(),
                );
                out.set_len(len);
            }
            return;
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(not(target_feature = "aes"))]
        #[cfg(not(debug_assertions))]
        if has_inline
            && let Some((first_start, stride)) = uniform_info
            && (17..=32).contains(&stride)
            && has_x86_aes()
        {
            unsafe {
                self.resolve_inline_flat_aes_x86(
                    data_ptr.add(first_start),
                    stride,
                    len,
                    out.as_mut_ptr(),
                );
                out.set_len(len);
            }
            return;
        }
        let mut chunk_h: [u64; 1024] = [0u64; 1024];
        let mut base: usize = 0;
        while base < len {
            let take: usize = (len - base).min(1024);
            let mut k: usize = 0;
            if let Some((first_start, stride)) = uniform_info
                && (17..=32).contains(&stride)
            {
                let cur_p: *const u8 = unsafe { data_ptr.add(first_start + base * stride) };
                #[cfg(target_arch = "aarch64")]
                #[cfg(any(target_feature = "aes", target_os = "macos"))]
                {
                    k = unsafe {
                        Self::hash_flat_uniform_aes_aarch64(cur_p, stride, &mut chunk_h[..take])
                    };
                }
                #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
                {
                    let stride2: usize = stride * 2;
                    let stride3: usize = stride * 3;
                    let stride4: usize = stride * 4;
                    let mut p: *const u8 = cur_p;
                    while k + 4 <= take {
                        unsafe {
                            *chunk_h.get_unchecked_mut(k) =
                                hash_aes_17_32(slice::from_raw_parts(p, stride), 0);
                            *chunk_h.get_unchecked_mut(k + 1) =
                                hash_aes_17_32(slice::from_raw_parts(p.add(stride), stride), 0);
                            *chunk_h.get_unchecked_mut(k + 2) =
                                hash_aes_17_32(slice::from_raw_parts(p.add(stride2), stride), 0);
                            *chunk_h.get_unchecked_mut(k + 3) =
                                hash_aes_17_32(slice::from_raw_parts(p.add(stride3), stride), 0);
                            p = p.add(stride4);
                        }
                        k += 4;
                    }
                }
            }
            while k + 4 <= take {
                let hs: [u64; 4] = unsafe {
                    let o0: usize = *off_ptr.add(base + k) as usize;
                    let o1: usize = *off_ptr.add(base + k + 1) as usize;
                    let o2: usize = *off_ptr.add(base + k + 2) as usize;
                    let o3: usize = *off_ptr.add(base + k + 3) as usize;
                    let o4: usize = *off_ptr.add(base + k + 4) as usize;
                    KetamaHasher::hash_bytes_4([
                        slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                        slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                        slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                        slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                    ])
                };
                chunk_h[k] = hs[0];
                chunk_h[k + 1] = hs[1];
                chunk_h[k + 2] = hs[2];
                chunk_h[k + 3] = hs[3];
                k += 4;
            }
            while k < take {
                let key_slice: &[u8] = unsafe {
                    let s: usize = *off_ptr.add(base + k) as usize;
                    let e: usize = *off_ptr.add(base + k + 1) as usize;
                    slice::from_raw_parts(data_ptr.add(s), e - s)
                };
                chunk_h[k] = KetamaHasher::hash_bytes(key_slice);
                k += 1;
            }
            let pf_end: usize = take.min(RING_BATCH_STAGE_PREFETCH);
            let mut pk: usize = 0;
            while pk < pf_end {
                unsafe {
                    let b: usize = (*chunk_h.get_unchecked(pk) >> rshift) as usize;
                    if has_inline {
                        Self::prefetch_l1(inl_ptr.add(b));
                    } else {
                        Self::prefetch_l1(rad_ptr.add(b));
                    }
                }
                pk += 1;
            }
            self.append_by_hash_batch(&chunk_h[..take], out);
            base += take;
        }
    }

    /// Resolves primary physical nodes for a contiguous flat-buffer batch of keys without scattered `&[u8]` pointer chasing.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Contiguous backing byte buffer containing all keys.
    /// - `&[u32]` - Monotonic byte offsets into `data` (`offsets.len() == count + 1`).
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&N>>` - Resolved node references aligned with the encoded keys.
    #[inline]
    pub fn get_nodes_flat_batch(&self, data: &[u8], offsets: &[u32]) -> Vec<Option<&N>> {
        let mut out: Vec<Option<&N>> = Vec::with_capacity(offsets.len().saturating_sub(1));
        self.get_nodes_flat_batch_into(data, offsets, &mut out);
        out
    }

    /// Resolves up to `count` distinct physical nodes clockwise around the ring for `key`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Key bytes to route.
    /// - `usize` - Desired number of distinct replica nodes.
    ///
    /// # Returns
    ///
    /// - `Vec<&N>` - Up to `count.min(self.len())` distinct nodes in preference order.
    #[inline]
    pub fn get_replicas(&self, key: &[u8], count: usize) -> Vec<&N> {
        let mut out: Vec<&N> = Vec::with_capacity(count.min(self.len()));
        self.get_replicas_into(key, count, &mut out);
        out
    }

    /// Resolves up to `count` distinct physical nodes clockwise into a caller-reusable `out` buffer.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Hash ring instance.
    /// - `&[u8]` - Key bytes to route.
    /// - `usize` - Desired number of distinct replica nodes.
    /// - `&mut Vec<&'a N>` - Reusable output buffer cleared and populated in preference order.
    #[inline]
    pub fn get_replicas_into<'a>(&'a self, key: &[u8], count: usize, out: &mut Vec<&'a N>) {
        out.clear();
        let Self {
            values,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let node_count: usize = values.len();
        let wanted: usize = count.min(node_count);
        let ring_len: usize = ring_hashes.len();
        if wanted == 0 {
            return;
        }
        out.reserve(wanted);
        let dst: *mut &'a N = out.as_mut_ptr();
        let vals_ptr: *const N = values.as_ptr();
        let start_slot: usize = self.locate_slot(KetamaHasher::hash_bytes(key));
        let nodes_ptr: *const u32 = ring_nodes.as_ptr();
        let first_u32: u32 = unsafe { *nodes_ptr.add(start_slot) };
        let first_idx: usize = first_u32 as usize;
        unsafe {
            dst.write(&*vals_ptr.add(first_idx));
        }
        if wanted == 1 {
            unsafe {
                out.set_len(1);
            }
            return;
        }
        let mut slot: usize = start_slot + 1;
        if slot == ring_len {
            slot = 0;
        }
        if wanted <= 3 {
            let mut second_u32: u32 = first_u32;
            let mut found: usize = 1;
            let mut cur: usize = slot;
            loop {
                let n: u32 = unsafe { *nodes_ptr.add(cur) };
                if n != first_u32 && n != second_u32 {
                    unsafe {
                        dst.add(found).write(&*vals_ptr.add(n as usize));
                    }
                    found += 1;
                    if found == wanted {
                        unsafe {
                            out.set_len(wanted);
                        }
                        return;
                    }
                    second_u32 = n;
                }
                let next_cur: usize = cur + 1;
                cur = if next_cur == ring_len { 0 } else { next_cur };
            }
        }
        let mut found: usize = 1;
        if node_count <= 64 {
            let mut seen: u64 = 1u64 << first_idx;
            while found < wanted {
                let node_idx: usize = unsafe { *nodes_ptr.add(slot) as usize };
                let bit: u64 = 1u64 << node_idx;
                if (seen & bit) == 0 {
                    seen |= bit;
                    unsafe {
                        dst.add(found).write(&*vals_ptr.add(node_idx));
                    }
                    found += 1;
                }
                let next_slot: usize = slot + 1;
                slot = if next_slot == ring_len { 0 } else { next_slot };
            }
            unsafe {
                out.set_len(wanted);
            }
            return;
        }
        if node_count <= 256 {
            let mut seen: [u64; 4] = [0u64; 4];
            seen[first_idx >> 6] = 1u64 << (first_idx & 63);
            while found < wanted {
                let node_idx: usize = unsafe { *nodes_ptr.add(slot) as usize };
                let word: &mut u64 = unsafe { seen.get_unchecked_mut(node_idx >> 6) };
                let bit: u64 = 1u64 << (node_idx & 63);
                if (*word & bit) == 0 {
                    *word |= bit;
                    unsafe {
                        dst.add(found).write(&*vals_ptr.add(node_idx));
                    }
                    found += 1;
                }
                let next_slot: usize = slot + 1;
                slot = if next_slot == ring_len { 0 } else { next_slot };
            }
            unsafe {
                out.set_len(wanted);
            }
            return;
        }
        if wanted <= 16 {
            let mut seen: [usize; 16] = [0usize; 16];
            seen[0] = first_idx;
            while found < wanted {
                let node_idx: usize = unsafe { *nodes_ptr.add(slot) as usize };
                let mut duplicate: bool = false;
                let mut k: usize = 0;
                while k < found {
                    if unsafe { *seen.get_unchecked(k) } == node_idx {
                        duplicate = true;
                        break;
                    }
                    k += 1;
                }
                if !duplicate {
                    unsafe {
                        *seen.get_unchecked_mut(found) = node_idx;
                        dst.add(found).write(&*vals_ptr.add(node_idx));
                    }
                    found += 1;
                }
                let next_slot: usize = slot + 1;
                slot = if next_slot == ring_len { 0 } else { next_slot };
            }
            unsafe {
                out.set_len(wanted);
            }
            return;
        }
        if node_count <= 4096 {
            let mut seen: [u64; 64] = [0u64; 64];
            seen[first_idx >> 6] = 1u64 << (first_idx & 63);
            while found < wanted {
                let node_idx: usize = unsafe { *nodes_ptr.add(slot) as usize };
                let word: &mut u64 = unsafe { seen.get_unchecked_mut(node_idx >> 6) };
                let bit: u64 = 1u64 << (node_idx & 63);
                if (*word & bit) == 0 {
                    *word |= bit;
                    unsafe {
                        dst.add(found).write(&*vals_ptr.add(node_idx));
                    }
                    found += 1;
                }
                let next_slot: usize = slot + 1;
                slot = if next_slot == ring_len { 0 } else { next_slot };
            }
            unsafe {
                out.set_len(wanted);
            }
            return;
        }
        let mut seen: Vec<u64> = vec![0u64; (node_count + 63) >> 6];
        seen[first_idx >> 6] = 1u64 << (first_idx & 63);
        while found < wanted {
            let node_idx: usize = unsafe { *nodes_ptr.add(slot) as usize };
            let word: &mut u64 = unsafe { seen.get_unchecked_mut(node_idx >> 6) };
            let bit: u64 = 1u64 << (node_idx & 63);
            if (*word & bit) == 0 {
                *word |= bit;
                unsafe {
                    dst.add(found).write(&*vals_ptr.add(node_idx));
                }
                found += 1;
            }
            let next_slot: usize = slot + 1;
            slot = if next_slot == ring_len { 0 } else { next_slot };
        }
        unsafe {
            out.set_len(wanted);
        }
    }

    /// Incrementally merges virtual points for one newly appended physical node into the sorted ring.
    ///
    /// # Arguments
    ///
    /// - `usize` - Index of the newly appended node in `self.node_meta`.
    fn merge_new_node(&mut self, node_idx: usize) {
        let Self {
            virtual_nodes,
            node_meta,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let vcount: usize = node_meta[node_idx].weight.saturating_mul(*virtual_nodes);
        let id_bytes: &[u8] = node_meta[node_idx].id.as_bytes();
        let mut new_points: Vec<u64> = Vec::with_capacity(vcount);
        KetamaHasher::append_vnode_hashes_only(id_bytes, vcount, &mut new_points);
        new_points.sort_unstable();
        let old_len: usize = ring_hashes.len();
        let node_u32: u32 = node_idx as u32;
        if old_len == 0 {
            *ring_hashes = new_points;
            ring_nodes.clear();
            ring_nodes.resize(vcount, node_u32);
            self.rebuild_radix_index();
            return;
        }
        let total: usize = old_len + vcount;
        ring_hashes.reserve(vcount);
        ring_nodes.reserve(vcount);
        let rh_ptr: *mut u64 = ring_hashes.as_mut_ptr();
        let rn_ptr: *mut u32 = ring_nodes.as_mut_ptr();
        let np_ptr: *const u64 = new_points.as_ptr();
        let mut i: usize = old_len;
        let mut j: usize = vcount;
        let mut dst: usize = total;
        unsafe {
            while i > 0 && j > 0 {
                dst -= 1;
                let oh: u64 = *rh_ptr.add(i - 1);
                let nh: u64 = *np_ptr.add(j - 1);
                if oh > nh {
                    rh_ptr.add(dst).write(oh);
                    rn_ptr.add(dst).write(*rn_ptr.add(i - 1));
                    i -= 1;
                } else {
                    rh_ptr.add(dst).write(nh);
                    rn_ptr.add(dst).write(node_u32);
                    j -= 1;
                }
            }
            while j > 0 {
                dst -= 1;
                j -= 1;
                rh_ptr.add(dst).write(*np_ptr.add(j));
                rn_ptr.add(dst).write(node_u32);
            }
            ring_hashes.set_len(total);
            ring_nodes.set_len(total);
        }
        self.rebuild_radix_index();
    }

    /// Rebuilds and sorts all virtual node hash points across physical nodes.
    fn rebuild_ring(&mut self) {
        let Self {
            virtual_nodes,
            node_meta,
            ring_hashes,
            ring_nodes,
            ..
        } = self;
        let vnodes_per_weight: usize = *virtual_nodes;
        let total_vnodes: usize = node_meta
            .iter()
            .map(|m: &RingNodeMeta| m.weight.saturating_mul(vnodes_per_weight))
            .sum();
        let mut pairs: Vec<(u64, u32)> = Vec::with_capacity(total_vnodes);
        let mut counts: [u32; RING_REBUILD_RADIX_BUCKETS] = [0u32; RING_REBUILD_RADIX_BUCKETS];
        for (node_idx, meta) in node_meta.iter().enumerate() {
            let vcount: usize = meta.weight.saturating_mul(vnodes_per_weight);
            KetamaHasher::append_vnode_hashes(
                meta.id.as_bytes(),
                vcount,
                node_idx as u32,
                &mut pairs,
                &mut counts,
            );
        }
        ring_hashes.clear();
        ring_nodes.clear();
        ring_hashes.reserve(total_vnodes);
        ring_nodes.reserve(total_vnodes);
        if total_vnodes <= RING_REBUILD_RADIX_THRESHOLD {
            pairs.sort_unstable_by_key(|(h, idx): &(u64, u32)| (*h, *idx));
            for (h, idx) in pairs {
                ring_hashes.push(h);
                ring_nodes.push(idx);
            }
            self.rebuild_radix_index();
            return;
        }
        let mut offsets: [usize; RING_REBUILD_RADIX_BUCKETS] = [0usize; RING_REBUILD_RADIX_BUCKETS];
        let mut acc: usize = 0;
        let mut b: usize = 0;
        while b < RING_REBUILD_RADIX_BUCKETS {
            offsets[b] = acc;
            acc += counts[b] as usize;
            b += 1;
        }
        let mut buckets: Vec<(u64, u32)> = Vec::with_capacity(total_vnodes);
        let spare: &mut [MaybeUninit<(u64, u32)>] = buckets.spare_capacity_mut();
        let mut cursors: [usize; RING_REBUILD_RADIX_BUCKETS] = offsets;
        for &(h, idx) in &pairs {
            let bucket: usize = (h >> RING_REBUILD_RADIX_SHIFT) as usize;
            unsafe {
                let pos: usize = *cursors.get_unchecked(bucket);
                *cursors.get_unchecked_mut(bucket) = pos + 1;
                spare.get_unchecked_mut(pos).write((h, idx));
            }
        }
        // SAFETY: Every element in `0..total_vnodes` was initialized exactly once by the prefix-sum scatter.
        unsafe {
            buckets.set_len(total_vnodes);
        }
        let hashes_dst: *mut u64 = ring_hashes.as_mut_ptr();
        let nodes_dst: *mut u32 = ring_nodes.as_mut_ptr();
        let buckets_ptr: *mut (u64, u32) = buckets.as_mut_ptr();
        let mut bi: usize = 0;
        while bi < RING_REBUILD_RADIX_BUCKETS {
            let start: usize = offsets[bi];
            let end: usize = cursors[bi];
            let blen: usize = end - start;
            if blen > 1 {
                let slice: &mut [(u64, u32)] = &mut buckets[start..end];
                slice.sort_unstable_by_key(|(h, idx): &(u64, u32)| (*h, *idx));
            }
            let mut k: usize = start;
            while k < end {
                unsafe {
                    let (h, idx): (u64, u32) = *buckets_ptr.add(k);
                    hashes_dst.add(k).write(h);
                    nodes_dst.add(k).write(idx);
                }
                k += 1;
            }
            bi += 1;
        }
        // SAFETY: All `total_vnodes` slots of `ring_hashes` and `ring_nodes` were written above.
        unsafe {
            ring_hashes.set_len(total_vnodes);
            ring_nodes.set_len(total_vnodes);
        }
        self.rebuild_radix_index();
    }
}
