use super::*;

/// Compiles up to 4 flat non-nested `{a,b}` brace groups directly into branches via a 256-byte stack buffer.
///
/// Eliminates intermediate `String` and `Vec<String>` allocations from recursive [`expand_braces`]
/// for single-group and multi-group Cartesian brace patterns whose expanded branches fit in 256 bytes.
///
/// # Arguments
///
/// - `&str` - Raw or lowercased glob pattern string.
/// - `bool` - When `true`, `*` and `?` stop at `/`; `**` crosses `/`.
///
/// # Returns
///
/// - `Result<Option<Vec<CompiledBranch>>, GlobError>` - Compiled branches on fast-path hit, `None` to fall back, or syntax/limit error.
pub(crate) fn try_compile_simple_braces(
    pattern: &str,
    path_aware: bool,
) -> Result<Option<Vec<CompiledBranch>>, GlobError> {
    let bytes: &[u8] = pattern.as_bytes();
    let len: usize = bytes.len();
    let mut opens: [usize; 4] = [0; 4];
    let mut closes: [usize; 4] = [0; 4];
    let mut group_count: usize = 0;
    let mut in_brace: bool = false;
    let mut i: usize = 0;
    while i < len {
        let b: u8 = unsafe { *bytes.get_unchecked(i) };
        if (b == BYTE_BACKSLASH || b == BYTE_OPEN_BRACKET) || b == BYTE_CLOSE_BRACKET {
            return Ok(None);
        }
        if b == BYTE_OPEN_BRACE {
            if in_brace || group_count == 4 {
                return Ok(None);
            }
            opens[group_count] = i;
            in_brace = true;
        } else if b == BYTE_CLOSE_BRACE {
            if !in_brace {
                return Ok(None);
            }
            closes[group_count] = i;
            group_count += 1;
            in_brace = false;
        }
        i += 1;
    }
    if in_brace || group_count == 0 {
        return Ok(None);
    }
    if group_count == 1 {
        let open_idx: usize = opens[0];
        let close_idx: usize = closes[0];
        let prefix: &[u8] = unsafe { bytes.get_unchecked(..open_idx) };
        let suffix: &[u8] = unsafe { bytes.get_unchecked(close_idx + 1..) };
        let fixed_len: usize = prefix.len() + suffix.len();
        let mut alt_count: usize = 1;
        let mut max_alt_len: usize = 0;
        let mut cur_start: usize = open_idx + 1;
        let mut pos: usize = cur_start;
        while pos < close_idx {
            if unsafe { *bytes.get_unchecked(pos) } == BYTE_COMMA {
                let alt_len: usize = pos - cur_start;
                if alt_len > max_alt_len {
                    max_alt_len = alt_len;
                }
                alt_count += 1;
                cur_start = pos + 1;
            }
            pos += 1;
        }
        let last_alt_len: usize = close_idx - cur_start;
        if last_alt_len > max_alt_len {
            max_alt_len = last_alt_len;
        }
        if alt_count > MAX_BRACE_BRANCHES {
            return Err(GlobError::ExpansionLimitExceeded);
        }
        if fixed_len + max_alt_len > 256 {
            return Ok(None);
        }
        let mut stack: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
        let base: *mut u8 = stack.as_mut_ptr().cast::<u8>();
        unsafe {
            copy_nonoverlapping(prefix.as_ptr(), base, prefix.len());
        }
        let mut branches: Vec<CompiledBranch> = Vec::with_capacity(alt_count);
        let mut alt_start: usize = open_idx + 1;
        let mut scan: usize = alt_start;
        loop {
            if scan == close_idx || unsafe { *bytes.get_unchecked(scan) } == BYTE_COMMA {
                let alt_len: usize = scan - alt_start;
                let total_len: usize = fixed_len + alt_len;
                let branch: CompiledBranch = unsafe {
                    copy_nonoverlapping(
                        bytes.as_ptr().add(alt_start),
                        base.add(prefix.len()),
                        alt_len,
                    );
                    copy_nonoverlapping(
                        suffix.as_ptr(),
                        base.add(prefix.len() + alt_len),
                        suffix.len(),
                    );
                    let raw: &str =
                        from_utf8_unchecked(from_raw_parts(base.cast_const(), total_len));
                    if let Some(simple) = try_compile_simple_branch(raw, path_aware) {
                        simple
                    } else {
                        compile_branch(raw, path_aware)?
                    }
                };
                branches.push(branch);
                if scan == close_idx {
                    break;
                }
                alt_start = scan + 1;
            }
            scan += 1;
        }
        return Ok(Some(branches));
    }
    let mut alt_spans: [[(usize, usize); 16]; 4] = [[(0, 0); 16]; 4];
    let mut alt_counts: [usize; 4] = [0; 4];
    let mut total_branches: usize = 1;
    let mut max_expanded_len: usize = opens[0] + (len - closes[group_count - 1] - 1);
    let mut g: usize = 0;
    while g < group_count {
        if g > 0 {
            max_expanded_len += opens[g] - closes[g - 1] - 1;
        }
        let open_g: usize = opens[g];
        let close_g: usize = closes[g];
        let mut count_g: usize = 0;
        let mut max_alt_g: usize = 0;
        let mut cur_start: usize = open_g + 1;
        let mut pos: usize = cur_start;
        loop {
            if pos == close_g || unsafe { *bytes.get_unchecked(pos) } == BYTE_COMMA {
                if count_g == 16 {
                    return Ok(None);
                }
                let alt_len: usize = pos - cur_start;
                alt_spans[g][count_g] = (cur_start, alt_len);
                count_g += 1;
                if alt_len > max_alt_g {
                    max_alt_g = alt_len;
                }
                if pos == close_g {
                    break;
                }
                cur_start = pos + 1;
            }
            pos += 1;
        }
        alt_counts[g] = count_g;
        max_expanded_len += max_alt_g;
        total_branches = total_branches.saturating_mul(count_g);
        if total_branches > MAX_BRACE_BRANCHES {
            return Err(GlobError::ExpansionLimitExceeded);
        }
        g += 1;
    }
    if max_expanded_len > 256 {
        return Ok(None);
    }
    let mut stack: [MaybeUninit<u8>; 256] = [MaybeUninit::uninit(); 256];
    let base: *mut u8 = stack.as_mut_ptr().cast::<u8>();
    let prefix0_len: usize = opens[0];
    unsafe {
        copy_nonoverlapping(bytes.as_ptr(), base, prefix0_len);
    }
    let tail_start: usize = closes[group_count - 1] + 1;
    let tail_len: usize = len - tail_start;
    let mut branches: Vec<CompiledBranch> = Vec::with_capacity(total_branches);
    let mut choice: [usize; 4] = [0; 4];
    loop {
        let mut out_pos: usize = prefix0_len;
        let mut k: usize = 0;
        while k < group_count {
            let (alt_start, alt_len): (usize, usize) = alt_spans[k][choice[k]];
            unsafe {
                copy_nonoverlapping(bytes.as_ptr().add(alt_start), base.add(out_pos), alt_len);
            }
            out_pos += alt_len;
            if k + 1 < group_count {
                let mid_start: usize = closes[k] + 1;
                let mid_len: usize = opens[k + 1] - mid_start;
                unsafe {
                    copy_nonoverlapping(bytes.as_ptr().add(mid_start), base.add(out_pos), mid_len);
                }
                out_pos += mid_len;
            }
            k += 1;
        }
        unsafe {
            copy_nonoverlapping(bytes.as_ptr().add(tail_start), base.add(out_pos), tail_len);
        }
        out_pos += tail_len;
        let branch: CompiledBranch = unsafe {
            let raw: &str = from_utf8_unchecked(from_raw_parts(base.cast_const(), out_pos));
            if let Some(simple) = try_compile_simple_branch(raw, path_aware) {
                simple
            } else {
                compile_branch(raw, path_aware)?
            }
        };
        branches.push(branch);
        let mut dim: usize = group_count;
        loop {
            dim -= 1;
            choice[dim] += 1;
            if choice[dim] < alt_counts[dim] {
                break;
            }
            choice[dim] = 0;
            if dim == 0 {
                return Ok(Some(branches));
            }
        }
    }
}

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
        if b == BYTE_BACKSLASH {
            if idx + 1 >= len {
                return Err(GlobError::TrailingEscape);
            }
            let next_len: usize = pattern[idx + 1..].chars().next().map_or(1, char::len_utf8);
            idx += 1 + next_len;
            continue;
        }
        if in_class {
            if b == BYTE_CLOSE_BRACKET {
                in_class = false;
            }
            idx += 1;
            continue;
        }
        if b == BYTE_OPEN_BRACKET {
            in_class = true;
            idx += 1;
            continue;
        }
        if b == BYTE_OPEN_BRACE {
            if depth == 0 {
                open_idx = idx;
            }
            depth += 1;
        } else if b == BYTE_CLOSE_BRACE {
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
    let mut has_nested_brace: bool = false;
    let mut alt_has_class_or_esc: bool = false;
    let mut pos: usize = start + 1;
    while pos < end {
        let b: u8 = bytes[pos];
        if b == BYTE_BACKSLASH {
            alt_has_class_or_esc = true;
            let next_len: usize = pattern[pos + 1..end]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
            pos += 1 + next_len;
            continue;
        }
        if inner_class {
            if b == BYTE_CLOSE_BRACKET {
                inner_class = false;
            }
            pos += 1;
            continue;
        }
        if b == BYTE_OPEN_BRACKET {
            inner_class = true;
            alt_has_class_or_esc = true;
        } else if b == BYTE_OPEN_BRACE {
            nested_depth += 1;
            has_nested_brace = true;
        } else if b == BYTE_CLOSE_BRACE {
            nested_depth = nested_depth.saturating_sub(1);
        } else if b == BYTE_COMMA && nested_depth == 0 {
            alternatives.push(&pattern[alt_start..pos]);
            alt_start = pos + 1;
        }
        pos += 1;
    }
    alternatives.push(&pattern[alt_start..end]);
    let suffix_bytes: &[u8] = suffix.as_bytes();
    let mut suffix_has_meta: bool = false;
    let mut si: usize = 0;
    while si < suffix_bytes.len() {
        let sb: u8 = unsafe { *suffix_bytes.get_unchecked(si) };
        if (sb == BYTE_OPEN_BRACE || sb == BYTE_CLOSE_BRACE)
            || (sb == BYTE_OPEN_BRACKET || sb == BYTE_BACKSLASH)
        {
            suffix_has_meta = true;
            break;
        }
        si += 1;
    }
    if (!has_nested_brace && !alt_has_class_or_esc) && !suffix_has_meta {
        if alternatives.len() > MAX_BRACE_BRANCHES {
            return Err(GlobError::ExpansionLimitExceeded);
        }
        let mut expanded: Vec<String> = Vec::with_capacity(alternatives.len());
        let fixed_len: usize = prefix.len() + suffix.len();
        for alt in alternatives {
            let mut item: String = String::with_capacity(fixed_len + alt.len());
            item.push_str(prefix);
            item.push_str(alt);
            item.push_str(suffix);
            expanded.push(item);
        }
        return Ok(expanded);
    }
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

/// Inserts one inclusive character range `(lo, hi)` into a [`CharClass`] ASCII bitset and non-ASCII list.
///
/// # Arguments
///
/// - `&mut u64` - Low 64-bit ASCII bitset (`0..=63`).
/// - `&mut u64` - High 64-bit ASCII bitset (`64..=127`).
/// - `&mut Vec<(char, char)>` - Non-ASCII character range list.
/// - `char` - Inclusive range start character.
/// - `char` - Inclusive range end character.
#[inline(always)]
fn add_char_class_range(
    ascii_lo: &mut u64,
    ascii_hi: &mut u64,
    non_ascii: &mut Vec<(char, char)>,
    lo: char,
    hi: char,
) {
    let lo_u32: u32 = lo as u32;
    let hi_u32: u32 = hi as u32;
    if lo_u32 < 128 {
        let asc_end: u32 = hi_u32.min(127);
        if lo_u32 < 64 {
            let lo_end: u32 = asc_end.min(63);
            *ascii_lo |= (!0u64 >> (63 - (lo_end - lo_u32))) << lo_u32;
        }
        if asc_end >= 64 {
            let hi_start: u32 = lo_u32.saturating_sub(64);
            let hi_end: u32 = asc_end - 64;
            *ascii_hi |= (!0u64 >> (63 - (hi_end - hi_start))) << hi_start;
        }
    }
    if hi_u32 >= 128 {
        let non_lo: char = if lo_u32 < 128 { char::from(128u8) } else { lo };
        non_ascii.push((non_lo, hi));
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

/// Packs a 16-lane NEON byte comparison result into a 64-bit mask with one bit per lane at `4 * lane`.
///
/// # Arguments
///
/// - `uint8x16_t` - Comparison mask where each lane is `0x00` or `0xFF`.
///
/// # Returns
///
/// - `u64` - Bitmask with bit `4 * lane` set iff lane `lane` matched.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
#[inline(always)]
unsafe fn neon_byte_mask(cmp: uint8x16_t) -> u64 {
    // SAFETY: Pure NEON register arithmetic on little-endian aarch64.
    unsafe {
        vget_lane_u64(
            vreinterpret_u64_u8(vshrn_n_u16(vreinterpretq_u16_u8(cmp), 4)),
            0,
        ) & NEON_NIBBLE_LO
    }
}

/// Returns the byte offset of the first `needle` in `bytes`, or `None` if absent.
///
/// # Arguments
///
/// - `&[u8]` - Byte slice to scan.
/// - `u8` - Target byte to locate.
///
/// # Returns
///
/// - `Option<usize>` - First index of `needle`, or `None`.
#[inline(always)]
fn find_byte(bytes: &[u8], needle: u8) -> Option<usize> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut i: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: NEON is baseline on little-endian aarch64 and `i + 16 <= len` keeps every load in bounds.
        unsafe {
            let vneedle: uint8x16_t = vdupq_n_u8(needle);
            while i + 16 <= len {
                let mask: u64 = neon_byte_mask(vceqq_u8(vld1q_u8(ptr.add(i)), vneedle));
                if mask != 0 {
                    return Some(i + ((mask.trailing_zeros() as usize) >> 2));
                }
                i += 16;
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    {
        // SAFETY: AVX2 is guaranteed by `target_feature = "avx2"` and `i + 32 <= len` keeps every load in bounds.
        unsafe {
            let vneedle: __m256i = _mm256_set1_epi8(needle as i8);
            while i + 32 <= len {
                let mask: u32 = _mm256_movemask_epi8(_mm256_cmpeq_epi8(
                    _mm256_loadu_si256(ptr.add(i).cast::<__m256i>()),
                    vneedle,
                )) as u32;
                if mask != 0 {
                    return Some(i + (mask.trailing_zeros() as usize));
                }
                i += 32;
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    {
        // SAFETY: SSE2 is guaranteed by `target_feature = "sse2"` and `i + 16 <= len` keeps every load in bounds.
        unsafe {
            let vneedle: __m128i = _mm_set1_epi8(needle as i8);
            while i + 16 <= len {
                let mask: u32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(ptr.add(i).cast::<__m128i>()),
                    vneedle,
                )) as u32;
                if mask != 0 {
                    return Some(i + (mask.trailing_zeros() as usize));
                }
                i += 16;
            }
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
    #[cfg(target_endian = "little")]
    {
        let splat: u64 = u64::from(needle).wrapping_mul(SWAR_LO);
        while i + 8 <= len {
            let word: u64 = unsafe { ptr.add(i).cast::<u64>().read_unaligned() };
            let xor: u64 = word ^ splat;
            let has_zero: u64 = xor.wrapping_sub(SWAR_LO) & !xor & SWAR_HI;
            if has_zero != 0 {
                return Some(i + ((has_zero.trailing_zeros() as usize) >> 3));
            }
            i += 8;
        }
    }
    while i < len {
        if unsafe { *ptr.add(i) } == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Returns the offset of the first `needle` or `/` in `bytes`, paired with whether it matched `needle`.
///
/// # Arguments
///
/// - `&[u8]` - Byte slice to scan.
/// - `u8` - Target byte distinct from `/`.
///
/// # Returns
///
/// - `Option<(usize, bool)>` - `Some((offset, is_needle))`, or `None` if neither occurs.
#[inline(always)]
fn find_byte_or_slash(bytes: &[u8], needle: u8) -> Option<(usize, bool)> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut i: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: NEON is baseline on little-endian aarch64 and `i + 16 <= len` keeps every load in bounds.
        unsafe {
            let vneedle: uint8x16_t = vdupq_n_u8(needle);
            let vslash: uint8x16_t = vdupq_n_u8(PATH_SEP_BYTE);
            while i + 16 <= len {
                let chunk: uint8x16_t = vld1q_u8(ptr.add(i));
                let hit: uint8x16_t = vorrq_u8(vceqq_u8(chunk, vneedle), vceqq_u8(chunk, vslash));
                let mask: u64 = neon_byte_mask(hit);
                if mask != 0 {
                    let pos: usize = i + ((mask.trailing_zeros() as usize) >> 2);
                    return Some((pos, *ptr.add(pos) == needle));
                }
                i += 16;
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    {
        // SAFETY: AVX2 is guaranteed by `target_feature = "avx2"` and `i + 32 <= len` keeps every load in bounds.
        unsafe {
            let vneedle: __m256i = _mm256_set1_epi8(needle as i8);
            let vslash: __m256i = _mm256_set1_epi8(PATH_SEP_BYTE as i8);
            while i + 32 <= len {
                let chunk: __m256i = _mm256_loadu_si256(ptr.add(i).cast::<__m256i>());
                let hit: __m256i = _mm256_or_si256(
                    _mm256_cmpeq_epi8(chunk, vneedle),
                    _mm256_cmpeq_epi8(chunk, vslash),
                );
                let mask: u32 = _mm256_movemask_epi8(hit) as u32;
                if mask != 0 {
                    let pos: usize = i + (mask.trailing_zeros() as usize);
                    return Some((pos, *ptr.add(pos) == needle));
                }
                i += 32;
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    {
        // SAFETY: SSE2 is guaranteed by `target_feature = "sse2"` and `i + 16 <= len` keeps every load in bounds.
        unsafe {
            let vneedle: __m128i = _mm_set1_epi8(needle as i8);
            let vslash: __m128i = _mm_set1_epi8(PATH_SEP_BYTE as i8);
            while i + 16 <= len {
                let chunk: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                let hit: __m128i = _mm_or_si128(
                    _mm_cmpeq_epi8(chunk, vneedle),
                    _mm_cmpeq_epi8(chunk, vslash),
                );
                let mask: u32 = _mm_movemask_epi8(hit) as u32;
                if mask != 0 {
                    let pos: usize = i + (mask.trailing_zeros() as usize);
                    return Some((pos, *ptr.add(pos) == needle));
                }
                i += 16;
            }
        }
    }
    while i < len {
        let b: u8 = unsafe { *ptr.add(i) };
        if b == needle || b == PATH_SEP_BYTE {
            return Some((i, b == needle));
        }
        i += 1;
    }
    None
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
pub(crate) fn find_slash(bytes: &[u8]) -> Option<usize> {
    find_byte(bytes, PATH_SEP_BYTE)
}

/// Returns the byte offset of the last `/` in `bytes`, or `None` if absent.
///
/// # Arguments
///
/// - `&[u8]` - Byte slice to scan from the end.
///
/// # Returns
///
/// - `Option<usize>` - Last index of `b'/'`, or `None`.
#[inline(always)]
fn rfind_slash(bytes: &[u8]) -> Option<usize> {
    let mut i: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: NEON is baseline on little-endian aarch64 and `i >= 16` keeps `i - 16..i` in bounds.
        unsafe {
            let vslash: uint8x16_t = vdupq_n_u8(PATH_SEP_BYTE);
            while i >= 16 {
                let start: usize = i - 16;
                let mask: u64 = neon_byte_mask(vceqq_u8(vld1q_u8(ptr.add(start)), vslash));
                if mask != 0 {
                    let lane: usize = 15 - ((mask.leading_zeros() as usize) >> 2);
                    return Some(start + lane);
                }
                i = start;
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    {
        // SAFETY: SSE2 is guaranteed by `target_feature = "sse2"` and `i >= 16` keeps `i - 16..i` in bounds.
        unsafe {
            let vslash: __m128i = _mm_set1_epi8(PATH_SEP_BYTE as i8);
            while i >= 16 {
                let start: usize = i - 16;
                let mask: u32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(ptr.add(start).cast::<__m128i>()),
                    vslash,
                )) as u32;
                if mask != 0 {
                    let lane: usize = 31 - (mask.leading_zeros() as usize);
                    return Some(start + lane);
                }
                i = start;
            }
        }
    }
    while i > 0 {
        i -= 1;
        if unsafe { *ptr.add(i) } == PATH_SEP_BYTE {
            return Some(i);
        }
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
pub(crate) fn contains_slash(bytes: &[u8]) -> bool {
    let len: usize = bytes.len();
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len >= 16 {
        let ptr: *const u8 = bytes.as_ptr();
        // SAFETY: NEON is baseline on little-endian aarch64 and all 16-byte loads stay within `0..len`.
        unsafe {
            let vslash: uint8x16_t = vdupq_n_u8(PATH_SEP_BYTE);
            let mut i: usize = 0;
            while i + 16 <= len {
                if vmaxvq_u8(vceqq_u8(vld1q_u8(ptr.add(i)), vslash)) != 0 {
                    return true;
                }
                i += 16;
            }
            if i < len {
                return vmaxvq_u8(vceqq_u8(vld1q_u8(ptr.add(len - 16)), vslash)) != 0;
            }
        }
        return false;
    }
    #[cfg(target_endian = "little")]
    if (8..16).contains(&len) {
        let ptr: *const u8 = bytes.as_ptr();
        let splat: u64 = u64::from(PATH_SEP_BYTE).wrapping_mul(SWAR_LO);
        let lo: u64 = unsafe { ptr.cast::<u64>().read_unaligned() } ^ splat;
        let hi: u64 = unsafe { ptr.add(len - 8).cast::<u64>().read_unaligned() } ^ splat;
        let m0: u64 = lo.wrapping_sub(SWAR_LO) & !lo & SWAR_HI;
        let m1: u64 = hi.wrapping_sub(SWAR_LO) & !hi & SWAR_HI;
        return (m0 | m1) != 0;
    }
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
pub(crate) fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let nlen: usize = needle.len();
    let hlen: usize = haystack.len();
    let first: u8 = unsafe { *needle.get_unchecked(0) };
    let last_idx: usize = nlen - 1;
    let last: u8 = unsafe { *needle.get_unchecked(last_idx) };
    let limit: usize = hlen - nlen;
    let hptr: *const u8 = haystack.as_ptr();
    let mut i: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    {
        // SAFETY: NEON is baseline on little-endian aarch64 and `i + 16 <= limit + 1` keeps both `i..i+16` and `i+last_idx..i+last_idx+16` in bounds.
        unsafe {
            let vfirst: uint8x16_t = vdupq_n_u8(first);
            let vlast: uint8x16_t = vdupq_n_u8(last);
            while i + 16 <= limit + 1 {
                let c0: uint8x16_t = vceqq_u8(vld1q_u8(hptr.add(i)), vfirst);
                let c1: uint8x16_t = vceqq_u8(vld1q_u8(hptr.add(i + last_idx)), vlast);
                let mut hits: u64 = neon_byte_mask(vandq_u8(c0, c1));
                while hits != 0 {
                    let off: usize = i + ((hits.trailing_zeros() as usize) >> 2);
                    if bytes_eq_fast(haystack.get_unchecked(off..off + nlen), needle) {
                        return Some(off);
                    }
                    hits &= hits - 1;
                }
                i += 16;
            }
            if i <= limit && limit + 1 >= 16 {
                let tail_i: usize = limit + 1 - 16;
                let c0: uint8x16_t = vceqq_u8(vld1q_u8(hptr.add(tail_i)), vfirst);
                let c1: uint8x16_t = vceqq_u8(vld1q_u8(hptr.add(tail_i + last_idx)), vlast);
                let mut hits: u64 = neon_byte_mask(vandq_u8(c0, c1));
                while hits != 0 {
                    let off: usize = tail_i + ((hits.trailing_zeros() as usize) >> 2);
                    if bytes_eq_fast(haystack.get_unchecked(off..off + nlen), needle) {
                        return Some(off);
                    }
                    hits &= hits - 1;
                }
                return None;
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    {
        // SAFETY: AVX2 is guaranteed by `target_feature = "avx2"` and `i + 32 <= limit + 1` keeps both 32-byte loads in bounds.
        unsafe {
            let vfirst: __m256i = _mm256_set1_epi8(first as i8);
            let vlast: __m256i = _mm256_set1_epi8(last as i8);
            while i + 32 <= limit + 1 {
                let c0: __m256i =
                    _mm256_cmpeq_epi8(_mm256_loadu_si256(hptr.add(i).cast::<__m256i>()), vfirst);
                let c1: __m256i = _mm256_cmpeq_epi8(
                    _mm256_loadu_si256(hptr.add(i + last_idx).cast::<__m256i>()),
                    vlast,
                );
                let mut hits: u32 = _mm256_movemask_epi8(_mm256_and_si256(c0, c1)) as u32;
                while hits != 0 {
                    let off: usize = i + (hits.trailing_zeros() as usize);
                    if haystack.get_unchecked(off..off + nlen) == needle {
                        return Some(off);
                    }
                    hits &= hits - 1;
                }
                i += 32;
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    {
        // SAFETY: SSE2 is guaranteed by `target_feature = "sse2"` and `i + 16 <= limit + 1` keeps both 16-byte loads in bounds.
        unsafe {
            let vfirst: __m128i = _mm_set1_epi8(first as i8);
            let vlast: __m128i = _mm_set1_epi8(last as i8);
            while i + 16 <= limit + 1 {
                let c0: __m128i =
                    _mm_cmpeq_epi8(_mm_loadu_si128(hptr.add(i).cast::<__m128i>()), vfirst);
                let c1: __m128i = _mm_cmpeq_epi8(
                    _mm_loadu_si128(hptr.add(i + last_idx).cast::<__m128i>()),
                    vlast,
                );
                let mut hits: u32 = _mm_movemask_epi8(_mm_and_si128(c0, c1)) as u32;
                while hits != 0 {
                    let off: usize = i + (hits.trailing_zeros() as usize);
                    if haystack.get_unchecked(off..off + nlen) == needle {
                        return Some(off);
                    }
                    hits &= hits - 1;
                }
                i += 16;
            }
        }
    }
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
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
    let mut pure_wild_lit: bool = true;
    for tok in &mid_tokens {
        if matches!(tok, GlobToken::AnyChar | GlobToken::Class(_)) {
            pure_wild_lit = false;
            break;
        }
    }
    if pure_wild_lit {
        let mut steps: Vec<(bool, String, Option<usize>)> = Vec::new();
        let mut k: usize = 0;
        let mut min_mid: usize = 0;
        let tail_dstar: bool = loop {
            let is_dstar: bool = mid_tokens[k] == GlobToken::DoubleStar;
            k += 1;
            if k == mlen {
                break is_dstar;
            }
            let mut lit: String = String::new();
            while let GlobToken::Literal(ch) = mid_tokens[k] {
                lit.push(ch);
                k += 1;
            }
            min_mid += lit.len();
            let slash_off: Option<usize> = find_slash(lit.as_bytes());
            steps.push((is_dstar, lit, slash_off));
        };
        let mut tail_split_idx: usize = usize::MAX;
        if path_aware && !tail_dstar {
            let mut idx_s: usize = steps.len();
            while idx_s > 0 {
                idx_s -= 1;
                let (is_ds, lit, slash_off): &(bool, String, Option<usize>) = &steps[idx_s];
                if slash_off.is_some() {
                    if *is_ds && lit.as_bytes().ends_with(&[PATH_SEP_BYTE]) {
                        tail_split_idx = idx_s;
                    }
                    break;
                }
                if *is_ds {
                    break;
                }
            }
        }
        return CompiledBranch::WildAnchors {
            min_len: prefix.len() + suffix.len() + min_mid,
            prefix,
            suffix,
            steps,
            tail_dstar,
            tail_split_idx,
        };
    }
    let mut min_mid_bytes: usize = 0;
    let mut fixed_ok: bool = !mid_tokens.is_empty();
    let mut fixed_non_ascii_capable: bool = false;
    for tok in &mid_tokens {
        match *tok {
            GlobToken::Literal(ch) => {
                min_mid_bytes += ch.len_utf8();
                if (ch as u32) >= 128 {
                    fixed_ok = false;
                }
            }
            GlobToken::AnyChar => {
                min_mid_bytes += 1;
                fixed_non_ascii_capable = true;
            }
            GlobToken::Class(cls_idx) => {
                min_mid_bytes += 1;
                let cls: &CharClass = &classes[cls_idx as usize];
                if cls.negated || !cls.non_ascii.is_empty() {
                    fixed_non_ascii_capable = true;
                }
            }
            GlobToken::Star | GlobToken::DoubleStar => {
                fixed_ok = false;
            }
        }
    }
    let mut fixed_ops: Vec<u16> = Vec::new();
    let mut wild_anchors: Vec<(u16, u8, [u8; 13])> = Vec::new();
    if fixed_ok {
        fixed_ops.reserve(mid_tokens.len());
        for tok in &mid_tokens {
            let op: u16 = match *tok {
                GlobToken::Literal(ch) => ch as u16,
                GlobToken::Class(cls_idx) => 129 + cls_idx,
                _ => 128,
            };
            fixed_ops.push(op);
        }
    } else {
        let mut ti: usize = 0;
        while ti < mid_tokens.len() {
            let stop_at_slash: Option<bool> = match mid_tokens[ti] {
                GlobToken::DoubleStar => Some(false),
                GlobToken::Star => Some(true),
                _ => None,
            };
            if let Some(stop_slash) = stop_at_slash {
                let mut buf: [u8; 13] = [0u8; 13];
                let mut run_len: usize = 0;
                let limit: usize = mid_tokens.len().min(ti + 1 + 13);
                let mut j: usize = ti + 1;
                while j < limit {
                    let GlobToken::Literal(ch) = mid_tokens[j] else {
                        break;
                    };
                    let code: u32 = ch as u32;
                    if code >= 128 || (stop_slash && code == u32::from(PATH_SEP_BYTE)) {
                        break;
                    }
                    buf[run_len] = code as u8;
                    run_len += 1;
                    j += 1;
                }
                if run_len > 0 {
                    wild_anchors.push((ti as u16, run_len as u8, buf));
                }
            }
            ti += 1;
        }
    }
    CompiledBranch::Tokens {
        min_len: prefix.len() + suffix.len() + min_mid_bytes,
        prefix,
        suffix,
        tokens: mid_tokens,
        classes,
        fixed_ops,
        fixed_non_ascii_capable,
        wild_anchors,
    }
}

/// Attempts a zero-intermediate-allocation single-pass compile for brace/class/escape/`?`-free patterns.
///
/// Returns `None` when the pattern contains `{`, `}`, `[`, `\`, `?`, or more than 3 wildcard runs
/// (or an unsupported multi-wildcard shape), delegating to the full brace-expander and token compiler.
///
/// # Arguments
///
/// - `&str` - Raw glob pattern string.
/// - `bool` - Whether `*` stops at path separators (`/`).
///
/// # Returns
///
/// - `Option<CompiledBranch>` - Directly compiled branch on fast-path hit, or `None` for fallback.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn try_compile_simple_branch(pattern: &str, path_aware: bool) -> Option<CompiledBranch> {
    let bytes: &[u8] = pattern.as_bytes();
    let len: usize = bytes.len();
    let mut runs: [(usize, usize, bool); 3] = [(0, 0, false); 3];
    let mut run_count: usize = 0;
    let mut idx: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len >= 16 {
        let ptr: *const u8 = bytes.as_ptr();
        unsafe {
            let v_star: uint8x16_t = vdupq_n_u8(BYTE_STAR);
            let v_ob: uint8x16_t = vdupq_n_u8(BYTE_OPEN_BRACE);
            let v_cb: uint8x16_t = vdupq_n_u8(BYTE_CLOSE_BRACE);
            let v_bk: uint8x16_t = vdupq_n_u8(BYTE_OPEN_BRACKET);
            let v_bs: uint8x16_t = vdupq_n_u8(BYTE_BACKSLASH);
            let v_qm: uint8x16_t = vdupq_n_u8(BYTE_QUESTION);
            while idx + 16 <= len {
                let v: uint8x16_t = vld1q_u8(ptr.add(idx));
                let bad0: uint8x16_t = vorrq_u8(vceqq_u8(v, v_ob), vceqq_u8(v, v_cb));
                let bad1: uint8x16_t = vorrq_u8(vceqq_u8(v, v_bk), vceqq_u8(v, v_bs));
                let bad: uint8x16_t = vorrq_u8(vorrq_u8(bad0, bad1), vceqq_u8(v, v_qm));
                if vmaxvq_u8(bad) != 0 {
                    return None;
                }
                let star_eq: uint8x16_t = vceqq_u8(v, v_star);
                let star_mask: u64 = neon_byte_mask(star_eq);
                if star_mask == 0 {
                    idx += 16;
                    continue;
                }
                if run_count == 3 {
                    return None;
                }
                let start: usize = idx + ((star_mask.trailing_zeros() as usize) >> 2);
                idx = start + 1;
                while idx < len && *ptr.add(idx) == BYTE_STAR {
                    idx += 1;
                }
                let is_double: bool = (idx - start >= 2) || !path_aware;
                runs[run_count] = (start, idx, is_double);
                run_count += 1;
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    if len >= 16 {
        let ptr: *const u8 = bytes.as_ptr();
        unsafe {
            let v_star: __m128i = _mm_set1_epi8(BYTE_STAR as i8);
            let v_ob: __m128i = _mm_set1_epi8(BYTE_OPEN_BRACE as i8);
            let v_cb: __m128i = _mm_set1_epi8(BYTE_CLOSE_BRACE as i8);
            let v_bk: __m128i = _mm_set1_epi8(BYTE_OPEN_BRACKET as i8);
            let v_bs: __m128i = _mm_set1_epi8(BYTE_BACKSLASH as i8);
            let v_qm: __m128i = _mm_set1_epi8(BYTE_QUESTION as i8);
            while idx + 16 <= len {
                let v: __m128i = _mm_loadu_si128(ptr.add(idx).cast::<__m128i>());
                let bad0: __m128i = _mm_or_si128(_mm_cmpeq_epi8(v, v_ob), _mm_cmpeq_epi8(v, v_cb));
                let bad1: __m128i = _mm_or_si128(_mm_cmpeq_epi8(v, v_bk), _mm_cmpeq_epi8(v, v_bs));
                let bad: __m128i = _mm_or_si128(_mm_or_si128(bad0, bad1), _mm_cmpeq_epi8(v, v_qm));
                if _mm_movemask_epi8(bad) != 0 {
                    return None;
                }
                let star_mask: u32 = _mm_movemask_epi8(_mm_cmpeq_epi8(v, v_star)) as u32;
                if star_mask == 0 {
                    idx += 16;
                    continue;
                }
                if run_count == 3 {
                    return None;
                }
                let start: usize = idx + (star_mask.trailing_zeros() as usize);
                idx = start + 1;
                while idx < len && *ptr.add(idx) == BYTE_STAR {
                    idx += 1;
                }
                let is_double: bool = (idx - start >= 2) || !path_aware;
                runs[run_count] = (start, idx, is_double);
                run_count += 1;
            }
        }
    }
    while idx < len {
        let b: u8 = unsafe { *bytes.get_unchecked(idx) };
        if b == BYTE_STAR {
            if run_count == 3 {
                return None;
            }
            let start: usize = idx;
            idx += 1;
            while idx < len && unsafe { *bytes.get_unchecked(idx) } == BYTE_STAR {
                idx += 1;
            }
            let is_double: bool = (idx - start >= 2) || !path_aware;
            runs[run_count] = (start, idx, is_double);
            run_count += 1;
            continue;
        }
        if b == BYTE_OPEN_BRACE
            || b == BYTE_CLOSE_BRACE
            || b == BYTE_OPEN_BRACKET
            || b == BYTE_BACKSLASH
            || b == BYTE_QUESTION
        {
            return None;
        }
        idx += 1;
    }
    match run_count {
        0 => Some(CompiledBranch::Exact(pattern.to_owned())),
        1 => {
            let (s0, e0, d0): (usize, usize, bool) = runs[0];
            if e0 == len {
                let prefix: String = unsafe { pattern.get_unchecked(..s0) }.to_owned();
                if d0 {
                    Some(CompiledBranch::Prefix(prefix))
                } else {
                    Some(CompiledBranch::StarPrefix(prefix))
                }
            } else if s0 == 0 {
                let suffix: String = unsafe { pattern.get_unchecked(e0..) }.to_owned();
                if d0 {
                    Some(CompiledBranch::Suffix(suffix))
                } else {
                    Some(CompiledBranch::StarSuffix(suffix))
                }
            } else {
                let prefix: String = unsafe { pattern.get_unchecked(..s0) }.to_owned();
                let suffix: String = unsafe { pattern.get_unchecked(e0..) }.to_owned();
                if d0 {
                    Some(CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix })
                } else {
                    Some(CompiledBranch::PrefixStarSuffix { prefix, suffix })
                }
            }
        }
        2 => {
            let (s0, e0, d0): (usize, usize, bool) = runs[0];
            let (s1, e1, d1): (usize, usize, bool) = runs[1];
            if s0 == 0 && e1 == len && d0 && d1 {
                return Some(CompiledBranch::Contains(
                    unsafe { pattern.get_unchecked(e0..s1) }.to_owned(),
                ));
            }
            if d0
                && !d1
                && e0 + 1 == s1
                && unsafe { *bytes.get_unchecked(e0) } == PATH_SEP_BYTE
                && !contains_slash(unsafe { bytes.get_unchecked(e1..) })
            {
                let suffix: String = unsafe { pattern.get_unchecked(e1..) }.to_owned();
                if s0 == 0 {
                    return Some(CompiledBranch::DoubleStarSlashStarSuffix(suffix));
                }
                let prefix: String = unsafe { pattern.get_unchecked(..s0) }.to_owned();
                return Some(CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix });
            }
            if !d0
                && !d1
                && let Some(slash_offset) = find_slash(unsafe { bytes.get_unchecked(e0..s1) })
            {
                return Some(CompiledBranch::PrefixStarSlashMidStarSuffix {
                    prefix: unsafe { pattern.get_unchecked(..s0) }.to_owned(),
                    mid: unsafe { pattern.get_unchecked(e0..s1) }.to_owned(),
                    slash_offset,
                    suffix: unsafe { pattern.get_unchecked(e1..) }.to_owned(),
                });
            }
            None
        }
        _ => {
            let (s0, e0, d0): (usize, usize, bool) = runs[0];
            let (s1, e1, d1): (usize, usize, bool) = runs[1];
            let (s2, e2, d2): (usize, usize, bool) = runs[2];
            if s0 == 0
                && d0
                && d1
                && !d2
                && e1 + 1 == s2
                && unsafe { *bytes.get_unchecked(e1) } == PATH_SEP_BYTE
                && !contains_slash(unsafe { bytes.get_unchecked(e2..) })
            {
                return Some(CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix {
                    mid: unsafe { pattern.get_unchecked(e0..s1) }.to_owned(),
                    suffix: unsafe { pattern.get_unchecked(e2..) }.to_owned(),
                });
            }
            None
        }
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
                while idx + 1 < len && bytes[idx + 1] == BYTE_STAR {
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
                let negated: bool = bytes[idx] == BYTE_BANG || bytes[idx] == BYTE_CARET;
                if negated {
                    idx += 1;
                }
                let mut ascii_lo: u64 = 0;
                let mut ascii_hi: u64 = 0;
                let mut non_ascii: Vec<(char, char)> = Vec::new();
                let mut closed: bool = false;
                let mut first_in_class: bool = true;
                while idx < len {
                    if bytes[idx] == BYTE_CLOSE_BRACKET && !first_in_class {
                        closed = true;
                        idx += 1;
                        break;
                    }
                    first_in_class = false;
                    let start_ch: char = read_class_char(pattern, bytes, &mut idx);
                    if idx + 1 < len
                        && bytes[idx] == BYTE_DASH
                        && bytes[idx + 1] != BYTE_CLOSE_BRACKET
                    {
                        idx += 1;
                        let end_ch: char = read_class_char(pattern, bytes, &mut idx);
                        if start_ch > end_ch {
                            return Err(GlobError::InvalidRange);
                        }
                        add_char_class_range(
                            &mut ascii_lo,
                            &mut ascii_hi,
                            &mut non_ascii,
                            start_ch,
                            end_ch,
                        );
                    } else {
                        add_char_class_range(
                            &mut ascii_lo,
                            &mut ascii_hi,
                            &mut non_ascii,
                            start_ch,
                            start_ch,
                        );
                    }
                }
                if !closed {
                    return Err(GlobError::UnclosedClass);
                }
                if negated {
                    ascii_lo = !ascii_lo;
                    ascii_hi = !ascii_hi;
                }
                let cls_idx: u16 = classes.len() as u16;
                classes.push(CharClass {
                    ascii_lo,
                    ascii_hi,
                    negated,
                    non_ascii,
                });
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

/// Computes the minimum candidate byte length required for `branch` to match.
///
/// # Arguments
///
/// - `&CompiledBranch` - Compiled glob branch.
///
/// # Returns
///
/// - `usize` - Lower bound on matching byte length.
pub(crate) fn branch_min_len(branch: &CompiledBranch) -> usize {
    match branch {
        CompiledBranch::Exact(s)
        | CompiledBranch::Prefix(s)
        | CompiledBranch::StarPrefix(s)
        | CompiledBranch::Suffix(s)
        | CompiledBranch::StarSuffix(s)
        | CompiledBranch::Contains(s) => s.len(),
        CompiledBranch::DoubleStarSlashStarSuffix(s) => s.len() + 1,
        CompiledBranch::PrefixStarSuffix { prefix, suffix }
        | CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix } => prefix.len() + suffix.len(),
        CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix } => {
            prefix.len() + suffix.len() + 1
        }
        CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { mid, suffix } => {
            mid.len() + suffix.len() + 1
        }
        CompiledBranch::PrefixStarSlashMidStarSuffix {
            prefix,
            mid,
            suffix,
            ..
        } => prefix.len() + mid.len() + suffix.len(),
        CompiledBranch::WildAnchors { min_len, .. } | CompiledBranch::Tokens { min_len, .. } => {
            *min_len
        }
    }
}

/// Extracts the first two bytes of a literal slice.
///
/// # Arguments
///
/// - `&[u8]` - Literal byte slice.
///
/// # Returns
///
/// - `(Option<u8>, Option<u8>)` - Bytes at offsets `0` and `1`, when present.
#[inline(always)]
fn literal_prefix_2(bytes: &[u8]) -> (Option<u8>, Option<u8>) {
    (bytes.first().copied(), bytes.get(1).copied())
}

/// Extracts the last two bytes of a literal slice.
///
/// # Arguments
///
/// - `&[u8]` - Literal byte slice.
///
/// # Returns
///
/// - `(Option<u8>, Option<u8>)` - Bytes at offsets `len - 2` and `len - 1`, when present.
#[inline(always)]
fn literal_suffix_2(bytes: &[u8]) -> (Option<u8>, Option<u8>) {
    let len: usize = bytes.len();
    (
        if len >= 2 { Some(bytes[len - 2]) } else { None },
        bytes.last().copied(),
    )
}

/// Extracts a mandatory 1-segment or 2-segment static directory prefix (`"seg/"` or `"seg1/seg2/"`) of a branch if present.
///
/// # Arguments
///
/// - `&CompiledBranch` - Compiled case-sensitive wildcard branch.
///
/// # Returns
///
/// - `Option<(&[u8], bool)>` - `(prefix_slice, is_two_segment)` ending in `'/'`, or `None`.
#[inline]
pub(crate) fn branch_dir_prefix_depth(branch: &CompiledBranch) -> Option<(&[u8], bool)> {
    let prefix: &str = match branch {
        CompiledBranch::Prefix(p)
        | CompiledBranch::StarPrefix(p)
        | CompiledBranch::PrefixStarSuffix { prefix: p, .. }
        | CompiledBranch::PrefixDoubleStarSuffix { prefix: p, .. }
        | CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix: p, .. }
        | CompiledBranch::PrefixStarSlashMidStarSuffix { prefix: p, .. }
        | CompiledBranch::WildAnchors { prefix: p, .. }
        | CompiledBranch::Tokens { prefix: p, .. } => p.as_str(),
        CompiledBranch::Exact(_)
        | CompiledBranch::Suffix(_)
        | CompiledBranch::StarSuffix(_)
        | CompiledBranch::Contains(_)
        | CompiledBranch::DoubleStarSlashStarSuffix(_)
        | CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { .. } => return None,
    };
    let bytes: &[u8] = prefix.as_bytes();
    if bytes.len() < 2 {
        return None;
    }
    let rel1: usize = find_slash(&bytes[1..])?;
    let seg1_end: usize = rel1 + 2;
    if seg1_end < bytes.len()
        && let Some(rel2) = find_slash(&bytes[seg1_end..])
        && rel2 > 0
    {
        return Some((&bytes[..seg1_end + rel2 + 1], true));
    }
    Some((&bytes[..seg1_end], false))
}

/// Extracts 4-position literal anchor constraints `(first, second, penult, last, allows_len1, requires_slash)` for a compiled branch.
///
/// # Arguments
///
/// - `&CompiledBranch` - Compiled glob branch.
///
/// # Returns
///
/// - `(Option<u8>, Option<u8>, Option<u8>, Option<u8>, bool, bool)` - Byte constraints at offsets `0`, `1`, `len-2`, `len-1`, whether a 1-byte string may match, and whether `'/'` is mandatory.
pub(crate) fn branch_anchor_profile(
    branch: &CompiledBranch,
) -> (Option<u8>, Option<u8>, Option<u8>, Option<u8>, bool, bool) {
    match branch {
        CompiledBranch::Exact(s) => {
            let b: &[u8] = s.as_bytes();
            let (f0, f1): (Option<u8>, Option<u8>) = literal_prefix_2(b);
            let (l1, l0): (Option<u8>, Option<u8>) = literal_suffix_2(b);
            (f0, f1, l1, l0, b.len() == 1, b.contains(&PATH_SEP_BYTE))
        }
        CompiledBranch::Prefix(p) | CompiledBranch::StarPrefix(p) => {
            let b: &[u8] = p.as_bytes();
            let (f0, f1): (Option<u8>, Option<u8>) = literal_prefix_2(b);
            (f0, f1, None, None, b.len() <= 1, b.contains(&PATH_SEP_BYTE))
        }
        CompiledBranch::Suffix(s)
        | CompiledBranch::StarSuffix(s)
        | CompiledBranch::DoubleStarSlashStarSuffix(s) => {
            let b: &[u8] = s.as_bytes();
            let (l1, l0): (Option<u8>, Option<u8>) = literal_suffix_2(b);
            (None, None, l1, l0, b.len() <= 1, b.contains(&PATH_SEP_BYTE))
        }
        CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { mid, suffix } => {
            let sb: &[u8] = suffix.as_bytes();
            let mb: &[u8] = mid.as_bytes();
            let (l1, l0): (Option<u8>, Option<u8>) = literal_suffix_2(sb);
            (
                None,
                None,
                l1,
                l0,
                mb.len() + sb.len() <= 1,
                mb.contains(&PATH_SEP_BYTE),
            )
        }
        CompiledBranch::PrefixStarSuffix { prefix, suffix }
        | CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix }
        | CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            let (f0, f1): (Option<u8>, Option<u8>) = literal_prefix_2(pb);
            let (l1, l0): (Option<u8>, Option<u8>) = literal_suffix_2(sb);
            (
                f0,
                f1,
                l1,
                l0,
                pb.len() + sb.len() <= 1,
                pb.contains(&PATH_SEP_BYTE) || sb.contains(&PATH_SEP_BYTE),
            )
        }
        CompiledBranch::PrefixStarSlashMidStarSuffix {
            prefix,
            mid,
            suffix,
            ..
        } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            let (f0, f1): (Option<u8>, Option<u8>) = literal_prefix_2(pb);
            let (l1, l0): (Option<u8>, Option<u8>) = literal_suffix_2(sb);
            (
                f0,
                f1,
                l1,
                l0,
                pb.len() + 1 + mid.len() + sb.len() <= 1,
                true,
            )
        }
        CompiledBranch::Contains(c) => {
            let cb: &[u8] = c.as_bytes();
            (
                None,
                None,
                None,
                None,
                cb.len() <= 1,
                cb.contains(&PATH_SEP_BYTE),
            )
        }
        CompiledBranch::WildAnchors {
            prefix,
            suffix,
            min_len,
            steps,
            ..
        } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            let (f0, f1): (Option<u8>, Option<u8>) = literal_prefix_2(pb);
            let (l1, l0): (Option<u8>, Option<u8>) = literal_suffix_2(sb);
            let mut has_slash: bool = pb.contains(&PATH_SEP_BYTE) || sb.contains(&PATH_SEP_BYTE);
            for (_, _, slash_off) in steps {
                has_slash |= slash_off.is_some();
            }
            (f0, f1, l1, l0, *min_len <= 1, has_slash)
        }
        CompiledBranch::Tokens {
            prefix,
            suffix,
            min_len,
            tokens,
            ..
        } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            let (f0, f1): (Option<u8>, Option<u8>) = literal_prefix_2(pb);
            let (l1, l0): (Option<u8>, Option<u8>) = literal_suffix_2(sb);
            let mut has_slash: bool = pb.contains(&PATH_SEP_BYTE) || sb.contains(&PATH_SEP_BYTE);
            for tok in tokens {
                if let GlobToken::Literal(PATH_SEP) = tok {
                    has_slash = true;
                }
            }
            (f0, f1, l1, l0, *min_len <= 1, has_slash)
        }
    }
}

/// Lowercases ASCII bytes from `src` directly into `dst` using 16-byte NEON/SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Source UTF-8 byte slice.
/// - `*mut u8` - Destination buffer pointer with capacity `>= src.len()`.
#[inline(always)]
pub(crate) unsafe fn ascii_lowercase_simd_into(src: &[u8], dst: *mut u8) {
    let len: usize = src.len();
    let ptr: *const u8 = src.as_ptr();
    let mut i: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len >= 16 {
        // SAFETY: NEON is baseline on little-endian aarch64 and `len >= 16` keeps all 16B loads/stores in bounds.
        unsafe {
            let va: uint8x16_t = vdupq_n_u8(b'A');
            let v25: uint8x16_t = vdupq_n_u8(25);
            let v20: uint8x16_t = vdupq_n_u8(0x20);
            while i + 16 <= len {
                let v: uint8x16_t = vld1q_u8(ptr.add(i));
                let is_up: uint8x16_t = vcleq_u8(vsubq_u8(v, va), v25);
                vst1q_u8(dst.add(i), vorrq_u8(v, vandq_u8(is_up, v20)));
                i += 16;
            }
            if i < len {
                let tail: usize = len - 16;
                let v: uint8x16_t = vld1q_u8(ptr.add(tail));
                let is_up: uint8x16_t = vcleq_u8(vsubq_u8(v, va), v25);
                vst1q_u8(dst.add(tail), vorrq_u8(v, vandq_u8(is_up, v20)));
            }
        }
        return;
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    if len >= 16 {
        // SAFETY: SSE2 is guaranteed and `len >= 16` keeps all 16B loads/stores in bounds.
        unsafe {
            let va_bias: __m128i = _mm_set1_epi8(b'A'.wrapping_add(128) as i8);
            let v_lim: __m128i = _mm_set1_epi8(-102);
            let v20: __m128i = _mm_set1_epi8(0x20);
            while i + 16 <= len {
                let v: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                let is_up: __m128i = _mm_cmpgt_epi8(v_lim, _mm_sub_epi8(v, va_bias));
                _mm_storeu_si128(
                    dst.add(i).cast::<__m128i>(),
                    _mm_or_si128(v, _mm_and_si128(is_up, v20)),
                );
                i += 16;
            }
            if i < len {
                let tail: usize = len - 16;
                let v: __m128i = _mm_loadu_si128(ptr.add(tail).cast::<__m128i>());
                let is_up: __m128i = _mm_cmpgt_epi8(v_lim, _mm_sub_epi8(v, va_bias));
                _mm_storeu_si128(
                    dst.add(tail).cast::<__m128i>(),
                    _mm_or_si128(v, _mm_and_si128(is_up, v20)),
                );
            }
        }
        return;
    }
    while i < len {
        unsafe {
            *dst.add(i) = (*ptr.add(i)).to_ascii_lowercase();
        }
        i += 1;
    }
}

/// Tests whether `bytes` contains `needle` using 32-byte unrolled NEON/SSE2 SIMD vector comparisons.
///
/// # Arguments
///
/// - `&[u8]` - Candidate byte slice to scan.
/// - `u8` - Target ASCII byte (such as `b'/'`).
///
/// # Returns
///
/// - `bool` - `true` when `needle` occurs anywhere in `bytes`.
#[inline(always)]
pub(crate) fn has_byte_simd(bytes: &[u8], needle: u8) -> bool {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut i: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if len >= 16 {
        // SAFETY: NEON is baseline on little-endian aarch64 and `len >= 16` keeps all 16B loads in bounds.
        unsafe {
            let vneedle: uint8x16_t = vdupq_n_u8(needle);
            while i + 32 <= len {
                let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i)), vneedle);
                let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i + 16)), vneedle);
                if vmaxvq_u8(vorrq_u8(e0, e1)) != 0 {
                    return true;
                }
                i += 32;
            }
            if i + 16 <= len {
                if vmaxvq_u8(vceqq_u8(vld1q_u8(ptr.add(i)), vneedle)) != 0 {
                    return true;
                }
                i += 16;
            }
            if i < len {
                return vmaxvq_u8(vceqq_u8(vld1q_u8(ptr.add(len - 16)), vneedle)) != 0;
            }
        }
        return false;
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    if len >= 16 {
        // SAFETY: SSE2 is guaranteed and `len >= 16` keeps all 16B loads in bounds.
        unsafe {
            let vneedle: __m128i = _mm_set1_epi8(needle as i8);
            while i + 32 <= len {
                let e0: __m128i =
                    _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(i).cast::<__m128i>()), vneedle);
                let e1: __m128i =
                    _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(i + 16).cast::<__m128i>()), vneedle);
                if _mm_movemask_epi8(_mm_or_si128(e0, e1)) != 0 {
                    return true;
                }
                i += 32;
            }
            if i + 16 <= len {
                if _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(ptr.add(i).cast::<__m128i>()),
                    vneedle,
                )) != 0
                {
                    return true;
                }
                i += 16;
            }
            if i < len {
                return _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>()),
                    vneedle,
                )) != 0;
            }
        }
        return false;
    }
    let _: *const u8 = ptr;
    while i < len {
        if unsafe { *bytes.get_unchecked(i) } == needle {
            return true;
        }
        i += 1;
    }
    false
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
        CompiledBranch::WildAnchors { prefix, suffix, .. }
        | CompiledBranch::Tokens { prefix, suffix, .. } => (
            prefix.as_bytes().first().copied(),
            suffix.as_bytes().last().copied(),
        ),
    }
}

/// Compares two equally-sized byte slices inline using 16-byte SIMD or unaligned word loads without PLT calls.
///
/// # Arguments
///
/// - `&[u8]` - First byte slice.
/// - `&[u8]` - Second byte slice of identical length.
///
/// # Returns
///
/// - `bool` - `true` iff all bytes match.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn bytes_eq_fast(left: &[u8], right: &[u8]) -> bool {
    let len: usize = left.len();
    let lp: *const u8 = left.as_ptr();
    let rp: *const u8 = right.as_ptr();
    if len >= 16 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let mut acc: uint8x16_t =
                veorq_u8(vld1q_u8(lp.add(len - 16)), vld1q_u8(rp.add(len - 16)));
            let mut off: usize = 0;
            while off + 16 < len {
                acc = vorrq_u8(acc, veorq_u8(vld1q_u8(lp.add(off)), vld1q_u8(rp.add(off))));
                off += 16;
            }
            return vmaxvq_u8(acc) == 0;
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
        unsafe {
            if _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(lp.add(len - 16).cast::<__m128i>()),
                _mm_loadu_si128(rp.add(len - 16).cast::<__m128i>()),
            )) != 0xFFFF
            {
                return false;
            }
            let mut off: usize = 0;
            while off + 16 < len {
                if _mm_movemask_epi8(_mm_cmpeq_epi8(
                    _mm_loadu_si128(lp.add(off).cast::<__m128i>()),
                    _mm_loadu_si128(rp.add(off).cast::<__m128i>()),
                )) != 0xFFFF
                {
                    return false;
                }
                off += 16;
            }
            return true;
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
        return left == right;
    }
    if len >= 8 {
        unsafe {
            let d0: u64 = read_unaligned(lp.cast::<u64>()) ^ read_unaligned(rp.cast::<u64>());
            let d1: u64 = read_unaligned(lp.add(len - 8).cast::<u64>())
                ^ read_unaligned(rp.add(len - 8).cast::<u64>());
            return (d0 | d1) == 0;
        }
    }
    if len >= 4 {
        unsafe {
            let d0: u32 = read_unaligned(lp.cast::<u32>()) ^ read_unaligned(rp.cast::<u32>());
            let d1: u32 = read_unaligned(lp.add(len - 4).cast::<u32>())
                ^ read_unaligned(rp.add(len - 4).cast::<u32>());
            return (d0 | d1) == 0;
        }
    }
    if len >= 2 {
        unsafe {
            let d0: u16 = read_unaligned(lp.cast::<u16>()) ^ read_unaligned(rp.cast::<u16>());
            let d1: u16 = read_unaligned(lp.add(len - 2).cast::<u16>())
                ^ read_unaligned(rp.add(len - 2).cast::<u16>());
            return (d0 | d1) == 0;
        }
    }
    len == 0 || unsafe { *lp == *rp }
}

