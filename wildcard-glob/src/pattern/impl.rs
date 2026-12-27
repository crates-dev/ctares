use super::*;

/// Compilation and matching methods for [`GlobPattern`].
impl GlobPattern {
    /// Compiles a path-aware glob pattern where `*` and `?` do not match `/`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Glob pattern string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, GlobError>` - Compiled matcher or syntax error.
    pub fn compile(pattern: &str) -> Result<Self, GlobError> {
        Self::compile_with_mode(pattern, true)
    }

    /// Compiles a flat wildcard pattern where `*` and `?` match any character including `/`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Glob pattern string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, GlobError>` - Compiled matcher or syntax error.
    pub fn compile_flat(pattern: &str) -> Result<Self, GlobError> {
        Self::compile_with_mode(pattern, false)
    }

    /// Compiles an ASCII case-insensitive path-aware glob pattern where `*` and `?` do not match `/`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Glob pattern string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, GlobError>` - Compiled ASCII case-insensitive matcher or syntax error.
    pub fn compile_case_insensitive(pattern: &str) -> Result<Self, GlobError> {
        let bytes: &[u8] = pattern.as_bytes();
        let len: usize = bytes.len();
        if len <= 256 {
            let mut stack: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
            let dst: *mut u8 = stack.as_mut_ptr().cast::<u8>();
            unsafe {
                ascii_lowercase_simd_into(bytes, dst);
                let lowered: &str = from_utf8_unchecked(from_raw_parts(dst.cast_const(), len));
                return Self::compile_internal(pattern, lowered, true, true);
            }
        }
        let lower: String = pattern.to_ascii_lowercase();
        Self::compile_internal(pattern, &lower, true, true)
    }

