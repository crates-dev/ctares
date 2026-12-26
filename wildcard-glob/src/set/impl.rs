use super::*;

/// 8-byte folded WyHash implementation for [`FastHasher`].
impl Hasher for FastHasher {
    /// Returns the accumulated 64-bit hash digest.
    ///
    /// # Returns
    ///
    /// - `u64` - Finalized hash value.
    #[inline(always)]
    fn finish(&self) -> u64 {
        let Self { state } = self;
        *state
    }

    /// Incorporates a single byte (`0xff` delimiter from `str::hash`) at zero multiply cost.
    ///
    /// # Arguments
    ///
    /// - `u8` - Trailing delimiter byte.
    #[inline(always)]
    fn write_u8(&mut self, i: u8) {
        let Self { state } = self;
        *state ^= u64::from(i);
    }

    /// Mixes a byte slice into the WyHash state in 8-byte unaligned loads.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input bytes to hash.
    #[inline(always)]
    fn write(&mut self, bytes: &[u8]) {
        let Self { state } = self;
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        let (a, b): (u64, u64) = if len >= 8 {
            let mut st: u64 = *state;
            let mut off: usize = 0;
            while off + 16 < len {
                let w0: u64 = u64::from_le(unsafe { ptr.add(off).cast::<u64>().read_unaligned() });
                let w1: u64 =
                    u64::from_le(unsafe { ptr.add(off + 8).cast::<u64>().read_unaligned() });
                let p: u128 =
                    ((w0 ^ 0xe703_7ed1_a0b4_28db) as u128).wrapping_mul((w1 ^ st) as u128);
                st = (p as u64) ^ ((p >> 64) as u64);
                off += 16;
            }
            *state = st;
            let lo: u64 = u64::from_le(unsafe {
                ptr.add(len.saturating_sub(16))
                    .cast::<u64>()
                    .read_unaligned()
            });
            let hi: u64 = u64::from_le(unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned() });
            (lo, hi)
        } else if len >= 4 {
            let lo: u64 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64;
            let hi: u64 =
                u32::from_le(unsafe { ptr.add(len - 4).cast::<u32>().read_unaligned() }) as u64;
            (lo, hi)
        } else if len > 0 {
            let v: u64 = ((bytes[0] as u64) << 16)
                | ((bytes[len >> 1] as u64) << 8)
                | (bytes[len - 1] as u64);
            (v, 0)
        } else {
            (0, 0)
        };
        let prod: u128 = ((a ^ 0xa076_1d64_78bd_642f ^ (len as u64)) as u128)
            .wrapping_mul((b ^ *state ^ 0x8ebc_6af0_9c88_c6e3) as u128);
        *state = (prod as u64) ^ ((prod >> 64) as u64);
    }
}

/// Constructs [`FastHasher`] instances for [`HashSet`] exact-literal lookups.
impl BuildHasher for FastBuildHasher {
    type Hasher = FastHasher;

    /// Returns a fresh [`FastHasher`] initialized to `FNV_OFFSET_BASIS`.
    ///
    /// # Returns
    ///
    /// - `Self::Hasher` - Initialized hasher.
    #[inline(always)]
    fn build_hasher(&self) -> Self::Hasher {
        FastHasher {
            state: FNV_OFFSET_BASIS,
        }
    }
}

/// Default empty construction for [`GlobSet`].
impl Default for GlobSet {
    /// Creates an empty [`GlobSet`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty glob set.
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// Construction and lookup operations for [`GlobSet`].
impl GlobSet {
    /// Creates an empty [`GlobSet`].
    ///
    /// # Returns
    ///
    /// - `Self` - Empty glob set.
    pub fn new() -> Self {
        Self {
            exact: HashMap::with_hasher(FastBuildHasher),
            min_exact_len: usize::MAX,
            max_exact_len: 0,
            wildcard_count: 0,
            pattern_count: 0,
            branches: Vec::new(),
            first_masks: [0u64; 256],
            second_masks: [0u64; 256],
            penult_masks: [0u64; 256],
            last_masks: [0u64; 256],
            len1_mask: 0,
            empty_mask: 0,
            req_slash_mask: 0,
            teddy_mask: 0,
            teddy_count: 0,
            teddy_slots: [0u64; 8],
            teddy_lo0: [0u8; 16],
            teddy_hi0: [0u8; 16],
            teddy_lo1: [0u8; 16],
            teddy_hi1: [0u8; 16],
            extra_masks: Vec::new(),
        }
    }

    /// Selects a representative 2-byte adjacent fingerprint from a `Contains` literal, avoiding `'/'` when possible.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Non-empty literal byte slice of length `>= 2`.
    ///
    /// # Returns
    ///
    /// - `(u8, u8)` - Adjacent byte pair guaranteed to appear in every matching candidate.
    #[inline]
    fn pick_teddy_pair(lit: &[u8]) -> (u8, u8) {
        let len: usize = lit.len();
        let mid: usize = (len / 2).saturating_sub(1);
        if lit[mid] != PATH_SEP_BYTE && lit[mid + 1] != PATH_SEP_BYTE {
            return (lit[mid], lit[mid + 1]);
        }
        let mut i: usize = 0;
        while i + 1 < len {
            if lit[i] != PATH_SEP_BYTE && lit[i + 1] != PATH_SEP_BYTE {
                return (lit[i], lit[i + 1]);
            }
            i += 1;
        }
        (lit[0], lit[1])
    }

