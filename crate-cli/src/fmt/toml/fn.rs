use super::*;

/// Returns `true` when `b` is a valid TOML bare key byte (`A-Za-z0-9_-`).
///
/// # Arguments
///
/// - `u8` - Candidate byte.
///
/// # Returns
///
/// - `bool` - Whether `b` is allowed in an unquoted TOML bare key.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn is_toml_bare_key_byte(b: u8) -> bool {
    TOML_BARE_KEY_LUT[b as usize] != 0
}

/// Advances `pos` past ASCII spaces inside a single TOML line.
///
/// # Arguments
///
/// - `&[u8]` - Single TOML line bytes.
/// - `&mut usize` - Current byte offset.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn skip_toml_spaces(line: &[u8], pos: &mut usize) {
    let len: usize = line.len();
    let mut i: usize = *pos;
    while i < len && line[i] == TOML_BYTE_SPACE {
        i += 1;
    }
    *pos = i;
}

/// Validates a TOML bare table header `[a.b]` or `[[a.b]]` containing no spaces or quoted segments.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed TOML header line bytes.
///
/// # Returns
///
/// - `bool` - `true` when the header can be emitted verbatim with Taplo parity.
#[inline]
pub(crate) fn is_simple_toml_table_header(line: &[u8]) -> bool {
    let len: usize = line.len();
    let (inner_start, inner_end): (usize, usize) = if len >= 5 && line[1] == TOML_BYTE_LBRACKET {
        if line[len - 1] != TOML_BYTE_RBRACKET || line[len - 2] != TOML_BYTE_RBRACKET {
            return false;
        }
        (2, len - 2)
    } else if len >= 3 && line[len - 1] == TOML_BYTE_RBRACKET {
        (1, len - 1)
    } else {
        return false;
    };
    let mut prev_dot: bool = true;
    for &b in &line[inner_start..inner_end] {
        if b == TOML_BYTE_DOT {
            if prev_dot {
                return false;
            }
            prev_dot = true;
        } else if is_toml_bare_key_byte(b) {
            prev_dot = false;
        } else {
            return false;
        }
    }
    !prev_dot
}

/// Parses and formats a single-line TOML primitive value (plain ASCII basic string, boolean, or canonical integer).
///
/// # Arguments
///
/// - `&str` - Single trimmed TOML line slice.
/// - `&[u8]` - Same line as raw bytes.
/// - `&mut usize` - Current byte cursor.
/// - `&mut String` - Destination formatted buffer.
///
/// # Returns
///
/// - `bool` - `true` when a valid primitive was emitted, `false` to fall back to `tidy`.
#[inline]
pub(crate) fn write_toml_fast_primitive(
    line_str: &str,
    line: &[u8],
    pos: &mut usize,
    out: &mut String,
) -> bool {
    let len: usize = line.len();
    let start: usize = *pos;
    if start >= len {
        return false;
    }
    match line[start] {
        TOML_BYTE_DQUOTE => {
            if start + 2 < len
                && line[start + 1] == TOML_BYTE_DQUOTE
                && line[start + 2] == TOML_BYTE_DQUOTE
            {
                return false;
            }
            let end_quote: usize = find_byte_simd(line, start + 1, TOML_BYTE_DQUOTE);
            if end_quote >= len {
                return false;
            }
            out.push_str(&line_str[start..=end_quote]);
            *pos = end_quote + 1;
            true
        }
        TOML_BYTE_LOWER_T => {
            if line[start..].starts_with(TOML_BYTES_TRUE) {
                let end: usize = start + TOML_BYTES_TRUE.len();
                if end < len && is_toml_bare_key_byte(line[end]) {
                    return false;
                }
                out.push_str(&line_str[start..end]);
                *pos = end;
                return true;
            }
            false
        }
        TOML_BYTE_LOWER_F => {
            if line[start..].starts_with(TOML_BYTES_FALSE) {
                let end: usize = start + TOML_BYTES_FALSE.len();
                if end < len && is_toml_bare_key_byte(line[end]) {
                    return false;
                }
                out.push_str(&line_str[start..end]);
                *pos = end;
                return true;
            }
            false
        }
        TOML_BYTE_DASH | TOML_BYTE_ZERO..=TOML_BYTE_NINE => {
            let mut i: usize = start;
            let negative: bool = line[i] == TOML_BYTE_DASH;
            if negative {
                i += 1;
                if i >= len {
                    return false;
                }
            }
            if line[i] == TOML_BYTE_ZERO {
                if negative {
                    return false;
                }
                i += 1;
                if i < len && (line[i].is_ascii_alphanumeric() || line[i] == TOML_BYTE_UNDER) {
                    return false;
                }
            } else if (TOML_BYTE_ZERO + 1..=TOML_BYTE_NINE).contains(&line[i]) {
                i += 1;
                while i < len && line[i].is_ascii_digit() {
                    i += 1;
                }
                if i < len && (line[i].is_ascii_alphabetic() || line[i] == TOML_BYTE_UNDER) {
                    return false;
                }
            } else {
                return false;
            }
            if i < len
                && (line[i] == TOML_BYTE_DOT
                    || line[i] == TOML_BYTE_DASH
                    || line[i] == TOML_BYTE_COLON
                    || line[i] == TOML_BYTE_PLUS)
            {
                return false;
            }
            out.push_str(&line_str[start..i]);
            *pos = i;
            true
        }
        _ => false,
    }
}

