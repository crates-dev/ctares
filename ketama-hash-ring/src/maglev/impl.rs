use super::*;

/// Construction and O(1) lookup operations for [`MaglevHash`].
impl<N> MaglevHash<N> {
    /// Builds a Maglev lookup table with [`DEFAULT_MAGLEV_TABLE_SIZE`] slots.
    ///
    /// # Arguments
    ///
    /// - `Vec<(String, N)>` - Named backend nodes `(id, value)`.
    ///
    /// # Returns
    ///
    /// - `Self` - Populated Maglev consistent hash table.
    pub fn new(nodes: Vec<(String, N)>) -> Self {
        Self::with_table_size(nodes, DEFAULT_MAGLEV_TABLE_SIZE)
    }

    /// Builds a Maglev lookup table with a prime table size `>= min_table_size`.
    ///
    /// # Arguments
    ///
    /// - `Vec<(String, N)>` - Named backend nodes `(id, value)`.
    /// - `usize` - Minimum lookup table size (rounded up to the next prime).
    ///
    /// # Returns
    ///
    /// - `Self` - Populated Maglev consistent hash table.
    pub fn with_table_size(nodes: Vec<(String, N)>, min_table_size: usize) -> Self {
        let m: usize = next_prime(min_table_size);
        let lookup: MaglevTable = Self::populate(&nodes, m);
        let values: Vec<N> = nodes.into_iter().map(|(_, v): (String, N)| v).collect();
        Self {
            table_size: m,
            values,
            lookup,
        }
    }

    /// Returns the prime lookup table size `M`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of entries in the Maglev lookup table.
    #[inline(always)]
    pub fn table_size(&self) -> usize {
        let Self { table_size, .. } = self;
        *table_size
    }

