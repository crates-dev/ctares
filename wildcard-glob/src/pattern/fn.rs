use super::*;

/// Expands top-level and nested `{a,b}` brace alternations into concrete branch strings.
///
/// # Arguments
///
/// - `&str` - Raw glob pattern string.
///
/// # Returns
///
/// - `Result<Vec<String>, GlobError>` - Expanded pattern strings or a syntax/limit error.
pub(crate) fn expand_braces(pattern: &str) -> Result<Vec<String>, GlobError> {
    let bytes: &[u8] = pattern.as_bytes();
    let len: usize = bytes.len();
    let mut open_idx: usize = 0;
    let mut brace_span: Option<(usize, usize)> = None;
    let mut depth: usize = 0;
    let mut in_class: bool = false;
    let mut idx: usize = 0;
    while idx < len {
        let b: u8 = bytes[idx];
        if b == b'\\' {
            if idx + 1 >= len {
                return Err(GlobError::TrailingEscape);
            }
            let next_len: usize = pattern[idx + 1..].chars().next().map_or(1, char::len_utf8);
            idx += 1 + next_len;
            continue;
        }
        if in_class {
            if b == b']' {
                in_class = false;
            }
            idx += 1;
            continue;
        }
        if b == b'[' {
            in_class = true;
            idx += 1;
            continue;
        }
        if b == b'{' {
            if depth == 0 {
                open_idx = idx;
            }
            depth += 1;
        } else if b == b'}' {
            if depth == 0 {
                return Err(GlobError::UnmatchedCloseBrace);
            }
            depth -= 1;
            if depth == 0 {
                brace_span = Some((open_idx, idx));
                break;
            }
        }
        idx += 1;
    }
    if in_class {
        return Err(GlobError::UnclosedClass);
    }
    if depth != 0 {
        return Err(GlobError::UnclosedBrace);
    }
    let Some((start, end)) = brace_span else {
        return Ok(vec![pattern.to_owned()]);
    };
    let prefix: &str = &pattern[..start];
    let suffix: &str = &pattern[end + 1..];
    let mut alternatives: Vec<&str> = Vec::new();
    let mut alt_start: usize = start + 1;
    let mut nested_depth: usize = 0;
    let mut inner_class: bool = false;
    let mut pos: usize = start + 1;
    while pos < end {
        let b: u8 = bytes[pos];
        if b == b'\\' {
            let next_len: usize = pattern[pos + 1..end]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
            pos += 1 + next_len;
            continue;
        }
        if inner_class {
            if b == b']' {
                inner_class = false;
            }
            pos += 1;
            continue;
        }
        if b == b'[' {
            inner_class = true;
        } else if b == b'{' {
            nested_depth += 1;
        } else if b == b'}' {
            nested_depth = nested_depth.saturating_sub(1);
        } else if b == b',' && nested_depth == 0 {
            alternatives.push(&pattern[alt_start..pos]);
            alt_start = pos + 1;
        }
        pos += 1;
    }
    alternatives.push(&pattern[alt_start..end]);
    let mut expanded: Vec<String> = Vec::with_capacity(alternatives.len());
    let mut combined: String = String::new();
    for alt in alternatives {
        combined.clear();
        combined.reserve(prefix.len() + alt.len() + suffix.len());
        combined.push_str(prefix);
        combined.push_str(alt);
        combined.push_str(suffix);
        let sub: Vec<String> = expand_braces(&combined)?;
        if expanded.len().saturating_add(sub.len()) > MAX_BRACE_BRANCHES {
            return Err(GlobError::ExpansionLimitExceeded);
        }
        expanded.extend(sub);
    }
    Ok(expanded)
}