/// Parses and formats a compact single-line TOML primitive array `[v1, v2]`.
///
/// # Arguments
///
/// - `&str` - Single trimmed TOML line slice.
/// - `&[u8]` - Same line as raw bytes.
/// - `&mut usize` - Current byte cursor positioned at `[`.
/// - `&mut String` - Destination formatted buffer.
///
/// # Returns
///
/// - `bool` - `true` when a valid compact array was emitted, `false` to fall back to `tidy`.
#[inline]
pub(crate) fn write_toml_fast_array(
    line_str: &str,
    line: &[u8],
    pos: &mut usize,
    out: &mut String,
) -> bool {
    let len: usize = line.len();
    *pos += 1;
    skip_toml_spaces(line, pos);
    out.push('[');
    if *pos < len && line[*pos] == TOML_BYTE_RBRACKET {
        *pos += 1;
        out.push(']');
        return true;
    }
    let mut first: bool = true;
    loop {
        if !first {
            out.push_str(TOML_COMMA_SEP);
        }
        first = false;
        if !write_toml_fast_primitive(line_str, line, pos, out) {
            return false;
        }
        skip_toml_spaces(line, pos);
        if *pos >= len {
            return false;
        }
        if line[*pos] == TOML_BYTE_COMMA {
            *pos += 1;
            skip_toml_spaces(line, pos);
            if *pos >= len || line[*pos] == TOML_BYTE_RBRACKET {
                return false;
            }
            continue;
        }
        if line[*pos] == TOML_BYTE_RBRACKET {
            *pos += 1;
            out.push(']');
            return true;
        }
        return false;
    }
}