/// Tests whether `hay` starts with `pre` using inline SIMD / word comparison without PLT calls.
///
/// # Arguments
///
/// - `&[u8]` - Candidate byte slice.
/// - `&[u8]` - Required prefix byte slice.
///
/// # Returns
///
/// - `bool` - `true` when `hay` begins with `pre`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn starts_with_fast(hay: &[u8], pre: &[u8]) -> bool {
    let plen: usize = pre.len();
    hay.len() >= plen && bytes_eq_fast(unsafe { hay.get_unchecked(..plen) }, pre)
}

/// Tests whether `hay` ends with `suf` using inline SIMD / word comparison without PLT calls.
///
/// # Arguments
///
/// - `&[u8]` - Candidate byte slice.
/// - `&[u8]` - Required suffix byte slice.
///
/// # Returns
///
/// - `bool` - `true` when `hay` ends with `suf`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn ends_with_fast(hay: &[u8], suf: &[u8]) -> bool {
    let hlen: usize = hay.len();
    let slen: usize = suf.len();
    hlen >= slen && bytes_eq_fast(unsafe { hay.get_unchecked(hlen - slen..) }, suf)
}

/// Evaluates branchless SWAR ASCII case-insensitive equality between `raw` and pre-lowercased `lower` (1..=8 bytes).
///
/// # Arguments
///
/// - `u64` - Little-endian unnormalized raw bytes.
/// - `u64` - Little-endian pre-lowercased literal bytes.
///
/// # Returns
///
/// - `bool` - `true` iff every byte matches ignoring ASCII letter case.
#[inline(always)]
fn swar_eq_ci_lower_u64(raw: u64, lower: u64) -> bool {
    let diff: u64 = raw ^ lower;
    let masked: u64 = lower & 0x7F7F_7F7F_7F7F_7F7Fu64;
    let ge_a: u64 = masked.wrapping_add(0x1F1F_1F1F_1F1F_1F1Fu64);
    let le_z: u64 = masked.wrapping_add(0x0505_0505_0505_0505u64);
    let is_lower: u64 = ((!lower & ge_a) & !le_z) & 0x8080_8080_8080_8080u64;
    (diff & !(is_lower >> 2)) == 0
}