    /// Updates the 128-bit ASCII first/last byte anchor masks from one compiled branch.
    ///
    /// # Arguments
    ///
    /// - `&CompiledBranch` - Compiled branch whose anchor bytes are inspected.
    /// - `&mut (u64, u64)` - `(first_ascii_lo, first_ascii_hi)` accumulator.
    /// - `&mut (u64, u64)` - `(last_ascii_lo, last_ascii_hi)` accumulator.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn accumulate_anchor_masks(
        branch: &CompiledBranch,
        first_ascii: &mut (u64, u64),
        last_ascii: &mut (u64, u64),
    ) {
        let (req_first, req_last): (Option<u8>, Option<u8>) = branch_anchor_bytes(branch);
        match req_first {
            Some(b) if b < 64 => first_ascii.0 |= 1u64 << b,
            Some(b) if b < 128 => first_ascii.1 |= 1u64 << (b - 64),
            _ => {
                first_ascii.0 = u64::MAX;
                first_ascii.1 = u64::MAX;
            }
        }
        match req_last {
            Some(b) if b < 64 => last_ascii.0 |= 1u64 << b,
            Some(b) if b < 128 => last_ascii.1 |= 1u64 << (b - 64),
            _ => {
                last_ascii.0 = u64::MAX;
                last_ascii.1 = u64::MAX;
            }
        }
    }

    /// Compiles a glob pattern from an original `source` text and pre-normalized `compiled_input`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Original source pattern retained for display.
    /// - `&str` - Pattern text to compile (already lowercased when `case_insensitive` is `true`).
    /// - `bool` - When `true`, `*` and `?` stop at `/`; `**` crosses `/`.
    /// - `bool` - Whether ASCII letters match case-insensitively.
    ///
    /// # Returns
    ///
    /// - `Result<Self, GlobError>` - Compiled matcher or syntax error.
    fn compile_internal(
        source: &str,
        compiled_input: &str,
        path_aware: bool,
        case_insensitive: bool,
    ) -> Result<Self, GlobError> {
        let mut first_ascii: (u64, u64) = (0, 0);
        let mut last_ascii: (u64, u64) = (0, 0);
        if let Some(branch) = try_compile_simple_branch(compiled_input, path_aware) {
            let min_len: usize = branch_min_len(&branch);
            Self::accumulate_anchor_masks(&branch, &mut first_ascii, &mut last_ascii);
            return Ok(Self {
                source: source.to_owned(),
                path_aware,
                case_insensitive,
                min_len,
                first_ascii_lo: first_ascii.0,
                first_ascii_hi: first_ascii.1,
                last_ascii_lo: last_ascii.0,
                last_ascii_hi: last_ascii.1,
                branches: vec![branch],
            });
        }
        let expanded: Vec<String> = expand_braces(compiled_input)?;
        let mut branches: Vec<CompiledBranch> = Vec::with_capacity(expanded.len());
        let mut min_len: usize = usize::MAX;
        for raw in expanded {
            let branch: CompiledBranch = compile_branch(&raw, path_aware)?;
            min_len = min_len.min(branch_min_len(&branch));
            Self::accumulate_anchor_masks(&branch, &mut first_ascii, &mut last_ascii);
            branches.push(branch);
        }
        Ok(Self {
            source: source.to_owned(),
            path_aware,
            case_insensitive,
            min_len,
            first_ascii_lo: first_ascii.0,
            first_ascii_hi: first_ascii.1,
            last_ascii_lo: last_ascii.0,
            last_ascii_hi: last_ascii.1,
            branches,
        })
    }

    /// Compiles a glob pattern with explicit path-separator awareness.
    ///
    /// # Arguments
    ///
    /// - `&str` - Glob pattern string.
    /// - `bool` - When `true`, `*` and `?` stop at `/`; `**` crosses `/`.
    ///
    /// # Returns
    ///
    /// - `Result<Self, GlobError>` - Compiled matcher or syntax error.
    pub fn compile_with_mode(pattern: &str, path_aware: bool) -> Result<Self, GlobError> {
        Self::compile_internal(pattern, pattern, path_aware, false)
    }

    /// Returns the original pattern text.
    ///
    /// # Returns
    ///
    /// - `&str` - Original source pattern.
    #[inline(always)]
    pub fn as_str(&self) -> &str {
        let Self { source, .. } = self;
        source.as_str()
    }

    /// Returns whether single-segment wildcards stop at `/`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for path-aware matching.
    #[inline(always)]
    pub fn is_path_aware(&self) -> bool {
        let Self { path_aware, .. } = self;
        *path_aware
    }

    /// Returns whether ASCII letter matching is case-insensitive.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for ASCII case-insensitive matching.
    #[inline(always)]
    pub fn is_case_insensitive(&self) -> bool {
        let Self {
            case_insensitive, ..
        } = self;
        *case_insensitive
    }

    /// Returns whether `candidate` matches this compiled glob pattern.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input string to match.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if any compiled branch matches `candidate`.
    #[inline]
    pub fn is_match(&self, candidate: &str) -> bool {
        let Self {
            case_insensitive,
            min_len,
            first_ascii_lo,
            first_ascii_hi,
            last_ascii_lo,
            last_ascii_hi,
            branches,
            ..
        } = self;
        if *case_insensitive {
            let bytes: &[u8] = candidate.as_bytes();
            let len: usize = bytes.len();
            if len < *min_len {
                return false;
            }
            if len > 0 {
                let f_raw: u8 = unsafe { *bytes.get_unchecked(0) };
                let f_low: u8 = if f_raw.wrapping_sub(b'A') <= 25 {
                    f_raw | 0x20
                } else {
                    f_raw
                };
                if f_low < 128 {
                    let fw: u64 = if f_low < 64 {
                        *first_ascii_lo
                    } else {
                        *first_ascii_hi
                    };
                    if ((fw >> (f_low & 63)) & 1) == 0 {
                        return false;
                    }
                }
                let l_raw: u8 = unsafe { *bytes.get_unchecked(len - 1) };
                let l_low: u8 = if l_raw.wrapping_sub(b'A') <= 25 {
                    l_raw | 0x20
                } else {
                    l_raw
                };
                if l_low < 128 {
                    let lw: u64 = if l_low < 64 {
                        *last_ascii_lo
                    } else {
                        *last_ascii_hi
                    };
                    if ((lw >> (l_low & 63)) & 1) == 0 {
                        return false;
                    }
                }
            }
            if len <= 256 {
                let mut stack: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
                let dst: *mut u8 = stack.as_mut_ptr().cast::<u8>();
                unsafe {
                    ascii_lowercase_simd_into(bytes, dst);
                    let lowered: &str = from_utf8_unchecked(from_raw_parts(dst.cast_const(), len));
                    return self.is_match_branches(lowered);
                }
            }
            if branches.len() == 1
                && let Some(matched) =
                    try_match_branch_ci(unsafe { branches.get_unchecked(0) }, candidate)
            {
                return matched;
            }
            let lowered: String = candidate.to_ascii_lowercase();
            return self.is_match_branches(&lowered);
        }
        self.is_match_raw(candidate)
    }

    /// Evaluates a single-branch case-insensitive batch using hoisted per-byte case-folding masks.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Candidate strings to test.
    /// - `(&[u8], &[u8], u8)` - Hoisted `(prefix, suffix, slash_mode)` descriptor.
    /// - `usize` - Minimum candidate byte length.
    /// - `*mut bool` - Destination buffer with capacity `>= candidates.len()`.
    #[inline(never)]
    fn match_batch_ci_masked<S>(
        candidates: &[S],
        spec: (&[u8], &[u8], u8),
        min_l: usize,
        dst: *mut bool,
    ) where
        S: AsRef<str>,
    {
        let (pre, suf, slash_mode): (&[u8], &[u8], u8) = spec;
        let len: usize = candidates.len();
        let p_len: usize = pre.len();
        let s_len: usize = suf.len();
        let pre_mask: [u8; 32] = build_ci_mask_32(pre);
        let suf_mask: [u8; 32] = build_ci_mask_32(suf);
        let p0: u8 = if p_len > 0 { pre[0] } else { 0 };
        let pm0: u8 = pre_mask[0];
        let sl: u8 = if s_len > 0 { suf[s_len - 1] } else { 0 };
        let sml: u8 = if s_len > 0 { suf_mask[s_len - 1] } else { 0 };
        let mut i: usize = 0;
        while i < len {
            let s: &str = unsafe { candidates.get_unchecked(i) }.as_ref();
            let bytes: &[u8] = s.as_bytes();
            let blen: usize = bytes.len();
            let hit: bool = if slash_mode == 3 {
                blen == p_len
                    && (p_len == 0
                        || (((unsafe { *bytes.get_unchecked(0) } | pm0) == p0)
                            && (p_len == 1 || bytes_eq_ci_masked(bytes, pre, &pre_mask))))
            } else if blen >= min_l {
                let anchor_ok: bool = (p_len == 0
                    || (unsafe { *bytes.get_unchecked(0) } | pm0) == p0)
                    && (s_len == 0 || (unsafe { *bytes.get_unchecked(blen - 1) } | sml) == sl);
                let pre_ok: bool = anchor_ok
                    && (p_len <= 1
                        || bytes_eq_ci_masked(
                            unsafe { bytes.get_unchecked(..p_len) },
                            pre,
                            &pre_mask,
                        ));
                let suf_ok: bool = pre_ok
                    && (s_len <= 1
                        || bytes_eq_ci_masked(
                            unsafe { bytes.get_unchecked(blen - s_len..) },
                            suf,
                            &suf_mask,
                        ));
                if !suf_ok {
                    false
                } else if slash_mode == 0 {
                    true
                } else {
                    let mid: &[u8] = unsafe { bytes.get_unchecked(p_len..blen - s_len) };
                    if slash_mode == 1 {
                        !contains_slash(mid)
                    } else {
                        contains_slash(mid)
                    }
                }
            } else {
                false
            };
            unsafe {
                *dst.add(i) = hit;
            }
            i += 1;
        }
    }

    /// Evaluates a single-branch case-sensitive batch for structural prefix/suffix/exact branches without per-item enum dispatch.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Candidate strings to test.
    /// - `&CompiledBranch` - Single compiled structural branch.
    /// - `*mut bool` - Destination buffer with capacity `>= candidates.len()`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if handled directly, `false` to fall back to general matching.
    #[inline]
    fn try_match_batch_cs_fast<S>(candidates: &[S], branch: &CompiledBranch, dst: *mut bool) -> bool
    where
        S: AsRef<str>,
    {
        let len: usize = candidates.len();
        match branch {
            CompiledBranch::Exact(lit) => {
                let lb: &[u8] = lit.as_bytes();
                let l_len: usize = lb.len();
                let mut i: usize = 0;
                if l_len == 0 {
                    while i < len {
                        let s: &str = unsafe { candidates.get_unchecked(i) }.as_ref();
                        unsafe {
                            *dst.add(i) = s.is_empty();
                        }
                        i += 1;
                    }
                } else {
                    let l0: u8 = unsafe { *lb.get_unchecked(0) };
                    let ll: u8 = unsafe { *lb.get_unchecked(l_len - 1) };
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        let hit: bool = b.len() == l_len
                            && unsafe { *b.get_unchecked(0) } == l0
                            && unsafe { *b.get_unchecked(l_len - 1) } == ll
                            && bytes_eq_fast(b, lb);
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                }
                true
            }
            CompiledBranch::Prefix(pre) => {
                let pb: &[u8] = pre.as_bytes();
                let p_len: usize = pb.len();
                let mut i: usize = 0;
                if p_len == 0 {
                    while i < len {
                        unsafe {
                            *dst.add(i) = true;
                        }
                        i += 1;
                    }
                } else {
                    let p0: u8 = unsafe { *pb.get_unchecked(0) };
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        let hit: bool = b.len() >= p_len
                            && unsafe { *b.get_unchecked(0) } == p0
                            && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb);
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                }
                true
            }
            CompiledBranch::Suffix(suf) => {
                let sb: &[u8] = suf.as_bytes();
                let s_len: usize = sb.len();
                let sl: u8 = unsafe { *sb.get_unchecked(s_len - 1) };
                let mut i: usize = 0;
                while i < len {
                    let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                    let blen: usize = b.len();
                    let hit: bool = blen >= s_len
                        && unsafe { *b.get_unchecked(blen - 1) } == sl
                        && bytes_eq_fast(unsafe { b.get_unchecked(blen - s_len..) }, sb);
                    unsafe {
                        *dst.add(i) = hit;
                    }
                    i += 1;
                }
                true
            }
            CompiledBranch::StarPrefix(pre) => {
                let pb: &[u8] = pre.as_bytes();
                let p_len: usize = pb.len();
                let mut i: usize = 0;
                if p_len == 0 {
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        unsafe {
                            *dst.add(i) = !contains_slash(b);
                        }
                        i += 1;
                    }
                } else {
                    let p0: u8 = unsafe { *pb.get_unchecked(0) };
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        let hit: bool = b.len() >= p_len
                            && unsafe { *b.get_unchecked(0) } == p0
                            && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb)
                            && !contains_slash(unsafe { b.get_unchecked(p_len..) });
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                }
                true
            }
            CompiledBranch::StarSuffix(suf) => {
                let sb: &[u8] = suf.as_bytes();
                let s_len: usize = sb.len();
                let sl: u8 = unsafe { *sb.get_unchecked(s_len - 1) };
                let mut i: usize = 0;
                while i < len {
                    let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                    let blen: usize = b.len();
                    let hit: bool = blen >= s_len
                        && unsafe { *b.get_unchecked(blen - 1) } == sl
                        && bytes_eq_fast(unsafe { b.get_unchecked(blen - s_len..) }, sb)
                        && !contains_slash(unsafe { b.get_unchecked(..blen - s_len) });
                    unsafe {
                        *dst.add(i) = hit;
                    }
                    i += 1;
                }
                true
            }
            CompiledBranch::DoubleStarSlashStarSuffix(suf) => {
                let sb: &[u8] = suf.as_bytes();
                let s_len: usize = sb.len();
                let min_l: usize = s_len + 1;
                let mut i: usize = 0;
                if s_len == 0 {
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        let hit: bool = !b.is_empty() && contains_slash(b);
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                } else {
                    let sl: u8 = unsafe { *sb.get_unchecked(s_len - 1) };
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        let blen: usize = b.len();
                        let hit: bool = blen >= min_l
                            && unsafe { *b.get_unchecked(blen - 1) } == sl
                            && bytes_eq_fast(unsafe { b.get_unchecked(blen - s_len..) }, sb)
                            && contains_slash(unsafe { b.get_unchecked(..blen - s_len) });
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                }
                true
            }
            CompiledBranch::PrefixStarSuffix { prefix, suffix } => {
                let pb: &[u8] = prefix.as_bytes();
                let sb: &[u8] = suffix.as_bytes();
                let p_len: usize = pb.len();
                let s_len: usize = sb.len();
                let min_l: usize = p_len + s_len;
                let p0: u8 = unsafe { *pb.get_unchecked(0) };
                let sl: u8 = unsafe { *sb.get_unchecked(s_len - 1) };
                let mut i: usize = 0;
                while i < len {
                    let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                    let blen: usize = b.len();
                    let hit: bool = blen >= min_l
                        && unsafe { *b.get_unchecked(0) } == p0
                        && unsafe { *b.get_unchecked(blen - 1) } == sl
                        && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb)
                        && bytes_eq_fast(unsafe { b.get_unchecked(blen - s_len..) }, sb)
                        && !contains_slash(unsafe { b.get_unchecked(p_len..blen - s_len) });
                    unsafe {
                        *dst.add(i) = hit;
                    }
                    i += 1;
                }
                true
            }
            CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix } => {
                let pb: &[u8] = prefix.as_bytes();
                let sb: &[u8] = suffix.as_bytes();
                let p_len: usize = pb.len();
                let s_len: usize = sb.len();
                let min_l: usize = p_len + s_len;
                let p0: u8 = unsafe { *pb.get_unchecked(0) };
                let sl: u8 = unsafe { *sb.get_unchecked(s_len - 1) };
                let mut i: usize = 0;
                while i < len {
                    let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                    let blen: usize = b.len();
                    let hit: bool = blen >= min_l
                        && unsafe { *b.get_unchecked(0) } == p0
                        && unsafe { *b.get_unchecked(blen - 1) } == sl
                        && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb)
                        && bytes_eq_fast(unsafe { b.get_unchecked(blen - s_len..) }, sb);
                    unsafe {
                        *dst.add(i) = hit;
                    }
                    i += 1;
                }
                true
            }
            CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix } => {
                let pb: &[u8] = prefix.as_bytes();
                let sb: &[u8] = suffix.as_bytes();
                let p_len: usize = pb.len();
                let s_len: usize = sb.len();
                let min_l: usize = p_len + s_len + 1;
                let p0: u8 = unsafe { *pb.get_unchecked(0) };
                let mut i: usize = 0;
                if s_len == 0 {
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        let blen: usize = b.len();
                        let hit: bool = blen >= min_l
                            && unsafe { *b.get_unchecked(0) } == p0
                            && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb)
                            && contains_slash(unsafe { b.get_unchecked(p_len..) });
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                } else {
                    let sl: u8 = unsafe { *sb.get_unchecked(s_len - 1) };
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        let blen: usize = b.len();
                        let hit: bool = blen >= min_l
                            && unsafe { *b.get_unchecked(blen - 1) } == sl
                            && unsafe { *b.get_unchecked(0) } == p0
                            && bytes_eq_fast(unsafe { b.get_unchecked(blen - s_len..) }, sb)
                            && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb)
                            && contains_slash(unsafe { b.get_unchecked(p_len..blen - s_len) });
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Evaluates a slice of candidate strings against this compiled pattern into reusable `out`.
    ///
    /// Hoists pattern metadata, anchor bitmasks, and single-branch dispatch outside the loop
    /// to eliminate repeated checks and amortize case-folding stack setup across the batch.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Candidate strings to test.
    /// - `&mut Vec<bool>` - Reusable output vector cleared and populated in input order.
    #[inline]
    pub fn match_batch_into<S>(&self, candidates: &[S], out: &mut Vec<bool>)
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
            path_aware,
            case_insensitive,
            min_len,
            first_ascii_lo,
            first_ascii_hi,
            last_ascii_lo,
            last_ascii_hi,
            branches,
            ..
        } = self;
        let pa: bool = *path_aware;
        let min_l: usize = *min_len;
        let f_lo: u64 = *first_ascii_lo;
        let f_hi: u64 = *first_ascii_hi;
        let l_lo: u64 = *last_ascii_lo;
        let l_hi: u64 = *last_ascii_hi;
        if *case_insensitive {
            if branches.len() == 1
                && let Some(spec) = extract_ci_fast_spec(unsafe { branches.get_unchecked(0) })
            {
                Self::match_batch_ci_masked(candidates, spec, min_l, dst);
                unsafe {
                    out.set_len(len);
                }
                return;
            }
            let mut stack: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
            let stack_ptr: *mut u8 = stack.as_mut_ptr().cast::<u8>();
            let single_branch: Option<&CompiledBranch> = if branches.len() == 1 {
                Some(unsafe { branches.get_unchecked(0) })
            } else {
                None
            };
            let mut i: usize = 0;
            while i < len {
                let s: &str = unsafe { candidates.get_unchecked(i) }.as_ref();
                let bytes: &[u8] = s.as_bytes();
                let blen: usize = bytes.len();
                let mut hit: bool = false;
                if blen >= min_l {
                    let mut anchor_ok: bool = true;
                    if blen > 0 {
                        let f_raw: u8 = unsafe { *bytes.get_unchecked(0) };
                        let f_low: u8 = if f_raw.wrapping_sub(b'A') <= 25 {
                            f_raw | 0x20
                        } else {
                            f_raw
                        };
                        if f_low < 128 {
                            let fw: u64 = if f_low < 64 { f_lo } else { f_hi };
                            if ((fw >> (f_low & 63)) & 1) == 0 {
                                anchor_ok = false;
                            }
                        }
                        if anchor_ok {
                            let l_raw: u8 = unsafe { *bytes.get_unchecked(blen - 1) };
                            let l_low: u8 = if l_raw.wrapping_sub(b'A') <= 25 {
                                l_raw | 0x20
                            } else {
                                l_raw
                            };
                            if l_low < 128 {
                                let lw: u64 = if l_low < 64 { l_lo } else { l_hi };
                                if ((lw >> (l_low & 63)) & 1) == 0 {
                                    anchor_ok = false;
                                }
                            }
                        }
                    }
                    if anchor_ok {
                        if blen <= 256 {
                            unsafe {
                                ascii_lowercase_simd_into(bytes, stack_ptr);
                                let lowered: &str = from_utf8_unchecked(from_raw_parts(
                                    stack_ptr.cast_const(),
                                    blen,
                                ));
                                hit = match single_branch {
                                    Some(branch) => match_branch(branch, lowered, pa),
                                    None => self.is_match_branches(lowered),
                                };
                            }
                        } else if let Some(branch) = single_branch
                            && let Some(matched) = try_match_branch_ci(branch, s)
                        {
                            hit = matched;
                        } else {
                            let lowered: String = s.to_ascii_lowercase();
                            hit = match single_branch {
                                Some(branch) => match_branch(branch, &lowered, pa),
                                None => self.is_match_branches(&lowered),
                            };
                        }
                    }
                }
                unsafe {
                    *dst.add(i) = hit;
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        if branches.len() == 1 {
            let branch: &CompiledBranch = unsafe { branches.get_unchecked(0) };
            if Self::try_match_batch_cs_fast(candidates, branch, dst) {
                unsafe {
                    out.set_len(len);
                }
                return;
            }
            let mut i: usize = 0;
            while i < len {
                let s: &str = unsafe { candidates.get_unchecked(i) }.as_ref();
                let bytes: &[u8] = s.as_bytes();
                let blen: usize = bytes.len();
                let mut hit: bool = false;
                if blen >= min_l {
                    let mut anchor_ok: bool = true;
                    let first: u8 = unsafe { *bytes.get_unchecked(0) };
                    if first < 128 {
                        let fw: u64 = if first < 64 { f_lo } else { f_hi };
                        if ((fw >> (first & 63)) & 1) == 0 {
                            anchor_ok = false;
                        }
                    }
                    if anchor_ok {
                        let last: u8 = unsafe { *bytes.get_unchecked(blen - 1) };
                        if last < 128 {
                            let lw: u64 = if last < 64 { l_lo } else { l_hi };
                            if ((lw >> (last & 63)) & 1) == 0 {
                                anchor_ok = false;
                            }
                        }
                    }
                    if anchor_ok {
                        hit = match_branch(branch, s, pa);
                    }
                }
                unsafe {
                    *dst.add(i) = hit;
                }
                i += 1;
            }
            unsafe {
                out.set_len(len);
            }
            return;
        }
        let mut i: usize = 0;
        while i < len {
            let s: &str = unsafe { candidates.get_unchecked(i) }.as_ref();
            unsafe {
                *dst.add(i) = self.is_match_raw(s);
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Returns whether a UTF-8 byte slice matches this compiled glob pattern (`false` on invalid UTF-8).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate UTF-8 byte slice.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if valid UTF-8 and matched by any compiled branch.
    #[inline]
    pub fn is_match_bytes(&self, candidate: &[u8]) -> bool {
        from_utf8(candidate).is_ok_and(|text: &str| self.is_match(text))
    }

    /// Evaluates compiled branches directly against `candidate` after length and anchor guards pass.
    ///
    /// # Arguments
    ///
    /// - `&str` - Normalized candidate string already verified against length and anchor bitmasks.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if any compiled branch matches.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn is_match_branches(&self, candidate: &str) -> bool {
        let Self {
            path_aware,
            branches,
            ..
        } = self;
        for branch in branches {
            if match_branch(branch, candidate, *path_aware) {
                return true;
            }
        }
        false
    }

    /// Evaluates compiled branches directly against `candidate` without case folding.
    ///
    /// # Arguments
    ///
    /// - `&str` - Normalized candidate string.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if any compiled branch matches.
    #[inline]
    fn is_match_raw(&self, candidate: &str) -> bool {
        let Self {
            path_aware,
            min_len,
            first_ascii_lo,
            first_ascii_hi,
            last_ascii_lo,
            last_ascii_hi,
            branches,
            ..
        } = self;
        let bytes: &[u8] = candidate.as_bytes();
        if bytes.len() < *min_len {
            return false;
        }
        if let Some(&first) = bytes.first()
            && first < 128
        {
            let word: u64 = if first < 64 {
                *first_ascii_lo
            } else {
                *first_ascii_hi
            };
            if ((word >> (first & 63)) & 1) == 0 {
                return false;
            }
        }
        if let Some(&last) = bytes.last()
            && last < 128
        {
            let word: u64 = if last < 64 {
                *last_ascii_lo
            } else {
                *last_ascii_hi
            };
            if ((word >> (last & 63)) & 1) == 0 {
                return false;
            }
        }
        for branch in branches {
            if match_branch(branch, candidate, *path_aware) {
                return true;
            }
        }
        false
    }

    /// Consumes this pattern and returns its compiled branches, path-awareness, and case-insensitivity flags.
    ///
    /// # Returns
    ///
    /// - `(Vec<CompiledBranch>, bool, bool)` - `(branches, path_aware, case_insensitive)`.
    #[inline(always)]
    pub(crate) fn into_compiled_parts(self) -> (Vec<CompiledBranch>, bool, bool) {
        let Self {
            branches,
            path_aware,
            case_insensitive,
            ..
        } = self;
        (branches, path_aware, case_insensitive)
    }

    /// Returns `Some(&str)` if this pattern consists of a single pure literal branch.
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - Exact literal text when no wildcards or alternations exist.
    #[inline(always)]
    pub(crate) fn exact_literal(&self) -> Option<&str> {
        let Self { branches, .. } = self;
        if branches.len() == 1
            && let CompiledBranch::Exact(ref lit) = branches[0]
        {
            return Some(lit.as_str());
        }
        None
    }
}

/// Parses a path-aware [`GlobPattern`] from a string slice.
impl FromStr for GlobPattern {
    type Err = GlobError;

    /// Compiles `s` as a path-aware glob pattern.
    ///
    /// # Arguments
    ///
    /// - `&str` - Source glob pattern.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Compiled matcher or syntax error.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::compile(s)
    }
}

/// Formats [`GlobPattern`] as its original pattern string.
impl fmt::Display for GlobPattern {
    /// Writes the original pattern string into `f`.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