/// Parses and formats a single-line TOML value (primitive, compact primitive array, or non-empty inline table).
///
/// # Arguments
///
/// - `&str` - Single trimmed TOML line slice.
/// - `&[u8]` - Same line as raw bytes.
/// - `&mut usize` - Current byte cursor.
/// - `bool` - Whether inline tables are permitted at this nesting level.
/// - `&mut String` - Destination formatted buffer.
///
/// # Returns
///
/// - `bool` - `true` when formatted cleanly, `false` to fall back to `tidy`.
#[inline]
pub(crate) fn write_toml_fast_value(
    line_str: &str,
    line: &[u8],
    pos: &mut usize,
    allow_inline_table: bool,
    out: &mut String,
) -> bool {
    let len: usize = line.len();
    if *pos >= len {
        return false;
    }
    match line[*pos] {
        TOML_BYTE_LBRACKET => write_toml_fast_array(line_str, line, pos, out),
        TOML_BYTE_LBRACE if allow_inline_table => {
            *pos += 1;
            skip_toml_spaces(line, pos);
            if *pos >= len || line[*pos] == TOML_BYTE_RBRACE {
                return false;
            }
            out.push_str(TOML_INLINE_TABLE_OPEN);
            let mut first: bool = true;
            loop {
                if !first {
                    out.push_str(TOML_COMMA_SEP);
                }
                first = false;
                let key_start: usize = *pos;
                while *pos < len && is_toml_bare_key_byte(line[*pos]) {
                    *pos += 1;
                }
                if *pos == key_start {
                    return false;
                }
                out.push_str(&line_str[key_start..*pos]);
                skip_toml_spaces(line, pos);
                if *pos >= len || line[*pos] != TOML_BYTE_EQ {
                    return false;
                }
                *pos += 1;
                skip_toml_spaces(line, pos);
                out.push_str(TOML_EQ_SEP);
                if !write_toml_fast_value(line_str, line, pos, false, out) {
                    return false;
                }
                skip_toml_spaces(line, pos);
                if *pos >= len {
                    return false;
                }
                if line[*pos] == TOML_BYTE_COMMA {
                    *pos += 1;
                    skip_toml_spaces(line, pos);
                    if *pos >= len || line[*pos] == TOML_BYTE_RBRACE {
                        return false;
                    }
                    continue;
                }
                if line[*pos] == TOML_BYTE_RBRACE {
                    *pos += 1;
                    out.push_str(TOML_INLINE_TABLE_CLOSE);
                    return true;
                }
                return false;
            }
        }
        _ => write_toml_fast_primitive(line_str, line, pos, out),
    }
}

/// Returns `true` when `bytes` contains any byte requiring full CST TOML formatting (`>= 0x80`, `< 0x20` except `\n`, `0x7F`, `'`, or `\`).
///
/// # Arguments
///
/// - `&[u8]` - Raw TOML source bytes.
///
/// # Returns
///
/// - `bool` - `true` if a slow-path trigger byte is present.
#[inline]
pub(crate) fn has_toml_slow_byte_simd(bytes: &[u8]) -> bool {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut i: usize = 0;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        if len >= 16 {
            let vspace: uint8x16_t = vdupq_n_u8(TOML_BYTE_SPACE);
            let vlf: uint8x16_t = vdupq_n_u8(TOML_BYTE_LF);
            let vdel: uint8x16_t = vdupq_n_u8(TOML_BYTE_DEL);
            let vsquote: uint8x16_t = vdupq_n_u8(TOML_BYTE_SQUOTE);
            let vbslash: uint8x16_t = vdupq_n_u8(TOML_BYTE_BACKSLASH);
            while i + 32 <= len {
                let v0: uint8x16_t = vld1q_u8(ptr.add(i));
                let v1: uint8x16_t = vld1q_u8(ptr.add(i + 16));
                let ctrl0: uint8x16_t = vbicq_u8(vcltq_u8(v0, vspace), vceqq_u8(v0, vlf));
                let ctrl1: uint8x16_t = vbicq_u8(vcltq_u8(v1, vspace), vceqq_u8(v1, vlf));
                let hi0: uint8x16_t = vcgeq_u8(v0, vdel);
                let hi1: uint8x16_t = vcgeq_u8(v1, vdel);
                let esc0: uint8x16_t = vorrq_u8(vceqq_u8(v0, vsquote), vceqq_u8(v0, vbslash));
                let esc1: uint8x16_t = vorrq_u8(vceqq_u8(v1, vsquote), vceqq_u8(v1, vbslash));
                let bad0: uint8x16_t = vorrq_u8(vorrq_u8(ctrl0, hi0), esc0);
                let bad1: uint8x16_t = vorrq_u8(vorrq_u8(ctrl1, hi1), esc1);
                if vmaxvq_u8(vorrq_u8(bad0, bad1)) != 0 {
                    return true;
                }
                i += 32;
            }
            while i + 16 <= len {
                let v: uint8x16_t = vld1q_u8(ptr.add(i));
                let ctrl: uint8x16_t = vbicq_u8(vcltq_u8(v, vspace), vceqq_u8(v, vlf));
                let bad: uint8x16_t = vorrq_u8(
                    vorrq_u8(ctrl, vcgeq_u8(v, vdel)),
                    vorrq_u8(vceqq_u8(v, vsquote), vceqq_u8(v, vbslash)),
                );
                if vmaxvq_u8(bad) != 0 {
                    return true;
                }
                i += 16;
            }
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        if len >= 16 {
            let vspace: __m128i = _mm_set1_epi8(TOML_BYTE_SPACE as i8);
            let vlf: __m128i = _mm_set1_epi8(TOML_BYTE_LF as i8);
            let vsquote: __m128i = _mm_set1_epi8(TOML_BYTE_SQUOTE as i8);
            let vbslash: __m128i = _mm_set1_epi8(TOML_BYTE_BACKSLASH as i8);
            let vdel: __m128i = _mm_set1_epi8(TOML_BYTE_DEL as i8);
            while i + 16 <= len {
                let chunk: __m128i = _mm_loadu_si128(ptr.add(i).cast::<__m128i>());
                let ctrl: __m128i =
                    _mm_andnot_si128(_mm_cmpeq_epi8(chunk, vlf), _mm_cmpgt_epi8(vspace, chunk));
                let m0: __m128i = _mm_or_si128(
                    _mm_cmpeq_epi8(chunk, vsquote),
                    _mm_cmpeq_epi8(chunk, vbslash),
                );
                let m1: __m128i = _mm_or_si128(_mm_or_si128(ctrl, m0), _mm_cmpeq_epi8(chunk, vdel));
                let mask: i32 = _mm_movemask_epi8(chunk) | _mm_movemask_epi8(m1);
                if mask != 0 {
                    return true;
                }
                i += 16;
            }
        }
    }
    while i < len {
        if TOML_SLOW_LUT[unsafe { *ptr.add(i) } as usize] != 0 {
            return true;
        }
        i += 1;
    }
    false
}

