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
        if let Some(branches) = try_compile_simple_braces(compiled_input, path_aware)? {
            let mut min_len: usize = usize::MAX;
            for branch in &branches {
                min_len = min_len.min(branch_min_len(branch));
                Self::accumulate_anchor_masks(branch, &mut first_ascii, &mut last_ascii);
            }
            return Ok(Self {
                source: source.to_owned(),
                path_aware,
                case_insensitive,
                min_len,
                first_ascii_lo: first_ascii.0,
                first_ascii_hi: first_ascii.1,
                last_ascii_lo: last_ascii.0,
                last_ascii_hi: last_ascii.1,
                branches,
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

    /// Out-of-line case-insensitive fallback that ASCII-lowercases `candidate` into a stack or heap buffer.
    ///
    /// Keeping the 256-byte stack buffer out of [`GlobPattern::is_match`] avoids stack-frame setup on
    /// fast prefilter rejections and zero-copy simple branch matches.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate string to ASCII-lowercase and match.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if any compiled branch matches the lowercased candidate.
    #[cold]
    #[inline(never)]
    fn is_match_ci_lower_fallback(&self, candidate: &str) -> bool {
        let bytes: &[u8] = candidate.as_bytes();
        let len: usize = bytes.len();
        if len <= 256 {
            let mut stack: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
            let dst: *mut u8 = stack.as_mut_ptr().cast::<u8>();
            unsafe {
                ascii_lowercase_simd_into(bytes, dst);
                let lowered: &str = from_utf8_unchecked(from_raw_parts(dst.cast_const(), len));
                return self.is_match_branches(lowered);
            }
        }
        let lowered: String = candidate.to_ascii_lowercase();
        self.is_match_branches(&lowered)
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
            let mut all_handled: bool = true;
            for branch in branches {
                match try_match_branch_ci(branch, candidate) {
                    Some(true) => return true,
                    Some(false) => {}
                    None => {
                        all_handled = false;
                        break;
                    }
                }
            }
            if all_handled {
                return false;
            }
            return self.is_match_ci_lower_fallback(candidate);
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
    /// - `bool` - Whether single-segment wildcards exclude `/`.
    /// - `*mut bool` - Destination buffer with capacity `>= candidates.len()`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if handled directly, `false` to fall back to general matching.
    #[inline]
    fn try_match_batch_cs_fast<S>(
        candidates: &[S],
        branch: &CompiledBranch,
        path_aware: bool,
        dst: *mut bool,
    ) -> bool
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
            CompiledBranch::Contains(sub) => {
                let needle: &[u8] = sub.as_bytes();
                let nlen: usize = needle.len();
                let mut i: usize = 0;
                while i < len {
                    let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                    let hit: bool = b.len() >= nlen && find_bytes(b, needle).is_some();
                    unsafe {
                        *dst.add(i) = hit;
                    }
                    i += 1;
                }
                true
            }
            CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { mid, suffix } => {
                let mb: &[u8] = mid.as_bytes();
                let sb: &[u8] = suffix.as_bytes();
                let m_len: usize = mb.len();
                let s_len: usize = sb.len();
                let min_l: usize = m_len + s_len + 1;
                let mut i: usize = 0;
                if s_len == 0 {
                    while i < len {
                        let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                        let hit: bool = b.len() >= min_l
                            && match find_bytes(b, mb) {
                                Some(pos) => {
                                    contains_slash(unsafe { b.get_unchecked(pos + m_len..) })
                                }
                                None => false,
                            };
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
                            && match find_bytes(unsafe { b.get_unchecked(..blen - s_len) }, mb) {
                                Some(pos) => contains_slash(unsafe {
                                    b.get_unchecked(pos + m_len..blen - s_len)
                                }),
                                None => false,
                            };
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                }
                true
            }
            CompiledBranch::WildAnchors {
                prefix,
                suffix,
                min_len,
                steps,
                tail_dstar,
                tail_split_idx,
            } => {
                let pb: &[u8] = prefix.as_bytes();
                let sb: &[u8] = suffix.as_bytes();
                let p_len: usize = pb.len();
                let s_len: usize = sb.len();
                let min_l: usize = *min_len;
                let p0: u8 = if p_len > 0 {
                    unsafe { *pb.get_unchecked(0) }
                } else {
                    0
                };
                let sl: u8 = if s_len > 0 {
                    unsafe { *sb.get_unchecked(s_len - 1) }
                } else {
                    0
                };
                let mut i: usize = 0;
                while i < len {
                    let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
                    let blen: usize = b.len();
                    let hit: bool = blen >= min_l
                        && (p_len == 0
                            || (unsafe { *b.get_unchecked(0) } == p0
                                && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb)))
                        && (s_len == 0
                            || (unsafe { *b.get_unchecked(blen - 1) } == sl
                                && bytes_eq_fast(unsafe { b.get_unchecked(blen - s_len..) }, sb)))
                        && match_wild_anchors(steps, *tail_dstar, *tail_split_idx, unsafe {
                            b.get_unchecked(p_len..blen - s_len)
                        });
                    unsafe {
                        *dst.add(i) = hit;
                    }
                    i += 1;
                }
                true
            }
            CompiledBranch::Tokens {
                prefix,
                suffix,
                min_len,
                tokens,
                classes,
                fixed_ops,
                fixed_non_ascii_capable,
                wild_anchors,
            } => {
                let pb: &[u8] = prefix.as_bytes();
                let sb: &[u8] = suffix.as_bytes();
                let p_len: usize = pb.len();
                let s_len: usize = sb.len();
                let min_l: usize = *min_len;
                let p0: u8 = if p_len > 0 {
                    unsafe { *pb.get_unchecked(0) }
                } else {
                    0
                };
                let sl: u8 = if s_len > 0 {
                    unsafe { *sb.get_unchecked(s_len - 1) }
                } else {
                    0
                };
                let mut i: usize = 0;
                if !fixed_ops.is_empty() {
                    let non_asc: bool = *fixed_non_ascii_capable;
                    while i < len {
                        let s: &str = unsafe { candidates.get_unchecked(i) }.as_ref();
                        let b: &[u8] = s.as_bytes();
                        let blen: usize = b.len();
                        let hit: bool = (blen == min_l || (non_asc && blen > min_l))
                            && (p_len == 0
                                || (unsafe { *b.get_unchecked(0) } == p0
                                    && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb)))
                            && (s_len == 0
                                || (unsafe { *b.get_unchecked(blen - 1) } == sl
                                    && bytes_eq_fast(
                                        unsafe { b.get_unchecked(blen - s_len..) },
                                        sb,
                                    )))
                            && match_fixed_ascii_ops(
                                fixed_ops,
                                classes,
                                tokens,
                                non_asc,
                                unsafe { s.get_unchecked(p_len..blen - s_len) },
                                path_aware,
                            );
                        unsafe {
                            *dst.add(i) = hit;
                        }
                        i += 1;
                    }
                } else {
                    while i < len {
                        let s: &str = unsafe { candidates.get_unchecked(i) }.as_ref();
                        let b: &[u8] = s.as_bytes();
                        let blen: usize = b.len();
                        let hit: bool = blen >= min_l
                            && (p_len == 0
                                || (unsafe { *b.get_unchecked(0) } == p0
                                    && bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, pb)))
                            && (s_len == 0
                                || (unsafe { *b.get_unchecked(blen - 1) } == sl
                                    && bytes_eq_fast(
                                        unsafe { b.get_unchecked(blen - s_len..) },
                                        sb,
                                    )))
                            && match_tokens_anchored(
                                tokens,
                                classes,
                                wild_anchors,
                                unsafe { s.get_unchecked(p_len..blen - s_len) },
                                path_aware,
                            );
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

    /// Lowercases 8 ASCII bytes packed in a little-endian `u64` without carries across byte lanes.
    ///
    /// # Arguments
    ///
    /// - `u64` - Little-endian 8-byte word.
    ///
    /// # Returns
    ///
    /// - `u64` - Word with ASCII uppercase letters (`A..=Z`) folded to lowercase (`a..=z`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn swar_lower_u64(word: u64) -> u64 {
        let ascii: u64 = word & 0x7F7F_7F7F_7F7F_7F7F;
        let ge_a: u64 = ascii.wrapping_add(0x3F3F_3F3F_3F3F_3F3F);
        let gt_z: u64 = ascii.wrapping_add(0x2525_2525_2525_2525);
        let is_upper: u64 = ((!word) & (ge_a & (!gt_z))) & SWAR_HI;
        word | (is_upper >> 2)
    }

    /// Executes a hoisted batch matcher for homogeneous multi-branch suffix patterns (2..=16 branches).
    ///
    /// Evaluates shared prefix once per candidate and filters trailing extensions via a 256-bit
    /// last-byte or last-2-byte hash mask plus packed `u64` tail comparisons without full-string lowercasing.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Candidate strings to evaluate.
    /// - `*mut bool` - Destination buffer with capacity `>= candidates.len()`.
    /// - `&[u8]` - Shared literal prefix bytes (may be empty).
    /// - `u8` - Slash constraint mode (`0` = forbid `/`, `1` = require `/`, `2` = unrestricted).
    /// - `(&[u64; 16], &[u64; 16])` - Packed suffix words and masks.
    /// - `(&[u8; 16], &[&[u8]; 16], usize)` - Suffix lengths, byte slices, and count.
    /// - `(&[u64; 4], bool, usize)` - `(filter_bits, use_last2, min_candidate_len)`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn match_batch_multi_suffix_core<S, const CI: bool>(
        candidates: &[S],
        dst: *mut bool,
        prefix: &[u8],
        mode: u8,
        suf_packed: (&[u64; 16], &[u64; 16]),
        suf_meta: (&[u8; 16], &[&[u8]; 16], usize),
        filter: (&[u64; 4], bool, usize),
    ) where
        S: AsRef<str>,
    {
        let (suf_words, suf_masks): (&[u64; 16], &[u64; 16]) = suf_packed;
        let (suf_lens, suf_slices, n_sufs): (&[u8; 16], &[&[u8]; 16], usize) = suf_meta;
        let (filter_bits, use_last2, min_l): (&[u64; 4], bool, usize) = filter;
        let p_len: usize = prefix.len();
        let p0: u8 = if p_len > 0 {
            unsafe { *prefix.get_unchecked(0) }
        } else {
            0
        };
        let extra_slash: usize = usize::from(mode == 1);
        let len: usize = candidates.len();
        let mut i: usize = 0;
        while i < len {
            let b: &[u8] = unsafe { candidates.get_unchecked(i) }.as_ref().as_bytes();
            let blen: usize = b.len();
            let mut hit: bool = false;
            if blen >= min_l {
                if p_len > 0 {
                    let b0: u8 = unsafe { *b.get_unchecked(0) };
                    let first_match: bool = if CI {
                        let f: u8 = if b0.wrapping_sub(b'A') <= 25 {
                            b0 | 0x20
                        } else {
                            b0
                        };
                        f == p0
                    } else {
                        b0 == p0
                    };
                    if !first_match {
                        unsafe {
                            *dst.add(i) = false;
                        }
                        i += 1;
                        continue;
                    }
                }
                if blen >= 8 {
                    let raw_tail: u64 = u64::from_le(unsafe {
                        read_unaligned(b.as_ptr().add(blen - 8).cast::<u64>())
                    });
                    let tail: u64 = if CI {
                        Self::swar_lower_u64(raw_tail)
                    } else {
                        raw_tail
                    };
                    let filter_idx: usize = if use_last2 {
                        let pair: u32 = ((tail >> 48) as u16) as u32;
                        (pair.wrapping_mul(0x9E37_79B1) >> 24) as usize
                    } else {
                        (tail >> 56) as usize
                    };
                    if ((unsafe { *filter_bits.get_unchecked(filter_idx >> 6) }
                        >> (filter_idx & 63))
                        & 1)
                        != 0
                    {
                        let prefix_ok: bool = if p_len == 0 {
                            true
                        } else if CI {
                            bytes_eq_ci_lower(unsafe { b.get_unchecked(..p_len) }, prefix)
                        } else {
                            bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, prefix)
                        };
                        if prefix_ok {
                            let mut j: usize = 0;
                            while j < n_sufs {
                                let sw: u64 = unsafe { *suf_words.get_unchecked(j) };
                                let sm: u64 = unsafe { *suf_masks.get_unchecked(j) };
                                if (tail & sm) == sw {
                                    let s_len: usize =
                                        usize::from(unsafe { *suf_lens.get_unchecked(j) });
                                    if blen >= p_len + s_len + extra_slash {
                                        let mid: &[u8] =
                                            unsafe { b.get_unchecked(p_len..blen - s_len) };
                                        let slash_ok: bool = if mode == 0 {
                                            !contains_slash(mid)
                                        } else if mode == 1 {
                                            contains_slash(mid)
                                        } else {
                                            true
                                        };
                                        if slash_ok {
                                            hit = true;
                                            break;
                                        }
                                    }
                                }
                                j += 1;
                            }
                        }
                    }
                } else {
                    let prefix_ok: bool = if p_len == 0 {
                        true
                    } else if CI {
                        bytes_eq_ci_lower(unsafe { b.get_unchecked(..p_len) }, prefix)
                    } else {
                        bytes_eq_fast(unsafe { b.get_unchecked(..p_len) }, prefix)
                    };
                    if prefix_ok {
                        let mut j: usize = 0;
                        while j < n_sufs {
                            let sb: &[u8] = unsafe { suf_slices.get_unchecked(j) };
                            let s_len: usize = sb.len();
                            if blen >= p_len + s_len + extra_slash {
                                let tail_slice: &[u8] = unsafe { b.get_unchecked(blen - s_len..) };
                                let suf_ok: bool = if CI {
                                    bytes_eq_ci_lower(tail_slice, sb)
                                } else {
                                    bytes_eq_fast(tail_slice, sb)
                                };
                                if suf_ok {
                                    let mid: &[u8] =
                                        unsafe { b.get_unchecked(p_len..blen - s_len) };
                                    let slash_ok: bool = if mode == 0 {
                                        !contains_slash(mid)
                                    } else if mode == 1 {
                                        contains_slash(mid)
                                    } else {
                                        true
                                    };
                                    if slash_ok {
                                        hit = true;
                                        break;
                                    }
                                }
                            }
                            j += 1;
                        }
                    }
                }
            }
            unsafe {
                *dst.add(i) = hit;
            }
            i += 1;
        }
    }

    /// Attempts to evaluate a multi-branch suffix brace pattern via a hoisted prefix + packed-suffix batch loop.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Candidate strings to evaluate.
    /// - `*mut bool` - Destination buffer with capacity `>= candidates.len()`.
    /// - `bool` - Whether ASCII case-insensitive matching is active.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if handled by the multi-branch suffix fast path, `false` to fall back.
    #[inline]
    fn try_match_batch_multi_suffix<S>(
        &self,
        candidates: &[S],
        dst: *mut bool,
        case_insensitive: bool,
    ) -> bool
    where
        S: AsRef<str>,
    {
        let Self { branches, .. } = self;
        let n_sufs: usize = branches.len();
        if !(2..=16).contains(&n_sufs) {
            return false;
        }
        let (mode, prefix): (u8, &[u8]) = match unsafe { branches.get_unchecked(0) } {
            CompiledBranch::StarSuffix(_) => (0, b""),
            CompiledBranch::PrefixStarSuffix { prefix, .. } => (0, prefix.as_bytes()),
            CompiledBranch::DoubleStarSlashStarSuffix(_) => (1, b""),
            CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, .. } => {
                (1, prefix.as_bytes())
            }
            CompiledBranch::Suffix(_) => (2, b""),
            CompiledBranch::PrefixDoubleStarSuffix { prefix, .. } => (2, prefix.as_bytes()),
            _ => return false,
        };
        let mut suf_words: [u64; 16] = [0u64; 16];
        let mut suf_masks: [u64; 16] = [0u64; 16];
        let mut suf_lens: [u8; 16] = [0u8; 16];
        let mut suf_slices: [&[u8]; 16] = [b""; 16];
        let mut min_suf_len: usize = usize::MAX;
        let mut idx: usize = 0;
        while idx < n_sufs {
            let (b_mode, b_pre, b_suf): (u8, &[u8], &[u8]) =
                match unsafe { branches.get_unchecked(idx) } {
                    CompiledBranch::StarSuffix(s) => (0, b"", s.as_bytes()),
                    CompiledBranch::PrefixStarSuffix {
                        prefix: p,
                        suffix: s,
                    } => (0, p.as_bytes(), s.as_bytes()),
                    CompiledBranch::DoubleStarSlashStarSuffix(s) => (1, b"", s.as_bytes()),
                    CompiledBranch::PrefixDoubleStarSlashStarSuffix {
                        prefix: p,
                        suffix: s,
                    } => (1, p.as_bytes(), s.as_bytes()),
                    CompiledBranch::Suffix(s) => (2, b"", s.as_bytes()),
                    CompiledBranch::PrefixDoubleStarSuffix {
                        prefix: p,
                        suffix: s,
                    } => (2, p.as_bytes(), s.as_bytes()),
                    _ => return false,
                };
            let slen: usize = b_suf.len();
            if (b_mode != mode || b_pre != prefix) || (slen == 0 || slen > 8) {
                return false;
            }
            let mut buf: [u8; 8] = [0u8; 8];
            buf[8 - slen..].copy_from_slice(b_suf);
            suf_words[idx] = u64::from_le_bytes(buf);
            suf_masks[idx] = !0u64 << ((8 - slen) * 8);
            suf_lens[idx] = slen as u8;
            suf_slices[idx] = b_suf;
            if slen < min_suf_len {
                min_suf_len = slen;
            }
            idx += 1;
        }
        let use_last2: bool = min_suf_len >= 2;
        let mut filter_bits: [u64; 4] = [0u64; 4];
        let mut fi: usize = 0;
        while fi < n_sufs {
            let sb: &[u8] = suf_slices[fi];
            let slen: usize = sb.len();
            let bit: usize = if use_last2 {
                let p: u8 = sb[slen - 2];
                let l: u8 = sb[slen - 1];
                let pair: u32 = u32::from(p) | (u32::from(l) << 8);
                (pair.wrapping_mul(0x9E37_79B1) >> 24) as usize
            } else {
                sb[slen - 1] as usize
            };
            filter_bits[bit >> 6] |= 1u64 << (bit & 63);
            fi += 1;
        }
        let min_l: usize = prefix.len() + min_suf_len + usize::from(mode == 1);
        if case_insensitive {
            Self::match_batch_multi_suffix_core::<S, true>(
                candidates,
                dst,
                prefix,
                mode,
                (&suf_words, &suf_masks),
                (&suf_lens, &suf_slices, n_sufs),
                (&filter_bits, use_last2, min_l),
            );
        } else {
            Self::match_batch_multi_suffix_core::<S, false>(
                candidates,
                dst,
                prefix,
                mode,
                (&suf_words, &suf_masks),
                (&suf_lens, &suf_slices, n_sufs),
                (&filter_bits, use_last2, min_l),
            );
        }
        true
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
            if branches.len() > 1 && self.try_match_batch_multi_suffix(candidates, dst, true) {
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
            let all_ci_direct: bool = branches
                .iter()
                .all(|b: &CompiledBranch| try_match_branch_ci(b, "").is_some());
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
                        if let Some(branch) = single_branch
                            && let Some(matched) = try_match_branch_ci(branch, s)
                        {
                            hit = matched;
                        } else if all_ci_direct {
                            for branch in branches {
                                if let Some(true) = try_match_branch_ci(branch, s) {
                                    hit = true;
                                    break;
                                }
                            }
                        } else if blen <= 256 {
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
            if Self::try_match_batch_cs_fast(candidates, branch, pa, dst) {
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
        if self.try_match_batch_multi_suffix(candidates, dst, false) {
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
        let &Self {
            min_len,
            case_insensitive,
            first_ascii_lo,
            first_ascii_hi,
            last_ascii_lo,
            last_ascii_hi,
            ..
        } = self;
        let blen: usize = candidate.len();
        if blen < min_len {
            return false;
        }
        if blen > 0 {
            let f_raw: u8 = unsafe { *candidate.get_unchecked(0) };
            let f_chk: u8 = if case_insensitive && f_raw.wrapping_sub(b'A') <= 25 {
                f_raw | 0x20
            } else {
                f_raw
            };
            if f_chk < 128 {
                let fw: u64 = if f_chk < 64 {
                    first_ascii_lo
                } else {
                    first_ascii_hi
                };
                if ((fw >> (f_chk & 63)) & 1) == 0 {
                    return false;
                }
            }
            let l_raw: u8 = unsafe { *candidate.get_unchecked(blen - 1) };
            let l_chk: u8 = if case_insensitive && l_raw.wrapping_sub(b'A') <= 25 {
                l_raw | 0x20
            } else {
                l_raw
            };
            if l_chk < 128 {
                let lw: u64 = if l_chk < 64 {
                    last_ascii_lo
                } else {
                    last_ascii_hi
                };
                if ((lw >> (l_chk & 63)) & 1) == 0 {
                    return false;
                }
            }
        }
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