/// Builds a [`CharClass`] with a pre-negated 128-bit ASCII bitset and fallback non-ASCII ranges.
///
/// # Arguments
///
/// - `bool` - Whether the character class is negated.
/// - `&[(char, char)]` - Parsed inclusive character ranges.
///
/// # Returns
///
/// - `CharClass` - Compiled O(1) ASCII + Unicode character class.
fn build_char_class(negated: bool, ranges: &[(char, char)]) -> CharClass {
    let mut ascii_lo: u64 = 0;
    let mut ascii_hi: u64 = 0;
    let mut non_ascii: Vec<(char, char)> = Vec::new();
    for &(lo, hi) in ranges {
        let lo_u32: u32 = lo as u32;
        let hi_u32: u32 = hi as u32;
        if lo_u32 < 128 {
            let asc_end: u32 = hi_u32.min(127);
            let mut c: u32 = lo_u32;
            while c <= asc_end {
                if c < 64 {
                    ascii_lo |= 1u64 << c;
                } else {
                    ascii_hi |= 1u64 << (c - 64);
                }
                c += 1;
            }
        }
        if hi_u32 >= 128 {
            let non_lo: char = if lo_u32 < 128 { char::from(128u8) } else { lo };
            non_ascii.push((non_lo, hi));
        }
    }
    if negated {
        ascii_lo = !ascii_lo;
        ascii_hi = !ascii_hi;
    }
    CharClass {
        ascii_lo,
        ascii_hi,
        negated,
        non_ascii,
    }
}

/// Decodes the UTF-8 character starting at byte offset `idx` in `pattern`.
///
/// # Arguments
///
/// - `&str` - Source UTF-8 string slice.
/// - `&[u8]` - Raw byte view of `pattern`.
/// - `usize` - Valid UTF-8 character boundary offset within `pattern`.
///
/// # Returns
///
/// - `char` - Decoded Unicode scalar value at `idx`.
#[inline(always)]
fn char_at(pattern: &str, bytes: &[u8], idx: usize) -> char {
    if bytes[idx] < 128 {
        char::from(bytes[idx])
    } else {
        pattern[idx..].chars().next().unwrap_or_default()
    }
}

/// Reads one possibly backslash-escaped character inside a `[...]` class and advances `idx`.
///
/// # Arguments
///
/// - `&str` - Source UTF-8 pattern string.
/// - `&[u8]` - Raw byte view of `pattern`.
/// - `&mut usize` - Current byte cursor, advanced past the consumed character.
///
/// # Returns
///
/// - `char` - Decoded character value.
#[inline(always)]
fn read_class_char(pattern: &str, bytes: &[u8], idx: &mut usize) -> char {
    if bytes[*idx] == b'\\' {
        *idx += 1;
    }
    let ch: char = char_at(pattern, bytes, *idx);
    *idx += ch.len_utf8();
    ch
}

/// Collects a slice of pure `GlobToken::Literal` tokens into a `String`, or returns `None`.
///
/// # Arguments
///
/// - `&[GlobToken]` - Candidate literal token slice.
///
/// # Returns
///
/// - `Option<String>` - Literal string if every token is `GlobToken::Literal`.
#[inline]
fn collect_literals(tokens: &[GlobToken]) -> Option<String> {
    let mut out: String = String::with_capacity(tokens.len());
    for tok in tokens {
        match tok {
            GlobToken::Literal(c) => out.push(*c),
            _ => return None,
        }
    }
    Some(out)
}