/// Validates a single-line TOML primitive value in-place without writing output.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed single TOML line bytes.
/// - `&mut usize` - Current byte cursor, advanced past the primitive on success.
///
/// # Returns
///
/// - `bool` - `true` when `line[*pos..]` starts with a valid canonical primitive.
#[inline]
fn validate_toml_fast_primitive(line: &[u8], pos: &mut usize) -> bool {
    let len: usize = line.len();
    let start: usize = *pos;
    if start >= len {
        return false;
    }
    match line[start] {
        TOML_BYTE_DQUOTE => {
            if start + 2 < len
                && line[start + 1] == TOML_BYTE_DQUOTE
                && line[start + 2] == TOML_BYTE_DQUOTE
            {
                return false;
            }
            let end_quote: usize = find_byte_simd(line, start + 1, TOML_BYTE_DQUOTE);
            if end_quote >= len {
                return false;
            }
            *pos = end_quote + 1;
            true
        }
        TOML_BYTE_LOWER_T => {
            if line[start..].starts_with(TOML_BYTES_TRUE) {
                let end: usize = start + TOML_BYTES_TRUE.len();
                if end < len && is_toml_bare_key_byte(line[end]) {
                    return false;
                }
                *pos = end;
                return true;
            }
            false
        }
        TOML_BYTE_LOWER_F => {
            if line[start..].starts_with(TOML_BYTES_FALSE) {
                let end: usize = start + TOML_BYTES_FALSE.len();
                if end < len && is_toml_bare_key_byte(line[end]) {
                    return false;
                }
                *pos = end;
                return true;
            }
            false
        }
        TOML_BYTE_DASH | TOML_BYTE_ZERO..=TOML_BYTE_NINE => {
            let mut i: usize = start;
            let negative: bool = line[i] == TOML_BYTE_DASH;
            if negative {
                i += 1;
                if i >= len {
                    return false;
                }
            }
            if line[i] == TOML_BYTE_ZERO {
                if negative {
                    return false;
                }
                i += 1;
                if i < len && (line[i].is_ascii_alphanumeric() || line[i] == TOML_BYTE_UNDER) {
                    return false;
                }
            } else if (TOML_BYTE_ZERO + 1..=TOML_BYTE_NINE).contains(&line[i]) {
                i += 1;
                while i < len && line[i].is_ascii_digit() {
                    i += 1;
                }
                if i < len && (line[i].is_ascii_alphabetic() || line[i] == TOML_BYTE_UNDER) {
                    return false;
                }
            } else {
                return false;
            }
            if i < len
                && (line[i] == TOML_BYTE_DOT
                    || line[i] == TOML_BYTE_DASH
                    || line[i] == TOML_BYTE_COLON
                    || line[i] == TOML_BYTE_PLUS)
            {
                return false;
            }
            *pos = i;
            true
        }
        _ => false,
    }
}

