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
            exact: HashSet::with_hasher(FastBuildHasher),
            min_exact_len: usize::MAX,
            max_exact_len: 0,
            wildcard_count: 0,
            branches: Vec::new(),
            first_masks: [0u64; 256],
            last_masks: [0u64; 256],
            empty_mask: 0,
        }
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
            branches,
            first_masks,
            last_masks,
            empty_mask,
        } = self;
        if let Some(lit) = pattern.exact_literal() {
            let len: usize = lit.len();
            if len < *min_exact_len {
                *min_exact_len = len;
            }
            if len > *max_exact_len {
                *max_exact_len = len;
            }
            exact.insert(lit.to_owned());
        } else {
            *wildcard_count += 1;
            let (pat_branches, path_aware): (Vec<CompiledBranch>, bool) =
                pattern.into_compiled_parts();
            branches.reserve(pat_branches.len());
            for branch in pat_branches {
                let idx: usize = branches.len();
                if idx < 64 {
                    let bit: u64 = 1u64 << idx;
                    let (req_first, req_last): (Option<u8>, Option<u8>) =
                        branch_anchor_bytes(&branch);
                    match req_first {
                        Some(fb) => first_masks[fb as usize] |= bit,
                        None => {
                            let mut b: usize = 0;
                            while b < 256 {
                                first_masks[b] |= bit;
                                b += 1;
                            }
                        }
                    }
                    match req_last {
                        Some(lb) => last_masks[lb as usize] |= bit,
                        None => {
                            let mut b: usize = 0;
                            while b < 256 {
                                last_masks[b] |= bit;
                                b += 1;
                            }
                        }
                    }
                    if req_first.is_none() && req_last.is_none() {
                        *empty_mask |= bit;
                    }
                }
                branches.push((branch, path_aware));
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
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        if len >= *min_exact_len && len <= *max_exact_len && exact.contains(candidate) {
            return true;
        }
        let branch_len: usize = branches.len();
        if branch_len == 0 {
            return false;
        }
        let mut mask: u64 = if len > 0 {
            first_masks[bytes[0] as usize] & last_masks[bytes[len - 1] as usize]
        } else {
            *empty_mask
        };
        while mask != 0 {
            let idx: usize = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let (branch, path_aware): &(CompiledBranch, bool) =
                unsafe { branches.get_unchecked(idx) };
            if match_branch(branch, candidate, *path_aware) {
                return true;
            }
        }
        if branch_len > 64 {
            for (branch, path_aware) in &branches[64..] {
                if match_branch(branch, candidate, *path_aware) {
                    return true;
                }
            }
        }
        false
    }
}
