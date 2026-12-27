use super::*;

/// Returns `true` when `val` is a clean single-line plain ASCII YAML scalar that Prettier preserves verbatim.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed scalar bytes.
///
/// # Returns
///
/// - `bool` - Whether Prettier leaves this plain scalar completely unchanged.
#[inline]
pub(crate) fn is_fast_yaml_plain_scalar(val: &[u8]) -> bool {
    let len: usize = val.len();
    if len == 0 {
        return false;
    }
    let first: u8 = val[0];
    if !(first.is_ascii_alphanumeric() || first == YAML_BYTE_UNDER || first == YAML_BYTE_SLASH) {
        return false;
    }
    let mut prev_space: bool = false;
    let mut prev_colon: bool = false;
    for &b in val {
        if b == YAML_BYTE_SPACE {
            if prev_space || prev_colon {
                return false;
            }
            prev_space = true;
            prev_colon = false;
            continue;
        }
        if YAML_PLAIN_BAD_LUT[b as usize] != 0 {
            return false;
        }
        prev_colon = b == YAML_BYTE_COLON;
        prev_space = false;
    }
    !prev_colon
}

/// Validates and formats a clean YAML double-quoted string (`"..."` -> `'...'`) with no apostrophe or backslash escapes.
///
/// # Arguments
///
/// - `&str` - Trimmed candidate value slice.
/// - `&mut String` - Destination formatted buffer.
///
/// # Returns
///
/// - `bool` - `true` if `val` was a clean double-quoted string emitted as `'...'`.
#[inline]
pub(crate) fn write_fast_yaml_dquoted(val: &str, out: &mut String) -> bool {
    let bytes: &[u8] = val.as_bytes();
    if bytes.len() < 2 || bytes[bytes.len() - 1] != YAML_BYTE_DQUOTE {
        return false;
    }
    let inner: &[u8] = &bytes[1..(bytes.len() - 1)];
    if find_byte_simd(inner, 0, YAML_BYTE_DQUOTE) < inner.len() {
        return false;
    }
    out.push('\'');
    out.push_str(&val[1..(val.len() - 1)]);
    out.push('\'');
    true
}

/// Validates and formats a single-line YAML value (clean `"..."`, single-line flow array `[...]`, or safe plain scalar).
///
/// # Arguments
///
/// - `&str` - Trimmed value text after `: `.
/// - `&mut String` - Destination formatted buffer.
///
/// # Returns
///
/// - `bool` - `true` when emitted cleanly, `false` to fall back to `tidy::yaml::format`.
#[inline]
pub(crate) fn write_fast_yaml_value(val: &str, out: &mut String) -> bool {
    let bytes: &[u8] = val.as_bytes();
    match bytes[0] {
        YAML_BYTE_DQUOTE => write_fast_yaml_dquoted(val, out),
        YAML_BYTE_LBRACKET => {
            if bytes[bytes.len() - 1] != YAML_BYTE_RBRACKET {
                return false;
            }
            let inner: &str = val[1..(val.len() - 1)].trim_matches(TEXT_SPACE);
            if inner.is_empty() {
                out.push_str("[]");
                return true;
            }
            out.push('[');
            let mut pos: usize = 0;
            let inner_bytes: &[u8] = inner.as_bytes();
            let inner_len: usize = inner_bytes.len();
            let mut first: bool = true;
            loop {
                while pos < inner_len && inner_bytes[pos] == YAML_BYTE_SPACE {
                    pos += 1;
                }
                if pos >= inner_len {
                    return false;
                }
                if !first {
                    out.push_str(YAML_COMMA_SPACE);
                }
                first = false;
                if inner_bytes[pos] == YAML_BYTE_DQUOTE {
                    let start: usize = pos;
                    pos += 1;
                    while pos < inner_len && inner_bytes[pos] != YAML_BYTE_DQUOTE {
                        pos += 1;
                    }
                    if pos >= inner_len {
                        return false;
                    }
                    pos += 1;
                    out.push('\'');
                    out.push_str(&inner[(start + 1)..(pos - 1)]);
                    out.push('\'');
                } else {
                    let start: usize = pos;
                    while pos < inner_len
                        && inner_bytes[pos] != YAML_BYTE_COMMA
                        && inner_bytes[pos] != YAML_BYTE_SPACE
                    {
                        pos += 1;
                    }
                    let token: &str = &inner[start..pos];
                    if !is_fast_yaml_plain_scalar(token.as_bytes()) {
                        return false;
                    }
                    out.push_str(token);
                }
                while pos < inner_len && inner_bytes[pos] == YAML_BYTE_SPACE {
                    pos += 1;
                }
                if pos == inner_len {
                    out.push(']');
                    return true;
                }
                if inner_bytes[pos] == YAML_BYTE_COMMA {
                    pos += 1;
                    continue;
                }
                return false;
            }
        }
        _ => {
            if !is_fast_yaml_plain_scalar(bytes) {
                return false;
            }
            out.push_str(val);
            true
        }
    }
}