/// Validates an already-canonical single-line TOML primitive array (`[]` or `[v1, v2]`) in-place.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed single TOML line bytes.
/// - `&mut usize` - Current byte cursor positioned at `[`.
///
/// # Returns
///
/// - `bool` - `true` when the array is already formatted identically to Taplo 0.7.0.
#[inline]
fn validate_toml_canonical_array(line: &[u8], pos: &mut usize) -> bool {
    let len: usize = line.len();
    *pos += 1;
    if *pos < len && line[*pos] == TOML_BYTE_RBRACKET {
        *pos += 1;
        return true;
    }
    loop {
        if !validate_toml_fast_primitive(line, pos) {
            return false;
        }
        if *pos >= len {
            return false;
        }
        if line[*pos] == TOML_BYTE_COMMA {
            if *pos + 2 >= len || line[*pos + 1] != TOML_BYTE_SPACE {
                return false;
            }
            *pos += 2;
            continue;
        }
        if line[*pos] == TOML_BYTE_RBRACKET {
            *pos += 1;
            return true;
        }
        return false;
    }
}

/// Validates an already-canonical single-line TOML value (primitive, compact array, or inline table) in-place.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed single TOML line bytes.
/// - `&mut usize` - Current byte cursor.
/// - `bool` - Whether inline tables are allowed at this nesting level.
///
/// # Returns
///
/// - `bool` - `true` when the value is already canonically formatted.
#[inline]
fn validate_toml_canonical_value(line: &[u8], pos: &mut usize, allow_inline_table: bool) -> bool {
    let len: usize = line.len();
    match line[*pos] {
        TOML_BYTE_LBRACKET => validate_toml_canonical_array(line, pos),
        TOML_BYTE_LBRACE if allow_inline_table => {
            if *pos + 2 >= len || line[*pos + 1] != TOML_BYTE_SPACE {
                return false;
            }
            *pos += 2;
            loop {
                let key_start: usize = *pos;
                while *pos < len && is_toml_bare_key_byte(line[*pos]) {
                    *pos += 1;
                }
                if *pos == key_start
                    || *pos + 3 >= len
                    || line[*pos] != TOML_BYTE_SPACE
                    || line[*pos + 1] != TOML_BYTE_EQ
                    || line[*pos + 2] != TOML_BYTE_SPACE
                {
                    return false;
                }
                *pos += 3;
                if !validate_toml_canonical_value(line, pos, false) {
                    return false;
                }
                if *pos >= len {
                    return false;
                }
                if line[*pos] == TOML_BYTE_COMMA {
                    if *pos + 2 >= len || line[*pos + 1] != TOML_BYTE_SPACE {
                        return false;
                    }
                    *pos += 2;
                    continue;
                }
                if line[*pos] == TOML_BYTE_SPACE && line[*pos + 1] == TOML_BYTE_RBRACE {
                    *pos += 2;
                    return true;
                }
                return false;
            }
        }
        _ => validate_toml_fast_primitive(line, pos),
    }
}

/// Returns `true` when a trimmed TOML key-value line is already formatted identically to Taplo 0.7.0.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed non-empty TOML line bytes.
/// - `usize` - End byte offset of the already-validated bare/dotted key.
///
/// # Returns
///
/// - `bool` - `true` when the entire line needs zero rewriting.
#[inline]
fn is_canonical_toml_kv_line(line: &[u8], key_end: usize) -> bool {
    let len: usize = line.len();
    if key_end + 3 >= len
        || line[key_end] != TOML_BYTE_SPACE
        || line[key_end + 1] != TOML_BYTE_EQ
        || line[key_end + 2] != TOML_BYTE_SPACE
    {
        return false;
    }
    let mut pos: usize = key_end + 3;
    validate_toml_canonical_value(line, &mut pos, true) && pos == len
}

