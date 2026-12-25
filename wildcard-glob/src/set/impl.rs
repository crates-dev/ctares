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
            last_masks: [0u64; 256],
            empty_mask: 0,
            extra_masks: Vec::new(),
        }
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

    /// Records anchor bitmask entries for one wildcard branch into a 64-branch mask block.
    ///
    /// # Arguments
    ///
    /// - `&mut [u64; 256]` - First-byte anchor mask table.
    /// - `&mut [u64; 256]` - Last-byte anchor mask table.
    /// - `&mut u64` - Empty-candidate anchor mask.
    /// - `u64` - Single bit identifying this branch within its 64-branch block.
    /// - `&CompiledBranch` - Compiled wildcard branch being indexed.
    /// - `bool` - Whether ASCII letter matching is case-insensitive.
    fn record_anchor_bit(
        first_table: &mut [u64; 256],
        last_table: &mut [u64; 256],
        empty_slot: &mut u64,
        bit: u64,
        branch: &CompiledBranch,
        case_insensitive: bool,
    ) {
        let (req_first, req_last): (Option<u8>, Option<u8>) = branch_anchor_bytes(branch);
        match req_first {
            Some(fb) => {
                first_table[fb as usize] |= bit;
                if case_insensitive && fb.is_ascii_lowercase() {
                    first_table[fb.to_ascii_uppercase() as usize] |= bit;
                }
            }
            None => {
                let mut b: usize = 0;
                while b < 256 {
                    first_table[b] |= bit;
                    b += 1;
                }
            }
        }
        match req_last {
            Some(lb) => {
                last_table[lb as usize] |= bit;
                if case_insensitive && lb.is_ascii_lowercase() {
                    last_table[lb.to_ascii_uppercase() as usize] |= bit;
                }
            }
            None => {
                let mut b: usize = 0;
                while b < 256 {
                    last_table[b] |= bit;
                    b += 1;
                }
            }
        }
        if req_first.is_none() && req_last.is_none() {
            *empty_slot |= bit;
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
            if !bytes.iter().any(|b: &u8| b.is_ascii_uppercase()) {
                *lower_state = 1;
            } else if len <= 256 {
                let mut i: usize = 0;
                while i < len {
                    unsafe {
                        stack_buf
                            .get_unchecked_mut(i)
                            .write(bytes.get_unchecked(i).to_ascii_lowercase());
                    }
                    i += 1;
                }
                *lower_state = 2;
            } else {
                *heap_lower = candidate.to_ascii_lowercase();
                *lower_state = 3;
            }
        }
        match *lower_state {
            1 => candidate,
            2 => unsafe {
                from_utf8_unchecked(from_raw_parts(stack_buf.as_ptr().cast::<u8>(), len))
            },
            _ => heap_lower.as_str(),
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
            last_masks,
            empty_mask,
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
                        first_masks,
                        last_masks,
                        empty_mask,
                        bit,
                        &branch,
                        case_insensitive,
                    );
                } else {
                    let block_idx: usize = (idx >> 6) - 1;
                    if block_idx >= extra_masks.len() {
                        extra_masks.push(AnchorBlock {
                            first: [0u64; 256],
                            last: [0u64; 256],
                            empty: 0,
                        });
                    }
                    let block: &mut AnchorBlock = &mut extra_masks[block_idx];
                    Self::record_anchor_bit(
                        &mut block.first,
                        &mut block.last,
                        &mut block.empty,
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
            last_masks,
            empty_mask,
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
        let mut mask: u64 = if len > 0 {
            first_masks[bytes[0] as usize] & last_masks[bytes[len - 1] as usize]
        } else {
            *empty_mask
        };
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
            let mut extra_mask: u64 = if len > 0 {
                block.first[bytes[0] as usize] & block.last[bytes[len - 1] as usize]
            } else {
                block.empty
            };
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
            last_masks,
            empty_mask,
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
        let mut mask: u64 = if len > 0 {
            first_masks[bytes[0] as usize] & last_masks[bytes[len - 1] as usize]
        } else {
            *empty_mask
        };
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
            let mut extra_mask: u64 = if len > 0 {
                block.first[bytes[0] as usize] & block.last[bytes[len - 1] as usize]
            } else {
                block.empty
            };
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
            last_masks,
            empty_mask,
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
            let mut mask: u64 = if len > 0 {
                first_masks[bytes[0] as usize] & last_masks[bytes[len - 1] as usize]
            } else {
                *empty_mask
            };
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
                let mut extra_mask: u64 = if len > 0 {
                    block.first[bytes[0] as usize] & block.last[bytes[len - 1] as usize]
                } else {
                    block.empty
                };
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