/// Returns the byte offset of the first `/` in `bytes`, or `None` if absent.
///
/// # Arguments
///
/// - `&[u8]` - Byte slice to scan.
///
/// # Returns
///
/// - `Option<usize>` - First index of `b'/'`, or `None`.
#[inline(always)]
fn find_slash(bytes: &[u8]) -> Option<usize> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut i: usize = 0;
    #[cfg(target_endian = "little")]
    while i + 8 <= len {
        let word: u64 = unsafe { ptr.add(i).cast::<u64>().read_unaligned() };
        let xor: u64 = word ^ SWAR_SLASH;
        let has_zero: u64 = xor.wrapping_sub(SWAR_LO) & !xor & SWAR_HI;
        if has_zero != 0 {
            return Some(i + ((has_zero.trailing_zeros() as usize) >> 3));
        }
        i += 8;
    }
    while i < len {
        if unsafe { *ptr.add(i) } == PATH_SEP_BYTE {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Returns whether `bytes` contains at least one `/` byte.
///
/// # Arguments
///
/// - `&[u8]` - Byte slice to scan.
///
/// # Returns
///
/// - `bool` - `true` when `b'/'` appears in `bytes`.
#[inline(always)]
fn contains_slash(bytes: &[u8]) -> bool {
    find_slash(bytes).is_some()
}

/// Finds the first occurrence of non-empty `needle` inside `haystack` (`needle.len() <= haystack.len()`).
///
/// # Arguments
///
/// - `&[u8]` - Haystack byte slice (`haystack.len() >= needle.len()`).
/// - `&[u8]` - Non-empty needle byte slice.
///
/// # Returns
///
/// - `Option<usize>` - Starting offset of the first match, or `None`.
#[inline(always)]
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let nlen: usize = needle.len();
    let hlen: usize = haystack.len();
    let first: u8 = unsafe { *needle.get_unchecked(0) };
    let last_idx: usize = nlen - 1;
    let last: u8 = unsafe { *needle.get_unchecked(last_idx) };
    let limit: usize = hlen - nlen;
    let hptr: *const u8 = haystack.as_ptr();
    let mut i: usize = 0;
    #[cfg(target_endian = "little")]
    {
        let splat: u64 = u64::from(first).wrapping_mul(SWAR_LO);
        while i + 8 <= limit + 1 {
            let word: u64 = unsafe { hptr.add(i).cast::<u64>().read_unaligned() };
            let xor: u64 = word ^ splat;
            let mut hits: u64 = xor.wrapping_sub(SWAR_LO) & !xor & SWAR_HI;
            while hits != 0 {
                let off: usize = i + ((hits.trailing_zeros() as usize) >> 3);
                if unsafe { *hptr.add(off + last_idx) } == last
                    && unsafe { haystack.get_unchecked(off..off + nlen) } == needle
                {
                    return Some(off);
                }
                hits &= hits - 1;
            }
            i += 8;
        }
    }
    while i <= limit {
        if unsafe { *hptr.add(i) } == first
            && unsafe { *hptr.add(i + last_idx) } == last
            && unsafe { haystack.get_unchecked(i..i + nlen) } == needle
        {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Builds a specialized or general `CompiledBranch` after stripping leading and trailing literal runs.
///
/// # Arguments
///
/// - `Vec<GlobToken>` - Full token sequence.
/// - `Vec<CharClass>` - Character class table.
/// - `bool` - Whether single-segment wildcards stop at `/`.
///
/// # Returns
///
/// - `CompiledBranch` - Compiled branch with prefix/suffix guards or specialized fast path.
fn build_tokens_branch(
    tokens: Vec<GlobToken>,
    classes: Vec<CharClass>,
    path_aware: bool,
) -> CompiledBranch {
    let mut pre_end: usize = 0;
    let mut prefix: String = String::new();
    for tok in &tokens {
        match tok {
            GlobToken::Literal(ch) => {
                prefix.push(*ch);
                pre_end += 1;
            }
            _ => break,
        }
    }
    let mut suf_start: usize = tokens.len();
    let mut rev_suffix: Vec<char> = Vec::new();
    for tok in tokens[pre_end..].iter().rev() {
        match tok {
            GlobToken::Literal(ch) => {
                rev_suffix.push(*ch);
                suf_start -= 1;
            }
            _ => break,
        }
    }
    let suffix: String = rev_suffix.into_iter().rev().collect();
    let mid_tokens: Vec<GlobToken> = tokens[pre_end..suf_start].to_vec();
    let mlen: usize = mid_tokens.len();
    if path_aware && !contains_slash(suffix.as_bytes()) {
        if mlen == 3
            && mid_tokens[0] == GlobToken::DoubleStar
            && mid_tokens[1] == GlobToken::Literal(PATH_SEP)
            && mid_tokens[2] == GlobToken::Star
        {
            return CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix };
        }
        if prefix.is_empty()
            && mlen >= 5
            && mid_tokens[0] == GlobToken::DoubleStar
            && mid_tokens[mlen - 3] == GlobToken::DoubleStar
            && mid_tokens[mlen - 2] == GlobToken::Literal(PATH_SEP)
            && mid_tokens[mlen - 1] == GlobToken::Star
            && let Some(mid) = collect_literals(&mid_tokens[1..mlen - 3])
        {
            return CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { mid, suffix };
        }
    }
    if path_aware
        && mlen >= 3
        && mid_tokens[0] == GlobToken::Star
        && mid_tokens[mlen - 1] == GlobToken::Star
        && let Some(mid) = collect_literals(&mid_tokens[1..mlen - 1])
        && let Some(slash_offset) = find_slash(mid.as_bytes())
    {
        return CompiledBranch::PrefixStarSlashMidStarSuffix {
            prefix,
            mid,
            slash_offset,
            suffix,
        };
    }
    let mut min_mid_bytes: usize = 0;
    for tok in &mid_tokens {
        match tok {
            GlobToken::Literal(ch) => min_mid_bytes += ch.len_utf8(),
            GlobToken::AnyChar | GlobToken::Class(_) => min_mid_bytes += 1,
            GlobToken::Star | GlobToken::DoubleStar => {}
        }
    }
    CompiledBranch::Tokens {
        min_len: prefix.len() + suffix.len() + min_mid_bytes,
        prefix,
        suffix,
        tokens: mid_tokens,
        classes,
    }
}

/// Compiles one brace-free glob pattern string into an optimized [`CompiledBranch`].
///
/// # Arguments
///
/// - `&str` - Brace-free pattern string.
/// - `bool` - Whether `*` and `?` stop at path separators (`/`).
///
/// # Returns
///
/// - `Result<CompiledBranch, GlobError>` - Compiled branch representation or syntax error.
pub(crate) fn compile_branch(pattern: &str, path_aware: bool) -> Result<CompiledBranch, GlobError> {
    let bytes: &[u8] = pattern.as_bytes();
    let len: usize = bytes.len();
    let mut tokens: Vec<GlobToken> = Vec::with_capacity(len);
    let mut classes: Vec<CharClass> = Vec::new();
    let mut idx: usize = 0;
    while idx < len {
        let ch: char = char_at(pattern, bytes, idx);
        let ch_len: usize = ch.len_utf8();
        match ch {
            '\\' => {
                idx += 1;
                let esc: char = char_at(pattern, bytes, idx);
                tokens.push(GlobToken::Literal(esc));
                idx += esc.len_utf8();
            }
            '?' => {
                tokens.push(GlobToken::AnyChar);
                idx += 1;
            }
            '*' => {
                let mut is_double: bool = false;
                while idx + 1 < len && bytes[idx + 1] == b'*' {
                    is_double = true;
                    idx += 1;
                }
                let tok: GlobToken = if is_double || !path_aware {
                    GlobToken::DoubleStar
                } else {
                    GlobToken::Star
                };
                tokens.push(tok);
                idx += 1;
            }
            '[' => {
                idx += 1;
                let negated: bool = bytes[idx] == b'!' || bytes[idx] == b'^';
                if negated {
                    idx += 1;
                }
                let mut ranges: Vec<(char, char)> = Vec::new();
                let mut closed: bool = false;
                let mut first_in_class: bool = true;
                while idx < len {
                    if bytes[idx] == b']' && !first_in_class {
                        closed = true;
                        idx += 1;
                        break;
                    }
                    first_in_class = false;
                    let start_ch: char = read_class_char(pattern, bytes, &mut idx);
                    if idx + 1 < len && bytes[idx] == b'-' && bytes[idx + 1] != b']' {
                        idx += 1;
                        let end_ch: char = read_class_char(pattern, bytes, &mut idx);
                        if start_ch > end_ch {
                            return Err(GlobError::InvalidRange);
                        }
                        ranges.push((start_ch, end_ch));
                    } else {
                        ranges.push((start_ch, start_ch));
                    }
                }
                if !closed {
                    return Err(GlobError::UnclosedClass);
                }
                let cls_idx: u16 = classes.len() as u16;
                classes.push(build_char_class(negated, &ranges));
                tokens.push(GlobToken::Class(cls_idx));
            }
            other => {
                tokens.push(GlobToken::Literal(other));
                idx += ch_len;
            }
        }
    }
    if let Some(exact) = collect_literals(&tokens) {
        return Ok(CompiledBranch::Exact(exact));
    }
    let last_idx: usize = tokens.len() - 1;
    if let Some(prefix) = collect_literals(&tokens[..last_idx]) {
        match tokens[last_idx] {
            GlobToken::DoubleStar => return Ok(CompiledBranch::Prefix(prefix)),
            GlobToken::Star => return Ok(CompiledBranch::StarPrefix(prefix)),
            _ => {}
        }
    }
    if let Some(suffix) = collect_literals(&tokens[1..]) {
        match tokens[0] {
            GlobToken::DoubleStar => return Ok(CompiledBranch::Suffix(suffix)),
            GlobToken::Star => return Ok(CompiledBranch::StarSuffix(suffix)),
            _ => {}
        }
    }
    if tokens.len() >= 3
        && tokens[0] == GlobToken::DoubleStar
        && tokens[last_idx] == GlobToken::DoubleStar
        && let Some(mid) = collect_literals(&tokens[1..last_idx])
    {
        return Ok(CompiledBranch::Contains(mid));
    }
    if tokens.len() >= 3
        && tokens[0] == GlobToken::DoubleStar
        && tokens[1] == GlobToken::Literal(PATH_SEP)
        && tokens[2] == GlobToken::Star
        && let Some(suffix) = collect_literals(&tokens[3..])
        && !suffix.as_bytes().contains(&PATH_SEP_BYTE)
    {
        return Ok(CompiledBranch::DoubleStarSlashStarSuffix(suffix));
    }
    let mut wild_is_double: Option<bool> = None;
    let mut single_wild: bool = true;
    let mut prefix: String = String::new();
    let mut suffix: String = String::new();
    for tok in &tokens {
        match *tok {
            GlobToken::Literal(c) => {
                if wild_is_double.is_some() {
                    suffix.push(c);
                } else {
                    prefix.push(c);
                }
            }
            GlobToken::Star | GlobToken::DoubleStar => {
                if wild_is_double.is_some() {
                    single_wild = false;
                    break;
                }
                wild_is_double = Some(*tok == GlobToken::DoubleStar);
            }
            _ => {
                single_wild = false;
                break;
            }
        }
    }
    if single_wild {
        return if wild_is_double == Some(true) {
            Ok(CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix })
        } else {
            Ok(CompiledBranch::PrefixStarSuffix { prefix, suffix })
        };
    }
    Ok(build_tokens_branch(tokens, classes, path_aware))
}

/// Extracts optional required first and last ASCII bytes for `GlobSet` bitmask prefiltering.
///
/// # Arguments
///
/// - `&CompiledBranch` - Compiled glob branch.
///
/// # Returns
///
/// - `(Option<u8>, Option<u8>)` - `(required_first_byte, required_last_byte)`.
pub(crate) fn branch_anchor_bytes(branch: &CompiledBranch) -> (Option<u8>, Option<u8>) {
    match branch {
        CompiledBranch::Exact(s) => (s.as_bytes().first().copied(), s.as_bytes().last().copied()),
        CompiledBranch::Prefix(p) | CompiledBranch::StarPrefix(p) => {
            (p.as_bytes().first().copied(), None)
        }
        CompiledBranch::Suffix(s)
        | CompiledBranch::StarSuffix(s)
        | CompiledBranch::DoubleStarSlashStarSuffix(s)
        | CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { suffix: s, .. } => {
            (None, s.as_bytes().last().copied())
        }
        CompiledBranch::PrefixStarSuffix { prefix, suffix }
        | CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix }
        | CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix }
        | CompiledBranch::PrefixStarSlashMidStarSuffix { prefix, suffix, .. } => (
            prefix.as_bytes().first().copied(),
            suffix.as_bytes().last().copied(),
        ),
        CompiledBranch::Contains(_) => (None, None),
        CompiledBranch::Tokens { prefix, suffix, .. } => (
            prefix.as_bytes().first().copied(),
            suffix.as_bytes().last().copied(),
        ),
    }
}