/// Parses and formats (or validates in-place) a multi-line TOML primitive array starting at `open_next_start`.
///
/// Matches Taplo 0.7.0 `array_auto_collapse = true`, `array_trailing_comma = true`, and 4-space indentation
/// bit-for-bit, advancing `clean_run_end` without allocating when the multi-line array is already canonical.
///
/// # Arguments
///
/// - `&str` - Full TOML source text.
/// - `&[u8]` - Raw source bytes.
/// - `(usize, usize, usize, bool)` - `(trim_start, key_end, open_next_start, open_is_canonical)`.
/// - `&mut String` - Output buffer allocated lazily on first rewrite.
/// - `&mut usize` - Start byte of the current canonical clean run.
/// - `&mut usize` - End byte of the current canonical clean run.
///
/// # Returns
///
/// - `Option<usize>` - Next byte offset after the closing `]` line, or `None` to fall back to `tidy`.
fn handle_toml_multiline_array(
    input: &str,
    bytes: &[u8],
    header: (usize, usize, usize, bool),
    out: &mut String,
    clean_run_start: &mut usize,
    clean_run_end: &mut usize,
) -> Option<usize> {
    let (trim_start, key_end, open_next_start, open_is_canonical): (usize, usize, usize, bool) =
        header;
    let total_len: usize = bytes.len();
    let mut cursor: usize = open_next_start;
    let mut all_canonical: bool = open_is_canonical;
    let mut stack_items: [(usize, usize); 64] = [(0, 0); 64];
    let mut stack_len: usize = 0;
    let mut overflow_items: Vec<(usize, usize)> = Vec::new();
    let mut total_item_bytes: usize = 0;
    let mut missing_prev_comma: bool = false;
    while cursor < total_len {
        let item_line_end: usize = find_byte_simd(bytes, cursor, TOML_BYTE_LF);
        let item_has_lf: bool = item_line_end < total_len;
        let item_next: usize = if item_has_lf {
            item_line_end + 1
        } else {
            total_len
        };
        let mut s: usize = cursor;
        while s < item_line_end && bytes[s] == TOML_BYTE_SPACE {
            s += 1;
        }
        let mut e: usize = item_line_end;
        while e > s && bytes[e - 1] == TOML_BYTE_SPACE {
            e -= 1;
        }
        if s == e {
            return None;
        }
        if e - s == 1 && bytes[s] == TOML_BYTE_RBRACKET {
            let item_count: usize = if overflow_items.is_empty() {
                stack_len
            } else {
                overflow_items.len()
            };
            if item_count == 0 {
                return None;
            }
            let close_canonical: bool = item_has_lf && s == cursor && e == item_line_end;
            let collapsed_len: usize = key_end + 5 + total_item_bytes + 2 * (item_count - 1);
            if collapsed_len > VSCODE_TOML_COLUMN_WIDTH {
                if all_canonical && close_canonical {
                    *clean_run_end = item_next;
                    return Some(item_next);
                }
                if out.is_empty() {
                    out.reserve(total_len + 32);
                }
                if *clean_run_end > *clean_run_start {
                    out.push_str(&input[*clean_run_start..*clean_run_end]);
                }
                out.push_str(&input[trim_start..trim_start + key_end]);
                out.push_str(TOML_MULTILINE_ARRAY_OPEN);
                let slice: &[(usize, usize)] = if overflow_items.is_empty() {
                    &stack_items[..stack_len]
                } else {
                    overflow_items.as_slice()
                };
                for &(is, ie) in slice {
                    out.push_str(TOML_INDENT_4);
                    out.push_str(&input[is..ie]);
                    out.push_str(TOML_MULTILINE_ITEM_END);
                }
                out.push_str(TOML_MULTILINE_ARRAY_CLOSE);
            } else {
                if out.is_empty() {
                    out.reserve(total_len + 32);
                }
                if *clean_run_end > *clean_run_start {
                    out.push_str(&input[*clean_run_start..*clean_run_end]);
                }
                out.push_str(&input[trim_start..trim_start + key_end]);
                out.push_str(TOML_EQ_SEP);
                out.push('[');
                for (idx, &(is, ie)) in stack_items[..stack_len].iter().enumerate() {
                    if idx > 0 {
                        out.push_str(TOML_COMMA_SEP);
                    }
                    out.push_str(&input[is..ie]);
                }
                out.push(']');
                out.push(TEXT_LF);
            }
            *clean_run_start = item_next;
            *clean_run_end = item_next;
            return Some(item_next);
        }
        if missing_prev_comma {
            return None;
        }
        let sub: &[u8] = &bytes[s..e];
        let mut p: usize = 0;
        if !validate_toml_fast_primitive(sub, &mut p) {
            return None;
        }
        let val_len: usize = p;
        if val_len + TOML_INDENT_4.len() + 1 > VSCODE_TOML_COLUMN_WIDTH {
            return None;
        }
        let prim_end_abs: usize = s + val_len;
        let has_comma_tight: bool = p + 1 == sub.len() && sub[p] == TOML_BYTE_COMMA;
        if has_comma_tight {
            if !(s - cursor == TOML_INDENT_4.len() && e == item_line_end) {
                all_canonical = false;
            }
        } else {
            all_canonical = false;
            skip_toml_spaces(sub, &mut p);
            if p == sub.len() {
                missing_prev_comma = true;
            } else if sub[p] == TOML_BYTE_COMMA && p + 1 == sub.len() {
                missing_prev_comma = false;
            } else {
                return None;
            }
        }
        if overflow_items.is_empty() && stack_len < stack_items.len() {
            stack_items[stack_len] = (s, prim_end_abs);
            stack_len += 1;
        } else {
            if overflow_items.is_empty() {
                overflow_items.reserve(stack_len + 16);
                overflow_items.extend_from_slice(&stack_items[..stack_len]);
            }
            overflow_items.push((s, prim_end_abs));
        }
        total_item_bytes += val_len;
        cursor = item_next;
    }
    None
}