    /// Scans `bytes` in a single SIMD pass against the 8-bucket 2-byte Teddy nibble masks and prunes non-matching `Contains` bits.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes.
    /// - `u64` - Current 64-branch candidate bitmask.
    ///
    /// # Returns
    ///
    /// - `u64` - Pruned 64-branch candidate bitmask.
    #[inline(always)]
    fn apply_teddy_filter(&self, bytes: &[u8], mask: u64) -> u64 {
        let Self {
            teddy_mask,
            teddy_slots,
            teddy_lo0,
            teddy_hi0,
            teddy_lo1,
            teddy_hi1,
            ..
        } = self;
        if (mask & *teddy_mask) == 0 {
            return mask;
        }
        let len: usize = bytes.len();
        if len < 2 {
            return mask & !*teddy_mask;
        }
        let limit: usize = len - 1;
        let ptr: *const u8 = bytes.as_ptr();
        let mut hit_buckets: u8 = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if limit >= 16 {
            unsafe {
                let vlo0: uint8x16_t = vld1q_u8(teddy_lo0.as_ptr());
                let vhi0: uint8x16_t = vld1q_u8(teddy_hi0.as_ptr());
                let vlo1: uint8x16_t = vld1q_u8(teddy_lo1.as_ptr());
                let vhi1: uint8x16_t = vld1q_u8(teddy_hi1.as_ptr());
                let m0f: uint8x16_t = vdupq_n_u8(0x0F);
                let mut acc: uint8x16_t = vdupq_n_u8(0);
                let mut i: usize = 0;
                while i + 16 <= limit {
                    let v0: uint8x16_t = vld1q_u8(ptr.add(i));
                    let v1: uint8x16_t = vld1q_u8(ptr.add(i + 1));
                    let p0: uint8x16_t = vandq_u8(
                        vqtbl1q_u8(vlo0, vandq_u8(v0, m0f)),
                        vqtbl1q_u8(vhi0, vshrq_n_u8(v0, 4)),
                    );
                    let p1: uint8x16_t = vandq_u8(
                        vqtbl1q_u8(vlo1, vandq_u8(v1, m0f)),
                        vqtbl1q_u8(vhi1, vshrq_n_u8(v1, 4)),
                    );
                    acc = vorrq_u8(acc, vandq_u8(p0, p1));
                    i += 16;
                }
                if i < limit {
                    let tail: usize = limit - 16;
                    let v0: uint8x16_t = vld1q_u8(ptr.add(tail));
                    let v1: uint8x16_t = vld1q_u8(ptr.add(tail + 1));
                    let p0: uint8x16_t = vandq_u8(
                        vqtbl1q_u8(vlo0, vandq_u8(v0, m0f)),
                        vqtbl1q_u8(vhi0, vshrq_n_u8(v0, 4)),
                    );
                    let p1: uint8x16_t = vandq_u8(
                        vqtbl1q_u8(vlo1, vandq_u8(v1, m0f)),
                        vqtbl1q_u8(vhi1, vshrq_n_u8(v1, 4)),
                    );
                    acc = vorrq_u8(acc, vandq_u8(p0, p1));
                }
                let u64v: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(acc))
                    | vgetq_lane_u64::<1>(vreinterpretq_u64_u8(acc));
                let u32v: u32 = (u64v as u32) | ((u64v >> 32) as u32);
                let u16v: u16 = (u32v as u16) | ((u32v >> 16) as u16);
                hit_buckets = (u16v as u8) | ((u16v >> 8) as u8);
            }
        } else {
            let mut i: usize = 0;
            while i < limit {
                let b0: usize = unsafe { *ptr.add(i) } as usize;
                let b1: usize = unsafe { *ptr.add(i + 1) } as usize;
                hit_buckets |= (teddy_lo0[b0 & 0x0F] & teddy_hi0[b0 >> 4])
                    & (teddy_lo1[b1 & 0x0F] & teddy_hi1[b1 >> 4]);
                i += 1;
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
        if limit >= 16 {
            unsafe {
                let vlo0: __m128i = _mm_loadu_si128(teddy_lo0.as_ptr().cast::<__m128i>());
                let vhi0: __m128i = _mm_loadu_si128(teddy_hi0.as_ptr().cast::<__m128i>());
                let vlo1: __m128i = _mm_loadu_si128(teddy_lo1.as_ptr().cast::<__m128i>());
                let vhi1: __m128i = _mm_loadu_si128(teddy_hi1.as_ptr().cast::<__m128i>());
                let m0f: __m128i = _mm_set1_epi8(0x0F);
                let mut acc: __m128i = _mm_set1_epi8(0);
                let mut i: usize = 0;
                while i + 16 <= limit {
                    let v0: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                    let v1: __m128i = _mm_loadu_si128(ptr.add(i + 1).cast::<__m128i>());
                    let p0: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo0, _mm_and_si128(v0, m0f)),
                        _mm_shuffle_epi8(vhi0, _mm_and_si128(_mm_srli_epi16::<4>(v0), m0f)),
                    );
                    let p1: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo1, _mm_and_si128(v1, m0f)),
                        _mm_shuffle_epi8(vhi1, _mm_and_si128(_mm_srli_epi16::<4>(v1), m0f)),
                    );
                    acc = _mm_or_si128(acc, _mm_and_si128(p0, p1));
                    i += 16;
                }
                if i < limit {
                    let tail: usize = limit - 16;
                    let v0: __m128i = _mm_loadu_si128(ptr.add(tail).cast::<__m128i>());
                    let v1: __m128i = _mm_loadu_si128(ptr.add(tail + 1).cast::<__m128i>());
                    let p0: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo0, _mm_and_si128(v0, m0f)),
                        _mm_shuffle_epi8(vhi0, _mm_and_si128(_mm_srli_epi16::<4>(v0), m0f)),
                    );
                    let p1: __m128i = _mm_and_si128(
                        _mm_shuffle_epi8(vlo1, _mm_and_si128(v1, m0f)),
                        _mm_shuffle_epi8(vhi1, _mm_and_si128(_mm_srli_epi16::<4>(v1), m0f)),
                    );
                    acc = _mm_or_si128(acc, _mm_and_si128(p0, p1));
                }
                let mut lanes: [u8; 16] = [0u8; 16];
                _mm_storeu_si128(lanes.as_mut_ptr().cast::<__m128i>(), acc);
                let mut k: usize = 0;
                while k < 16 {
                    hit_buckets |= lanes[k];
                    k += 1;
                }
            }
        } else {
            let mut i: usize = 0;
            while i < limit {
                let b0: usize = unsafe { *ptr.add(i) } as usize;
                let b1: usize = unsafe { *ptr.add(i + 1) } as usize;
                hit_buckets |= (teddy_lo0[b0 & 0x0F] & teddy_hi0[b0 >> 4])
                    & (teddy_lo1[b1 & 0x0F] & teddy_hi1[b1 >> 4]);
                i += 1;
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
        {
            let mut i: usize = 0;
            while i < limit {
                let b0: usize = unsafe { *ptr.add(i) } as usize;
                let b1: usize = unsafe { *ptr.add(i + 1) } as usize;
                hit_buckets |= (teddy_lo0[b0 & 0x0F] & teddy_hi0[b0 >> 4])
                    & (teddy_lo1[b1 & 0x0F] & teddy_hi1[b1 >> 4]);
                i += 1;
            }
        }
        if hit_buckets == 0 {
            return mask & !*teddy_mask;
        }
        let mut allowed: u64 = 0;
        let mut rem_b: u8 = hit_buckets;
        while rem_b != 0 {
            let bucket: usize = rem_b.trailing_zeros() as usize;
            rem_b &= rem_b - 1;
            allowed |= unsafe { *teddy_slots.get_unchecked(bucket) };
        }
        (mask & !*teddy_mask) | (mask & allowed)
    }

    /// Compiles a path-aware pattern string and inserts it into the set.
    ///
    /// # Arguments
    ///
    /// - `&str` - Glob pattern string to compile and add.
    ///
    /// # Returns
    ///
    /// - `Result<(), GlobError>` - `Ok(())` on success or syntax error.
    pub fn add_str(&mut self, pattern: &str) -> Result<(), GlobError> {
        self.add_pattern(GlobPattern::compile(pattern)?);
        Ok(())
    }

    /// Compiles an iterator of path-aware glob patterns into a [`GlobSet`].
    ///
    /// # Arguments
    ///
    /// - `I` - Iterator yielding pattern string references.
    ///
    /// # Returns
    ///
    /// - `Result<Self, GlobError>` - Compiled glob set or first pattern compile error.
    pub fn compile<I, S>(patterns: I) -> Result<Self, GlobError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut set: Self = Self::new();
        for pat in patterns {
            set.add_pattern(GlobPattern::compile(pat.as_ref())?);
        }
        Ok(set)
    }

    /// Marks one byte constraint in a 256-entry anchor bitmask table.
    ///
    /// # Arguments
    ///
    /// - `&mut [u64; 256]` - Target 256-entry bitmask table.
    /// - `Option<u8>` - Optional required byte value (`None` allows every byte).
    /// - `u64` - Single bit identifying this branch within its 64-branch block.
    /// - `bool` - Whether ASCII letter matching is case-insensitive.
    #[inline]
    fn set_byte_mask(table: &mut [u64; 256], req: Option<u8>, bit: u64, case_insensitive: bool) {
        match req {
            Some(byte) => {
                table[byte as usize] |= bit;
                if case_insensitive && byte.is_ascii_lowercase() {
                    table[byte.to_ascii_uppercase() as usize] |= bit;
                }
            }
            None => {
                let mut b: usize = 0;
                while b < 256 {
                    table[b] |= bit;
                    b += 1;
                }
            }
        }
    }

    /// Computes the filtered 64-branch candidate bitmask from 4-byte edge tables and lazy SIMD slash prefiltering.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate byte slice.
    /// - `(&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256])` - `(first, second, penult, last)` mask tables.
    /// - `(u64, u64, u64)` - `(len1_mask, empty_mask, req_slash_mask)`.
    /// - `&mut u8` - Lazy slash-presence cache (`0` = unknown, `1` = absent, `2` = present).
    ///
    /// # Returns
    ///
    /// - `u64` - Filtered 64-branch candidate mask.
    #[inline(always)]
    fn prefilter_block_mask(
        bytes: &[u8],
        tables: (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]),
        flags: (u64, u64, u64),
        slash_state: &mut u8,
    ) -> u64 {
        let (first, second, penult, last): (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]) =
            tables;
        let (len1, empty, req_slash): (u64, u64, u64) = flags;
        let len: usize = bytes.len();
        let mut mask: u64 = if len >= 2 {
            unsafe {
                *first.get_unchecked(*bytes.get_unchecked(0) as usize)
                    & *second.get_unchecked(*bytes.get_unchecked(1) as usize)
                    & *penult.get_unchecked(*bytes.get_unchecked(len - 2) as usize)
                    & *last.get_unchecked(*bytes.get_unchecked(len - 1) as usize)
            }
        } else if len == 1 {
            let b0: usize = bytes[0] as usize;
            first[b0] & last[b0] & len1
        } else {
            empty
        };
        if (mask & req_slash) != 0 {
            if *slash_state == 0 {
                *slash_state = if has_byte_simd(bytes, PATH_SEP_BYTE) {
                    2
                } else {
                    1
                };
            }
            if *slash_state == 1 {
                mask &= !req_slash;
            }
        }
        mask
    }

    /// Records 4-byte and slash anchor bitmask entries for one wildcard branch into a 64-branch mask block.
    ///
    /// # Arguments
    ///
    /// - `(&mut [u64; 256], &mut [u64; 256])` - `(first, second)` leading byte mask tables.
    /// - `(&mut [u64; 256], &mut [u64; 256])` - `(penult, last)` trailing byte mask tables.
    /// - `(&mut u64, &mut u64, &mut u64)` - `(len1, empty, req_slash)` slots.
    /// - `u64` - Single bit identifying this branch within its 64-branch block.
    /// - `&CompiledBranch` - Compiled wildcard branch being indexed.
    /// - `bool` - Whether ASCII letter matching is case-insensitive.
    fn record_anchor_bit(
        head_tables: (&mut [u64; 256], &mut [u64; 256]),
        tail_tables: (&mut [u64; 256], &mut [u64; 256]),
        slots: (&mut u64, &mut u64, &mut u64),
        bit: u64,
        branch: &CompiledBranch,
        case_insensitive: bool,
    ) {
        let (first_table, second_table): (&mut [u64; 256], &mut [u64; 256]) = head_tables;
        let (penult_table, last_table): (&mut [u64; 256], &mut [u64; 256]) = tail_tables;
        let (len1_slot, empty_slot, req_slash_slot): (&mut u64, &mut u64, &mut u64) = slots;
        let (req_first, req_second, req_penult, req_last, allows_len1, req_slash): (
            Option<u8>,
            Option<u8>,
            Option<u8>,
            Option<u8>,
            bool,
            bool,
        ) = branch_anchor_profile(branch);
        Self::set_byte_mask(first_table, req_first, bit, case_insensitive);
        Self::set_byte_mask(second_table, req_second, bit, case_insensitive);
        Self::set_byte_mask(penult_table, req_penult, bit, case_insensitive);
        Self::set_byte_mask(last_table, req_last, bit, case_insensitive);
        if allows_len1 {
            *len1_slot |= bit;
        }
        if req_first.is_none() && req_last.is_none() {
            *empty_slot |= bit;
        }
        if req_slash {
            *req_slash_slot |= bit;
        }
    }

    /// Resolves an ASCII-lowercased view of `candidate` lazily on first case-insensitive branch,
    /// using the caller's 256-byte stack buffer for short inputs and falling back to `heap_lower`.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Original candidate string.
    /// - `&'a mut [MaybeUninit<u8>; 256]` - Stack buffer for zero-allocation lowercasing.
    /// - `&'a mut String` - Heap fallback buffer for inputs longer than 256 bytes.
    /// - `&mut u8` - Cache state (`0` = uninitialized, `1` = already lowercase, `2` = stack, `3` = heap).
    ///
    /// # Returns
    ///
    /// - `&'a str` - Lowercased candidate view.
    #[inline(always)]
    fn resolve_lowered<'a>(
        candidate: &'a str,
        stack_buf: &'a mut [MaybeUninit<u8>; 256],
        heap_lower: &'a mut String,
        lower_state: &mut u8,
    ) -> &'a str {
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        if *lower_state == 0 {
            if len <= 256 {
                unsafe {
                    ascii_lowercase_simd_into(bytes, stack_buf.as_mut_ptr().cast::<u8>());
                }
                *lower_state = 2;
            } else {
                *heap_lower = candidate.to_ascii_lowercase();
                *lower_state = 3;
            }
        }
        if *lower_state == 2 {
            unsafe { from_utf8_unchecked(from_raw_parts(stack_buf.as_ptr().cast::<u8>(), len)) }
        } else {
            heap_lower.as_str()
        }
    }

    /// Evaluates one wildcard branch against `candidate`, reusing a lazily computed lowercase view.
    ///
    /// # Arguments
    ///
    /// - `&CompiledBranch` - Compiled wildcard branch.
    /// - `&str` - Candidate string.
    /// - `bool` - Whether single-segment wildcards stop at `/`.
    /// - `bool` - Whether ASCII letters match case-insensitively.
    /// - `&mut [MaybeUninit<u8>; 256]` - Stack lowercase cache buffer.
    /// - `&mut String` - Heap lowercase fallback buffer.
    /// - `&mut u8` - Lazy lowercase cache state.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `branch` matches `candidate`.
    #[inline(always)]
    fn match_branch_cached(
        branch: &CompiledBranch,
        candidate: &str,
        path_aware: bool,
        case_insensitive: bool,
        stack_buf: &mut [MaybeUninit<u8>; 256],
        heap_lower: &mut String,
        lower_state: &mut u8,
    ) -> bool {
        if case_insensitive {
            let lowered: &str =
                Self::resolve_lowered(candidate, stack_buf, heap_lower, lower_state);
            return match_branch(branch, lowered, path_aware);
        }
        match_branch(branch, candidate, path_aware)
    }

    /// Adds a compiled [`GlobPattern`] into the set.
    ///
    /// # Arguments
    ///
    /// - `GlobPattern` - Compiled pattern to insert.
    pub fn add_pattern(&mut self, pattern: GlobPattern) {
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            wildcard_count,
            pattern_count,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            req_slash_mask,
            teddy_mask,
            teddy_count,
            teddy_slots,
            teddy_lo0,
            teddy_hi0,
            teddy_lo1,
            teddy_hi1,
            extra_masks,
        } = self;
        let pat_idx: usize = *pattern_count;
        *pattern_count += 1;
        if !pattern.is_case_insensitive()
            && let Some(lit) = pattern.exact_literal()
        {
            let len: usize = lit.len();
            if len < *min_exact_len {
                *min_exact_len = len;
            }
            if len > *max_exact_len {
                *max_exact_len = len;
            }
            let _: &mut usize = exact.entry(lit.to_owned()).or_insert(pat_idx);
        } else {
            *wildcard_count += 1;
            let (pat_branches, path_aware, case_insensitive): (Vec<CompiledBranch>, bool, bool) =
                pattern.into_compiled_parts();
            branches.reserve(pat_branches.len());
            for branch in pat_branches {
                let idx: usize = branches.len();
                let bit: u64 = 1u64 << (idx & 63);
                if idx < 64 {
                    Self::record_anchor_bit(
                        (first_masks, second_masks),
                        (penult_masks, last_masks),
                        (len1_mask, empty_mask, req_slash_mask),
                        bit,
                        &branch,
                        case_insensitive,
                    );
                    if !case_insensitive
                        && let CompiledBranch::Contains(ref lit) = branch
                        && lit.len() >= 2
                    {
                        let bucket: usize = *teddy_count & 7;
                        *teddy_count += 1;
                        let bbit: u8 = 1u8 << bucket;
                        let (b0, b1): (u8, u8) = Self::pick_teddy_pair(lit.as_bytes());
                        teddy_lo0[(b0 & 0x0F) as usize] |= bbit;
                        teddy_hi0[(b0 >> 4) as usize] |= bbit;
                        teddy_lo1[(b1 & 0x0F) as usize] |= bbit;
                        teddy_hi1[(b1 >> 4) as usize] |= bbit;
                        teddy_slots[bucket] |= bit;
                        *teddy_mask |= bit;
                    }
                } else {
                    let block_idx: usize = (idx >> 6) - 1;
                    if block_idx >= extra_masks.len() {
                        extra_masks.push(AnchorBlock {
                            first: [0u64; 256],
                            second: [0u64; 256],
                            penult: [0u64; 256],
                            last: [0u64; 256],
                            len1: 0,
                            empty: 0,
                            req_slash: 0,
                        });
                    }
                    let block: &mut AnchorBlock = &mut extra_masks[block_idx];
                    Self::record_anchor_bit(
                        (&mut block.first, &mut block.second),
                        (&mut block.penult, &mut block.last),
                        (&mut block.len1, &mut block.empty, &mut block.req_slash),
                        bit,
                        &branch,
                        case_insensitive,
                    );
                }
                branches.push((branch, path_aware, case_insensitive, pat_idx));
            }
        }
    }

    /// Returns the total number of patterns stored in the set.
    ///
    /// # Returns
    ///
    /// - `usize` - Combined count of exact and wildcard patterns.
    #[inline(always)]
    pub fn len(&self) -> usize {
        let Self {
            exact,
            wildcard_count,
            ..
        } = self;
        exact.len() + *wildcard_count
    }

    /// Returns whether the set contains zero patterns.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Tests whether `candidate` matches at least one pattern in the set.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to match.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any member pattern matches.
    #[inline(always)]
    pub fn is_match(&self, candidate: &str) -> bool {
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            req_slash_mask,
            extra_masks,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        if len >= *min_exact_len && len <= *max_exact_len && exact.contains_key(candidate) {
            return true;
        }
        if branches.is_empty() {
            return false;
        }
        let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
        let mut heap_lower: String = String::new();
        let mut lower_state: u8 = 0;
        let mut slash_state: u8 = 0;
        let mut mask: u64 = self.apply_teddy_filter(
            bytes,
            Self::raw_anchor_mask(
                bytes,
                (first_masks, second_masks, penult_masks, last_masks),
                (*len1_mask, *empty_mask),
            ),
        );
        if (mask & *req_slash_mask) != 0 {
            slash_state = if has_byte_simd(bytes, PATH_SEP_BYTE) {
                2
            } else {
                1
            };
            if slash_state == 1 {
                mask &= !*req_slash_mask;
            }
        }
        while mask != 0 {
            let idx: usize = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (branch, path_aware, case_insensitive, _): &(CompiledBranch, bool, bool, usize) =
                unsafe { branches.get_unchecked(idx) };
            if Self::match_branch_cached(
                branch,
                candidate,
                *path_aware,
                *case_insensitive,
                &mut stack_buf,
                &mut heap_lower,
                &mut lower_state,
            ) {
                return true;
            }
        }
        for (block_idx, block) in extra_masks.iter().enumerate() {
            let base: usize = (block_idx + 1) << 6;
            let mut extra_mask: u64 = Self::prefilter_block_mask(
                bytes,
                (&block.first, &block.second, &block.penult, &block.last),
                (block.len1, block.empty, block.req_slash),
                &mut slash_state,
            );
            while extra_mask != 0 {
                let idx: usize = base + (extra_mask.trailing_zeros() as usize);
                extra_mask &= extra_mask - 1;
                let (branch, path_aware, case_insensitive, _): &(
                    CompiledBranch,
                    bool,
                    bool,
                    usize,
                ) = unsafe { branches.get_unchecked(idx) };
                if Self::match_branch_cached(
                    branch,
                    candidate,
                    *path_aware,
                    *case_insensitive,
                    &mut stack_buf,
                    &mut heap_lower,
                    &mut lower_state,
                ) {
                    return true;
                }
            }
        }
        false
    }

    /// Issues a non-blocking L1 data-cache prefetch for a candidate byte pointer.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to prefetch into L1 cache.
    #[inline(always)]
    unsafe fn prefetch_l1(ptr: *const u8) {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            asm!("prfm pldl1keep, [{p}]", p = in(reg) ptr, options(nostack, readonly, preserves_flags));
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            _mm_prefetch(ptr.cast::<i8>(), _MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let _: *const u8 = ptr;
    }

    /// Computes the raw 4-byte anchor prefilter mask for `bytes` without slash checking.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 bytes.
    /// - `(&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256])` - `(first, second, penult, last)` anchor bitmask tables.
    /// - `(u64, u64)` - `(len1_mask, empty_mask)`.
    ///
    /// # Returns
    ///
    /// - `u64` - Candidate 64-branch anchor mask prior to slash filtering.
    #[inline(always)]
    fn raw_anchor_mask(
        bytes: &[u8],
        tables: (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]),
        len_flags: (u64, u64),
    ) -> u64 {
        let (first, second, penult, last): (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]) =
            tables;
        let (len1, empty): (u64, u64) = len_flags;
        let len: usize = bytes.len();
        if len >= 2 {
            unsafe {
                *first.get_unchecked(*bytes.get_unchecked(0) as usize)
                    & *second.get_unchecked(*bytes.get_unchecked(1) as usize)
                    & *penult.get_unchecked(*bytes.get_unchecked(len - 2) as usize)
                    & *last.get_unchecked(*bytes.get_unchecked(len - 1) as usize)
            }
        } else if len == 1 {
            let b0: usize = bytes[0] as usize;
            first[b0] & last[b0] & len1
        } else {
            empty
        }
    }

    /// Evaluates a candidate against the first 64-branch block given a precomputed non-zero `raw_mask`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate string.
    /// - `u64` - Precomputed raw anchor mask for the first 64 branches.
    /// - `&mut [MaybeUninit<u8>; 256]` - Reusable stack lowercase buffer.
    /// - `&mut String` - Reusable heap lowercase fallback buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any branch in the first 64 matches `candidate`.
    #[inline(always)]
    fn eval_first_block_with_mask(
        &self,
        candidate: &str,
        mut mask: u64,
        stack_buf: &mut [MaybeUninit<u8>; 256],
        heap_lower: &mut String,
    ) -> bool {
        let Self {
            branches,
            req_slash_mask,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        mask = self.apply_teddy_filter(bytes, mask);
        if mask == 0 {
            return false;
        }
        if (mask & *req_slash_mask) != 0 && !has_byte_simd(bytes, PATH_SEP_BYTE) {
            mask &= !*req_slash_mask;
        }
        let mut lower_state: u8 = 0;
        while mask != 0 {
            let idx: usize = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (branch, path_aware, case_insensitive, _): &(CompiledBranch, bool, bool, usize) =
                unsafe { branches.get_unchecked(idx) };
            if Self::match_branch_cached(
                branch,
                candidate,
                *path_aware,
                *case_insensitive,
                stack_buf,
                heap_lower,
                &mut lower_state,
            ) {
                return true;
            }
        }
        false
    }

    /// Tests a batch of `candidates` for membership against the set into reusable `out` using 4-way prefetched anchor bitmask filtering.
    ///
    /// Software-prefetches upcoming candidate strings 4-ahead and interleaves 4-way anchor-mask filtering
    /// so non-matching quads reject in a single branch with zero per-candidate heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of candidate strings to evaluate.
    /// - `&mut Vec<bool>` - Reusable output buffer cleared and populated in input order.
    #[inline]
    pub fn matches_batch_into<S>(&self, candidates: &[S], out: &mut Vec<bool>)
    where
        S: AsRef<str>,
    {
        out.clear();
        let len: usize = candidates.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let dst: *mut bool = out.as_mut_ptr();
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            extra_masks,
            ..
        } = self;
        if extra_masks.is_empty() && !branches.is_empty() {
            let has_exact: bool = !exact.is_empty();
            let min_ex: usize = *min_exact_len;
            let max_ex: usize = *max_exact_len;
            let tables: (&[u64; 256], &[u64; 256], &[u64; 256], &[u64; 256]) =
                (first_masks, second_masks, penult_masks, last_masks);
            let flags: (u64, u64) = (*len1_mask, *empty_mask);
            let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
            let mut heap_lower: String = String::new();
            let mut i: usize = 0;
            while i + 4 <= len {
                if i + 8 <= len {
                    unsafe {
                        Self::prefetch_l1(candidates.get_unchecked(i + 4).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 5).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 6).as_ref().as_ptr());
                        Self::prefetch_l1(candidates.get_unchecked(i + 7).as_ref().as_ptr());
                    }
                }
                let s0: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                let s1: &str = unsafe { candidates.get_unchecked(i + 1).as_ref() };
                let s2: &str = unsafe { candidates.get_unchecked(i + 2).as_ref() };
                let s3: &str = unsafe { candidates.get_unchecked(i + 3).as_ref() };
                let e0: bool =
                    has_exact && s0.len() >= min_ex && s0.len() <= max_ex && exact.contains_key(s0);
                let e1: bool =
                    has_exact && s1.len() >= min_ex && s1.len() <= max_ex && exact.contains_key(s1);
                let e2: bool =
                    has_exact && s2.len() >= min_ex && s2.len() <= max_ex && exact.contains_key(s2);
                let e3: bool =
                    has_exact && s3.len() >= min_ex && s3.len() <= max_ex && exact.contains_key(s3);
                let m0: u64 = if e0 {
                    0
                } else {
                    Self::raw_anchor_mask(s0.as_bytes(), tables, flags)
                };
                let m1: u64 = if e1 {
                    0
                } else {
                    Self::raw_anchor_mask(s1.as_bytes(), tables, flags)
                };
                let m2: u64 = if e2 {
                    0
                } else {
                    Self::raw_anchor_mask(s2.as_bytes(), tables, flags)
                };
                let m3: u64 = if e3 {
                    0
                } else {
                    Self::raw_anchor_mask(s3.as_bytes(), tables, flags)
                };
                if ((m0 | m1) | (m2 | m3)) == 0 {
                    unsafe {
                        dst.add(i).write(e0);
                        dst.add(i + 1).write(e1);
                        dst.add(i + 2).write(e2);
                        dst.add(i + 3).write(e3);
                    }
                } else {
                    let r0: bool = e0
                        || (m0 != 0
                            && self.eval_first_block_with_mask(
                                s0,
                                m0,
                                &mut stack_buf,
                                &mut heap_lower,
                            ));
                    let r1: bool = e1
                        || (m1 != 0
                            && self.eval_first_block_with_mask(
                                s1,
                                m1,
                                &mut stack_buf,
                                &mut heap_lower,
                            ));
                    let r2: bool = e2
                        || (m2 != 0
                            && self.eval_first_block_with_mask(
                                s2,
                                m2,
                                &mut stack_buf,
                                &mut heap_lower,
                            ));
                    let r3: bool = e3
                        || (m3 != 0
                            && self.eval_first_block_with_mask(
                                s3,
                                m3,
                                &mut stack_buf,
                                &mut heap_lower,
                            ));
                    unsafe {
                        dst.add(i).write(r0);
                        dst.add(i + 1).write(r1);
                        dst.add(i + 2).write(r2);
                        dst.add(i + 3).write(r3);
                    }
                }
                i += 4;
            }
            while i < len {
                let s: &str = unsafe { candidates.get_unchecked(i).as_ref() };
                let r: bool =
                    (has_exact && s.len() >= min_ex && s.len() <= max_ex && exact.contains_key(s))
                        || {
                            let m: u64 = Self::raw_anchor_mask(s.as_bytes(), tables, flags);
                            m != 0
                                && self.eval_first_block_with_mask(
                                    s,
                                    m,
                                    &mut stack_buf,
                                    &mut heap_lower,
                                )
                        };
                unsafe {
                    dst.add(i).write(r);
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let mut i: usize = 0;
        while i + 4 <= len {
            if i + 8 <= len {
                unsafe {
                    Self::prefetch_l1(candidates.get_unchecked(i + 4).as_ref().as_ptr());
                    Self::prefetch_l1(candidates.get_unchecked(i + 5).as_ref().as_ptr());
                    Self::prefetch_l1(candidates.get_unchecked(i + 6).as_ref().as_ptr());
                    Self::prefetch_l1(candidates.get_unchecked(i + 7).as_ref().as_ptr());
                }
            }
            unsafe {
                dst.add(i)
                    .write(self.is_match(candidates.get_unchecked(i).as_ref()));
                dst.add(i + 1)
                    .write(self.is_match(candidates.get_unchecked(i + 1).as_ref()));
                dst.add(i + 2)
                    .write(self.is_match(candidates.get_unchecked(i + 2).as_ref()));
                dst.add(i + 3)
                    .write(self.is_match(candidates.get_unchecked(i + 3).as_ref()));
            }
            i += 4;
        }
        while i < len {
            unsafe {
                dst.add(i)
                    .write(self.is_match(candidates.get_unchecked(i).as_ref()));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Returns the lowest insertion index of any pattern matching `candidate`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to match.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Earliest matching pattern index, or `None` when unmatched.
    pub fn first_match(&self, candidate: &str) -> Option<usize> {
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            req_slash_mask,
            extra_masks,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        let best: Option<usize> = if len >= *min_exact_len && len <= *max_exact_len {
            exact.get(candidate).copied()
        } else {
            None
        };
        if branches.is_empty() {
            return best;
        }
        let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
        let mut heap_lower: String = String::new();
        let mut lower_state: u8 = 0;
        let mut slash_state: u8 = 0;
        let mut mask: u64 = Self::prefilter_block_mask(
            bytes,
            (first_masks, second_masks, penult_masks, last_masks),
            (*len1_mask, *empty_mask, *req_slash_mask),
            &mut slash_state,
        );
        while mask != 0 {
            let idx: usize = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (branch, path_aware, case_insensitive, pat_idx): &(
                CompiledBranch,
                bool,
                bool,
                usize,
            ) = unsafe { branches.get_unchecked(idx) };
            if best.is_some_and(|cur: usize| *pat_idx >= cur) {
                return best;
            }
            if Self::match_branch_cached(
                branch,
                candidate,
                *path_aware,
                *case_insensitive,
                &mut stack_buf,
                &mut heap_lower,
                &mut lower_state,
            ) {
                return Some(*pat_idx);
            }
        }
        for (block_idx, block) in extra_masks.iter().enumerate() {
            let base: usize = (block_idx + 1) << 6;
            let mut extra_mask: u64 = Self::prefilter_block_mask(
                bytes,
                (&block.first, &block.second, &block.penult, &block.last),
                (block.len1, block.empty, block.req_slash),
                &mut slash_state,
            );
            while extra_mask != 0 {
                let idx: usize = base + (extra_mask.trailing_zeros() as usize);
                extra_mask &= extra_mask - 1;
                let (branch, path_aware, case_insensitive, pat_idx): &(
                    CompiledBranch,
                    bool,
                    bool,
                    usize,
                ) = unsafe { branches.get_unchecked(idx) };
                if best.is_some_and(|cur: usize| *pat_idx >= cur) {
                    return best;
                }
                if Self::match_branch_cached(
                    branch,
                    candidate,
                    *path_aware,
                    *case_insensitive,
                    &mut stack_buf,
                    &mut heap_lower,
                    &mut lower_state,
                ) {
                    return Some(*pat_idx);
                }
            }
        }
        best
    }

    /// Returns sorted unique insertion indices of all patterns matching `candidate`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to match.
    ///
    /// # Returns
    ///
    /// - `Vec<usize>` - Ascending unique matching pattern indices.
    pub fn matches(&self, candidate: &str) -> Vec<usize> {
        let Self {
            exact,
            min_exact_len,
            max_exact_len,
            branches,
            first_masks,
            second_masks,
            penult_masks,
            last_masks,
            len1_mask,
            empty_mask,
            req_slash_mask,
            extra_masks,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        let exact_idx: Option<usize> = if len >= *min_exact_len && len <= *max_exact_len {
            exact.get(candidate).copied()
        } else {
            None
        };
        let mut matched: Vec<usize> = Vec::new();
        if !branches.is_empty() {
            let mut stack_buf: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
            let mut heap_lower: String = String::new();
            let mut lower_state: u8 = 0;
            let mut slash_state: u8 = 0;
            let mut mask: u64 = Self::prefilter_block_mask(
                bytes,
                (first_masks, second_masks, penult_masks, last_masks),
                (*len1_mask, *empty_mask, *req_slash_mask),
                &mut slash_state,
            );
            while mask != 0 {
                let idx: usize = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let (branch, path_aware, case_insensitive, pat_idx): &(
                    CompiledBranch,
                    bool,
                    bool,
                    usize,
                ) = unsafe { branches.get_unchecked(idx) };
                if matched.last() == Some(pat_idx) {
                    continue;
                }
                if Self::match_branch_cached(
                    branch,
                    candidate,
                    *path_aware,
                    *case_insensitive,
                    &mut stack_buf,
                    &mut heap_lower,
                    &mut lower_state,
                ) {
                    matched.push(*pat_idx);
                }
            }
            for (block_idx, block) in extra_masks.iter().enumerate() {
                let base: usize = (block_idx + 1) << 6;
                let mut extra_mask: u64 = Self::prefilter_block_mask(
                    bytes,
                    (&block.first, &block.second, &block.penult, &block.last),
                    (block.len1, block.empty, block.req_slash),
                    &mut slash_state,
                );
                while extra_mask != 0 {
                    let idx: usize = base + (extra_mask.trailing_zeros() as usize);
                    extra_mask &= extra_mask - 1;
                    let (branch, path_aware, case_insensitive, pat_idx): &(
                        CompiledBranch,
                        bool,
                        bool,
                        usize,
                    ) = unsafe { branches.get_unchecked(idx) };
                    if matched.last() == Some(pat_idx) {
                        continue;
                    }
                    if Self::match_branch_cached(
                        branch,
                        candidate,
                        *path_aware,
                        *case_insensitive,
                        &mut stack_buf,
                        &mut heap_lower,
                        &mut lower_state,
                    ) {
                        matched.push(*pat_idx);
                    }
                }
            }
        }
        if let Some(eidx) = exact_idx {
            let pos: usize = matched.partition_point(|&v: &usize| v < eidx);
            matched.insert(pos, eidx);
        }
        matched
    }
}