/// Evaluates whether a compiled [`CompiledBranch`] matches `candidate`.
///
/// # Arguments
///
/// - `&CompiledBranch` - Compiled branch representation.
/// - `&str` - Candidate string to test.
/// - `bool` - Whether single-segment wildcards stop at `/`.
///
/// # Returns
///
/// - `bool` - `true` if `candidate` matches `branch`.
#[inline(always)]
pub(crate) fn match_branch(branch: &CompiledBranch, candidate: &str, path_aware: bool) -> bool {
    match branch {
        CompiledBranch::Exact(lit) => candidate == lit.as_str(),
        CompiledBranch::Prefix(pre) => candidate.starts_with(pre.as_str()),
        CompiledBranch::Suffix(suf) => candidate.ends_with(suf.as_str()),
        CompiledBranch::StarPrefix(pre) => {
            candidate.starts_with(pre.as_str())
                && !candidate.as_bytes()[pre.len()..].contains(&PATH_SEP_BYTE)
        }
        CompiledBranch::StarSuffix(suf) => {
            candidate.ends_with(suf.as_str())
                && !candidate.as_bytes()[..candidate.len() - suf.len()].contains(&PATH_SEP_BYTE)
        }
        CompiledBranch::PrefixStarSuffix { prefix, suffix } => {
            let min_len: usize = prefix.len() + suffix.len();
            candidate.len() >= min_len
                && candidate.starts_with(prefix.as_str())
                && candidate.ends_with(suffix.as_str())
                && !candidate.as_bytes()[prefix.len()..candidate.len() - suffix.len()]
                    .contains(&PATH_SEP_BYTE)
        }
        CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix } => {
            candidate.len() >= prefix.len() + suffix.len()
                && candidate.starts_with(prefix.as_str())
                && candidate.ends_with(suffix.as_str())
        }
        CompiledBranch::Contains(sub) => candidate.contains(sub.as_str()),
        CompiledBranch::DoubleStarSlashStarSuffix(suf) => {
            candidate.ends_with(suf.as_str())
                && contains_slash(&candidate.as_bytes()[..candidate.len() - suf.len()])
        }
        CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix } => {
            let p_len: usize = prefix.len();
            let s_len: usize = suffix.len();
            candidate.len() > p_len + s_len
                && candidate.starts_with(prefix.as_str())
                && candidate.ends_with(suffix.as_str())
                && contains_slash(&candidate.as_bytes()[p_len..candidate.len() - s_len])
        }
        CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { mid, suffix } => {
            let s_len: usize = suffix.len();
            let m_len: usize = mid.len();
            if candidate.len() <= m_len + s_len || !candidate.ends_with(suffix.as_str()) {
                return false;
            }
            let head: &[u8] = &candidate.as_bytes()[..candidate.len() - s_len];
            let Some(pos) = find_bytes(head, mid.as_bytes()) else {
                return false;
            };
            contains_slash(&head[pos + m_len..])
        }
        CompiledBranch::PrefixStarSlashMidStarSuffix {
            prefix,
            mid,
            slash_offset,
            suffix,
        } => {
            let p_len: usize = prefix.len();
            let s_len: usize = suffix.len();
            let m_len: usize = mid.len();
            if candidate.len() < p_len + m_len + s_len
                || !candidate.starts_with(prefix.as_str())
                || !candidate.ends_with(suffix.as_str())
            {
                return false;
            }
            let body: &[u8] = &candidate.as_bytes()[p_len..candidate.len() - s_len];
            let Some(fs) = find_slash(body) else {
                return false;
            };
            if fs < *slash_offset {
                return false;
            }
            let pos: usize = fs - *slash_offset;
            pos + m_len <= body.len()
                && &body[pos..pos + m_len] == mid.as_bytes()
                && !contains_slash(&body[pos + m_len..])
        }
        CompiledBranch::Tokens {
            prefix,
            suffix,
            min_len,
            tokens,
            classes,
        } => {
            if candidate.len() < *min_len
                || !candidate.starts_with(prefix.as_str())
                || !candidate.ends_with(suffix.as_str())
            {
                return false;
            }
            let mid: &str = &candidate[prefix.len()..candidate.len() - suffix.len()];
            match_tokens(tokens, classes, mid, path_aware)
        }
    }
}