/// Attempts zero-CST Taplo 0.7.0 formatting for clean ASCII TOML, returning `Cow::Borrowed` with zero allocation when already canonical.
///
/// # Arguments
///
/// - `&'a str` - Raw TOML source text.
///
/// # Returns
///
/// - `Option<Cow<'a, str>>` - Borrowed or newly formatted TOML on fast-path hit, or `None` to fall back to `tidy::toml::format`.
pub(crate) fn try_format_toml_fast_cow<'a>(input: &'a str) -> Option<Cow<'a, str>> {
    let bytes: &[u8] = input.as_bytes();
    if bytes.is_empty() || has_toml_slow_byte_simd(bytes) {
        return None;
    }
    let mut out: String = String::new();
    let mut pending_blanks: usize = 0;
    let mut clean_run_start: usize = 0;
    let mut clean_run_end: usize = 0;
    let mut line_start: usize = 0;
    let total_len: usize = bytes.len();
    while line_start < total_len {
        let line_end: usize = find_byte_simd(bytes, line_start, TOML_BYTE_LF);
        let has_lf: bool = line_end < total_len;
        let next_start: usize = if has_lf { line_end + 1 } else { total_len };
        let mut clean_end: usize = line_end;
        let raw_end: usize = clean_end;
        let mut trim_start: usize = line_start;
        while trim_start < clean_end && bytes[trim_start] == TOML_BYTE_SPACE {
            trim_start += 1;
        }
        while clean_end > trim_start && bytes[clean_end - 1] == TOML_BYTE_SPACE {
            clean_end -= 1;
        }
        if trim_start == clean_end {
            if out.is_empty() && clean_run_start == clean_run_end {
                return None;
            }
            if has_lf
                && trim_start == line_start
                && pending_blanks < VSCODE_TOML_ALLOWED_BLANK_LINES
            {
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
                if pending_blanks < VSCODE_TOML_ALLOWED_BLANK_LINES {
                    out.push(TEXT_LF);
                }
            }
            pending_blanks += 1;
            line_start = next_start;
            continue;
        }
        pending_blanks = 0;
        let line_bytes: &[u8] = &bytes[trim_start..clean_end];
        let line_str: &str = &input[trim_start..clean_end];
        let is_untrimmed_with_lf: bool = has_lf && trim_start == line_start && clean_end == raw_end;
        if line_bytes[0] == TOML_BYTE_HASH {
            if raw_end - trim_start > VSCODE_TOML_COLUMN_WIDTH {
                return None;
            }
            if has_lf && trim_start == line_start {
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
            out.push_str(&input[trim_start..raw_end]);
            out.push(TEXT_LF);
            clean_run_start = next_start;
            clean_run_end = next_start;
            line_start = next_start;
            continue;
        }
        if line_bytes[0] == TOML_BYTE_LBRACKET {
            if line_bytes.len() > VSCODE_TOML_COLUMN_WIDTH
                || !is_simple_toml_table_header(line_bytes)
            {
                return None;
            }
            if is_untrimmed_with_lf {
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
            out.push_str(line_str);
            out.push(TEXT_LF);
            clean_run_start = next_start;
            clean_run_end = next_start;
            line_start = next_start;
            continue;
        }
        let mut pos: usize = 0;
        let mut prev_dot: bool = true;
        while pos < line_bytes.len() {
            let b: u8 = line_bytes[pos];
            if is_toml_bare_key_byte(b) {
                prev_dot = false;
                pos += 1;
            } else if b == TOML_BYTE_DOT && !prev_dot {
                prev_dot = true;
                pos += 1;
            } else {
                break;
            }
        }
        if pos == 0 || prev_dot {
            return None;
        }
        if is_untrimmed_with_lf
            && line_bytes.len() <= VSCODE_TOML_COLUMN_WIDTH
            && is_canonical_toml_kv_line(line_bytes, pos)
        {
            clean_run_end = next_start;
            line_start = next_start;
            continue;
        }
        let key_end: usize = pos;
        skip_toml_spaces(line_bytes, &mut pos);
        if pos >= line_bytes.len() || line_bytes[pos] != TOML_BYTE_EQ {
            return None;
        }
        pos += 1;
        skip_toml_spaces(line_bytes, &mut pos);
        if pos + 1 == line_bytes.len() && line_bytes[pos] == TOML_BYTE_LBRACKET {
            let open_canonical: bool = is_untrimmed_with_lf
                && key_end + 4 == line_bytes.len()
                && line_bytes[key_end] == TOML_BYTE_SPACE
                && line_bytes[key_end + 1] == TOML_BYTE_EQ;
            line_start = handle_toml_multiline_array(
                input,
                bytes,
                (trim_start, key_end, next_start, open_canonical),
                &mut out,
                &mut clean_run_start,
                &mut clean_run_end,
            )?;
            continue;
        }
        if out.is_empty() {
            out.reserve(total_len + 32);
        }
        if clean_run_end > clean_run_start {
            out.push_str(&input[clean_run_start..clean_run_end]);
        }
        let out_line_start: usize = out.len();
        out.push_str(&line_str[..key_end]);
        out.push_str(TOML_EQ_SEP);
        if !write_toml_fast_value(line_str, line_bytes, &mut pos, true, &mut out) {
            return None;
        }
        if pos != line_bytes.len() {
            return None;
        }
        if out.len() - out_line_start > VSCODE_TOML_COLUMN_WIDTH {
            return None;
        }
        out.push(TEXT_LF);
        clean_run_start = next_start;
        clean_run_end = next_start;
        line_start = next_start;
    }
    let trim_trailing_blanks: usize = pending_blanks.min(VSCODE_TOML_ALLOWED_BLANK_LINES);
    if out.is_empty() && trim_trailing_blanks == 0 {
        return Some(Cow::Borrowed(input));
    }
    if clean_run_end > clean_run_start {
        out.push_str(&input[clean_run_start..clean_run_end]);
    }
    if trim_trailing_blanks > 0 {
        out.truncate(out.len() - trim_trailing_blanks);
    }
    Some(Cow::Owned(out))
}

/// Attempts zero-CST Taplo 0.7.0 formatting for clean ASCII TOML (including full-line `#` comments) with single-line values fitting within 80 columns.
///
/// # Arguments
///
/// - `&str` - Raw TOML source text.
///
/// # Returns
///
/// - `Option<String>` - Formatted TOML on fast-path hit, or `None` to fall back to `tidy::toml::format`.
#[inline]
pub(crate) fn try_format_toml_fast(input: &str) -> Option<String> {
    try_format_toml_fast_cow(input).map(Cow::into_owned)
}