/// Scans `bytes` for any non-ASCII or syntax byte disqualifying the YAML fast path using NEON table lookup, x86_64 SSE2 SIMD, or scalar LUT.
///
/// # Arguments
///
/// - `&[u8]` - Raw YAML input bytes.
///
/// # Returns
///
/// - `bool` - `true` if any byte requires fallback to `tidy::yaml::format`.
#[inline(always)]
fn has_yaml_forbidden_byte(bytes: &[u8]) -> bool {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut p: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        if len >= 16 {
            let hi_lut: uint8x16_t = vld1q_u8(YAML_FORBIDDEN_HI_LUT.as_ptr());
            let lo_lut: uint8x16_t = vld1q_u8(YAML_FORBIDDEN_LO_LUT.as_ptr());
            let v0f: uint8x16_t = vdupq_n_u8(0x0F);
            while p + 32 <= len {
                let v0: uint8x16_t = vld1q_u8(ptr.add(p));
                let v1: uint8x16_t = vld1q_u8(ptr.add(p + 16));
                let f0: uint8x16_t = vandq_u8(
                    vqtbl1q_u8(lo_lut, vandq_u8(v0, v0f)),
                    vqtbl1q_u8(hi_lut, vshrq_n_u8::<4>(v0)),
                );
                let f1: uint8x16_t = vandq_u8(
                    vqtbl1q_u8(lo_lut, vandq_u8(v1, v0f)),
                    vqtbl1q_u8(hi_lut, vshrq_n_u8::<4>(v1)),
                );
                if vmaxvq_u8(vorrq_u8(f0, f1)) != 0 {
                    return true;
                }
                p += 32;
            }
            while p + 16 <= len {
                let v: uint8x16_t = vld1q_u8(ptr.add(p));
                let f: uint8x16_t = vandq_u8(
                    vqtbl1q_u8(lo_lut, vandq_u8(v, v0f)),
                    vqtbl1q_u8(hi_lut, vshrq_n_u8::<4>(v)),
                );
                if vmaxvq_u8(f) != 0 {
                    return true;
                }
                p += 16;
            }
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        if len >= 16 {
            let vspace: __m128i = _mm_set1_epi8(YAML_BYTE_SPACE as i8);
            let vlf: __m128i = _mm_set1_epi8(YAML_BYTE_LF as i8);
            let vdel: __m128i = _mm_set1_epi8(YAML_BYTE_DEL as i8);
            let vsquote: __m128i = _mm_set1_epi8(YAML_BYTE_SQUOTE as i8);
            let vbslash: __m128i = _mm_set1_epi8(YAML_BYTE_BACKSLASH as i8);
            let vdollar: __m128i = _mm_set1_epi8(YAML_BYTE_DOLLAR as i8);
            let vlbrace: __m128i = _mm_set1_epi8(b'{' as i8);
            let vrbrace: __m128i = _mm_set1_epi8(b'}' as i8);
            let vpipe: __m128i = _mm_set1_epi8(b'|' as i8);
            let vgt: __m128i = _mm_set1_epi8(b'>' as i8);
            let vamp: __m128i = _mm_set1_epi8(b'&' as i8);
            let vstar: __m128i = _mm_set1_epi8(b'*' as i8);
            let vbang: __m128i = _mm_set1_epi8(b'!' as i8);
            let vqmark: __m128i = _mm_set1_epi8(b'?' as i8);
            while p + 16 <= len {
                let chunk: __m128i = _mm_loadu_si128(ptr.add(p).cast::<__m128i>());
                let ctrl: __m128i =
                    _mm_andnot_si128(_mm_cmpeq_epi8(chunk, vlf), _mm_cmpgt_epi8(vspace, chunk));
                let m0: __m128i = _mm_or_si128(ctrl, _mm_cmpeq_epi8(chunk, vdel));
                let m1: __m128i = _mm_or_si128(
                    _mm_cmpeq_epi8(chunk, vsquote),
                    _mm_cmpeq_epi8(chunk, vbslash),
                );
                let m2: __m128i = _mm_or_si128(
                    _mm_cmpeq_epi8(chunk, vdollar),
                    _mm_cmpeq_epi8(chunk, vlbrace),
                );
                let m3: __m128i =
                    _mm_or_si128(_mm_cmpeq_epi8(chunk, vrbrace), _mm_cmpeq_epi8(chunk, vpipe));
                let m4: __m128i =
                    _mm_or_si128(_mm_cmpeq_epi8(chunk, vgt), _mm_cmpeq_epi8(chunk, vamp));
                let m5: __m128i =
                    _mm_or_si128(_mm_cmpeq_epi8(chunk, vstar), _mm_cmpeq_epi8(chunk, vbang));
                let m6: __m128i = _mm_or_si128(
                    _mm_or_si128(_mm_or_si128(m0, m1), _mm_or_si128(m2, m3)),
                    _mm_or_si128(_mm_or_si128(m4, m5), _mm_cmpeq_epi8(chunk, vqmark)),
                );
                let mask: i32 = _mm_movemask_epi8(chunk) | _mm_movemask_epi8(m6);
                if mask != 0 {
                    return true;
                }
                p += 16;
            }
        }
    }
    while p < len {
        if YAML_FORBIDDEN_LUT[unsafe { *ptr.add(p) } as usize] != 0 {
            return true;
        }
        p += 1;
    }
    false
}