/// Evaluates whether a token slice matches `text` without heap allocations or exponential blowup.
///
/// # Arguments
///
/// - `&[GlobToken]` - Compiled glob tokens.
/// - `&[CharClass]` - Side table of character classes.
/// - `&str` - Candidate string to test.
/// - `bool` - Whether single-segment wildcards exclude `/`.
///
/// # Returns
///
/// - `bool` - `true` if `text` matches `tokens`.
#[inline]
pub(crate) fn match_tokens(
    tokens: &[GlobToken],
    classes: &[CharClass],
    text: &str,
    path_aware: bool,
) -> bool {
    match_tokens_ascii(tokens, classes, text, path_aware)
}

/// Tests whether an ASCII byte matches a compiled [`CharClass`] in O(1).
///
/// # Arguments
///
/// - `&CharClass` - Compiled character class.
/// - `u8` - ASCII byte (`0..=127`).
///
/// # Returns
///
/// - `bool` - `true` if the byte matches the class.
#[inline(always)]
fn match_class_ascii(cls: &CharClass, b: u8) -> bool {
    let word: u64 = if b < 64 { cls.ascii_lo } else { cls.ascii_hi };
    ((word >> (b & 63)) & 1) != 0
}

/// Tests whether a Unicode character matches a compiled [`CharClass`].
///
/// # Arguments
///
/// - `&CharClass` - Compiled character class.
/// - `char` - Candidate character.
///
/// # Returns
///
/// - `bool` - `true` if the character matches the class.
#[inline(always)]
fn match_class_char(cls: &CharClass, ch: char) -> bool {
    let code: u32 = ch as u32;
    if code < 128 {
        return match_class_ascii(cls, code as u8);
    }
    let in_set: bool = cls
        .non_ascii
        .iter()
        .any(|(lo, hi): &(char, char)| ch >= *lo && ch <= *hi);
    in_set != cls.negated
}