/// Evaluates branchless SWAR ASCII case-insensitive equality between `raw` and pre-lowercased `lower` (4 bytes).
///
/// # Arguments
///
/// - `u32` - Little-endian unnormalized raw bytes.
/// - `u32` - Little-endian pre-lowercased literal bytes.
///
/// # Returns
///
/// - `bool` - `true` iff every byte matches ignoring ASCII letter case.
#[inline(always)]
fn swar_eq_ci_lower_u32(raw: u32, lower: u32) -> bool {
    let diff: u32 = raw ^ lower;
    let masked: u32 = lower & 0x7F7F_7F7Fu32;
    let ge_a: u32 = masked.wrapping_add(0x1F1F_1F1Fu32);
    let le_z: u32 = masked.wrapping_add(0x0505_0505u32);
    let is_lower: u32 = ((!lower & ge_a) & !le_z) & 0x8080_8080u32;
    (diff & !(is_lower >> 2)) == 0
}

/// Evaluates branchless SWAR ASCII case-insensitive equality between `raw` and pre-lowercased `lower` (2 bytes).
///
/// # Arguments
///
/// - `u16` - Little-endian unnormalized raw bytes.
/// - `u16` - Little-endian pre-lowercased literal bytes.
///
/// # Returns
///
/// - `bool` - `true` iff both bytes match ignoring ASCII letter case.
#[inline(always)]
fn swar_eq_ci_lower_u16(raw: u16, lower: u16) -> bool {
    let diff: u16 = raw ^ lower;
    let masked: u16 = lower & 0x7F7Fu16;
    let ge_a: u16 = masked.wrapping_add(0x1F1Fu16);
    let le_z: u16 = masked.wrapping_add(0x0505u16);
    let is_lower: u16 = ((!lower & ge_a) & !le_z) & 0x8080u16;
    (diff & !(is_lower >> 2)) == 0
}