    /// Returns the number of backend nodes.
    ///
    /// # Returns
    ///
    /// - `usize` - Count of backend nodes.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self { values, .. } = self;
        values.len()
    }

    /// Returns whether zero backend nodes are configured.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Performs an O(1) Maglev lookup for `key`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Key bytes to route.
    ///
    /// # Returns
    ///
    /// - `Option<&N>` - Selected backend node or `None` if empty.
    #[inline(always)]
    pub fn get(&self, key: &[u8]) -> Option<&N> {
        let Self {
            table_size,
            values,
            lookup,
        } = self;
        let m_u64: u64 = *table_size as u64;
        let idx: usize = match lookup {
            MaglevTable::Empty => return None,
            MaglevTable::U8(table) => {
                let slot: usize = (((KetamaHasher::hash_bytes(key) as u32 as u64)
                    .wrapping_mul(m_u64))
                    >> 32) as usize;
                unsafe { usize::from(*table.get_unchecked(slot)) }
            }
            MaglevTable::U16(table) => {
                let slot: usize = (((KetamaHasher::hash_bytes(key) as u32 as u64)
                    .wrapping_mul(m_u64))
                    >> 32) as usize;
                unsafe { usize::from(*table.get_unchecked(slot)) }
            }
            MaglevTable::U32(table) => {
                let slot: usize = (((KetamaHasher::hash_bytes(key) as u32 as u64)
                    .wrapping_mul(m_u64))
                    >> 32) as usize;
                unsafe { *table.get_unchecked(slot) as usize }
            }
        };
        Some(unsafe { values.get_unchecked(idx) })
    }

    /// Issues a non-faulting L1 cache read prefetch hint for a Maglev lookup table element.
    ///
    /// # Arguments
    ///
    /// - `*const T` - Pointer to the upcoming Maglev table entry.
    #[inline(always)]
    unsafe fn prefetch_slot<T>(ptr: *const T) {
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

    /// Computes four zero-seed 64-bit hashes for four `17..=32`-byte keys sharing `spec_len` using inlined hardware AES or scalar fallback.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 4]` - Four key pointers each having `spec_len` readable bytes.
    /// - `usize` - Common key length (`17..=32`).
    ///
    /// # Returns
    ///
    /// - `[u64; 4]` - Four 64-bit hashes matching [`KetamaHasher::hash_bytes`].
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn hash_same_len_17_32_4(ptrs: [*const u8; 4], spec_len: usize) -> [u64; 4] {
        #[cfg(target_arch = "aarch64")]
        #[cfg(any(target_feature = "aes", target_os = "macos"))]
        {
            unsafe { hash_aes_17_32_4_same_len_aarch64(ptrs, spec_len) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
        {
            unsafe {
                [
                    hash_aes_17_32(slice::from_raw_parts(ptrs[0], spec_len), 0),
                    hash_aes_17_32(slice::from_raw_parts(ptrs[1], spec_len), 0),
                    hash_aes_17_32(slice::from_raw_parts(ptrs[2], spec_len), 0),
                    hash_aes_17_32(slice::from_raw_parts(ptrs[3], spec_len), 0),
                ]
            }
        }
    }

    /// Computes four Maglev table slots packed into two `(s0|s1<<32, s2|s3<<32)` pairs via ARMv8 `aes` and NEON `vmull_u32`.
    ///
    /// # Arguments
    ///
    /// - `[*const u8; 4]` - Four key pointers each having `tail_off + 16` readable bytes.
    /// - `usize` - Tail load byte offset (`spec_len - 16`).
    /// - `uint8x16_t` - Length-salted first AES round key.
    /// - `uint8x16_t` - Second AES round key.
    /// - `uint32x4_t` - Duplicated 32-bit Maglev table size `M`.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Two packed slot pairs `((s0 | (s1 << 32)), (s2 | (s3 << 32)))`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn hash_4_slots_aes_aarch64(
        ptrs: [*const u8; 4],
        tail_off: usize,
        rk0: uint8x16_t,
        key1: uint8x16_t,
        m_v4: uint32x4_t,
    ) -> (u64, u64) {
        unsafe {
            let [p0, p1, p2, p3]: [*const u8; 4] = ptrs;
            let a0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0), rk0));
            let b0: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p0.add(tail_off)), key1));
            let a1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1), rk0));
            let b1: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p1.add(tail_off)), key1));
            let r0: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a0, b0)));
            let r1: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a1, b1)));
            let a2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2), rk0));
            let b2: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p2.add(tail_off)), key1));
            let a3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3), rk0));
            let b3: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(p3.add(tail_off)), key1));
            let r2: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a2, b2)));
            let r3: uint64x2_t = vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a3, b3)));
            let t01: uint32x4_t = vreinterpretq_u32_u64(vuzp1q_u64(r0, r1));
            let t23: uint32x4_t = vreinterpretq_u32_u64(vuzp1q_u64(r2, r3));
            let h32: uint32x4_t = vuzp1q_u32(t01, t23);
            let p01: uint64x2_t = vmull_u32(vget_low_u32(h32), vget_low_u32(m_v4));
            let p23: uint64x2_t = vmull_high_u32(h32, m_v4);
            let slots: uint64x2_t = vreinterpretq_u64_u32(vuzp2q_u32(
                vreinterpretq_u32_u64(p01),
                vreinterpretq_u32_u64(p23),
            ));
            (vgetq_lane_u64(slots, 0), vgetq_lane_u64(slots, 1))
        }
    }

    /// Runs the hot 16-way software-pipelined ARMv8 `aes` + NEON `vmull_u32` Maglev direct-table loop over uniform `17..=32`-byte slices.
    ///
    /// # Arguments
    ///
    /// - `&[K]` - Input keys (`len >= 16`).
    /// - `usize` - Expected key byte length (`17..=32`).
    /// - `u32` - Prime lookup table size `M`.
    /// - `*const T` - Base pointer to the compact Maglev lookup table.
    /// - `*const N` - Base pointer to the backend node slice.
    /// - `*mut Option<&N>` - Destination buffer pointer.
    /// - `&F` - Decoder converting table element `T` to `usize`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of leading keys resolved on the fast path.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn run_batch_table_uniform_aes_aarch64<K, T, F>(
        keys: &[K],
        spec_len: usize,
        m_u32: u32,
        tbl_ptr: *const T,
        val_ptr: *const N,
        dst: *mut Option<&N>,
        decode: &F,
    ) -> usize
    where
        K: AsRef<[u8]>,
        T: Copy,
        F: Fn(T) -> usize,
    {
        let len: usize = keys.len();
        let tail_off: usize = spec_len - 16;
        unsafe {
            let ik0: &[u8] = keys.get_unchecked(0).as_ref();
            let ik1: &[u8] = keys.get_unchecked(1).as_ref();
            let ik2: &[u8] = keys.get_unchecked(2).as_ref();
            let ik3: &[u8] = keys.get_unchecked(3).as_ref();
            let ik4: &[u8] = keys.get_unchecked(4).as_ref();
            let ik5: &[u8] = keys.get_unchecked(5).as_ref();
            let ik6: &[u8] = keys.get_unchecked(6).as_ref();
            let ik7: &[u8] = keys.get_unchecked(7).as_ref();
            if (((ik0.len() ^ spec_len)
                | (ik1.len() ^ spec_len)
                | (ik2.len() ^ spec_len)
                | (ik3.len() ^ spec_len))
                | ((ik4.len() ^ spec_len)
                    | (ik5.len() ^ spec_len)
                    | (ik6.len() ^ spec_len)
                    | (ik7.len() ^ spec_len)))
                != 0
            {
                return 0;
            }
            let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
            let rk0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
                key0,
                vsetq_lane_u64(0, vdupq_n_u64(spec_len as u64), 1),
            ));
            let m_v2: uint32x4_t = vdupq_n_u32(m_u32);
            let (mut q0_lo, mut q0_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                [ik0.as_ptr(), ik1.as_ptr(), ik2.as_ptr(), ik3.as_ptr()],
                tail_off,
                rk0,
                key1,
                m_v2,
            );
            let (mut q1_lo, mut q1_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                [ik4.as_ptr(), ik5.as_ptr(), ik6.as_ptr(), ik7.as_ptr()],
                tail_off,
                rk0,
                key1,
                m_v2,
            );
            let mut i: usize = 0;
            while i + 16 <= len {
                let k0: &[u8] = keys.get_unchecked(i + 8).as_ref();
                let k1: &[u8] = keys.get_unchecked(i + 9).as_ref();
                let k2: &[u8] = keys.get_unchecked(i + 10).as_ref();
                let k3: &[u8] = keys.get_unchecked(i + 11).as_ref();
                let k4: &[u8] = keys.get_unchecked(i + 12).as_ref();
                let k5: &[u8] = keys.get_unchecked(i + 13).as_ref();
                let k6: &[u8] = keys.get_unchecked(i + 14).as_ref();
                let k7: &[u8] = keys.get_unchecked(i + 15).as_ref();
                if (((k0.len() ^ spec_len)
                    | (k1.len() ^ spec_len)
                    | (k2.len() ^ spec_len)
                    | (k3.len() ^ spec_len))
                    | ((k4.len() ^ spec_len)
                        | (k5.len() ^ spec_len)
                        | (k6.len() ^ spec_len)
                        | (k7.len() ^ spec_len)))
                    != 0
                {
                    break;
                }
                let n0: usize = decode(*tbl_ptr.add((q0_lo & 0xFFFF_FFFF) as usize));
                let n1: usize = decode(*tbl_ptr.add((q0_lo >> 32) as usize));
                let n2: usize = decode(*tbl_ptr.add((q0_hi & 0xFFFF_FFFF) as usize));
                let n3: usize = decode(*tbl_ptr.add((q0_hi >> 32) as usize));
                let (nq0_lo, nq0_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                    [k0.as_ptr(), k1.as_ptr(), k2.as_ptr(), k3.as_ptr()],
                    tail_off,
                    rk0,
                    key1,
                    m_v2,
                );
                dst.add(i).write(Some(&*val_ptr.add(n0)));
                dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
                dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
                dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
                q0_lo = nq0_lo;
                q0_hi = nq0_hi;
                let n4: usize = decode(*tbl_ptr.add((q1_lo & 0xFFFF_FFFF) as usize));
                let n5: usize = decode(*tbl_ptr.add((q1_lo >> 32) as usize));
                let n6: usize = decode(*tbl_ptr.add((q1_hi & 0xFFFF_FFFF) as usize));
                let n7: usize = decode(*tbl_ptr.add((q1_hi >> 32) as usize));
                let (nq1_lo, nq1_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                    [k4.as_ptr(), k5.as_ptr(), k6.as_ptr(), k7.as_ptr()],
                    tail_off,
                    rk0,
                    key1,
                    m_v2,
                );
                dst.add(i + 4).write(Some(&*val_ptr.add(n4)));
                dst.add(i + 5).write(Some(&*val_ptr.add(n5)));
                dst.add(i + 6).write(Some(&*val_ptr.add(n6)));
                dst.add(i + 7).write(Some(&*val_ptr.add(n7)));
                q1_lo = nq1_lo;
                q1_hi = nq1_hi;
                i += 8;
            }
            let n0: usize = decode(*tbl_ptr.add((q0_lo & 0xFFFF_FFFF) as usize));
            let n1: usize = decode(*tbl_ptr.add((q0_lo >> 32) as usize));
            let n2: usize = decode(*tbl_ptr.add((q0_hi & 0xFFFF_FFFF) as usize));
            let n3: usize = decode(*tbl_ptr.add((q0_hi >> 32) as usize));
            let n4: usize = decode(*tbl_ptr.add((q1_lo & 0xFFFF_FFFF) as usize));
            let n5: usize = decode(*tbl_ptr.add((q1_lo >> 32) as usize));
            let n6: usize = decode(*tbl_ptr.add((q1_hi & 0xFFFF_FFFF) as usize));
            let n7: usize = decode(*tbl_ptr.add((q1_hi >> 32) as usize));
            dst.add(i).write(Some(&*val_ptr.add(n0)));
            dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
            dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
            dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
            dst.add(i + 4).write(Some(&*val_ptr.add(n4)));
            dst.add(i + 5).write(Some(&*val_ptr.add(n5)));
            dst.add(i + 6).write(Some(&*val_ptr.add(n6)));
            dst.add(i + 7).write(Some(&*val_ptr.add(n7)));
            i + 8
        }
    }

    /// Runs the hot 16-way software-pipelined ARMv8 `aes` + NEON `vmull_u32` Maglev direct-table loop over a uniform-stride `17..=32`-byte flat buffer.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first key byte in the contiguous flat buffer.
    /// - `[usize; 2]` - Uniform key byte stride (`17..=32`) and total key count (`>= 16`).
    /// - `u32` - Prime lookup table size `M`.
    /// - `*const T` - Base pointer to the compact Maglev lookup table.
    /// - `*const N` - Base pointer to the backend node slice.
    /// - `*mut Option<&N>` - Destination buffer pointer.
    /// - `&F` - Decoder converting table element `T` to `usize`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of leading keys resolved on the fast path.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn run_flat_batch_table_uniform_aes_aarch64<T, F>(
        base_kp: *const u8,
        stride_len: [usize; 2],
        m_u32: u32,
        tbl_ptr: *const T,
        val_ptr: *const N,
        dst: *mut Option<&N>,
        decode: &F,
    ) -> usize
    where
        T: Copy,
        F: Fn(T) -> usize,
    {
        let stride: usize = stride_len[0];
        let len: usize = stride_len[1];
        let tail_off: usize = stride - 16;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        unsafe {
            let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
            let rk0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
                key0,
                vsetq_lane_u64(0, vdupq_n_u64(stride as u64), 1),
            ));
            let m_v2: uint32x4_t = vdupq_n_u32(m_u32);
            let p0: *const u8 = base_kp;
            let q0: *const u8 = base_kp.add(stride4);
            let (mut s0_lo, mut s0_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                [p0, p0.add(stride), p0.add(stride2), p0.add(stride3)],
                tail_off,
                rk0,
                key1,
                m_v2,
            );
            let (mut s1_lo, mut s1_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                [q0, q0.add(stride), q0.add(stride2), q0.add(stride3)],
                tail_off,
                rk0,
                key1,
                m_v2,
            );
            let mut cur_p: *const u8 = q0.add(stride4);
            let mut i: usize = 0;
            if len >= 32 {
                let r0: *const u8 = cur_p;
                let t0: *const u8 = cur_p.add(stride4);
                let (mut s2_lo, mut s2_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                    [r0, r0.add(stride), r0.add(stride2), r0.add(stride3)],
                    tail_off,
                    rk0,
                    key1,
                    m_v2,
                );
                let (mut s3_lo, mut s3_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                    [t0, t0.add(stride), t0.add(stride2), t0.add(stride3)],
                    tail_off,
                    rk0,
                    key1,
                    m_v2,
                );
                cur_p = t0.add(stride4);
                while i + 32 <= len {
                    let b0: *const u8 = cur_p;
                    let b1: *const u8 = b0.add(stride4);
                    let b2: *const u8 = b1.add(stride4);
                    let b3: *const u8 = b2.add(stride4);
                    cur_p = b3.add(stride4);
                    let n0: usize = decode(*tbl_ptr.add((s0_lo & 0xFFFF_FFFF) as usize));
                    let n1: usize = decode(*tbl_ptr.add((s0_lo >> 32) as usize));
                    let n2: usize = decode(*tbl_ptr.add((s0_hi & 0xFFFF_FFFF) as usize));
                    let n3: usize = decode(*tbl_ptr.add((s0_hi >> 32) as usize));
                    let (ns0_lo, ns0_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                        [b0, b0.add(stride), b0.add(stride2), b0.add(stride3)],
                        tail_off,
                        rk0,
                        key1,
                        m_v2,
                    );
                    dst.add(i).write(Some(&*val_ptr.add(n0)));
                    dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
                    dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
                    dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
                    s0_lo = ns0_lo;
                    s0_hi = ns0_hi;
                    let n4: usize = decode(*tbl_ptr.add((s1_lo & 0xFFFF_FFFF) as usize));
                    let n5: usize = decode(*tbl_ptr.add((s1_lo >> 32) as usize));
                    let n6: usize = decode(*tbl_ptr.add((s1_hi & 0xFFFF_FFFF) as usize));
                    let n7: usize = decode(*tbl_ptr.add((s1_hi >> 32) as usize));
                    let (ns1_lo, ns1_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                        [b1, b1.add(stride), b1.add(stride2), b1.add(stride3)],
                        tail_off,
                        rk0,
                        key1,
                        m_v2,
                    );
                    dst.add(i + 4).write(Some(&*val_ptr.add(n4)));
                    dst.add(i + 5).write(Some(&*val_ptr.add(n5)));
                    dst.add(i + 6).write(Some(&*val_ptr.add(n6)));
                    dst.add(i + 7).write(Some(&*val_ptr.add(n7)));
                    s1_lo = ns1_lo;
                    s1_hi = ns1_hi;
                    let n8: usize = decode(*tbl_ptr.add((s2_lo & 0xFFFF_FFFF) as usize));
                    let n9: usize = decode(*tbl_ptr.add((s2_lo >> 32) as usize));
                    let n10: usize = decode(*tbl_ptr.add((s2_hi & 0xFFFF_FFFF) as usize));
                    let n11: usize = decode(*tbl_ptr.add((s2_hi >> 32) as usize));
                    let (ns2_lo, ns2_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                        [b2, b2.add(stride), b2.add(stride2), b2.add(stride3)],
                        tail_off,
                        rk0,
                        key1,
                        m_v2,
                    );
                    dst.add(i + 8).write(Some(&*val_ptr.add(n8)));
                    dst.add(i + 9).write(Some(&*val_ptr.add(n9)));
                    dst.add(i + 10).write(Some(&*val_ptr.add(n10)));
                    dst.add(i + 11).write(Some(&*val_ptr.add(n11)));
                    s2_lo = ns2_lo;
                    s2_hi = ns2_hi;
                    let n12: usize = decode(*tbl_ptr.add((s3_lo & 0xFFFF_FFFF) as usize));
                    let n13: usize = decode(*tbl_ptr.add((s3_lo >> 32) as usize));
                    let n14: usize = decode(*tbl_ptr.add((s3_hi & 0xFFFF_FFFF) as usize));
                    let n15: usize = decode(*tbl_ptr.add((s3_hi >> 32) as usize));
                    let (ns3_lo, ns3_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                        [b3, b3.add(stride), b3.add(stride2), b3.add(stride3)],
                        tail_off,
                        rk0,
                        key1,
                        m_v2,
                    );
                    dst.add(i + 12).write(Some(&*val_ptr.add(n12)));
                    dst.add(i + 13).write(Some(&*val_ptr.add(n13)));
                    dst.add(i + 14).write(Some(&*val_ptr.add(n14)));
                    dst.add(i + 15).write(Some(&*val_ptr.add(n15)));
                    s3_lo = ns3_lo;
                    s3_hi = ns3_hi;
                    i += 16;
                }
                dst.add(i).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s0_lo & 0xFFFF_FFFF) as usize))),
                ));
                dst.add(i + 1).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s0_lo >> 32) as usize))),
                ));
                dst.add(i + 2).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s0_hi & 0xFFFF_FFFF) as usize))),
                ));
                dst.add(i + 3).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s0_hi >> 32) as usize))),
                ));
                dst.add(i + 4).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s1_lo & 0xFFFF_FFFF) as usize))),
                ));
                dst.add(i + 5).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s1_lo >> 32) as usize))),
                ));
                dst.add(i + 6).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s1_hi & 0xFFFF_FFFF) as usize))),
                ));
                dst.add(i + 7).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s1_hi >> 32) as usize))),
                ));
                dst.add(i + 8).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s2_lo & 0xFFFF_FFFF) as usize))),
                ));
                dst.add(i + 9).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s2_lo >> 32) as usize))),
                ));
                dst.add(i + 10).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s2_hi & 0xFFFF_FFFF) as usize))),
                ));
                dst.add(i + 11).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s2_hi >> 32) as usize))),
                ));
                dst.add(i + 12).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s3_lo & 0xFFFF_FFFF) as usize))),
                ));
                dst.add(i + 13).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s3_lo >> 32) as usize))),
                ));
                dst.add(i + 14).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s3_hi & 0xFFFF_FFFF) as usize))),
                ));
                dst.add(i + 15).write(Some(
                    &*val_ptr.add(decode(*tbl_ptr.add((s3_hi >> 32) as usize))),
                ));
                return i + 16;
            }
            while i + 16 <= len {
                let b0: *const u8 = cur_p;
                let b1: *const u8 = b0.add(stride4);
                cur_p = b1.add(stride4);
                let n0: usize = decode(*tbl_ptr.add((s0_lo & 0xFFFF_FFFF) as usize));
                let n1: usize = decode(*tbl_ptr.add((s0_lo >> 32) as usize));
                let n2: usize = decode(*tbl_ptr.add((s0_hi & 0xFFFF_FFFF) as usize));
                let n3: usize = decode(*tbl_ptr.add((s0_hi >> 32) as usize));
                let (ns0_lo, ns0_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                    [b0, b0.add(stride), b0.add(stride2), b0.add(stride3)],
                    tail_off,
                    rk0,
                    key1,
                    m_v2,
                );
                dst.add(i).write(Some(&*val_ptr.add(n0)));
                dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
                dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
                dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
                s0_lo = ns0_lo;
                s0_hi = ns0_hi;
                let n4: usize = decode(*tbl_ptr.add((s1_lo & 0xFFFF_FFFF) as usize));
                let n5: usize = decode(*tbl_ptr.add((s1_lo >> 32) as usize));
                let n6: usize = decode(*tbl_ptr.add((s1_hi & 0xFFFF_FFFF) as usize));
                let n7: usize = decode(*tbl_ptr.add((s1_hi >> 32) as usize));
                let (ns1_lo, ns1_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                    [b1, b1.add(stride), b1.add(stride2), b1.add(stride3)],
                    tail_off,
                    rk0,
                    key1,
                    m_v2,
                );
                dst.add(i + 4).write(Some(&*val_ptr.add(n4)));
                dst.add(i + 5).write(Some(&*val_ptr.add(n5)));
                dst.add(i + 6).write(Some(&*val_ptr.add(n6)));
                dst.add(i + 7).write(Some(&*val_ptr.add(n7)));
                s1_lo = ns1_lo;
                s1_hi = ns1_hi;
                i += 8;
            }
            dst.add(i).write(Some(
                &*val_ptr.add(decode(*tbl_ptr.add((s0_lo & 0xFFFF_FFFF) as usize))),
            ));
            dst.add(i + 1).write(Some(
                &*val_ptr.add(decode(*tbl_ptr.add((s0_lo >> 32) as usize))),
            ));
            dst.add(i + 2).write(Some(
                &*val_ptr.add(decode(*tbl_ptr.add((s0_hi & 0xFFFF_FFFF) as usize))),
            ));
            dst.add(i + 3).write(Some(
                &*val_ptr.add(decode(*tbl_ptr.add((s0_hi >> 32) as usize))),
            ));
            dst.add(i + 4).write(Some(
                &*val_ptr.add(decode(*tbl_ptr.add((s1_lo & 0xFFFF_FFFF) as usize))),
            ));
            dst.add(i + 5).write(Some(
                &*val_ptr.add(decode(*tbl_ptr.add((s1_lo >> 32) as usize))),
            ));
            dst.add(i + 6).write(Some(
                &*val_ptr.add(decode(*tbl_ptr.add((s1_hi & 0xFFFF_FFFF) as usize))),
            ));
            dst.add(i + 7).write(Some(
                &*val_ptr.add(decode(*tbl_ptr.add((s1_hi >> 32) as usize))),
            ));
            i + 8
        }
    }

    /// Resolves a batch of keys against a typed Maglev lookup table using 8-way software-pipelined lookup and 16-ahead prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[K]` - Input keys.
    /// - `usize` - Prime lookup table size `M`.
    /// - `&[T]` - Compact Maglev lookup table.
    /// - `&'a [N]` - Contiguous backend node slice.
    /// - `&mut Vec<Option<&'a N>>` - Destination buffer with reserved capacity.
    /// - `F` - Conversion function mapping `T` table entries to `usize` node indices.
    #[inline(always)]
    fn run_batch_table<'a, K, T, F>(
        keys: &[K],
        table_size: usize,
        table: &[T],
        values: &'a [N],
        out: &mut Vec<Option<&'a N>>,
        decode: F,
    ) where
        K: AsRef<[u8]>,
        T: Copy,
        F: Fn(T) -> usize,
    {
        let len: usize = keys.len();
        let m_u64: u64 = table_size as u64;
        let tbl_ptr: *const T = table.as_ptr();
        let val_ptr: *const N = values.as_ptr();
        let dst: *mut Option<&'a N> = out.as_mut_ptr();
        if size_of_val(table) <= MAGLEV_DIRECT_MAX_BYTES {
            let mut i: usize = 0;
            let spec_len: usize = unsafe { keys.get_unchecked(0) }.as_ref().len();
            if len >= 16 && spec_len.wrapping_sub(17) < 16 {
                #[cfg(target_arch = "aarch64")]
                #[cfg(any(target_feature = "aes", target_os = "macos"))]
                {
                    i = unsafe {
                        Self::run_batch_table_uniform_aes_aarch64(
                            keys,
                            spec_len,
                            table_size as u32,
                            tbl_ptr,
                            val_ptr,
                            dst,
                            &decode,
                        )
                    };
                }
                #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
                {
                    let ik0: &[u8] = unsafe { keys.get_unchecked(0) }.as_ref();
                    let ik1: &[u8] = unsafe { keys.get_unchecked(1) }.as_ref();
                    let ik2: &[u8] = unsafe { keys.get_unchecked(2) }.as_ref();
                    let ik3: &[u8] = unsafe { keys.get_unchecked(3) }.as_ref();
                    if ((ik0.len() ^ spec_len)
                        | (ik1.len() ^ spec_len)
                        | (ik2.len() ^ spec_len)
                        | (ik3.len() ^ spec_len))
                        == 0
                    {
                        let [h0, h1, h2, h3]: [u64; 4] = unsafe {
                            Self::hash_same_len_17_32_4(
                                [ik0.as_ptr(), ik1.as_ptr(), ik2.as_ptr(), ik3.as_ptr()],
                                spec_len,
                            )
                        };
                        let mut ps0: usize =
                            (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                        let mut ps1: usize =
                            (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                        let mut ps2: usize =
                            (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                        let mut ps3: usize =
                            (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                        while i + 8 <= len {
                            let k0: &[u8] = unsafe { keys.get_unchecked(i + 4) }.as_ref();
                            let k1: &[u8] = unsafe { keys.get_unchecked(i + 5) }.as_ref();
                            let k2: &[u8] = unsafe { keys.get_unchecked(i + 6) }.as_ref();
                            let k3: &[u8] = unsafe { keys.get_unchecked(i + 7) }.as_ref();
                            if ((k0.len() ^ spec_len)
                                | (k1.len() ^ spec_len)
                                | (k2.len() ^ spec_len)
                                | (k3.len() ^ spec_len))
                                != 0
                            {
                                break;
                            }
                            unsafe {
                                let n0: usize = decode(*tbl_ptr.add(ps0));
                                let n1: usize = decode(*tbl_ptr.add(ps1));
                                let n2: usize = decode(*tbl_ptr.add(ps2));
                                let n3: usize = decode(*tbl_ptr.add(ps3));
                                dst.add(i).write(Some(&*val_ptr.add(n0)));
                                dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
                                dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
                                dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
                                let [nh0, nh1, nh2, nh3]: [u64; 4] = Self::hash_same_len_17_32_4(
                                    [k0.as_ptr(), k1.as_ptr(), k2.as_ptr(), k3.as_ptr()],
                                    spec_len,
                                );
                                ps0 = (((nh0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                                ps1 = (((nh1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                                ps2 = (((nh2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                                ps3 = (((nh3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                            }
                            i += 4;
                        }
                        unsafe {
                            let n0: usize = decode(*tbl_ptr.add(ps0));
                            let n1: usize = decode(*tbl_ptr.add(ps1));
                            let n2: usize = decode(*tbl_ptr.add(ps2));
                            let n3: usize = decode(*tbl_ptr.add(ps3));
                            dst.add(i).write(Some(&*val_ptr.add(n0)));
                            dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
                            dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
                            dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
                        }
                        i += 4;
                    }
                }
            }
            while i + 8 <= len {
                let [h0, h1, h2, h3]: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                    [
                        keys.get_unchecked(i).as_ref(),
                        keys.get_unchecked(i + 1).as_ref(),
                        keys.get_unchecked(i + 2).as_ref(),
                        keys.get_unchecked(i + 3).as_ref(),
                    ]
                });
                let [h4, h5, h6, h7]: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                    [
                        keys.get_unchecked(i + 4).as_ref(),
                        keys.get_unchecked(i + 5).as_ref(),
                        keys.get_unchecked(i + 6).as_ref(),
                        keys.get_unchecked(i + 7).as_ref(),
                    ]
                });
                let s0: usize = (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s1: usize = (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s2: usize = (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s3: usize = (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s4: usize = (((h4 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s5: usize = (((h5 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s6: usize = (((h6 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s7: usize = (((h7 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                unsafe {
                    let n0: usize = decode(*tbl_ptr.add(s0));
                    let n1: usize = decode(*tbl_ptr.add(s1));
                    let n2: usize = decode(*tbl_ptr.add(s2));
                    let n3: usize = decode(*tbl_ptr.add(s3));
                    let n4: usize = decode(*tbl_ptr.add(s4));
                    let n5: usize = decode(*tbl_ptr.add(s5));
                    let n6: usize = decode(*tbl_ptr.add(s6));
                    let n7: usize = decode(*tbl_ptr.add(s7));
                    dst.add(i).write(Some(values.get_unchecked(n0)));
                    dst.add(i + 1).write(Some(values.get_unchecked(n1)));
                    dst.add(i + 2).write(Some(values.get_unchecked(n2)));
                    dst.add(i + 3).write(Some(values.get_unchecked(n3)));
                    dst.add(i + 4).write(Some(values.get_unchecked(n4)));
                    dst.add(i + 5).write(Some(values.get_unchecked(n5)));
                    dst.add(i + 6).write(Some(values.get_unchecked(n6)));
                    dst.add(i + 7).write(Some(values.get_unchecked(n7)));
                }
                i += 8;
            }
            while i + 4 <= len {
                let [h0, h1, h2, h3]: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                    [
                        keys.get_unchecked(i).as_ref(),
                        keys.get_unchecked(i + 1).as_ref(),
                        keys.get_unchecked(i + 2).as_ref(),
                        keys.get_unchecked(i + 3).as_ref(),
                    ]
                });
                let s0: usize = (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s1: usize = (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s2: usize = (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s3: usize = (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                unsafe {
                    let n0: usize = decode(*tbl_ptr.add(s0));
                    let n1: usize = decode(*tbl_ptr.add(s1));
                    let n2: usize = decode(*tbl_ptr.add(s2));
                    let n3: usize = decode(*tbl_ptr.add(s3));
                    dst.add(i).write(Some(values.get_unchecked(n0)));
                    dst.add(i + 1).write(Some(values.get_unchecked(n1)));
                    dst.add(i + 2).write(Some(values.get_unchecked(n2)));
                    dst.add(i + 3).write(Some(values.get_unchecked(n3)));
                }
                i += 4;
            }
            while i < len {
                let h: u64 = KetamaHasher::hash_bytes(unsafe { keys.get_unchecked(i) }.as_ref());
                let slot: usize = (((h as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let node_idx: usize = decode(unsafe { *tbl_ptr.add(slot) });
                unsafe {
                    dst.add(i).write(Some(values.get_unchecked(node_idx)));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        if len < MAGLEV_BATCH_PREFETCH {
            let mut i: usize = 0;
            while i < len {
                let h: u64 = KetamaHasher::hash_bytes(unsafe { keys.get_unchecked(i) }.as_ref());
                let slot: usize = (((h as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let node_idx: usize = decode(unsafe { *tbl_ptr.add(slot) });
                unsafe {
                    dst.add(i).write(Some(values.get_unchecked(node_idx)));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let mut ring: [usize; MAGLEV_BATCH_PREFETCH] = [0usize; MAGLEV_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < MAGLEV_BATCH_PREFETCH {
            let [h0, h1, h2, h3]: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                [
                    keys.get_unchecked(init).as_ref(),
                    keys.get_unchecked(init + 1).as_ref(),
                    keys.get_unchecked(init + 2).as_ref(),
                    keys.get_unchecked(init + 3).as_ref(),
                ]
            });
            let s0: usize = (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let s1: usize = (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let s2: usize = (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let s3: usize = (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            ring[init] = s0;
            ring[init + 1] = s1;
            ring[init + 2] = s2;
            ring[init + 3] = s3;
            unsafe {
                Self::prefetch_slot(tbl_ptr.add(s0));
                Self::prefetch_slot(tbl_ptr.add(s1));
                Self::prefetch_slot(tbl_ptr.add(s2));
                Self::prefetch_slot(tbl_ptr.add(s3));
            }
            init += 4;
        }
        let main_end: usize = len - MAGLEV_BATCH_PREFETCH;
        let mut i: usize = 0;
        while i + 4 <= main_end {
            let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
            let slot0: usize = ring[r];
            let slot1: usize = ring[r + 1];
            let slot2: usize = ring[r + 2];
            let slot3: usize = ring[r + 3];
            let next: usize = i + MAGLEV_BATCH_PREFETCH;
            let [nh0, nh1, nh2, nh3]: [u64; 4] = KetamaHasher::hash_bytes_4(unsafe {
                [
                    keys.get_unchecked(next).as_ref(),
                    keys.get_unchecked(next + 1).as_ref(),
                    keys.get_unchecked(next + 2).as_ref(),
                    keys.get_unchecked(next + 3).as_ref(),
                ]
            });
            let ns0: usize = (((nh0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let ns1: usize = (((nh1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let ns2: usize = (((nh2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let ns3: usize = (((nh3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            ring[r] = ns0;
            ring[r + 1] = ns1;
            ring[r + 2] = ns2;
            ring[r + 3] = ns3;
            unsafe {
                Self::prefetch_slot(tbl_ptr.add(ns0));
                Self::prefetch_slot(tbl_ptr.add(ns1));
                Self::prefetch_slot(tbl_ptr.add(ns2));
                Self::prefetch_slot(tbl_ptr.add(ns3));
                let n0: usize = decode(*tbl_ptr.add(slot0));
                let n1: usize = decode(*tbl_ptr.add(slot1));
                let n2: usize = decode(*tbl_ptr.add(slot2));
                let n3: usize = decode(*tbl_ptr.add(slot3));
                dst.add(i).write(Some(values.get_unchecked(n0)));
                dst.add(i + 1).write(Some(values.get_unchecked(n1)));
                dst.add(i + 2).write(Some(values.get_unchecked(n2)));
                dst.add(i + 3).write(Some(values.get_unchecked(n3)));
            }
            i += 4;
        }
        while i < main_end {
            let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
            let slot: usize = ring[r];
            let nh: u64 = KetamaHasher::hash_bytes(
                unsafe { keys.get_unchecked(i + MAGLEV_BATCH_PREFETCH) }.as_ref(),
            );
            let ns: usize = (((nh as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            ring[r] = ns;
            unsafe {
                Self::prefetch_slot(tbl_ptr.add(ns));
                let node_idx: usize = decode(*tbl_ptr.add(slot));
                dst.add(i).write(Some(values.get_unchecked(node_idx)));
            }
            i += 1;
        }
        while i < len {
            let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
            let slot: usize = ring[r];
            unsafe {
                let node_idx: usize = decode(*tbl_ptr.add(slot));
                dst.add(i).write(Some(values.get_unchecked(node_idx)));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Performs O(1) batched Maglev lookups into reusable `out` with 4-ahead table prefetching.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Maglev lookup table instance.
    /// - `&[K]` - Slice of byte-key references to route.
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
        let Self {
            table_size,
            values,
            lookup,
        } = self;
        match lookup {
            MaglevTable::Empty => {
                out.resize(len, None);
            }
            MaglevTable::U8(table) => {
                out.reserve(len);
                Self::run_batch_table(keys, *table_size, table, values, out, |v: u8| {
                    usize::from(v)
                });
            }
            MaglevTable::U16(table) => {
                out.reserve(len);
                Self::run_batch_table(keys, *table_size, table, values, out, |v: u16| {
                    usize::from(v)
                });
            }
            MaglevTable::U32(table) => {
                out.reserve(len);
                Self::run_batch_table(keys, *table_size, table, values, out, |v: u32| v as usize);
            }
        }
    }

    /// Executes direct-table uniform-stride `8..=16`-byte flat-buffer Maglev lookups with 4-way pipelined WyHash.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first key byte in the contiguous buffer.
    /// - `[usize; 2]` - `[stride, len]` where `stride in 8..=16` and `len >= 8`.
    /// - `u64` - Maglev lookup table size `M`.
    /// - `*const T` - Compact lookup table pointer.
    /// - `*const N` - Backend node slice pointer.
    /// - `*mut Option<&N>` - Destination buffer pointer with capacity `>= len`.
    /// - `&F` - Index decoder converting table element `T` to `usize`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of leading keys resolved into `dst`.
    #[inline(never)]
    unsafe fn run_flat_batch_table_uniform_wyhash_8_16<T, F>(
        base_kp: *const u8,
        stride_len: [usize; 2],
        m_u64: u64,
        tbl_ptr: *const T,
        val_ptr: *const N,
        dst: *mut Option<&N>,
        decode: &F,
    ) -> usize
    where
        T: Copy,
        F: Fn(T) -> usize,
    {
        let stride: usize = stride_len[0];
        let len: usize = stride_len[1];
        let tail_off: usize = stride - 8;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let len_x: u64 = WYHASH_S0 ^ (stride as u64);
        let b_mask: u64 = WYHASH_S0 ^ WYHASH_S2;
        unsafe {
            let p0: *const u8 = base_kp;
            let p1: *const u8 = base_kp.add(stride);
            let p2: *const u8 = base_kp.add(stride2);
            let p3: *const u8 = base_kp.add(stride3);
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
            let mut ps0: usize = (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let mut ps1: usize = (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let mut ps2: usize = (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let mut ps3: usize = (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let mut cur_p: *const u8 = base_kp.add(stride4);
            let mut i: usize = 0;
            while i + 8 <= len {
                let n0: usize = decode(*tbl_ptr.add(ps0));
                let n1: usize = decode(*tbl_ptr.add(ps1));
                let n2: usize = decode(*tbl_ptr.add(ps2));
                let n3: usize = decode(*tbl_ptr.add(ps3));
                dst.add(i).write(Some(&*val_ptr.add(n0)));
                dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
                dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
                dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
                let q0: *const u8 = cur_p;
                let q1: *const u8 = cur_p.add(stride);
                let q2: *const u8 = cur_p.add(stride2);
                let q3: *const u8 = cur_p.add(stride3);
                cur_p = cur_p.add(stride4);
                let nh0: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(q0) ^ WYHASH_S1,
                        read_u64_le(q0.add(tail_off)) ^ b_mask,
                    ),
                );
                let nh1: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(q1) ^ WYHASH_S1,
                        read_u64_le(q1.add(tail_off)) ^ b_mask,
                    ),
                );
                let nh2: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(q2) ^ WYHASH_S1,
                        read_u64_le(q2.add(tail_off)) ^ b_mask,
                    ),
                );
                let nh3: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(q3) ^ WYHASH_S1,
                        read_u64_le(q3.add(tail_off)) ^ b_mask,
                    ),
                );
                ps0 = (((nh0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                ps1 = (((nh1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                ps2 = (((nh2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                ps3 = (((nh3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                i += 4;
            }
            let n0: usize = decode(*tbl_ptr.add(ps0));
            let n1: usize = decode(*tbl_ptr.add(ps1));
            let n2: usize = decode(*tbl_ptr.add(ps2));
            let n3: usize = decode(*tbl_ptr.add(ps3));
            dst.add(i).write(Some(&*val_ptr.add(n0)));
            dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
            dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
            dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
            i + 4
        }
    }

    /// Executes large-table prefetched uniform-stride `8..=16`-byte flat-buffer Maglev lookups with 4-way WyHash.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first key byte in the contiguous buffer.
    /// - `[usize; 2]` - `[stride, len]` where `stride in 8..=16` and `len >= MAGLEV_BATCH_PREFETCH`.
    /// - `u64` - Maglev lookup table size `M`.
    /// - `*const T` - Compact lookup table pointer.
    /// - `*const N` - Backend node slice pointer.
    /// - `*mut Option<&N>` - Destination buffer pointer with capacity `>= len`.
    /// - `&F` - Index decoder converting table element `T` to `usize`.
    #[inline(never)]
    unsafe fn run_flat_batch_table_prefetch_wyhash_8_16<T, F>(
        base_kp: *const u8,
        stride_len: [usize; 2],
        m_u64: u64,
        tbl_ptr: *const T,
        val_ptr: *const N,
        dst: *mut Option<&N>,
        decode: &F,
    ) where
        T: Copy,
        F: Fn(T) -> usize,
    {
        let stride: usize = stride_len[0];
        let len: usize = stride_len[1];
        let tail_off: usize = stride - 8;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let len_x: u64 = WYHASH_S0 ^ (stride as u64);
        let b_mask: u64 = WYHASH_S0 ^ WYHASH_S2;
        let mut ring: [usize; MAGLEV_BATCH_PREFETCH] = [0usize; MAGLEV_BATCH_PREFETCH];
        let mut cur_p: *const u8 = base_kp;
        unsafe {
            let mut init: usize = 0;
            while init < MAGLEV_BATCH_PREFETCH {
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
                let s0: usize = (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s1: usize = (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s2: usize = (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s3: usize = (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                ring[init] = s0;
                ring[init + 1] = s1;
                ring[init + 2] = s2;
                ring[init + 3] = s3;
                Self::prefetch_slot(tbl_ptr.add(s0));
                Self::prefetch_slot(tbl_ptr.add(s1));
                Self::prefetch_slot(tbl_ptr.add(s2));
                Self::prefetch_slot(tbl_ptr.add(s3));
                init += 4;
            }
            let main_end: usize = len - MAGLEV_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
                let slot0: usize = ring[r];
                let slot1: usize = ring[r + 1];
                let slot2: usize = ring[r + 2];
                let slot3: usize = ring[r + 3];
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
                let ns0: usize = (((nh0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let ns1: usize = (((nh1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let ns2: usize = (((nh2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let ns3: usize = (((nh3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                ring[r] = ns0;
                ring[r + 1] = ns1;
                ring[r + 2] = ns2;
                ring[r + 3] = ns3;
                Self::prefetch_slot(tbl_ptr.add(ns0));
                Self::prefetch_slot(tbl_ptr.add(ns1));
                Self::prefetch_slot(tbl_ptr.add(ns2));
                Self::prefetch_slot(tbl_ptr.add(ns3));
                dst.add(i)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot0)))));
                dst.add(i + 1)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot1)))));
                dst.add(i + 2)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot2)))));
                dst.add(i + 3)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot3)))));
                i += 4;
            }
            while i < main_end {
                let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
                let slot: usize = ring[r];
                let nh: u64 = wymix(
                    len_x,
                    wymix(
                        read_u64_le(cur_p) ^ WYHASH_S1,
                        read_u64_le(cur_p.add(tail_off)) ^ b_mask,
                    ),
                );
                cur_p = cur_p.add(stride);
                let ns: usize = (((nh as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                ring[r] = ns;
                Self::prefetch_slot(tbl_ptr.add(ns));
                dst.add(i)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot)))));
                i += 1;
            }
            while i < len {
                let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
                let slot: usize = ring[r];
                dst.add(i)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot)))));
                i += 1;
            }
        }
    }

    /// Executes large-table prefetched uniform-stride `17..=32`-byte flat-buffer Maglev lookups with 4-way ARMv8 `aes`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to the first key byte in the contiguous buffer.
    /// - `[usize; 2]` - `[stride, len]` where `stride in 17..=32` and `len >= MAGLEV_BATCH_PREFETCH`.
    /// - `u32` - Maglev lookup table size `M`.
    /// - `*const T` - Compact lookup table pointer.
    /// - `*const N` - Backend node slice pointer.
    /// - `*mut Option<&N>` - Destination buffer pointer with capacity `>= len`.
    /// - `&F` - Index decoder converting table element `T` to `usize`.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "aes", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "aes"), target_feature(enable = "aes"))]
    #[inline(never)]
    unsafe fn run_flat_batch_table_prefetch_aes_aarch64<T, F>(
        base_kp: *const u8,
        stride_len: [usize; 2],
        m_u32: u32,
        tbl_ptr: *const T,
        val_ptr: *const N,
        dst: *mut Option<&N>,
        decode: &F,
    ) where
        T: Copy,
        F: Fn(T) -> usize,
    {
        let stride: usize = stride_len[0];
        let len: usize = stride_len[1];
        let tail_off: usize = stride - 16;
        let stride2: usize = stride * 2;
        let stride3: usize = stride * 3;
        let stride4: usize = stride * 4;
        let m_u64: u64 = u64::from(m_u32);
        let mut ring: [usize; MAGLEV_BATCH_PREFETCH] = [0usize; MAGLEV_BATCH_PREFETCH];
        let mut cur_p: *const u8 = base_kp;
        unsafe {
            let key0: uint64x2_t = vld1q_u64(AES_HASH_KEY0.as_ptr().cast::<u64>());
            let key1: uint8x16_t = vld1q_u8(AES_HASH_KEY1.as_ptr());
            let rk0: uint8x16_t = vreinterpretq_u8_u64(veorq_u64(
                key0,
                vsetq_lane_u64(0, vdupq_n_u64(stride as u64), 1),
            ));
            let m_v2: uint32x4_t = vdupq_n_u32(m_u32);
            let mut init: usize = 0;
            while init < MAGLEV_BATCH_PREFETCH {
                let p0: *const u8 = cur_p;
                cur_p = cur_p.add(stride4);
                let (s_lo, s_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                    [p0, p0.add(stride), p0.add(stride2), p0.add(stride3)],
                    tail_off,
                    rk0,
                    key1,
                    m_v2,
                );
                let s0: usize = (s_lo & 0xFFFF_FFFF) as usize;
                let s1: usize = (s_lo >> 32) as usize;
                let s2: usize = (s_hi & 0xFFFF_FFFF) as usize;
                let s3: usize = (s_hi >> 32) as usize;
                ring[init] = s0;
                ring[init + 1] = s1;
                ring[init + 2] = s2;
                ring[init + 3] = s3;
                Self::prefetch_slot(tbl_ptr.add(s0));
                Self::prefetch_slot(tbl_ptr.add(s1));
                Self::prefetch_slot(tbl_ptr.add(s2));
                Self::prefetch_slot(tbl_ptr.add(s3));
                init += 4;
            }
            let main_end: usize = len - MAGLEV_BATCH_PREFETCH;
            let mut i: usize = 0;
            while i + 4 <= main_end {
                let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
                let slot0: usize = ring[r];
                let slot1: usize = ring[r + 1];
                let slot2: usize = ring[r + 2];
                let slot3: usize = ring[r + 3];
                let p0: *const u8 = cur_p;
                cur_p = cur_p.add(stride4);
                let (ns_lo, ns_hi): (u64, u64) = Self::hash_4_slots_aes_aarch64(
                    [p0, p0.add(stride), p0.add(stride2), p0.add(stride3)],
                    tail_off,
                    rk0,
                    key1,
                    m_v2,
                );
                let ns0: usize = (ns_lo & 0xFFFF_FFFF) as usize;
                let ns1: usize = (ns_lo >> 32) as usize;
                let ns2: usize = (ns_hi & 0xFFFF_FFFF) as usize;
                let ns3: usize = (ns_hi >> 32) as usize;
                ring[r] = ns0;
                ring[r + 1] = ns1;
                ring[r + 2] = ns2;
                ring[r + 3] = ns3;
                Self::prefetch_slot(tbl_ptr.add(ns0));
                Self::prefetch_slot(tbl_ptr.add(ns1));
                Self::prefetch_slot(tbl_ptr.add(ns2));
                Self::prefetch_slot(tbl_ptr.add(ns3));
                dst.add(i)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot0)))));
                dst.add(i + 1)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot1)))));
                dst.add(i + 2)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot2)))));
                dst.add(i + 3)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot3)))));
                i += 4;
            }
            while i < main_end {
                let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
                let slot: usize = ring[r];
                let a: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(cur_p), rk0));
                let b: uint8x16_t = vaesmcq_u8(vaeseq_u8(vld1q_u8(cur_p.add(tail_off)), key1));
                cur_p = cur_p.add(stride);
                let nh: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(vaesmcq_u8(vaeseq_u8(a, b))), 0);
                let ns: usize = (((nh as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                ring[r] = ns;
                Self::prefetch_slot(tbl_ptr.add(ns));
                dst.add(i)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot)))));
                i += 1;
            }
            while i < len {
                let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
                let slot: usize = ring[r];
                dst.add(i)
                    .write(Some(&*val_ptr.add(decode(*tbl_ptr.add(slot)))));
                i += 1;
            }
        }
    }

    /// Executes batched Maglev lookups over a contiguous CSR flat buffer `(data, offsets)` for a typed compact table `table`.
    ///
    /// # Arguments
    ///
    /// - `(&[u8], &[u32], Option<(usize, usize)>)` - `(data, offsets, uniform_info)` validated flat batch input.
    /// - `usize` - Maglev lookup table size `M`.
    /// - `&[T]` - Compact lookup table slice (`u8`, `u16`, or `u32`).
    /// - `&'a [N]` - Backend node payload slice.
    /// - `&mut Vec<Option<&'a N>>` - Pre-reserved output buffer populated with `count` results.
    /// - `F` - Index decoder converting table element `T` to `usize`.
    #[inline]
    fn run_flat_batch_table<'a, T, F>(
        input: (&[u8], &[u32], Option<(usize, usize)>),
        table_size: usize,
        table: &[T],
        values: &'a [N],
        out: &mut Vec<Option<&'a N>>,
        decode: F,
    ) where
        T: Copy,
        F: Fn(T) -> usize,
    {
        let (data, offsets, uniform_info): (&[u8], &[u32], Option<(usize, usize)>) = input;
        let len: usize = offsets.len() - 1;
        let m_u64: u64 = table_size as u64;
        let tbl_ptr: *const T = table.as_ptr();
        let val_ptr: *const N = values.as_ptr();
        let dst: *mut Option<&'a N> = out.as_mut_ptr();
        let data_ptr: *const u8 = data.as_ptr();
        let off_ptr: *const u32 = offsets.as_ptr();
        if size_of_val(table) <= MAGLEV_DIRECT_MAX_BYTES {
            let mut i: usize = 0;
            if let Some((first_start, stride)) = uniform_info
                && len >= 8
                && (8..=16).contains(&stride)
            {
                let base_kp: *const u8 = unsafe { data_ptr.add(first_start) };
                i = unsafe {
                    Self::run_flat_batch_table_uniform_wyhash_8_16(
                        base_kp,
                        [stride, len],
                        m_u64,
                        tbl_ptr,
                        val_ptr,
                        dst,
                        &decode,
                    )
                };
            } else if let Some((first_start, stride)) = uniform_info
                && len >= 16
                && (17..=32).contains(&stride)
            {
                let base_kp: *const u8 = unsafe { data_ptr.add(first_start) };
                #[cfg(target_arch = "aarch64")]
                #[cfg(any(target_feature = "aes", target_os = "macos"))]
                {
                    i = unsafe {
                        Self::run_flat_batch_table_uniform_aes_aarch64(
                            base_kp,
                            [stride, len],
                            table_size as u32,
                            tbl_ptr,
                            val_ptr,
                            dst,
                            &decode,
                        )
                    };
                }
                #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                #[cfg(not(all(target_arch = "aarch64", target_feature = "aes")))]
                {
                    let stride2: usize = stride * 2;
                    let stride3: usize = stride * 3;
                    let stride4: usize = stride * 4;
                    let [h0, h1, h2, h3]: [u64; 4] = unsafe {
                        Self::hash_same_len_17_32_4(
                            [
                                base_kp,
                                base_kp.add(stride),
                                base_kp.add(stride2),
                                base_kp.add(stride3),
                            ],
                            stride,
                        )
                    };
                    let mut ps0: usize = (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                    let mut ps1: usize = (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                    let mut ps2: usize = (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                    let mut ps3: usize = (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                    let mut cur_p: *const u8 = unsafe { base_kp.add(stride4) };
                    while i + 8 <= len {
                        unsafe {
                            let n0: usize = decode(*tbl_ptr.add(ps0));
                            let n1: usize = decode(*tbl_ptr.add(ps1));
                            let n2: usize = decode(*tbl_ptr.add(ps2));
                            let n3: usize = decode(*tbl_ptr.add(ps3));
                            dst.add(i).write(Some(&*val_ptr.add(n0)));
                            dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
                            dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
                            dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
                            let [nh0, nh1, nh2, nh3]: [u64; 4] = Self::hash_same_len_17_32_4(
                                [
                                    cur_p,
                                    cur_p.add(stride),
                                    cur_p.add(stride2),
                                    cur_p.add(stride3),
                                ],
                                stride,
                            );
                            cur_p = cur_p.add(stride4);
                            ps0 = (((nh0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                            ps1 = (((nh1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                            ps2 = (((nh2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                            ps3 = (((nh3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                        }
                        i += 4;
                    }
                    unsafe {
                        let n0: usize = decode(*tbl_ptr.add(ps0));
                        let n1: usize = decode(*tbl_ptr.add(ps1));
                        let n2: usize = decode(*tbl_ptr.add(ps2));
                        let n3: usize = decode(*tbl_ptr.add(ps3));
                        dst.add(i).write(Some(&*val_ptr.add(n0)));
                        dst.add(i + 1).write(Some(&*val_ptr.add(n1)));
                        dst.add(i + 2).write(Some(&*val_ptr.add(n2)));
                        dst.add(i + 3).write(Some(&*val_ptr.add(n3)));
                    }
                    i += 4;
                }
            }
            while i + 4 <= len {
                let [h0, h1, h2, h3]: [u64; 4] = unsafe {
                    let o0: usize = *off_ptr.add(i) as usize;
                    let o1: usize = *off_ptr.add(i + 1) as usize;
                    let o2: usize = *off_ptr.add(i + 2) as usize;
                    let o3: usize = *off_ptr.add(i + 3) as usize;
                    let o4: usize = *off_ptr.add(i + 4) as usize;
                    KetamaHasher::hash_bytes_4([
                        slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                        slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                        slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                        slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                    ])
                };
                let s0: usize = (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s1: usize = (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s2: usize = (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let s3: usize = (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                unsafe {
                    dst.add(i)
                        .write(Some(values.get_unchecked(decode(*tbl_ptr.add(s0)))));
                    dst.add(i + 1)
                        .write(Some(values.get_unchecked(decode(*tbl_ptr.add(s1)))));
                    dst.add(i + 2)
                        .write(Some(values.get_unchecked(decode(*tbl_ptr.add(s2)))));
                    dst.add(i + 3)
                        .write(Some(values.get_unchecked(decode(*tbl_ptr.add(s3)))));
                }
                i += 4;
            }
            while i < len {
                let key_slice: &[u8] = unsafe {
                    let s: usize = *off_ptr.add(i) as usize;
                    let e: usize = *off_ptr.add(i + 1) as usize;
                    slice::from_raw_parts(data_ptr.add(s), e - s)
                };
                let h: u64 = KetamaHasher::hash_bytes(key_slice);
                let slot: usize = (((h as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let node_idx: usize = decode(unsafe { *tbl_ptr.add(slot) });
                unsafe {
                    dst.add(i).write(Some(values.get_unchecked(node_idx)));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        if len < MAGLEV_BATCH_PREFETCH {
            let mut i: usize = 0;
            while i < len {
                let key_slice: &[u8] = unsafe {
                    let s: usize = *off_ptr.add(i) as usize;
                    let e: usize = *off_ptr.add(i + 1) as usize;
                    slice::from_raw_parts(data_ptr.add(s), e - s)
                };
                let h: u64 = KetamaHasher::hash_bytes(key_slice);
                let slot: usize = (((h as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
                let node_idx: usize = decode(unsafe { *tbl_ptr.add(slot) });
                unsafe {
                    dst.add(i).write(Some(values.get_unchecked(node_idx)));
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        if let Some((first_start, stride)) = uniform_info {
            if (8..=16).contains(&stride) {
                unsafe {
                    Self::run_flat_batch_table_prefetch_wyhash_8_16(
                        data_ptr.add(first_start),
                        [stride, len],
                        m_u64,
                        tbl_ptr,
                        val_ptr,
                        dst,
                        &decode,
                    );
                    out.set_len(len);
                }
                return;
            }
            #[cfg(target_arch = "aarch64")]
            #[cfg(any(target_feature = "aes", target_os = "macos"))]
            if (17..=32).contains(&stride) {
                unsafe {
                    Self::run_flat_batch_table_prefetch_aes_aarch64(
                        data_ptr.add(first_start),
                        [stride, len],
                        table_size as u32,
                        tbl_ptr,
                        val_ptr,
                        dst,
                        &decode,
                    );
                    out.set_len(len);
                }
                return;
            }
        }
        let mut ring: [usize; MAGLEV_BATCH_PREFETCH] = [0usize; MAGLEV_BATCH_PREFETCH];
        let mut init: usize = 0;
        while init < MAGLEV_BATCH_PREFETCH {
            let [h0, h1, h2, h3]: [u64; 4] = unsafe {
                let o0: usize = *off_ptr.add(init) as usize;
                let o1: usize = *off_ptr.add(init + 1) as usize;
                let o2: usize = *off_ptr.add(init + 2) as usize;
                let o3: usize = *off_ptr.add(init + 3) as usize;
                let o4: usize = *off_ptr.add(init + 4) as usize;
                KetamaHasher::hash_bytes_4([
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                ])
            };
            let s0: usize = (((h0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let s1: usize = (((h1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let s2: usize = (((h2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let s3: usize = (((h3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            ring[init] = s0;
            ring[init + 1] = s1;
            ring[init + 2] = s2;
            ring[init + 3] = s3;
            unsafe {
                Self::prefetch_slot(tbl_ptr.add(s0));
                Self::prefetch_slot(tbl_ptr.add(s1));
                Self::prefetch_slot(tbl_ptr.add(s2));
                Self::prefetch_slot(tbl_ptr.add(s3));
            }
            init += 4;
        }
        let main_end: usize = len - MAGLEV_BATCH_PREFETCH;
        let mut i: usize = 0;
        while i + 4 <= main_end {
            let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
            let slot0: usize = ring[r];
            let slot1: usize = ring[r + 1];
            let slot2: usize = ring[r + 2];
            let slot3: usize = ring[r + 3];
            let next: usize = i + MAGLEV_BATCH_PREFETCH;
            let [nh0, nh1, nh2, nh3]: [u64; 4] = unsafe {
                let o0: usize = *off_ptr.add(next) as usize;
                let o1: usize = *off_ptr.add(next + 1) as usize;
                let o2: usize = *off_ptr.add(next + 2) as usize;
                let o3: usize = *off_ptr.add(next + 3) as usize;
                let o4: usize = *off_ptr.add(next + 4) as usize;
                KetamaHasher::hash_bytes_4([
                    slice::from_raw_parts(data_ptr.add(o0), o1 - o0),
                    slice::from_raw_parts(data_ptr.add(o1), o2 - o1),
                    slice::from_raw_parts(data_ptr.add(o2), o3 - o2),
                    slice::from_raw_parts(data_ptr.add(o3), o4 - o3),
                ])
            };
            let ns0: usize = (((nh0 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let ns1: usize = (((nh1 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let ns2: usize = (((nh2 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            let ns3: usize = (((nh3 as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            ring[r] = ns0;
            ring[r + 1] = ns1;
            ring[r + 2] = ns2;
            ring[r + 3] = ns3;
            unsafe {
                Self::prefetch_slot(tbl_ptr.add(ns0));
                Self::prefetch_slot(tbl_ptr.add(ns1));
                Self::prefetch_slot(tbl_ptr.add(ns2));
                Self::prefetch_slot(tbl_ptr.add(ns3));
                dst.add(i)
                    .write(Some(values.get_unchecked(decode(*tbl_ptr.add(slot0)))));
                dst.add(i + 1)
                    .write(Some(values.get_unchecked(decode(*tbl_ptr.add(slot1)))));
                dst.add(i + 2)
                    .write(Some(values.get_unchecked(decode(*tbl_ptr.add(slot2)))));
                dst.add(i + 3)
                    .write(Some(values.get_unchecked(decode(*tbl_ptr.add(slot3)))));
            }
            i += 4;
        }
        while i < main_end {
            let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
            let slot: usize = ring[r];
            let next: usize = i + MAGLEV_BATCH_PREFETCH;
            let key_slice: &[u8] = unsafe {
                let s: usize = *off_ptr.add(next) as usize;
                let e: usize = *off_ptr.add(next + 1) as usize;
                slice::from_raw_parts(data_ptr.add(s), e - s)
            };
            let nh: u64 = KetamaHasher::hash_bytes(key_slice);
            let ns: usize = (((nh as u32 as u64).wrapping_mul(m_u64)) >> 32) as usize;
            ring[r] = ns;
            unsafe {
                Self::prefetch_slot(tbl_ptr.add(ns));
                let node_idx: usize = decode(*tbl_ptr.add(slot));
                dst.add(i).write(Some(values.get_unchecked(node_idx)));
            }
            i += 1;
        }
        while i < len {
            let r: usize = i & (MAGLEV_BATCH_PREFETCH - 1);
            let slot: usize = ring[r];
            unsafe {
                let node_idx: usize = decode(*tbl_ptr.add(slot));
                dst.add(i).write(Some(values.get_unchecked(node_idx)));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Performs O(1) batched Maglev lookups over a contiguous CSR flat buffer into reusable `out` without scattered `&[u8]` pointer chasing.
    ///
    /// # Arguments
    ///
    /// - `&'a self` - Maglev lookup table instance.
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
        let Self {
            table_size,
            values,
            lookup,
        } = self;
        match lookup {
            MaglevTable::Empty => {
                out.resize(len, None);
            }
            MaglevTable::U8(table) => {
                out.reserve(len);
                Self::run_flat_batch_table(
                    (data, offsets, uniform_info),
                    *table_size,
                    table,
                    values,
                    out,
                    |v: u8| usize::from(v),
                );
            }
            MaglevTable::U16(table) => {
                out.reserve(len);
                Self::run_flat_batch_table(
                    (data, offsets, uniform_info),
                    *table_size,
                    table,
                    values,
                    out,
                    |v: u16| usize::from(v),
                );
            }
            MaglevTable::U32(table) => {
                out.reserve(len);
                Self::run_flat_batch_table(
                    (data, offsets, uniform_info),
                    *table_size,
                    table,
                    values,
                    out,
                    |v: u32| v as usize,
                );
            }
        }
    }

    /// Performs O(1) batched Maglev lookups over a contiguous CSR flat buffer without scattered `&[u8]` pointer chasing.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Contiguous backing byte buffer containing all keys.
    /// - `&[u32]` - Monotonic byte offsets into `data` (`offsets.len() == count + 1`).
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&N>>` - Selected backend nodes aligned with the encoded keys.
    #[inline]
    pub fn get_nodes_flat_batch(&self, data: &[u8], offsets: &[u32]) -> Vec<Option<&N>> {
        let mut out: Vec<Option<&N>> = Vec::with_capacity(offsets.len().saturating_sub(1));
        self.get_nodes_flat_batch_into(data, offsets, &mut out);
        out
    }

    /// Performs O(1) batched Maglev lookups with 4-ahead table prefetching.
    ///
    /// # Arguments
    ///
    /// - `&[K]` - Slice of byte-key references to route.
    ///
    /// # Returns
    ///
    /// - `Vec<Option<&N>>` - Selected backend nodes aligned with `keys`.
    #[inline]
    pub fn get_batch<K>(&self, keys: &[K]) -> Vec<Option<&N>>
    where
        K: AsRef<[u8]>,
    {
        let mut out: Vec<Option<&N>> = Vec::with_capacity(keys.len());
        self.get_batch_into(keys, &mut out);
        out
    }

    /// Advances `cursor` by `skip` modulo `m` using guaranteed branchless arithmetic.
    ///
    /// # Arguments
    ///
    /// - `u32` - Current slot index (`< m`).
    /// - `u32` - Per-node step stride (`1..m`).
    /// - `u32` - Prime table size (`< 2^31`).
    ///
    /// # Returns
    ///
    /// - `u32` - Next slot index `(cursor + skip) % m`.
    #[inline(always)]
    fn step_mod_u32(cursor: u32, skip: u32, m: u32) -> u32 {
        let diff: u32 = cursor.wrapping_add(skip).wrapping_sub(m);
        let mask: u32 = ((diff as i32) >> 31) as u32;
        diff.wrapping_add(m & mask)
    }

    /// Computes `base^exp mod m` using binary exponentiation (used to invert strides modulo prime `m`).
    ///
    /// # Arguments
    ///
    /// - `u32` - Base value (`1..m`).
    /// - `u32` - Exponent (`m - 2` for Fermat inverse).
    /// - `u32` - Prime modulus `m`.
    ///
    /// # Returns
    ///
    /// - `u32` - Modular power in `0..m`.
    #[inline]
    fn mod_pow_u32(base: u32, mut exp: u32, m: u32) -> u32 {
        let m_u64: u64 = u64::from(m);
        let mut res: u64 = 1;
        let mut b: u64 = u64::from(base);
        while exp > 0 {
            if (exp & 1) != 0 {
                res = (res * b) % m_u64;
            }
            b = (b * b) % m_u64;
            exp >>= 1;
        }
        res as u32
    }

    /// Reduces `prod < m * m` modulo `m` via exact Barrett multiplication (`mu = floor(2^64 / m)`).
    ///
    /// # Arguments
    ///
    /// - `u64` - Product `d * inv_s` strictly less than `m * m`.
    /// - `u64` - Precomputed Barrett constant `floor(2^64 / m)`.
    /// - `u64` - Prime table size `m` as `u64`.
    /// - `u32` - Prime table size `m` as `u32`.
    ///
    /// # Returns
    ///
    /// - `u32` - Exact remainder `prod % m`.
    #[inline(always)]
    fn barrett_mod_u32(prod: u64, mu: u64, m_u64: u64, m_u32: u32) -> u32 {
        let q: u64 = ((u128::from(prod).wrapping_mul(u128::from(mu))) >> 64) as u64;
        let rem: u32 = prod.wrapping_sub(q.wrapping_mul(m_u64)) as u32;
        let diff: u32 = rem.wrapping_sub(m_u32);
        let mask: u32 = ((diff as i32) >> 31) as u32;
        diff.wrapping_add(m_u32 & mask)
    }

    /// Fills a compact Maglev preference table of prime size `m` using 4-way probing plus a modular-inverse end-game for the final tail slots.
    ///
    /// # Arguments
    ///
    /// - `&mut [u32]` - Mutable per-node probe cursors.
    /// - `&[[u32; 4]]` - Precomputed 1x..4x per-node probe strides modulo `m`.
    /// - `usize` - Prime lookup table size `m`.
    /// - `T` - Sentinel value indicating an unoccupied slot.
    /// - `F` - Index encoder converting node index `usize` into `T`.
    ///
    /// # Returns
    ///
    /// - `Vec<T>` - Populated lookup table of length `m`.
    #[inline(always)]
    fn fill_entries<T, F>(
        cursors: &mut [u32],
        strides: &[[u32; 4]],
        m: usize,
        empty: T,
        encode: F,
    ) -> Vec<T>
    where
        T: Copy + PartialEq,
        F: Fn(usize) -> T,
    {
        let n: usize = cursors.len();
        let m_u32: u32 = m as u32;
        let cur_ptr: *mut u32 = cursors.as_mut_ptr();
        let stride_ptr: *const [u32; 4] = strides.as_ptr();
        let mut entry: Vec<T> = vec![empty; m];
        let entry_ptr: *mut T = entry.as_mut_ptr();
        let end_k: usize = if m >= 1_024 { 256 } else { 0 };
        let direct_target: usize = m - end_k;
        let mut filled: usize = 0;
        let mut i: usize = 0;
        while filled < direct_target {
            let limit: usize = n.min(direct_target - filled);
            i = 0;
            while i < limit {
                // SAFETY: `i < limit <= n == cursors.len() == strides.len()`.
                let cur_slot: &mut u32 = unsafe { &mut *cur_ptr.add(i) };
                let [s1, s2, s3, s4]: [u32; 4] = unsafe { *stride_ptr.add(i) };
                let mut c: u32 = *cur_slot;
                let encoded: T = encode(i);
                loop {
                    let c1: u32 = Self::step_mod_u32(c, s1, m_u32);
                    // SAFETY: `c < m == entry.len()`.
                    if unsafe { *entry_ptr.add(c as usize) } == empty {
                        unsafe {
                            *entry_ptr.add(c as usize) = encoded;
                        }
                        *cur_slot = c1;
                        break;
                    }
                    let c2: u32 = Self::step_mod_u32(c, s2, m_u32);
                    if unsafe { *entry_ptr.add(c1 as usize) } == empty {
                        unsafe {
                            *entry_ptr.add(c1 as usize) = encoded;
                        }
                        *cur_slot = c2;
                        break;
                    }
                    let c3: u32 = Self::step_mod_u32(c, s3, m_u32);
                    if unsafe { *entry_ptr.add(c2 as usize) } == empty {
                        unsafe {
                            *entry_ptr.add(c2 as usize) = encoded;
                        }
                        *cur_slot = c3;
                        break;
                    }
                    let c4: u32 = Self::step_mod_u32(c, s4, m_u32);
                    if unsafe { *entry_ptr.add(c3 as usize) } == empty {
                        unsafe {
                            *entry_ptr.add(c3 as usize) = encoded;
                        }
                        *cur_slot = c4;
                        break;
                    }
                    c = c4;
                }
                i += 1;
            }
            filled += limit;
        }
        if i == n {
            i = 0;
        }
        if end_k > 0 {
            let m_u64: u64 = m as u64;
            let mu: u64 = ((1u128 << 64) / (m as u128)) as u64;
            let mut rem: [u32; 256] = [0u32; 256];
            let mut rem_len: usize = 0;
            let mut pos: usize = 0;
            while rem_len < end_k {
                // SAFETY: Exactly `end_k` slots remain `empty` in `entry[0..m]`, so `pos < m` holds until `rem_len == end_k`.
                if unsafe { *entry_ptr.add(pos) } == empty {
                    rem[rem_len] = pos as u32;
                    rem_len += 1;
                }
                pos += 1;
            }
            let mut inv_strides: Vec<u32> = vec![0u32; n];
            let inv_ptr: *mut u32 = inv_strides.as_mut_ptr();
            let rem_ptr: *mut u32 = rem.as_mut_ptr();
            while rem_len > 0 {
                // SAFETY: `i < n == cursors.len() == strides.len() == inv_strides.len()`.
                let cur_slot: &mut u32 = unsafe { &mut *cur_ptr.add(i) };
                let s1: u32 = unsafe { (*stride_ptr.add(i))[0] };
                let mut inv_s: u32 = unsafe { *inv_ptr.add(i) };
                if inv_s == 0 {
                    inv_s = Self::mod_pow_u32(s1, m_u32 - 2, m_u32);
                    // SAFETY: `i < n == inv_strides.len()`.
                    unsafe {
                        *inv_ptr.add(i) = inv_s;
                    }
                }
                let inv_u64: u64 = u64::from(inv_s);
                let c: u32 = *cur_slot;
                let mut best_idx: usize = 0;
                let mut best_t: u32 = u32::MAX;
                let mut r: usize = 0;
                while r + 4 <= rem_len {
                    // SAFETY: `r + 4 <= rem_len <= 384`.
                    let e0: u32 = unsafe { *rem_ptr.add(r) };
                    let e1: u32 = unsafe { *rem_ptr.add(r + 1) };
                    let e2: u32 = unsafe { *rem_ptr.add(r + 2) };
                    let e3: u32 = unsafe { *rem_ptr.add(r + 3) };
                    let d0: u32 = if e0 >= c { e0 - c } else { e0 + m_u32 - c };
                    let d1: u32 = if e1 >= c { e1 - c } else { e1 + m_u32 - c };
                    let d2: u32 = if e2 >= c { e2 - c } else { e2 + m_u32 - c };
                    let d3: u32 = if e3 >= c { e3 - c } else { e3 + m_u32 - c };
                    let t0: u32 = Self::barrett_mod_u32(u64::from(d0) * inv_u64, mu, m_u64, m_u32);
                    let t1: u32 = Self::barrett_mod_u32(u64::from(d1) * inv_u64, mu, m_u64, m_u32);
                    let t2: u32 = Self::barrett_mod_u32(u64::from(d2) * inv_u64, mu, m_u64, m_u32);
                    let t3: u32 = Self::barrett_mod_u32(u64::from(d3) * inv_u64, mu, m_u64, m_u32);
                    if t0 < best_t {
                        best_t = t0;
                        best_idx = r;
                    }
                    if t1 < best_t {
                        best_t = t1;
                        best_idx = r + 1;
                    }
                    if t2 < best_t {
                        best_t = t2;
                        best_idx = r + 2;
                    }
                    if t3 < best_t {
                        best_t = t3;
                        best_idx = r + 3;
                    }
                    r += 4;
                }
                while r < rem_len {
                    // SAFETY: `r < rem_len <= 384`.
                    let e: u32 = unsafe { *rem_ptr.add(r) };
                    let d: u32 = if e >= c { e - c } else { e + m_u32 - c };
                    let t: u32 = Self::barrett_mod_u32(u64::from(d) * inv_u64, mu, m_u64, m_u32);
                    if t < best_t {
                        best_t = t;
                        best_idx = r;
                    }
                    r += 1;
                }
                // SAFETY: `best_idx < rem_len <= 384` and `best_e < m == entry.len()`.
                let best_e: u32 = unsafe { *rem_ptr.add(best_idx) };
                unsafe {
                    *entry_ptr.add(best_e as usize) = encode(i);
                    rem_len -= 1;
                    *rem_ptr.add(best_idx) = *rem_ptr.add(rem_len);
                }
                *cur_slot = Self::step_mod_u32(best_e, s1, m_u32);
                i += 1;
                if i == n {
                    i = 0;
                }
            }
        }
        entry
    }

    /// Populates the compact Maglev preference table of prime size `m` using 4-way probing plus a modular-inverse end-game.
    ///
    /// # Arguments
    ///
    /// - `&[(String, N)]` - Backend nodes.
    /// - `usize` - Prime table size `m`.
    ///
    /// # Returns
    ///
    /// - `MaglevTable` - Compact populated lookup table of length `m`.
    fn populate(nodes: &[(String, N)], m: usize) -> MaglevTable {
        let n: usize = nodes.len();
        if n == 0 {
            return MaglevTable::Empty;
        }
        let m_u32: u32 = m as u32;
        let mut cursors: Vec<u32> = Vec::with_capacity(n);
        let mut strides: Vec<[u32; 4]> = Vec::with_capacity(n);
        for (name, _) in nodes {
            let bytes: &[u8] = name.as_bytes();
            let offset: u32 =
                ((KetamaHasher::hash_bytes_seeded(bytes, MAGLEV_SEED_OFFSET) as usize) % m) as u32;
            let s1: u32 = ((KetamaHasher::hash_bytes_seeded(bytes, MAGLEV_SEED_SKIP) as usize)
                % (m - 1)
                + 1) as u32;
            let s2: u32 = Self::step_mod_u32(s1, s1, m_u32);
            let s3: u32 = Self::step_mod_u32(s2, s1, m_u32);
            let s4: u32 = Self::step_mod_u32(s3, s1, m_u32);
            cursors.push(offset);
            strides.push([s1, s2, s3, s4]);
        }
        if n < usize::from(u8::MAX) {
            return MaglevTable::U8(Self::fill_entries(
                &mut cursors,
                &strides,
                m,
                u8::MAX,
                |i: usize| i as u8,
            ));
        }
        if n <= 256 {
            let tmp: Vec<u16> =
                Self::fill_entries(&mut cursors, &strides, m, u16::MAX, |i: usize| i as u16);
            return MaglevTable::U8(tmp.into_iter().map(|v: u16| v as u8).collect());
        }
        if n < usize::from(u16::MAX) {
            return MaglevTable::U16(Self::fill_entries(
                &mut cursors,
                &strides,
                m,
                u16::MAX,
                |i: usize| i as u16,
            ));
        }
        MaglevTable::U32(Self::fill_entries(
            &mut cursors,
            &strides,
            m,
            u32::MAX,
            |i: usize| i as u32,
        ))
    }
}