/// Evaluates a token sequence against ASCII input bytes, delegating lazily to UTF-8 on any byte `>= 128`.
///
/// # Arguments
///
/// - `&[GlobToken]` - Compiled glob tokens.
/// - `&[CharClass]` - Side table of character classes.
/// - `&str` - Candidate string slice.
/// - `bool` - Whether single-segment wildcards exclude `/`.
///
/// # Returns
///
/// - `bool` - `true` when matched.
#[inline]
fn match_tokens_ascii(
    tokens: &[GlobToken],
    classes: &[CharClass],
    text: &str,
    path_aware: bool,
) -> bool {
    let bytes: &[u8] = text.as_bytes();
    let tlen: usize = tokens.len();
    let blen: usize = bytes.len();
    let mut ti: usize = 0;
    let mut bi: usize = 0;
    let mut star_ti: Option<usize> = None;
    let mut star_bi: usize = 0;
    let mut dstar_ti: Option<usize> = None;
    let mut dstar_bi: usize = 0;
    while bi < blen {
        let byte: u8 = unsafe { *bytes.get_unchecked(bi) };
        if byte >= 128 {
            return match_tokens_utf8(tokens, classes, text, path_aware);
        }
        if ti < tlen {
            match unsafe { *tokens.get_unchecked(ti) } {
                GlobToken::DoubleStar => {
                    if ti + 1 == tlen {
                        return true;
                    }
                    dstar_ti = Some(ti);
                    dstar_bi = bi;
                    star_ti = None;
                    ti += 1;
                    continue;
                }
                GlobToken::Star => {
                    if ti + 1 == tlen {
                        if !contains_slash(&bytes[bi..]) {
                            return true;
                        }
                        if dstar_ti.is_none() {
                            return false;
                        }
                    } else {
                        star_ti = Some(ti);
                        star_bi = bi;
                        ti += 1;
                        continue;
                    }
                }
                GlobToken::AnyChar if !path_aware || byte != PATH_SEP_BYTE => {
                    ti += 1;
                    bi += 1;
                    continue;
                }
                GlobToken::Literal(expected) if expected as u32 == u32::from(byte) => {
                    ti += 1;
                    bi += 1;
                    continue;
                }
                GlobToken::Class(cls_idx)
                    if (!path_aware || byte != PATH_SEP_BYTE)
                        && match_class_ascii(
                            unsafe { classes.get_unchecked(cls_idx as usize) },
                            byte,
                        ) =>
                {
                    ti += 1;
                    bi += 1;
                    continue;
                }
                _ => {}
            }
        }
        if let Some(s_ti) = star_ti
            && unsafe { *bytes.get_unchecked(star_bi) } != PATH_SEP_BYTE
        {
            star_bi += 1;
            bi = star_bi;
            ti = s_ti + 1;
            continue;
        }
        if let Some(ds_ti) = dstar_ti {
            dstar_bi += 1;
            bi = dstar_bi;
            ti = ds_ti + 1;
            star_ti = None;
            continue;
        }
        return false;
    }
    while ti < tlen && matches!(tokens[ti], GlobToken::Star | GlobToken::DoubleStar) {
        ti += 1;
    }
    ti == tlen
}

