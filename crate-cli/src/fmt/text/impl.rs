use super::*;

/// Static methods for [`TextFormatter`].
impl TextFormatter {
    /// Normalizes CRLF and lone CR line endings to LF (`\n`) in a single pass.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw input text with arbitrary line endings.
    ///
    /// # Returns
    ///
    /// - `String` - Text with LF-only line endings.
    #[inline]
    pub fn normalize_line_endings(input: &str) -> String {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        let first_cr: usize = find_byte_simd(bytes, 0, b'\r');
        if first_cr == len {
            return input.to_string();
        }
        let mut out: String = String::with_capacity(len);
        out.push_str(&input[..first_cr]);
        let mut idx: usize = first_cr;
        while idx < len {
            out.push(TEXT_LF);
            if idx + 1 < len && bytes[idx + 1] == b'\n' {
                idx += 2;
            } else {
                idx += 1;
            }
            let start: usize = idx;
            idx = find_byte_simd(bytes, idx, b'\r');
            if idx > start {
                out.push_str(&input[start..idx]);
            }
        }
        out
    }

    /// Formats generic plain text files with LF line endings, trimmed trailing whitespace, and a single trailing newline.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw file content.
    /// - `bool` - When `true`, preserves leading tabs (for example in `Makefile`) while stripping trailing whitespace.
    ///
    /// # Returns
    ///
    /// - `String` - Normalized text content.
    pub fn format_plain_text(input: &str, preserve_tabs: bool) -> String {
        if input.is_empty() {
            return String::new();
        }
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        let mut clean: bool = bytes[len - 1] == b'\n';
        let mut has_non_empty: bool = false;
        let mut last_non_empty_lf: usize = 0;
        let mut pos: usize = 0;
        if clean {
            while pos < len {
                let line_end: usize = find_line_end_simd(bytes, pos);
                if bytes[line_end] == b'\r' {
                    clean = false;
                    break;
                }
                if line_end > pos {
                    let last_b: u8 = bytes[line_end - 1];
                    if last_b == b' ' || last_b == b'\t' || (!preserve_tabs && bytes[pos] == b'\t')
                    {
                        clean = false;
                        break;
                    }
                    has_non_empty = true;
                    last_non_empty_lf = line_end + 1;
                }
                pos = line_end + 1;
            }
            if clean {
                if !has_non_empty {
                    return String::new();
                }
                return input[..last_non_empty_lf].to_string();
            }
        }
        let mut out: String = String::with_capacity(len + 1);
        let mut last_non_empty_end: usize = 0;
        let mut start: usize = 0;
        let mut line_idx: usize = 0;
        loop {
            let idx: usize = find_line_end_simd(bytes, start);
            let mut end: usize = idx;
            while end > start && (bytes[end - 1] == b' ' || bytes[end - 1] == b'\t') {
                end -= 1;
            }
            if line_idx > 0 {
                out.push(TEXT_LF);
            }
            if end > start {
                if preserve_tabs || bytes[start] != b'\t' {
                    out.push_str(&input[start..end]);
                } else {
                    let mut tab_end: usize = start;
                    while bytes[tab_end] == b'\t' {
                        tab_end += 1;
                    }
                    push_spaces(&mut out, (tab_end - start) * PRETTIER_TAB_WIDTH);
                    out.push_str(&input[tab_end..end]);
                }
                last_non_empty_end = out.len();
            }
            if idx >= len {
                break;
            }
            if bytes[idx] == b'\r' && idx + 1 < len && bytes[idx + 1] == b'\n' {
                start = idx + 2;
            } else {
                start = idx + 1;
            }
            line_idx += 1;
        }
        if last_non_empty_end == 0 {
            return String::new();
        }
        out.truncate(last_non_empty_end);
        out.push(TEXT_LF);
        out
    }

    /// Computes the terminal/Prettier column display width of a single Unicode scalar value.
    ///
    /// # Arguments
    ///
    /// - `char` - Unicode character to measure.
    ///
    /// # Returns
    ///
    /// - `usize` - Display width (`0` for combining marks, `2` for East Asian wide/fullwidth/emoji characters, `1` otherwise).
    #[inline]
    pub fn char_display_width(ch: char) -> usize {
        let code: u32 = ch as u32;
        if (0x20..0x7F).contains(&code) {
            return 1;
        }
        if code < 0x20 || (0x7F..0xA0).contains(&code) {
            return 0;
        }
        if (0x0300..=0x036F).contains(&code)
            || (0x1AB0..=0x1AFF).contains(&code)
            || (0x1DC0..=0x1DFF).contains(&code)
            || (0x20D0..=0x20FF).contains(&code)
            || (0xFE00..=0xFE0F).contains(&code)
            || (0xFE20..=0xFE2F).contains(&code)
            || code == 0x200D
        {
            return 0;
        }
        if is_wide_codepoint(code) {
            return 2;
        }
        1
    }

    /// Computes the Prettier column display width of a string (CJK and emoji wide characters count as 2).
    ///
    /// # Arguments
    ///
    /// - `&str` - String slice to measure.
    ///
    /// # Returns
    ///
    /// - `usize` - Total column display width.
    #[inline]
    pub fn str_display_width(text: &str) -> usize {
        let bytes: &[u8] = text.as_bytes();
        if text.is_ascii() {
            let mut width: usize = 0;
            for &b in bytes {
                width += usize::from((0x20..0x7F).contains(&b));
            }
            return width;
        }
        let len: usize = bytes.len();
        let mut width: usize = 0;
        let mut idx: usize = 0;
        while idx < len {
            let b: u8 = bytes[idx];
            if b < 0x80 {
                width += usize::from((0x20..0x7F).contains(&b));
                idx += 1;
                continue;
            }
            let ch: char = text[idx..].chars().next().unwrap_or('\0');
            width += TextFormatter::char_display_width(ch);
            idx += ch.len_utf8();
        }
        width
    }
}