/// Compares `raw` against an already ASCII-lowercased `lower_lit` of identical length in registers without copying.
///
/// # Arguments
///
/// - `&[u8]` - Unnormalized candidate byte slice.
/// - `&[u8]` - Pre-lowercased literal byte slice of identical length.
///
/// # Returns
///
/// - `bool` - `true` iff `raw` equals `lower_lit` ignoring ASCII letter case.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn bytes_eq_ci_lower(raw: &[u8], lower_lit: &[u8]) -> bool {
    let len: usize = raw.len();
    let rp: *const u8 = raw.as_ptr();
    let lp: *const u8 = lower_lit.as_ptr();
    if len >= 16 {
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let va: uint8x16_t = vdupq_n_u8(b'A');
            let v25: uint8x16_t = vdupq_n_u8(25);
            let v20: uint8x16_t = vdupq_n_u8(0x20);
            let tail_r: uint8x16_t = vld1q_u8(rp.add(len - 16));
            let tail_low: uint8x16_t =
                vorrq_u8(tail_r, vandq_u8(vcleq_u8(vsubq_u8(tail_r, va), v25), v20));
            let mut acc: uint8x16_t = veorq_u8(tail_low, vld1q_u8(lp.add(len - 16)));
            let mut off: usize = 0;
            while off + 16 < len {
                let vr: uint8x16_t = vld1q_u8(rp.add(off));
                let vlow: uint8x16_t = vorrq_u8(vr, vandq_u8(vcleq_u8(vsubq_u8(vr, va), v25), v20));
                acc = vorrq_u8(acc, veorq_u8(vlow, vld1q_u8(lp.add(off))));
                off += 16;
            }
            return vmaxvq_u8(acc) == 0;
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
        unsafe {
            let vbias: __m128i = _mm_set1_epi8(b'A'.wrapping_add(128) as i8);
            let vlim: __m128i = _mm_set1_epi8(-102);
            let v20: __m128i = _mm_set1_epi8(0x20);
            let tr: __m128i = _mm_loadu_si128(rp.add(len - 16).cast::<__m128i>());
            let tl: __m128i = _mm_or_si128(
                tr,
                _mm_and_si128(_mm_cmpgt_epi8(vlim, _mm_sub_epi8(tr, vbias)), v20),
            );
            if _mm_movemask_epi8(_mm_cmpeq_epi8(
                tl,
                _mm_loadu_si128(lp.add(len - 16).cast::<__m128i>()),
            )) != 0xFFFF
            {
                return false;
            }
            let mut off: usize = 0;
            while off + 16 < len {
                let vr: __m128i = _mm_loadu_si128(rp.add(off).cast::<__m128i>());
                let vl: __m128i = _mm_or_si128(
                    vr,
                    _mm_and_si128(_mm_cmpgt_epi8(vlim, _mm_sub_epi8(vr, vbias)), v20),
                );
                if _mm_movemask_epi8(_mm_cmpeq_epi8(
                    vl,
                    _mm_loadu_si128(lp.add(off).cast::<__m128i>()),
                )) != 0xFFFF
                {
                    return false;
                }
                off += 16;
            }
            return true;
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
        {
            return raw.eq_ignore_ascii_case(lower_lit);
        }
    }
    if len >= 8 {
        unsafe {
            return swar_eq_ci_lower_u64(
                read_unaligned(rp.cast::<u64>()),
                read_unaligned(lp.cast::<u64>()),
            ) && swar_eq_ci_lower_u64(
                read_unaligned(rp.add(len - 8).cast::<u64>()),
                read_unaligned(lp.add(len - 8).cast::<u64>()),
            );
        }
    }
    if len >= 4 {
        unsafe {
            return swar_eq_ci_lower_u32(
                read_unaligned(rp.cast::<u32>()),
                read_unaligned(lp.cast::<u32>()),
            ) && swar_eq_ci_lower_u32(
                read_unaligned(rp.add(len - 4).cast::<u32>()),
                read_unaligned(lp.add(len - 4).cast::<u32>()),
            );
        }
    }
    if len >= 2 {
        unsafe {
            return swar_eq_ci_lower_u16(
                read_unaligned(rp.cast::<u16>()),
                read_unaligned(lp.cast::<u16>()),
            ) && swar_eq_ci_lower_u16(
                read_unaligned(rp.add(len - 2).cast::<u16>()),
                read_unaligned(lp.add(len - 2).cast::<u16>()),
            );
        }
    }
    if len == 0 {
        return true;
    }
    let b: u8 = unsafe { *rp };
    let low: u8 = if b.wrapping_sub(b'A') <= 25 {
        b | 0x20
    } else {
        b
    };
    low == unsafe { *lp }
}

