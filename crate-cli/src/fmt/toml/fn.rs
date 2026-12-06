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
fn is_toml_bare_key_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == TOML_BYTE_UNDER || b == TOML_BYTE_DASH
}

/// Advances `pos` past ASCII spaces inside a single TOML line.
///
/// # Arguments
///
/// - `&[u8]` - Single TOML line bytes.
/// - `&mut usize` - Current byte offset.
#[cfg_attr(not(debug_assertions), inline(always))]
fn skip_toml_spaces(line: &[u8], pos: &mut usize) {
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
fn is_simple_toml_table_header(line: &[u8]) -> bool {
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
fn write_toml_fast_primitive(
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
            let mut i: usize = start + 1;
            while i < len {
                let b: u8 = line[i];
                if b == TOML_BYTE_DQUOTE {
                    out.push_str(&line_str[start..=i]);
                    *pos = i + 1;
                    return true;
                }
                if !(TOML_BYTE_SPACE..TOML_BYTE_DEL).contains(&b) {
                    return false;
                }
                i += 1;
            }
            false
        }
        b't' => {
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
        b'f' => {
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
                    || line[i] == b':'
                    || line[i] == b'+')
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
fn write_toml_fast_array(line_str: &str, line: &[u8], pos: &mut usize, out: &mut String) -> bool {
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
fn write_toml_fast_value(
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

/// Attempts zero-CST Taplo 0.7.0 formatting for clean comment-free single-line-value ASCII TOML fitting within 80 columns.
///
/// # Arguments
///
/// - `&str` - Raw TOML source text.
///
/// # Returns
///
/// - `Option<String>` - Formatted TOML on fast-path hit, or `None` to fall back to `tidy::toml::format`.
fn try_format_toml_fast(input: &str) -> Option<String> {
    let bytes: &[u8] = input.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    for &b in bytes {
        if b >= 0x80
            || b == TOML_BYTE_HASH
            || b == TOML_BYTE_SQUOTE
            || b == TOML_BYTE_BACKSLASH
            || b == TOML_BYTE_TAB
        {
            return None;
        }
    }
    let mut out: String = String::with_capacity(bytes.len() + 32);
    let mut pending_blanks: usize = 0;
    let mut line_start: usize = 0;
    let total_len: usize = bytes.len();
    while line_start < total_len {
        let mut line_end: usize = line_start;
        while line_end < total_len && bytes[line_end] != TOML_BYTE_LF {
            line_end += 1;
        }
        let next_start: usize = if line_end < total_len {
            line_end + 1
        } else {
            total_len
        };
        let mut clean_end: usize = line_end;
        if clean_end > line_start && bytes[clean_end - 1] == TOML_BYTE_CR {
            clean_end -= 1;
        }
        let mut trim_start: usize = line_start;
        while trim_start < clean_end && bytes[trim_start] == TOML_BYTE_SPACE {
            trim_start += 1;
        }
        while clean_end > trim_start && bytes[clean_end - 1] == TOML_BYTE_SPACE {
            clean_end -= 1;
        }
        line_start = next_start;
        if trim_start == clean_end {
            if out.is_empty() {
                return None;
            }
            pending_blanks += 1;
            continue;
        }
        if pending_blanks > 0 {
            let emit_blanks: usize = pending_blanks.min(VSCODE_TOML_ALLOWED_BLANK_LINES);
            for _ in 0..emit_blanks {
                out.push(TEXT_LF);
            }
        }
        pending_blanks = 0;
        let line_bytes: &[u8] = &bytes[trim_start..clean_end];
        let line_str: &str = &input[trim_start..clean_end];
        let out_line_start: usize = out.len();
        if line_bytes[0] == TOML_BYTE_LBRACKET {
            if !is_simple_toml_table_header(line_bytes) {
                return None;
            }
            out.push_str(line_str);
        } else {
            let mut pos: usize = 0;
            while pos < line_bytes.len() && is_toml_bare_key_byte(line_bytes[pos]) {
                pos += 1;
            }
            if pos == 0 {
                return None;
            }
            out.push_str(&line_str[..pos]);
            skip_toml_spaces(line_bytes, &mut pos);
            if pos >= line_bytes.len() || line_bytes[pos] != TOML_BYTE_EQ {
                return None;
            }
            pos += 1;
            skip_toml_spaces(line_bytes, &mut pos);
            out.push_str(TOML_EQ_SEP);
            if !write_toml_fast_value(line_str, line_bytes, &mut pos, true, &mut out) {
                return None;
            }
            if pos != line_bytes.len() {
                return None;
            }
        }
        if out.len() - out_line_start > VSCODE_TOML_COLUMN_WIDTH {
            return None;
        }
        out.push(TEXT_LF);
    }
    Some(out)
}

/// Formats TOML files matching VS Code `tamasfe.even-better-toml` (Taplo 0.7.0 defaults with 4-space indentation).
///
/// # Arguments
///
/// - `&str` - Raw TOML source text.
///
/// # Returns
///
/// - `String` - Formatted TOML text, or unchanged input if syntax errors occur.
#[inline]
pub fn format_toml(input: &str) -> String {
    if let Some(fast) = try_format_toml_fast(input) {
        return fast;
    }
    let opts: &'static Options = vscode_tidy_options_ref();
    tidy::toml::format(input, &opts.toml).unwrap_or_else(|_: tidy::Error| input.to_string())
}