/// Evaluates a token sequence directly over a UTF-8 string slice with zero heap allocation.
///
/// # Arguments
///
/// - `&[GlobToken]` - Compiled glob tokens.
/// - `&[CharClass]` - Side table of character classes.
/// - `&str` - UTF-8 input string.
/// - `bool` - Whether single-segment wildcards exclude `/`.
///
/// # Returns
///
/// - `bool` - `true` when matched.
fn match_tokens_utf8(
    tokens: &[GlobToken],
    classes: &[CharClass],
    text: &str,
    path_aware: bool,
) -> bool {
    let tlen: usize = tokens.len();
    let blen: usize = text.len();
    let bytes: &[u8] = text.as_bytes();
    let mut ti: usize = 0;
    let mut bi: usize = 0;
    let mut star_ti: Option<usize> = None;
    let mut star_bi: usize = 0;
    let mut dstar_ti: Option<usize> = None;
    let mut dstar_bi: usize = 0;
    while bi < blen {
        let ch: char = char_at(text, bytes, bi);
        let ch_len: usize = ch.len_utf8();
        if ti < tlen {
            match tokens[ti] {
                GlobToken::DoubleStar => {
                    dstar_ti = Some(ti);
                    dstar_bi = bi;
                    star_ti = None;
                    ti += 1;
                    continue;
                }
                GlobToken::Star => {
                    star_ti = Some(ti);
                    star_bi = bi;
                    ti += 1;
                    continue;
                }
                GlobToken::AnyChar if !path_aware || ch != PATH_SEP => {
                    ti += 1;
                    bi += ch_len;
                    continue;
                }
                GlobToken::Literal(expected) if expected == ch => {
                    ti += 1;
                    bi += ch_len;
                    continue;
                }
                GlobToken::Class(cls_idx)
                    if (!path_aware || ch != PATH_SEP)
                        && match_class_char(&classes[cls_idx as usize], ch) =>
                {
                    ti += 1;
                    bi += ch_len;
                    continue;
                }
                _ => {}
            }
        }
        if let Some(s_ti) = star_ti
            && bytes[star_bi] != PATH_SEP_BYTE
        {
            star_bi += char_at(text, bytes, star_bi).len_utf8();
            bi = star_bi;
            ti = s_ti + 1;
            continue;
        }
        if let Some(ds_ti) = dstar_ti {
            dstar_bi += char_at(text, bytes, dstar_bi).len_utf8();
            bi = dstar_bi;
            ti = ds_ti + 1;
            star_ti = None;
            continue;
        }
        return false;
    }
    while ti < tlen && matches!(tokens[ti], GlobToken::Star | GlobToken::DoubleStar) {
        ti += 1;
    }
    ti == tlen
}