/// Builds a per-byte ASCII case-folding mask (`0x20` on `a..=z`, `0x00` elsewhere) for `lower_lit` (`<= 32` bytes).
///
/// # Arguments
///
/// - `&[u8]` - Pre-lowercased literal slice (`len <= 32`).
///
/// # Returns
///
/// - `[u8; 32]` - Case-folding bitmask aligned to `lower_lit`.
#[inline(always)]
pub(crate) fn build_ci_mask_32(lower_lit: &[u8]) -> [u8; 32] {
    let mut mask: [u8; 32] = [0u8; 32];
    let len: usize = lower_lit.len();
    let mut i: usize = 0;
    while i < len {
        let b: u8 = unsafe { *lower_lit.get_unchecked(i) };
        mask[i] = if b.wrapping_sub(b'a') <= 25 { 0x20 } else { 0 };
        i += 1;
    }
    mask
}

/// Evaluates ASCII case-insensitive equality against pre-lowercased `lower_lit` (`<= 32` bytes) using hoisted `ci_mask`.
///
/// # Arguments
///
/// - `&[u8]` - Unnormalized candidate slice of identical length.
/// - `&[u8]` - Pre-lowercased literal slice (`len <= 32`).
/// - `&[u8; 32]` - Precomputed case-folding mask from [`build_ci_mask_32`].
///
/// # Returns
///
/// - `bool` - `true` iff `(raw | ci_mask) == lower_lit`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn bytes_eq_ci_masked(raw: &[u8], lower_lit: &[u8], ci_mask: &[u8; 32]) -> bool {
    let len: usize = lower_lit.len();
    let rp: *const u8 = raw.as_ptr();
    let lp: *const u8 = lower_lit.as_ptr();
    let mp: *const u8 = ci_mask.as_ptr();
    if len >= 16 {
        let w0: u64 =
            unsafe { read_unaligned(rp.cast::<u64>()) | read_unaligned(mp.cast::<u64>()) };
        let l0: u64 = unsafe { read_unaligned(lp.cast::<u64>()) };
        let w1: u64 = unsafe {
            read_unaligned(rp.add(8).cast::<u64>()) | read_unaligned(mp.add(8).cast::<u64>())
        };
        let l1: u64 = unsafe { read_unaligned(lp.add(8).cast::<u64>()) };
        let tail: usize = len - 16;
        let w2: u64 = unsafe {
            read_unaligned(rp.add(tail).cast::<u64>()) | read_unaligned(mp.add(tail).cast::<u64>())
        };
        let l2: u64 = unsafe { read_unaligned(lp.add(tail).cast::<u64>()) };
        let w3: u64 = unsafe {
            read_unaligned(rp.add(len - 8).cast::<u64>())
                | read_unaligned(mp.add(len - 8).cast::<u64>())
        };
        let l3: u64 = unsafe { read_unaligned(lp.add(len - 8).cast::<u64>()) };
        return (((w0 ^ l0) | (w1 ^ l1)) | ((w2 ^ l2) | (w3 ^ l3))) == 0;
    }
    if len >= 8 {
        let w0: u64 =
            unsafe { read_unaligned(rp.cast::<u64>()) | read_unaligned(mp.cast::<u64>()) };
        let l0: u64 = unsafe { read_unaligned(lp.cast::<u64>()) };
        let w1: u64 = unsafe {
            read_unaligned(rp.add(len - 8).cast::<u64>())
                | read_unaligned(mp.add(len - 8).cast::<u64>())
        };
        let l1: u64 = unsafe { read_unaligned(lp.add(len - 8).cast::<u64>()) };
        return ((w0 ^ l0) | (w1 ^ l1)) == 0;
    }
    if len >= 4 {
        let w0: u32 =
            unsafe { read_unaligned(rp.cast::<u32>()) | read_unaligned(mp.cast::<u32>()) };
        let l0: u32 = unsafe { read_unaligned(lp.cast::<u32>()) };
        let w1: u32 = unsafe {
            read_unaligned(rp.add(len - 4).cast::<u32>())
                | read_unaligned(mp.add(len - 4).cast::<u32>())
        };
        let l1: u32 = unsafe { read_unaligned(lp.add(len - 4).cast::<u32>()) };
        return ((w0 ^ l0) | (w1 ^ l1)) == 0;
    }
    let w0: u16 = unsafe { read_unaligned(rp.cast::<u16>()) | read_unaligned(mp.cast::<u16>()) };
    let l0: u16 = unsafe { read_unaligned(lp.cast::<u16>()) };
    let w1: u16 = unsafe {
        read_unaligned(rp.add(len - 2).cast::<u16>())
            | read_unaligned(mp.add(len - 2).cast::<u16>())
    };
    let l1: u16 = unsafe { read_unaligned(lp.add(len - 2).cast::<u16>()) };
    ((w0 ^ l0) | (w1 ^ l1)) == 0
}