/// Attempts zero-CST Prettier 3.7.4 formatting for clean block ASCII YAML, returning `Cow::Borrowed` with zero allocation when already canonical.
///
/// # Arguments
///
/// - `&'a str` - Raw YAML source text.
///
/// # Returns
///
/// - `Option<Cow<'a, str>>` - Borrowed or newly formatted YAML on fast-path hit, or `None` to fall back to `tidy::yaml::format`.
pub(crate) fn try_format_yaml_fast_cow<'a>(input: &'a str) -> Option<Cow<'a, str>> {
    let bytes: &[u8] = input.as_bytes();
    if bytes.is_empty() || has_yaml_forbidden_byte(bytes) {
        return None;
    }
    let mut out: String = String::new();
    let mut scopes: [(usize, usize, bool); YAML_FAST_MAX_DEPTH] =
        [(0, 0, false); YAML_FAST_MAX_DEPTH];
    let mut scope_len: usize = 1;
    let mut pending_parent: Option<(usize, usize)> = None;
    let mut prev_blank: bool = false;
    let mut clean_run_start: usize = 0;
    let mut clean_run_end: usize = 0;
    let mut line_start: usize = 0;
    let total_len: usize = bytes.len();
    while line_start < total_len {
        let line_end: usize = find_byte_simd(bytes, line_start, YAML_BYTE_LF);
        let has_lf: bool = line_end < total_len;
        let next_start: usize = if has_lf { line_end + 1 } else { total_len };
        let line: &str = &input[line_start..line_end];
        let line_bytes: &[u8] = &bytes[line_start..line_end];
        let mut raw_indent: usize = 0;
        while raw_indent < line_bytes.len() && line_bytes[raw_indent] == YAML_BYTE_SPACE {
            raw_indent += 1;
        }
        if raw_indent == line_bytes.len() {
            let invalid_blank: bool =
                (out.is_empty() && clean_run_start == clean_run_end) || prev_blank;
            if invalid_blank || pending_parent.is_some() {
                return None;
            }
            if has_lf && raw_indent == 0 {
                clean_run_end = next_start;
            } else {
                if out.is_empty() {
                    out.reserve(total_len + 32);
                }
                if clean_run_end > clean_run_start {
                    out.push_str(&input[clean_run_start..clean_run_end]);
                }
                clean_run_start = next_start;
                clean_run_end = next_start;
                out.push(TEXT_LF);
            }
            prev_blank = true;
            line_start = next_start;
            continue;
        }
        if line_bytes[line_bytes.len() - 1] == YAML_BYTE_SPACE || (raw_indent & 1) != 0 {
            return None;
        }
        prev_blank = false;
        let rest: &str = &line[raw_indent..];
        let rest_bytes: &[u8] = &line_bytes[raw_indent..];
        if rest_bytes[0] == YAML_BYTE_HASH {
            let top: (usize, usize, bool) = scopes[scope_len - 1];
            if pending_parent.is_some() || raw_indent != top.0 || raw_indent != top.1 {
                return None;
            }
            if has_lf {
                clean_run_end = next_start;
                line_start = next_start;
                continue;
            }
            if out.is_empty() {
                out.reserve(total_len + 32);
            }
            if clean_run_end > clean_run_start {
                out.push_str(&input[clean_run_start..clean_run_end]);
            }
            out.push_str(line);
            out.push(TEXT_LF);
            clean_run_start = next_start;
            clean_run_end = next_start;
            line_start = next_start;
            continue;
        }
        let is_seq_item: bool = rest_bytes.len() >= 2
            && rest_bytes[0] == YAML_BYTE_DASH
            && rest_bytes[1] == YAML_BYTE_SPACE;
        let out_indent: usize = if let Some((parent_orig, parent_out)) = pending_parent.take() {
            let expected_out: usize = parent_out + PRETTIER_TAB_WIDTH;
            if is_seq_item
                && (raw_indent == parent_orig || raw_indent == parent_orig + PRETTIER_TAB_WIDTH)
            {
                if scope_len >= YAML_FAST_MAX_DEPTH {
                    return None;
                }
                scopes[scope_len] = (raw_indent, expected_out, true);
                scope_len += 1;
                expected_out
            } else if !is_seq_item && raw_indent == parent_orig + PRETTIER_TAB_WIDTH {
                if scope_len >= YAML_FAST_MAX_DEPTH {
                    return None;
                }
                scopes[scope_len] = (raw_indent, expected_out, false);
                scope_len += 1;
                expected_out
            } else {
                return None;
            }
        } else {
            while scope_len > 1 && scopes[scope_len - 1].0 > raw_indent {
                scope_len -= 1;
            }
            let top: (usize, usize, bool) = scopes[scope_len - 1];
            if top.0 != raw_indent || top.2 != is_seq_item {
                return None;
            }
            top.1
        };
        if is_seq_item && scope_len >= YAML_FAST_MAX_DEPTH {
            return None;
        }
        if raw_indent == out_indent && line_bytes.len() <= PRETTIER_PRINT_WIDTH {
            let entry_bytes: &[u8] = if is_seq_item {
                &rest_bytes[YAML_SEQ_PREFIX.len()..]
            } else {
                rest_bytes
            };
            if is_seq_item && entry_bytes[0] == YAML_BYTE_SPACE {
                return None;
            }
            let first_b: u8 = entry_bytes[0];
            if first_b.is_ascii_alphabetic() || first_b == YAML_BYTE_UNDER {
                let mut kpos: usize = 1;
                while kpos < entry_bytes.len() && YAML_KEY_LUT[entry_bytes[kpos] as usize] != 0 {
                    kpos += 1;
                }
                if kpos < entry_bytes.len() && entry_bytes[kpos] == YAML_BYTE_COLON {
                    if kpos + 1 == entry_bytes.len() {
                        if !has_lf {
                            return None;
                        }
                        if is_seq_item {
                            scopes[scope_len] = (
                                raw_indent + PRETTIER_TAB_WIDTH,
                                out_indent + PRETTIER_TAB_WIDTH,
                                false,
                            );
                            scope_len += 1;
                            pending_parent = Some((
                                raw_indent + PRETTIER_TAB_WIDTH,
                                out_indent + PRETTIER_TAB_WIDTH,
                            ));
                        } else {
                            pending_parent = Some((raw_indent, out_indent));
                        }
                        clean_run_end = next_start;
                        line_start = next_start;
                        continue;
                    }
                    if entry_bytes[kpos + 1] == YAML_BYTE_SPACE
                        && entry_bytes[kpos + 2] != YAML_BYTE_SPACE
                    {
                        let val_start: usize = kpos + 2;
                        let val_bytes: &[u8] = &entry_bytes[val_start..];
                        if val_bytes[0] == YAML_BYTE_DQUOTE
                            && val_bytes.len() >= 2
                            && val_bytes[val_bytes.len() - 1] == YAML_BYTE_DQUOTE
                        {
                            let inner: &[u8] = &val_bytes[1..(val_bytes.len() - 1)];
                            if inner.iter().all(|&b: &u8| b != YAML_BYTE_DQUOTE) {
                                if is_seq_item {
                                    scopes[scope_len] = (
                                        raw_indent + PRETTIER_TAB_WIDTH,
                                        out_indent + PRETTIER_TAB_WIDTH,
                                        false,
                                    );
                                    scope_len += 1;
                                }
                                if out.is_empty() {
                                    out.reserve(total_len + 32);
                                }
                                if clean_run_end > clean_run_start {
                                    out.push_str(&input[clean_run_start..clean_run_end]);
                                }
                                let out_line_start: usize = out.len();
                                let seq_off: usize = if is_seq_item {
                                    YAML_SEQ_PREFIX.len()
                                } else {
                                    0
                                };
                                let q0: usize = out_line_start + raw_indent + seq_off + val_start;
                                let q1: usize = out_line_start + line_bytes.len() - 1;
                                out.push_str(line);
                                out.push(TEXT_LF);
                                // SAFETY: Replacing ASCII `"` with ASCII `'` preserves UTF-8 validity.
                                let buf: &mut [u8] = unsafe { out.as_bytes_mut() };
                                buf[q0] = YAML_BYTE_SQUOTE;
                                buf[q1] = YAML_BYTE_SQUOTE;
                                clean_run_start = next_start;
                                clean_run_end = next_start;
                                line_start = next_start;
                                continue;
                            }
                            return None;
                        }
                        if val_bytes[0] != YAML_BYTE_LBRACKET {
                            if !is_fast_yaml_plain_scalar(val_bytes) {
                                return None;
                            }
                            if is_seq_item {
                                scopes[scope_len] = (
                                    raw_indent + PRETTIER_TAB_WIDTH,
                                    out_indent + PRETTIER_TAB_WIDTH,
                                    false,
                                );
                                scope_len += 1;
                            }
                            if has_lf {
                                clean_run_end = next_start;
                            } else {
                                if out.is_empty() {
                                    out.reserve(total_len + 32);
                                }
                                if clean_run_end > clean_run_start {
                                    out.push_str(&input[clean_run_start..clean_run_end]);
                                }
                                out.push_str(line);
                                out.push(TEXT_LF);
                                clean_run_start = next_start;
                                clean_run_end = next_start;
                            }
                            line_start = next_start;
                            continue;
                        }
                    }
                }
            }
            if is_seq_item && is_fast_yaml_plain_scalar(entry_bytes) {
                if has_lf {
                    clean_run_end = next_start;
                } else {
                    if out.is_empty() {
                        out.reserve(total_len + 32);
                    }
                    if clean_run_end > clean_run_start {
                        out.push_str(&input[clean_run_start..clean_run_end]);
                    }
                    out.push_str(line);
                    out.push(TEXT_LF);
                    clean_run_start = next_start;
                    clean_run_end = next_start;
                }
                line_start = next_start;
                continue;
            }
        }
        if out.is_empty() {
            out.reserve(total_len + 32);
        }
        if clean_run_end > clean_run_start {
            out.push_str(&input[clean_run_start..clean_run_end]);
        }
        let out_line_start: usize = out.len();
        push_spaces(&mut out, out_indent);
        let entry_str: &str = if is_seq_item {
            out.push_str(YAML_SEQ_PREFIX);
            let after_dash: &str = &rest[YAML_SEQ_PREFIX.len()..];
            if after_dash.as_bytes()[0] == YAML_BYTE_SPACE {
                return None;
            }
            after_dash
        } else {
            rest
        };
        let entry_bytes: &[u8] = entry_str.as_bytes();
        let entry_len: usize = entry_bytes.len();
        let mut colon_pos: Option<usize> = None;
        let first_b: u8 = entry_bytes[0];
        if first_b.is_ascii_alphabetic() || first_b == YAML_BYTE_UNDER {
            let mut kpos: usize = 1;
            while kpos < entry_len && YAML_KEY_LUT[entry_bytes[kpos] as usize] != 0 {
                kpos += 1;
            }
            if kpos < entry_len
                && entry_bytes[kpos] == YAML_BYTE_COLON
                && (kpos + 1 == entry_len || entry_bytes[kpos + 1] == YAML_BYTE_SPACE)
            {
                colon_pos = Some(kpos);
            }
        }
        if let Some(cpos) = colon_pos {
            let key: &str = &entry_str[..cpos];
            if is_seq_item {
                scopes[scope_len] = (
                    raw_indent + PRETTIER_TAB_WIDTH,
                    out_indent + PRETTIER_TAB_WIDTH,
                    false,
                );
                scope_len += 1;
            }
            out.push_str(key);
            if cpos + 1 == entry_bytes.len() {
                out.push(':');
                let (key_orig, key_out): (usize, usize) = if is_seq_item {
                    (
                        raw_indent + PRETTIER_TAB_WIDTH,
                        out_indent + PRETTIER_TAB_WIDTH,
                    )
                } else {
                    (raw_indent, out_indent)
                };
                pending_parent = Some((key_orig, key_out));
            } else {
                let val: &str = entry_str[(cpos + 1)..].trim_start_matches(TEXT_SPACE);
                out.push_str(YAML_COLON_SPACE);
                if !write_fast_yaml_value(val, &mut out) {
                    return None;
                }
            }
        } else if is_seq_item {
            if !write_fast_yaml_value(entry_str, &mut out) {
                return None;
            }
        } else {
            return None;
        }
        if out.len() - out_line_start > PRETTIER_PRINT_WIDTH {
            return None;
        }
        out.push(TEXT_LF);
        clean_run_start = next_start;
        clean_run_end = next_start;
        line_start = next_start;
    }
    if pending_parent.is_some() {
        return None;
    }
    if out.is_empty() && !prev_blank {
        return Some(Cow::Borrowed(input));
    }
    if clean_run_end > clean_run_start {
        out.push_str(&input[clean_run_start..clean_run_end]);
    }
    if prev_blank {
        let _: Option<char> = out.pop();
    }
    Some(Cow::Owned(out))
}