/// Extracts `(prefix, suffix, slash_mode)` from a simple structural branch when both literals are `<= 32` bytes.
///
/// `slash_mode`: `0` = no slash check, `1` = forbid `/` in middle, `2` = require `/` in middle, `3` = exact length.
///
/// # Arguments
///
/// - `&CompiledBranch` - Pre-lowercased compiled branch.
///
/// # Returns
///
/// - `Option<(&[u8], &[u8], u8)>` - Hoisted `(prefix, suffix, slash_mode)` descriptor or `None`.
#[inline(always)]
pub(crate) fn extract_ci_fast_spec(branch: &CompiledBranch) -> Option<(&[u8], &[u8], u8)> {
    let spec: (&[u8], &[u8], u8) = match branch {
        CompiledBranch::Exact(lit) => (lit.as_bytes(), &[], 3),
        CompiledBranch::Prefix(pre) => (pre.as_bytes(), &[], 0),
        CompiledBranch::Suffix(suf) => (&[], suf.as_bytes(), 0),
        CompiledBranch::StarPrefix(pre) => (pre.as_bytes(), &[], 1),
        CompiledBranch::StarSuffix(suf) => (&[], suf.as_bytes(), 1),
        CompiledBranch::PrefixStarSuffix { prefix, suffix } => {
            (prefix.as_bytes(), suffix.as_bytes(), 1)
        }
        CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix } => {
            (prefix.as_bytes(), suffix.as_bytes(), 0)
        }
        CompiledBranch::DoubleStarSlashStarSuffix(suf) => (&[], suf.as_bytes(), 2),
        CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix } => {
            (prefix.as_bytes(), suffix.as_bytes(), 2)
        }
        _ => return None,
    };
    if spec.0.len() <= 32 && spec.1.len() <= 32 {
        Some(spec)
    } else {
        None
    }
}

/// Evaluates simple prefix/suffix/exact compiled branches case-insensitively without copying `candidate`.
///
/// Returns `Some(bool)` for the nine direct structural variants whose literals are already ASCII-lowercased,
/// or `None` for general branches that require a lowercased candidate buffer.
///
/// # Arguments
///
/// - `&CompiledBranch` - Pre-lowercased compiled branch.
/// - `&str` - Original unnormalized candidate string.
///
/// # Returns
///
/// - `Option<bool>` - Direct match result or `None` to fall back to buffered lowercasing.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn try_match_branch_ci(branch: &CompiledBranch, candidate: &str) -> Option<bool> {
    let cbytes: &[u8] = candidate.as_bytes();
    let clen: usize = cbytes.len();
    match branch {
        CompiledBranch::Exact(lit) => {
            let lb: &[u8] = lit.as_bytes();
            Some(clen == lb.len() && bytes_eq_ci_lower(cbytes, lb))
        }
        CompiledBranch::Prefix(pre) => {
            let pb: &[u8] = pre.as_bytes();
            Some(
                clen >= pb.len()
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(..pb.len()) }, pb),
            )
        }
        CompiledBranch::Suffix(suf) => {
            let sb: &[u8] = suf.as_bytes();
            Some(
                clen >= sb.len()
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(clen - sb.len()..) }, sb),
            )
        }
        CompiledBranch::StarPrefix(pre) => {
            let pb: &[u8] = pre.as_bytes();
            Some(
                clen >= pb.len()
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(..pb.len()) }, pb)
                    && !contains_slash(unsafe { cbytes.get_unchecked(pb.len()..) }),
            )
        }
        CompiledBranch::StarSuffix(suf) => {
            let sb: &[u8] = suf.as_bytes();
            Some(
                clen >= sb.len()
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(clen - sb.len()..) }, sb)
                    && !contains_slash(unsafe { cbytes.get_unchecked(..clen - sb.len()) }),
            )
        }
        CompiledBranch::PrefixStarSuffix { prefix, suffix } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            Some(
                clen >= pb.len() + sb.len()
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(..pb.len()) }, pb)
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(clen - sb.len()..) }, sb)
                    && !contains_slash(unsafe { cbytes.get_unchecked(pb.len()..clen - sb.len()) }),
            )
        }
        CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            Some(
                clen >= pb.len() + sb.len()
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(..pb.len()) }, pb)
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(clen - sb.len()..) }, sb),
            )
        }
        CompiledBranch::DoubleStarSlashStarSuffix(suf) => {
            let sb: &[u8] = suf.as_bytes();
            Some(
                clen >= sb.len()
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(clen - sb.len()..) }, sb)
                    && contains_slash(unsafe { cbytes.get_unchecked(..clen - sb.len()) }),
            )
        }
        CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            Some(
                clen > pb.len() + sb.len()
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(clen - sb.len()..) }, sb)
                    && bytes_eq_ci_lower(unsafe { cbytes.get_unchecked(..pb.len()) }, pb)
                    && contains_slash(unsafe { cbytes.get_unchecked(pb.len()..clen - sb.len()) }),
            )
        }
        _ => None,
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
    let cbytes: &[u8] = candidate.as_bytes();
    match branch {
        CompiledBranch::Exact(lit) => {
            let lb: &[u8] = lit.as_bytes();
            cbytes.len() == lb.len() && bytes_eq_fast(cbytes, lb)
        }
        CompiledBranch::Prefix(pre) => starts_with_fast(cbytes, pre.as_bytes()),
        CompiledBranch::Suffix(suf) => ends_with_fast(cbytes, suf.as_bytes()),
        CompiledBranch::StarPrefix(pre) => {
            let pb: &[u8] = pre.as_bytes();
            starts_with_fast(cbytes, pb)
                && !contains_slash(unsafe { cbytes.get_unchecked(pb.len()..) })
        }
        CompiledBranch::StarSuffix(suf) => {
            let sb: &[u8] = suf.as_bytes();
            ends_with_fast(cbytes, sb)
                && !contains_slash(unsafe { cbytes.get_unchecked(..cbytes.len() - sb.len()) })
        }
        CompiledBranch::PrefixStarSuffix { prefix, suffix } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            let min_len: usize = pb.len() + sb.len();
            cbytes.len() >= min_len
                && bytes_eq_fast(unsafe { cbytes.get_unchecked(..pb.len()) }, pb)
                && bytes_eq_fast(
                    unsafe { cbytes.get_unchecked(cbytes.len() - sb.len()..) },
                    sb,
                )
                && !contains_slash(unsafe {
                    cbytes.get_unchecked(pb.len()..cbytes.len() - sb.len())
                })
        }
        CompiledBranch::PrefixDoubleStarSuffix { prefix, suffix } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            cbytes.len() >= pb.len() + sb.len()
                && bytes_eq_fast(unsafe { cbytes.get_unchecked(..pb.len()) }, pb)
                && bytes_eq_fast(
                    unsafe { cbytes.get_unchecked(cbytes.len() - sb.len()..) },
                    sb,
                )
        }
        CompiledBranch::Contains(sub) => {
            let needle: &[u8] = sub.as_bytes();
            cbytes.len() >= needle.len() && find_bytes(cbytes, needle).is_some()
        }
        CompiledBranch::DoubleStarSlashStarSuffix(suf) => {
            let sb: &[u8] = suf.as_bytes();
            ends_with_fast(cbytes, sb)
                && contains_slash(unsafe { cbytes.get_unchecked(..cbytes.len() - sb.len()) })
        }
        CompiledBranch::PrefixDoubleStarSlashStarSuffix { prefix, suffix } => {
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            let p_len: usize = pb.len();
            let s_len: usize = sb.len();
            cbytes.len() > p_len + s_len
                && bytes_eq_fast(unsafe { cbytes.get_unchecked(cbytes.len() - s_len..) }, sb)
                && bytes_eq_fast(unsafe { cbytes.get_unchecked(..p_len) }, pb)
                && contains_slash(unsafe { cbytes.get_unchecked(p_len..cbytes.len() - s_len) })
        }
        CompiledBranch::DoubleStarMidDoubleStarSlashStarSuffix { mid, suffix } => {
            let sb: &[u8] = suffix.as_bytes();
            let s_len: usize = sb.len();
            let m_len: usize = mid.len();
            if cbytes.len() <= m_len + s_len
                || !bytes_eq_fast(unsafe { cbytes.get_unchecked(cbytes.len() - s_len..) }, sb)
            {
                return false;
            }
            let head: &[u8] = unsafe { cbytes.get_unchecked(..cbytes.len() - s_len) };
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
            let pb: &[u8] = prefix.as_bytes();
            let sb: &[u8] = suffix.as_bytes();
            let p_len: usize = pb.len();
            let s_len: usize = sb.len();
            let m_len: usize = mid.len();
            if cbytes.len() < p_len + m_len + s_len
                || !bytes_eq_fast(unsafe { cbytes.get_unchecked(..p_len) }, pb)
                || !bytes_eq_fast(unsafe { cbytes.get_unchecked(cbytes.len() - s_len..) }, sb)
            {
                return false;
            }
            let body: &[u8] = unsafe { cbytes.get_unchecked(p_len..cbytes.len() - s_len) };
            let Some(fs) = find_slash(body) else {
                return false;
            };
            if fs < *slash_offset {
                return false;
            }
            let pos: usize = fs - *slash_offset;
            pos + m_len <= body.len()
                && bytes_eq_fast(&body[pos..pos + m_len], mid.as_bytes())
                && !contains_slash(&body[pos + m_len..])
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
            if cbytes.len() < *min_len
                || !bytes_eq_fast(unsafe { cbytes.get_unchecked(..pb.len()) }, pb)
                || !bytes_eq_fast(
                    unsafe { cbytes.get_unchecked(cbytes.len() - sb.len()..) },
                    sb,
                )
            {
                return false;
            }
            let body: &[u8] = unsafe { cbytes.get_unchecked(pb.len()..cbytes.len() - sb.len()) };
            match_wild_anchors(steps, *tail_dstar, *tail_split_idx, body)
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
            if cbytes.len() < *min_len
                || !bytes_eq_fast(unsafe { cbytes.get_unchecked(..pb.len()) }, pb)
                || !bytes_eq_fast(
                    unsafe { cbytes.get_unchecked(cbytes.len() - sb.len()..) },
                    sb,
                )
            {
                return false;
            }
            let mid: &str = unsafe { candidate.get_unchecked(pb.len()..cbytes.len() - sb.len()) };
            if !fixed_ops.is_empty() {
                return match_fixed_ascii_ops(
                    fixed_ops,
                    classes,
                    tokens,
                    *fixed_non_ascii_capable,
                    mid,
                    path_aware,
                );
            }
            match_tokens_anchored(tokens, classes, wild_anchors, mid, path_aware)
        }
    }
}