/// Attempts zero-CST Prettier 3.7.4 formatting for clean block ASCII YAML (including aligned full-line `#` comments) without block scalars, anchors, escapes, or lines exceeding 80 columns.
///
/// # Arguments
///
/// - `&str` - Raw YAML source text.
///
/// # Returns
///
/// - `Option<String>` - Formatted YAML on fast-path hit, or `None` to fall back to `tidy::yaml::format`.
#[inline]
pub(crate) fn try_format_yaml_fast(input: &str) -> Option<String> {
    try_format_yaml_fast_cow(input).map(Cow::into_owned)
}

/// Formats YAML content with an explicit file path so `.prettierrc` files are formatted as JSON when valid JSON or YAML otherwise.
///
/// # Arguments
///
/// - `&str` - Raw YAML or RC file content.
/// - `&Path` - Source file path hint.
///
/// # Returns
///
/// - `String` - Formatted YAML or JSON text, or unchanged input if syntax errors occur.
#[inline]
pub(crate) fn format_yaml_with_path(input: &str, path: &Path) -> String {
    let needs_rc_path: bool = path
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name: &str| FMT_NAME_YAML.contains(&name));
    if !needs_rc_path {
        return YamlFormatter::format_yaml(input);
    }
    let opts: &'static Options = vscode_tidy_options_ref();
    let mut yaml_opts: tidy::yaml::Options = opts.yaml.clone();
    yaml_opts.filepath = Some(path.to_string_lossy().into_owned());
    tidy::yaml::format(input, &yaml_opts).unwrap_or_else(|_: tidy::Error| input.to_string())
}