/// Evaluates a pre-extracted multi-wildcard literal-anchor sequence against `body` with SIMD anchor jumps and O(1) tail-slash split.
///
/// # Arguments
///
/// - `&[(bool, String, Option<usize>)]` - Pre-extracted `(crosses_slash, literal, first_slash_offset)` steps.
/// - `bool` - Whether the trailing wildcard crosses `/` (`true` for `**`, `false` for `*`).
/// - `usize` - Precomputed tail-slash split step index (`usize::MAX` when unavailable).
/// - `&[u8]` - Candidate body bytes after stripping prefix and suffix.
///
/// # Returns
///
/// - `bool` - `true` when `body` matches all anchor steps.
#[inline(always)]
pub(crate) fn match_wild_anchors(
    steps: &[(bool, String, Option<usize>)],
    tail_dstar: bool,
    tail_split_idx: usize,
    body: &[u8],
) -> bool {
    if tail_split_idx < steps.len() {
        let Some(ls) = rfind_slash(body) else {
            return false;
        };
        let mut seg_pos: usize = ls + 1;
        let mut j: usize = tail_split_idx + 1;
        while j < steps.len() {
            let lit: &[u8] = steps[j].1.as_bytes();
            let rem: &[u8] = &body[seg_pos..];
            if rem.len() < lit.len() {
                return false;
            }
            let Some(off) = find_bytes(rem, lit) else {
                return false;
            };
            seg_pos += off + lit.len();
            j += 1;
        }
        let split_lit: &[u8] = steps[tail_split_idx].1.as_bytes();
        let head_end: usize = ls + 1;
        if head_end < split_lit.len() || &body[head_end - split_lit.len()..head_end] != split_lit {
            return false;
        }
        if tail_split_idx == 0 {
            return true;
        }
        return match_wild_anchors_linear(
            &steps[..tail_split_idx],
            true,
            &body[..head_end - split_lit.len()],
        );
    }
    match_wild_anchors_linear(steps, tail_dstar, body)
}

/// Linear-time single-`DoubleStar`-backtrack matcher for pre-extracted literal-anchor steps.
///
/// # Arguments
///
/// - `&[(bool, String, Option<usize>)]` - Anchor steps `(crosses_slash, literal, first_slash_offset)`.
/// - `bool` - Whether the trailing wildcard crosses `/`.
/// - `&[u8]` - Candidate body bytes.
///
/// # Returns
///
/// - `bool` - `true` when `body` matches the anchor sequence.
#[inline]
fn match_wild_anchors_linear(
    steps: &[(bool, String, Option<usize>)],
    tail_dstar: bool,
    body: &[u8],
) -> bool {
    let slen: usize = steps.len();
    let blen: usize = body.len();
    let mut si: usize = 0;
    let mut bi: usize = 0;
    let mut bt: Option<(usize, usize)> = None;
    loop {
        if si == slen {
            if tail_dstar || !contains_slash(&body[bi..]) {
                return true;
            }
        } else {
            let (is_dstar, lit_str, slash_opt): &(bool, String, Option<usize>) = &steps[si];
            let lit: &[u8] = lit_str.as_bytes();
            if *is_dstar {
                if blen - bi < lit.len() {
                    return false;
                }
                let Some(off) = find_bytes(&body[bi..], lit) else {
                    return false;
                };
                let hit: usize = bi + off;
                bt = Some((si, hit + 1));
                bi = hit + lit.len();
                si += 1;
                continue;
            }
            if let Some(slash_off) = *slash_opt {
                if let Some(fs) = find_slash(&body[bi..])
                    && fs >= slash_off
                {
                    let hit: usize = bi + fs - slash_off;
                    if hit + lit.len() <= blen && &body[hit..hit + lit.len()] == lit {
                        bi = hit + lit.len();
                        si += 1;
                        continue;
                    }
                }
            } else {
                let seg_end: usize = find_slash(&body[bi..]).map_or(blen, |s: usize| bi + s);
                if seg_end - bi >= lit.len()
                    && let Some(off) = find_bytes(&body[bi..seg_end], lit)
                {
                    bi += off + lit.len();
                    si += 1;
                    continue;
                }
            }
        }
        let Some((bt_si, bt_from)) = bt else {
            return false;
        };
        si = bt_si;
        bi = bt_from;
    }
}

/// Matches a wildcard-free middle slice against compact fixed-width ASCII opcodes with UTF-8 fallback.
///
/// # Arguments
///
/// - `&[u16]` - Compact fixed opcodes (`0..128` literal byte, `128` any char, `129 + cls` character class).
/// - `&[CharClass]` - Compiled character class side table.
/// - `&[GlobToken]` - Original tokens used only on multi-byte UTF-8 fallback.
/// - `bool` - Whether any opcode can match a multi-byte UTF-8 scalar.
/// - `&str` - Candidate middle slice after prefix/suffix stripping.
/// - `bool` - Whether `?` and `[...]` exclude `/`.
///
/// # Returns
///
/// - `bool` - `true` iff `mid` matches all fixed tokens.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn match_fixed_ascii_ops(
    fixed_ops: &[u16],
    classes: &[CharClass],
    tokens: &[GlobToken],
    non_ascii_capable: bool,
    mid: &str,
    path_aware: bool,
) -> bool {
    let bytes: &[u8] = mid.as_bytes();
    let op_len: usize = fixed_ops.len();
    if bytes.len() == op_len {
        let mut i: usize = 0;
        while i < op_len {
            let b: u8 = unsafe { *bytes.get_unchecked(i) };
            let op: u16 = unsafe { *fixed_ops.get_unchecked(i) };
            if op < 128 {
                if b != (op as u8) {
                    return false;
                }
            } else {
                if b >= 128 || (path_aware && b == PATH_SEP_BYTE) {
                    return false;
                }
                if op > 128
                    && !match_class_ascii(unsafe { classes.get_unchecked((op - 129) as usize) }, b)
                {
                    return false;
                }
            }
            i += 1;
        }
        return true;
    }
    if !non_ascii_capable {
        return false;
    }
    match_tokens_utf8(tokens, classes, mid, path_aware)
}

/// Evaluates whether a token slice matches `text` using pre-extracted wildcard anchor slices.
///
/// # Arguments
///
/// - `&[GlobToken]` - Compiled glob tokens.
/// - `&[CharClass]` - Side table of character classes.
/// - `&[(u16, u8, [u8; 13])]` - Sorted pre-extracted `(token_idx, len, bytes)` wildcard anchors.
/// - `&str` - Candidate string slice.
/// - `bool` - Whether single-segment wildcards exclude `/`.
///
/// # Returns
///
/// - `bool` - `true` when matched.
#[inline]
pub(crate) fn match_tokens_anchored(
    tokens: &[GlobToken],
    classes: &[CharClass],
    wild_anchors: &[(u16, u8, [u8; 13])],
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
                    let Some((hit, run_len)) = find_dstar_anchor_pre(wild_anchors, ti, bytes, bi)
                    else {
                        return false;
                    };
                    dstar_ti = Some(ti);
                    dstar_bi = hit;
                    star_ti = None;
                    bi = hit + run_len;
                    ti += 1 + run_len;
                    continue;
                }
                GlobToken::Star => {
                    if ti + 1 == tlen {
                        if !contains_slash(unsafe { bytes.get_unchecked(bi..) }) {
                            return true;
                        }
                        if dstar_ti.is_none() {
                            return false;
                        }
                    } else if let Some((hit, run_len)) =
                        find_star_anchor_pre(wild_anchors, ti, bytes, bi)
                    {
                        star_ti = Some(ti);
                        star_bi = hit;
                        bi = hit + run_len;
                        ti += 1 + run_len;
                        continue;
                    } else if dstar_ti.is_none() {
                        return false;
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
            let next_start: usize = star_bi + 1;
            if let Some((hit, run_len)) =
                find_star_anchor_pre(wild_anchors, s_ti, bytes, next_start)
            {
                star_bi = hit;
                bi = hit + run_len;
                ti = s_ti + 1 + run_len;
                continue;
            }
        }
        if let Some(ds_ti) = dstar_ti {
            let next_start: usize = dstar_bi + 1;
            let Some((hit, run_len)) =
                find_dstar_anchor_pre(wild_anchors, ds_ti, bytes, next_start)
            else {
                return false;
            };
            dstar_bi = hit;
            bi = hit + run_len;
            ti = ds_ti + 1 + run_len;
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

/// Looks up the pre-extracted ASCII anchor byte slice for wildcard token index `tok_idx`.
///
/// # Arguments
///
/// - `&[(u16, u8, [u8; 13])]` - Pre-extracted wildcard anchor list.
/// - `usize` - Wildcard token index.
///
/// # Returns
///
/// - `&[u8]` - Pre-extracted anchor slice (empty when absent).
#[inline(always)]
fn lookup_wild_anchor(wild_anchors: &[(u16, u8, [u8; 13])], tok_idx: usize) -> &[u8] {
    let target: u16 = tok_idx as u16;
    for (idx, len, buf) in wild_anchors {
        if *idx == target {
            return unsafe { buf.get_unchecked(..usize::from(*len)) };
        }
        if *idx > target {
            break;
        }
    }
    &[]
}

/// Finds the next candidate position matching the pre-extracted literal anchor following a `**` token.
///
/// # Arguments
///
/// - `&[(u16, u8, [u8; 13])]` - Pre-extracted wildcard anchor list.
/// - `usize` - Index of the `GlobToken::DoubleStar` token.
/// - `&[u8]` - Full candidate byte slice.
/// - `usize` - Starting byte offset to search from.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - `Some((hit_pos, run_len))` on match, or `None` if impossible.
#[inline(always)]
fn find_dstar_anchor_pre(
    wild_anchors: &[(u16, u8, [u8; 13])],
    dstar_idx: usize,
    bytes: &[u8],
    from: usize,
) -> Option<(usize, usize)> {
    let run: &[u8] = lookup_wild_anchor(wild_anchors, dstar_idx);
    let run_len: usize = run.len();
    if run_len == 0 {
        return Some((from, 0));
    }
    if run_len == 1 {
        let off: usize = find_byte(unsafe { bytes.get_unchecked(from..) }, unsafe {
            *run.get_unchecked(0)
        })?;
        return Some((from + off, 1));
    }
    let hay: &[u8] = unsafe { bytes.get_unchecked(from..) };
    if hay.len() < run_len {
        return None;
    }
    let off: usize = find_bytes(hay, run)?;
    Some((from + off, run_len))
}

/// Finds the next position within the current path segment matching the pre-extracted anchor following a `*` token.
///
/// # Arguments
///
/// - `&[(u16, u8, [u8; 13])]` - Pre-extracted wildcard anchor list.
/// - `usize` - Index of the `GlobToken::Star` token.
/// - `&[u8]` - Full candidate byte slice.
/// - `usize` - Starting byte offset to search from.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - `Some((hit_pos, run_len))` on match, or `None` if no match precedes `/`.
#[inline(always)]
fn find_star_anchor_pre(
    wild_anchors: &[(u16, u8, [u8; 13])],
    star_idx: usize,
    bytes: &[u8],
    from: usize,
) -> Option<(usize, usize)> {
    let run: &[u8] = lookup_wild_anchor(wild_anchors, star_idx);
    let run_len: usize = run.len();
    if run_len == 0 {
        return Some((from, 0));
    }
    if run_len == 1 {
        let (off, true): (usize, bool) =
            find_byte_or_slash(unsafe { bytes.get_unchecked(from..) }, unsafe {
                *run.get_unchecked(0)
            })?
        else {
            return None;
        };
        return Some((from + off, 1));
    }
    let seg_end: usize =
        find_slash(unsafe { bytes.get_unchecked(from..) }).map_or(bytes.len(), |s: usize| from + s);
    let seg: &[u8] = unsafe { bytes.get_unchecked(from..seg_end) };
    if seg.len() < run_len {
        return None;
    }
    let off: usize = find_bytes(seg, run)?;
    Some((from + off, run_len))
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
