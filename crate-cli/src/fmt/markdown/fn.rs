use super::*;

/// Appends `count` ASCII `-` characters to `out` in bulk chunks.
///
/// # Arguments
///
/// - `&mut String` - Destination Markdown buffer.
/// - `usize` - Number of dashes to append.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn push_dashes(out: &mut String, count: usize) {
    let mut remaining: usize = count;
    while remaining >= MD_DASHES_CHUNK.len() {
        out.push_str(MD_DASHES_CHUNK);
        remaining -= MD_DASHES_CHUNK.len();
    }
    if remaining > 0 {
        out.push_str(&MD_DASHES_CHUNK[..remaining]);
    }
}

/// Returns `true` when `text` is clean single-line plain ASCII with no Markdown inline syntax or double spaces.
///
/// # Arguments
///
/// - `&str` - Trimmed candidate text slice.
///
/// # Returns
///
/// - `bool` - Whether Prettier leaves this text completely unmodified.
#[inline]
pub(crate) fn is_fast_md_plain_text(text: &str) -> bool {
    let bytes: &[u8] = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut prev_space: bool = false;
    let mut prev_colon: bool = false;
    for &b in bytes {
        if b == MD_BYTE_SPACE {
            if prev_space {
                return false;
            }
            prev_space = true;
            prev_colon = false;
            continue;
        }
        if prev_colon && b == MD_BYTE_SLASH {
            return false;
        }
        if MD_FAST_PLAIN_LUT[b as usize] == 0 {
            return false;
        }
        prev_colon = b == MD_BYTE_COLON;
        prev_space = false;
    }
    true
}

/// Parses a clean GFM pipe-table row `| c1 | c2 |` into trimmed plain-ASCII cell slices.
///
/// # Arguments
///
/// - `&'a str` - Raw table line without trailing CR/LF.
/// - `&mut [&'a str; MD_FAST_TABLE_MAX_COLS]` - Destination cell slice array.
///
/// # Returns
///
/// - `Option<usize>` - Column count on success, or `None` if malformed or unsupported.
#[inline]
pub(crate) fn parse_fast_md_table_row<'a>(
    line: &'a str,
    cells: &mut [&'a str; MD_FAST_TABLE_MAX_COLS],
) -> Option<usize> {
    let bytes: &[u8] = line.as_bytes();
    if bytes.len() < 3 || bytes[bytes.len() - 1] != MD_BYTE_PIPE {
        return None;
    }
    let mut col: usize = 0;
    let mut start: usize = 1;
    let end_limit: usize = bytes.len() - 1;
    let inner: &[u8] = &bytes[..end_limit];
    loop {
        let next_pipe: usize = find_byte_simd(inner, start, MD_BYTE_PIPE);
        if col >= MD_FAST_TABLE_MAX_COLS {
            return None;
        }
        let cell: &'a str = line[start..next_pipe].trim_matches(TEXT_SPACE);
        if !cell.is_empty() && !is_fast_md_plain_text(cell) {
            return None;
        }
        cells[col] = cell;
        col += 1;
        if next_pipe == end_limit {
            break;
        }
        start = next_pipe + 1;
    }
    Some(col)
}

/// Parses a GFM table delimiter row `|---|---:|` and verifies it matches `expected_cols`.
///
/// # Arguments
///
/// - `&str` - Candidate delimiter line without trailing CR/LF.
/// - `usize` - Expected column count from the header row.
/// - `&mut [FastMdTableAlign; MD_FAST_TABLE_MAX_COLS]` - Destination column alignments.
///
/// # Returns
///
/// - `bool` - `true` when the row is a valid GFM alignment delimiter row.
#[inline]
pub(crate) fn parse_fast_md_table_delim(
    line: &str,
    expected_cols: usize,
    aligns: &mut [FastMdTableAlign; MD_FAST_TABLE_MAX_COLS],
) -> bool {
    let bytes: &[u8] = line.as_bytes();
    if bytes.len() < 3 || bytes[0] != MD_BYTE_PIPE || bytes[bytes.len() - 1] != MD_BYTE_PIPE {
        return false;
    }
    let mut col: usize = 0;
    let mut start: usize = 1;
    let end_limit: usize = bytes.len() - 1;
    let inner: &[u8] = &bytes[..end_limit];
    loop {
        let next_pipe: usize = find_byte_simd(inner, start, MD_BYTE_PIPE);
        if col >= expected_cols {
            return false;
        }
        let cell: &[u8] = line[start..next_pipe].trim_matches(TEXT_SPACE).as_bytes();
        if cell.is_empty() {
            return false;
        }
        let left_colon: bool = cell[0] == MD_BYTE_COLON;
        let right_colon: bool = cell[cell.len() - 1] == MD_BYTE_COLON;
        let dash_start: usize = usize::from(left_colon);
        let dash_end: usize = cell.len().saturating_sub(usize::from(right_colon));
        if dash_end <= dash_start {
            return false;
        }
        for &b in &cell[dash_start..dash_end] {
            if b != MD_BYTE_DASH {
                return false;
            }
        }
        aligns[col] = match (left_colon, right_colon) {
            (true, true) => FastMdTableAlign::Center,
            (true, false) => FastMdTableAlign::Left,
            (false, true) => FastMdTableAlign::Right,
            (false, false) => FastMdTableAlign::None,
        };
        col += 1;
        if next_pipe == end_limit {
            break;
        }
        start = next_pipe + 1;
    }
    col == expected_cols
}

/// Writes one aligned GFM table row into `out`.
///
/// # Arguments
///
/// - `&[&str]` - Trimmed ASCII cells for this row.
/// - `&[usize]` - Column display widths.
/// - `&[FastMdTableAlign]` - Column alignments.
/// - `&mut String` - Destination formatted buffer.
#[inline]
pub(crate) fn write_fast_md_table_row(
    cells: &[&str],
    widths: &[usize],
    aligns: &[FastMdTableAlign],
    out: &mut String,
) {
    out.push_str(MD_TABLE_CELL_OPEN);
    for col in 0..cells.len() {
        if col > 0 {
            out.push_str(MD_TABLE_CELL_SEP);
        }
        let cell: &str = cells[col];
        let pad: usize = widths[col] - cell.len();
        match aligns[col] {
            FastMdTableAlign::None | FastMdTableAlign::Left => {
                out.push_str(cell);
                push_spaces(out, pad);
            }
            FastMdTableAlign::Right => {
                push_spaces(out, pad);
                out.push_str(cell);
            }
            FastMdTableAlign::Center => {
                let left_pad: usize = pad >> 1;
                let right_pad: usize = pad - left_pad;
                push_spaces(out, left_pad);
                out.push_str(cell);
                push_spaces(out, right_pad);
            }
        }
    }
    out.push_str(MD_TABLE_ROW_CLOSE);
}

/// Flushes any accumulated clean Markdown slice into `out` and inserts a separator blank line when needed.
///
/// # Arguments
///
/// - `&str` - Original Markdown input text.
/// - `&mut String` - Destination formatted buffer.
/// - `usize` - Current clean-run start byte offset.
/// - `usize` - Current clean-run end byte offset.
/// - `bool` - Whether a blank separator line is required before the incoming block.
/// - `bool` - Whether a single clean blank line is already buffered at the end of the clean run.
#[inline]
fn flush_md_clean_run(
    input: &str,
    out: &mut String,
    clean_run_start: usize,
    clean_run_end: usize,
    need_sep_blank: bool,
    has_clean_sep: bool,
) {
    if clean_run_end > clean_run_start {
        if out.is_empty() {
            out.reserve(input.len() + 16);
        }
        out.push_str(&input[clean_run_start..clean_run_end]);
    }
    if need_sep_blank && !has_clean_sep {
        out.push(TEXT_LF);
    }
}

/// Attempts zero-CST Prettier 3.7.4 formatting for clean top-level ASCII Markdown, returning `Cow::Borrowed` with zero allocation when already canonical.
///
/// # Arguments
///
/// - `&'a str` - Raw Markdown source text.
///
/// # Returns
///
/// - `Option<Cow<'a, str>>` - Borrowed or newly formatted Markdown on fast-path hit, or `None` to fall back to `tidy::markdown`.
pub(crate) fn try_format_markdown_fast_cow<'a>(input: &'a str) -> Option<Cow<'a, str>> {
    let bytes: &[u8] = input.as_bytes();
    let total_len: usize = bytes.len();
    if total_len == 0 {
        return None;
    }
    let mut out: String = String::new();
    let mut clean_run_start: usize = 0;
    let mut clean_run_end: usize = 0;
    let mut prev_block: FastMdBlockKind = FastMdBlockKind::None;
    let mut saw_blank: bool = false;
    let mut blank_count: usize = 0;
    let mut has_clean_sep: bool = false;
    let mut prev_ul_indent: usize = 0;
    let mut expected_ol_num: usize = 1;
    let mut cursor: usize = 0;
    while cursor < total_len {
        let line_start: usize = cursor;
        cursor = find_byte_simd(bytes, cursor, MD_BYTE_LF);
        let has_lf: bool = cursor < total_len;
        let mut line_end: usize = cursor;
        if has_lf {
            cursor += 1;
        }
        let has_cr: bool = line_end > line_start && bytes[line_end - 1] == MD_BYTE_CR;
        if has_cr {
            line_end -= 1;
        }
        let raw_line: &str = &input[line_start..line_end];
        let raw_bytes: &[u8] = &bytes[line_start..line_end];
        let trimmed_all: &str = raw_line.trim_matches(TEXT_SPACE);
        let line_clean: bool = has_lf && !has_cr;
        if trimmed_all.is_empty() {
            if prev_block != FastMdBlockKind::None
                && blank_count == 0
                && raw_bytes.is_empty()
                && line_clean
            {
                clean_run_end = cursor;
                has_clean_sep = true;
            } else {
                if clean_run_end > clean_run_start {
                    let flush_end: usize = clean_run_end - usize::from(has_clean_sep);
                    out.push_str(&input[clean_run_start..flush_end]);
                }
                clean_run_start = cursor;
                clean_run_end = cursor;
                has_clean_sep = false;
            }
            saw_blank = true;
            blank_count += 1;
            continue;
        }
        if !raw_line.is_ascii() {
            return None;
        }
        if prev_block == FastMdBlockKind::Paragraph && !saw_blank {
            return None;
        }
        let first: u8 = raw_bytes[0];
        if first == MD_BYTE_HASH {
            let mut level: usize = 0;
            while level < raw_bytes.len() && raw_bytes[level] == MD_BYTE_HASH {
                level += 1;
            }
            if level > MD_MAX_HEADING_LEVEL
                || level >= raw_bytes.len()
                || raw_bytes[level] != MD_BYTE_SPACE
            {
                return None;
            }
            let heading_text: &str = raw_line[(level + 1)..].trim_matches(TEXT_SPACE);
            if heading_text.is_empty()
                || heading_text.as_bytes()[heading_text.len() - 1] == MD_BYTE_HASH
                || !is_fast_md_plain_text(heading_text)
            {
                return None;
            }
            let need_sep_blank: bool = prev_block != FastMdBlockKind::None;
            let sep_clean: bool = if need_sep_blank {
                has_clean_sep
            } else {
                blank_count == 0
            };
            if line_clean && sep_clean && heading_text.len() == raw_bytes.len() - (level + 1) {
                clean_run_end = cursor;
            } else {
                flush_md_clean_run(
                    input,
                    &mut out,
                    clean_run_start,
                    clean_run_end,
                    need_sep_blank,
                    has_clean_sep,
                );
                out.push_str(&MD_HASHES_CHUNK[..level]);
                out.push(TEXT_SPACE);
                out.push_str(heading_text);
                out.push(TEXT_LF);
                clean_run_start = cursor;
                clean_run_end = cursor;
            }
            prev_block = FastMdBlockKind::Heading;
            saw_blank = false;
            blank_count = 0;
            has_clean_sep = false;
            continue;
        }
        if let Some(after_fence) = raw_line.strip_prefix(MD_FENCE_BACKTICK) {
            if raw_bytes.len() > 3 && raw_bytes[3] == MD_BYTE_BACKTICK {
                return None;
            }
            let lang_raw: &str = after_fence.trim_matches(TEXT_SPACE);
            let mut lang_buf: [u8; 16] = [0u8; 16];
            let lang_lower: &str = if lang_raw.is_empty() {
                ""
            } else {
                for &b in lang_raw.as_bytes() {
                    if !(b.is_ascii_alphanumeric() || b == MD_BYTE_DASH) {
                        return None;
                    }
                }
                lowercase_embed_lang(lang_raw, &mut lang_buf)?
            };
            if MD_FAST_DELEGATE_LANGS.contains(&lang_lower) {
                return None;
            }
            let body_start: usize = cursor;
            let mut body_end: usize = cursor;
            let mut found_close: bool = false;
            let mut close_clean: bool = false;
            while cursor < total_len {
                let fl_start: usize = cursor;
                cursor = find_byte_simd(bytes, cursor, MD_BYTE_LF);
                let fl_has_lf: bool = cursor < total_len;
                let mut fl_end: usize = cursor;
                if fl_has_lf {
                    cursor += 1;
                }
                let fl_has_cr: bool = fl_end > fl_start && bytes[fl_end - 1] == MD_BYTE_CR;
                if fl_has_cr {
                    fl_end -= 1;
                }
                if &input[fl_start..fl_end] == MD_FENCE_BACKTICK {
                    body_end = fl_start;
                    found_close = true;
                    close_clean = fl_has_lf && !fl_has_cr;
                    break;
                }
            }
            if !found_close || body_end <= body_start {
                return None;
            }
            let body: &str = &input[body_start..body_end];
            let formatted_body: Option<String> = match lang_lower {
                MD_EMBED_JSON => Some(try_format_json_fast(body, false, false)?),
                MD_EMBED_YAML_FULL | MD_EMBED_YML => Some(try_format_yaml_fast(body)?),
                _ => None,
            };
            let need_sep_blank: bool = prev_block != FastMdBlockKind::None;
            let sep_clean: bool = if need_sep_blank {
                has_clean_sep
            } else {
                blank_count == 0
            };
            let body_unchanged: bool = match &formatted_body {
                Some(fmt_str) => fmt_str.as_str() == body,
                None => !body.as_bytes().contains(&MD_BYTE_CR),
            };
            if formatted_body.is_none() && !body_unchanged {
                return None;
            }
            if line_clean
                && close_clean
                && sep_clean
                && lang_raw.len() == after_fence.len()
                && body_unchanged
            {
                clean_run_end = cursor;
            } else {
                flush_md_clean_run(
                    input,
                    &mut out,
                    clean_run_start,
                    clean_run_end,
                    need_sep_blank,
                    has_clean_sep,
                );
                out.push_str(MD_FENCE_BACKTICK);
                out.push_str(lang_raw);
                out.push(TEXT_LF);
                match formatted_body {
                    Some(fmt_str) => out.push_str(&fmt_str),
                    None => out.push_str(body),
                }
                out.push_str(MD_FENCE_BACKTICK);
                out.push(TEXT_LF);
                clean_run_start = cursor;
                clean_run_end = cursor;
            }
            prev_block = FastMdBlockKind::CodeFence;
            saw_blank = false;
            blank_count = 0;
            has_clean_sep = false;
            continue;
        }
        if first == MD_BYTE_PIPE {
            let mut rows: [[&str; MD_FAST_TABLE_MAX_COLS]; MD_FAST_TABLE_MAX_ROWS] =
                [[""; MD_FAST_TABLE_MAX_COLS]; MD_FAST_TABLE_MAX_ROWS];
            let cols: usize = parse_fast_md_table_row(raw_line, &mut rows[0])?;
            let delim_start: usize = cursor;
            if delim_start >= total_len {
                return None;
            }
            cursor = find_byte_simd(bytes, cursor, MD_BYTE_LF);
            let mut delim_end: usize = cursor;
            if cursor < total_len {
                cursor += 1;
            }
            if delim_end > delim_start && bytes[delim_end - 1] == MD_BYTE_CR {
                delim_end -= 1;
            }
            let mut aligns: [FastMdTableAlign; MD_FAST_TABLE_MAX_COLS] =
                [FastMdTableAlign::None; MD_FAST_TABLE_MAX_COLS];
            if !parse_fast_md_table_delim(&input[delim_start..delim_end], cols, &mut aligns) {
                return None;
            }
            let mut widths: [usize; MD_FAST_TABLE_MAX_COLS] =
                [MD_FAST_TABLE_MIN_WIDTH; MD_FAST_TABLE_MAX_COLS];
            for col in 0..cols {
                widths[col] = widths[col].max(rows[0][col].len());
            }
            let mut row_count: usize = 1;
            while cursor < total_len {
                let row_start: usize = cursor;
                let row_scan: usize = find_byte_simd(bytes, cursor, MD_BYTE_LF);
                let mut row_end: usize = row_scan;
                if row_end > row_start && bytes[row_end - 1] == MD_BYTE_CR {
                    row_end -= 1;
                }
                let row_str: &str = &input[row_start..row_end];
                if row_str.is_empty() || row_str.as_bytes()[0] != MD_BYTE_PIPE {
                    break;
                }
                if !row_str.is_ascii() || row_count >= MD_FAST_TABLE_MAX_ROWS {
                    return None;
                }
                let row_cols: usize = parse_fast_md_table_row(row_str, &mut rows[row_count])?;
                if row_cols != cols {
                    return None;
                }
                for col in 0..cols {
                    widths[col] = widths[col].max(rows[row_count][col].len());
                }
                row_count += 1;
                cursor = if row_scan < total_len {
                    row_scan + 1
                } else {
                    total_len
                };
            }
            if row_count < 2 {
                return None;
            }
            flush_md_clean_run(
                input,
                &mut out,
                clean_run_start,
                clean_run_end,
                prev_block != FastMdBlockKind::None,
                has_clean_sep,
            );
            write_fast_md_table_row(&rows[0][..cols], &widths[..cols], &aligns[..cols], &mut out);
            out.push_str(MD_TABLE_CELL_OPEN);
            for col in 0..cols {
                if col > 0 {
                    out.push_str(MD_TABLE_CELL_SEP);
                }
                let w: usize = widths[col];
                match aligns[col] {
                    FastMdTableAlign::None => push_dashes(&mut out, w),
                    FastMdTableAlign::Left => {
                        out.push(':');
                        push_dashes(&mut out, w - 1);
                    }
                    FastMdTableAlign::Right => {
                        push_dashes(&mut out, w - 1);
                        out.push(':');
                    }
                    FastMdTableAlign::Center => {
                        out.push(':');
                        push_dashes(&mut out, w - 2);
                        out.push(':');
                    }
                }
            }
            out.push_str(MD_TABLE_ROW_CLOSE);
            for row in rows.iter().take(row_count).skip(1) {
                write_fast_md_table_row(&row[..cols], &widths[..cols], &aligns[..cols], &mut out);
            }
            clean_run_start = cursor;
            clean_run_end = cursor;
            prev_block = FastMdBlockKind::Table;
            saw_blank = false;
            blank_count = 0;
            has_clean_sep = false;
            continue;
        }
        let indent: usize = raw_bytes
            .iter()
            .take_while(|&&b: &&u8| b == MD_BYTE_SPACE)
            .count();
        let rest_bytes: &[u8] = &raw_bytes[indent..];
        let rest_str: &str = &raw_line[indent..];
        if rest_bytes.len() >= 3
            && (rest_bytes[0] == MD_BYTE_STAR || rest_bytes[0] == MD_BYTE_DASH)
            && rest_bytes[1] == MD_BYTE_SPACE
        {
            if (indent & 1) != 0 {
                return None;
            }
            if prev_block == FastMdBlockKind::UnorderedList {
                if saw_blank || indent > prev_ul_indent + PRETTIER_TAB_WIDTH {
                    return None;
                }
            } else if indent != 0 {
                return None;
            }
            let item: &str = rest_str[2..].trim_matches(TEXT_SPACE);
            if !is_fast_md_plain_text(item) {
                return None;
            }
            let need_sep_blank: bool =
                prev_block != FastMdBlockKind::None && prev_block != FastMdBlockKind::UnorderedList;
            let sep_clean: bool = if need_sep_blank {
                has_clean_sep
            } else {
                blank_count == 0
            };
            if line_clean
                && sep_clean
                && rest_bytes[0] == MD_BYTE_DASH
                && item.len() == rest_bytes.len() - 2
            {
                clean_run_end = cursor;
            } else {
                flush_md_clean_run(
                    input,
                    &mut out,
                    clean_run_start,
                    clean_run_end,
                    need_sep_blank,
                    has_clean_sep,
                );
                push_spaces(&mut out, indent);
                out.push_str(MD_UNORDERED_PREFIX);
                out.push_str(item);
                out.push(TEXT_LF);
                clean_run_start = cursor;
                clean_run_end = cursor;
            }
            prev_block = FastMdBlockKind::UnorderedList;
            prev_ul_indent = indent;
            saw_blank = false;
            blank_count = 0;
            has_clean_sep = false;
            continue;
        }
        if indent == 0 && first.is_ascii_digit() {
            let mut d: usize = 0;
            let mut num: usize = 0;
            while d < raw_bytes.len() && d < 3 && raw_bytes[d].is_ascii_digit() {
                num = num * 10 + (raw_bytes[d] - MD_BYTE_ZERO) as usize;
                d += 1;
            }
            if d + 2 <= raw_bytes.len()
                && raw_bytes[d] == MD_BYTE_DOT
                && raw_bytes[d + 1] == MD_BYTE_SPACE
            {
                let item: &str = raw_line[(d + 2)..].trim_matches(TEXT_SPACE);
                if !is_fast_md_plain_text(item) {
                    return None;
                }
                if prev_block == FastMdBlockKind::OrderedList {
                    if saw_blank || num != expected_ol_num {
                        return None;
                    }
                } else if num != 1 {
                    return None;
                } else {
                    expected_ol_num = 1;
                }
                let need_sep_blank: bool = prev_block != FastMdBlockKind::None
                    && prev_block != FastMdBlockKind::OrderedList;
                let sep_clean: bool = if need_sep_blank {
                    has_clean_sep
                } else {
                    blank_count == 0
                };
                if line_clean && sep_clean && item.len() == raw_bytes.len() - (d + 2) {
                    clean_run_end = cursor;
                } else {
                    flush_md_clean_run(
                        input,
                        &mut out,
                        clean_run_start,
                        clean_run_end,
                        need_sep_blank,
                        has_clean_sep,
                    );
                    out.push_str(&raw_line[..d]);
                    out.push_str(MD_ORDERED_SEP);
                    out.push_str(item);
                    out.push(TEXT_LF);
                    clean_run_start = cursor;
                    clean_run_end = cursor;
                }
                prev_block = FastMdBlockKind::OrderedList;
                expected_ol_num += 1;
                saw_blank = false;
                blank_count = 0;
                has_clean_sep = false;
                continue;
            }
        }
        if indent == 0 && first.is_ascii_alphabetic() && is_fast_md_plain_text(trimmed_all) {
            let need_sep_blank: bool = prev_block != FastMdBlockKind::None;
            let sep_clean: bool = if need_sep_blank {
                has_clean_sep
            } else {
                blank_count == 0
            };
            if line_clean && sep_clean && trimmed_all.len() == raw_bytes.len() {
                clean_run_end = cursor;
            } else {
                flush_md_clean_run(
                    input,
                    &mut out,
                    clean_run_start,
                    clean_run_end,
                    need_sep_blank,
                    has_clean_sep,
                );
                out.push_str(trimmed_all);
                out.push(TEXT_LF);
                clean_run_start = cursor;
                clean_run_end = cursor;
            }
            prev_block = FastMdBlockKind::Paragraph;
            saw_blank = false;
            blank_count = 0;
            has_clean_sep = false;
            continue;
        }
        return None;
    }
    if out.is_empty() && clean_run_start == 0 && !has_clean_sep {
        return Some(Cow::Borrowed(input));
    }
    if clean_run_end > clean_run_start {
        let flush_end: usize = clean_run_end - usize::from(has_clean_sep);
        out.push_str(&input[clean_run_start..flush_end]);
    }
    if out.is_empty() {
        return None;
    }
    Some(Cow::Owned(out))
}

/// Attempts zero-CST Prettier 3.7.4 formatting for clean top-level ASCII Markdown composed of ATX headings, tight lists, ASCII GFM tables, and fenced code blocks.
///
/// # Arguments
///
/// - `&str` - Raw Markdown source text.
///
/// # Returns
///
/// - `Option<String>` - Formatted Markdown on fast-path hit, or `None` to fall back to `tidy::markdown`.
#[inline]
pub(crate) fn try_format_markdown_fast(input: &str) -> Option<String> {
    try_format_markdown_fast_cow(input).map(Cow::into_owned)
}

/// Formats Markdown at a specific line width and embedded recursion depth.
///
/// # Arguments
///
/// - `&str` - Raw Markdown text.
/// - `usize` - Target maximum line width.
/// - `usize` - Current embedded Markdown nesting depth.
///
/// # Returns
///
/// - `String` - Formatted Markdown text with Prettier 3.7.4 parity post-processing.
pub(crate) fn format_markdown_inner(input: &str, width: usize, depth: usize) -> String {
    let base_opts: &'static Options = vscode_tidy_options_ref();
    let prepared: Cow<'_, str> = normalize_markdown_triple_emphasis_prepass(input);
    let formatted: String = if width == PRETTIER_PRINT_WIDTH {
        tidy::markdown::format_with(&prepared, &base_opts.markdown, |code: Code<'_>| {
            format_markdown_embedded(code, base_opts, depth)
        })
    } else {
        let mut custom_opts: Options = base_opts.clone();
        custom_opts.markdown.width = width;
        tidy::markdown::format_with(&prepared, &custom_opts.markdown, |code: Code<'_>| {
            format_markdown_embedded(code, &custom_opts, depth)
        })
    };
    normalize_markdown_prettier_quirks(formatted)
}

/// Lowercases an ASCII fence language tag into a stack buffer without heap allocation.
///
/// # Arguments
///
/// - `&str` - Raw Markdown fence language identifier.
/// - `&'a mut [u8; 16]` - Stack scratch buffer.
///
/// # Returns
///
/// - `Option<&'a str>` - Lowercased language slice if short enough to match a Prettier language.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn lowercase_embed_lang<'a>(lang: &str, buf: &'a mut [u8; 16]) -> Option<&'a str> {
    let bytes: &[u8] = lang.as_bytes();
    let len: usize = bytes.len();
    if len > buf.len() {
        return None;
    }
    for (dst, &src) in buf[..len].iter_mut().zip(bytes.iter()) {
        *dst = src.to_ascii_lowercase();
    }
    from_utf8(&buf[..len]).ok()
}

/// Builds a width-adjusted `Options` copy only when an embedded block requires a non-default line width.
///
/// # Arguments
///
/// - `&Options` - Base VS Code formatter options.
/// - `usize` - Target maximum column width for the embedded block.
///
/// # Returns
///
/// - `Options` - Width-adjusted multi-language options preserving VS Code Prettier parity.
#[cold]
pub(crate) fn build_embedded_sub_options(base_opts: &Options, width: usize) -> Options {
    let mut sub_opts: Options = base_opts.clone();
    sub_opts.share(&Shared {
        width: Some(width),
        ..Shared::default()
    });
    sub_opts.js.semi = true;
    sub_opts.js.single_quote = true;
    sub_opts.js.jsdoc = false;
    sub_opts.yaml.single_quote = true;
    sub_opts
}

/// Formats Prettier-supported YAML frontmatter and embedded fenced code blocks inside Markdown, leaving non-Prettier languages verbatim.
///
/// # Arguments
///
/// - `Code<'_>` - Embedded code slice, language tag, and available column width.
/// - `&Options` - Base VS Code formatter options.
/// - `usize` - Current embedded Markdown nesting depth.
///
/// # Returns
///
/// - `Option<String>` - Formatted embedded code if supported and valid, or `None` to preserve verbatim.
pub(crate) fn format_markdown_embedded(
    code: Code<'_>,
    base_opts: &Options,
    depth: usize,
) -> Option<String> {
    let mut lang_buf: [u8; 16] = [0u8; 16];
    let lang: &str = lowercase_embed_lang(code.lang, &mut lang_buf)?;
    let default_width: bool = code.width == PRETTIER_PRINT_WIDTH;
    match lang {
        MD_EMBED_YAML_FULL | MD_EMBED_YML => {
            if default_width {
                try_format_yaml_fast(code.text)
                    .or_else(|| tidy::yaml::format(code.text, &base_opts.yaml).ok())
            } else {
                let mut yaml_opts: tidy::yaml::Options = base_opts.yaml.clone();
                yaml_opts.width = code.width;
                tidy::yaml::format(code.text, &yaml_opts).ok()
            }
        }
        MD_EMBED_JSON => {
            if default_width {
                JsonFormatter::format_json(code.text).ok()
            } else {
                let mut json_opts: tidy::json::Options = VSCODE_JSON_OPTIONS.clone();
                json_opts.width = code.width;
                tidy::json::format(code.text, &json_opts).ok()
            }
        }
        MD_EMBED_JSONC => {
            if default_width {
                tidy::json::format(code.text, &VSCODE_JSONC_OPTIONS).ok()
            } else {
                let mut json_opts: tidy::json::Options = VSCODE_JSONC_OPTIONS.clone();
                json_opts.width = code.width;
                tidy::json::format(code.text, &json_opts).ok()
            }
        }
        MD_EMBED_JSON5 => {
            if default_width {
                tidy::json::format(code.text, &VSCODE_JSON5_OPTIONS).ok()
            } else {
                let mut json_opts: tidy::json::Options = VSCODE_JSON5_OPTIONS.clone();
                json_opts.width = code.width;
                tidy::json::format(code.text, &json_opts).ok()
            }
        }
        MD_EMBED_MARKDOWN_FULL | "md" => {
            if depth < MD_MAX_EMBED_DEPTH {
                Some(format_markdown_inner(code.text, code.width, depth + 1))
            } else {
                None
            }
        }
        MD_EMBED_JAVASCRIPT | "js" | "mjs" | "cjs" | "jsx" => {
            let hint: &str = match lang {
                "cjs" => MD_HINT_CJS,
                "jsx" => MD_HINT_JSX,
                _ => MD_HINT_JS,
            };
            let mut embed: Verbatim = Verbatim;
            if default_width {
                tidy::format(
                    code.text,
                    Language::Js(tidy::js::Dialect::Js),
                    base_opts,
                    Some(hint),
                    &mut embed,
                )
                .ok()
            } else {
                let sub_opts: Options = build_embedded_sub_options(base_opts, code.width);
                tidy::format(
                    code.text,
                    Language::Js(tidy::js::Dialect::Js),
                    &sub_opts,
                    Some(hint),
                    &mut embed,
                )
                .ok()
            }
        }
        MD_EMBED_TYPESCRIPT | "ts" | "mts" | "cts" | "tsx" => {
            let hint: &str = match lang {
                "cts" => MD_HINT_CTS,
                "tsx" => MD_HINT_TSX,
                _ => MD_HINT_TS,
            };
            let mut embed: Verbatim = Verbatim;
            if default_width {
                tidy::format(
                    code.text,
                    Language::Js(tidy::js::Dialect::Ts),
                    base_opts,
                    Some(hint),
                    &mut embed,
                )
                .ok()
            } else {
                let sub_opts: Options = build_embedded_sub_options(base_opts, code.width);
                tidy::format(
                    code.text,
                    Language::Js(tidy::js::Dialect::Ts),
                    &sub_opts,
                    Some(hint),
                    &mut embed,
                )
                .ok()
            }
        }
        MD_EMBED_CSS | MD_EMBED_SCSS | MD_EMBED_LESS => {
            let dialect: Dialect = match lang {
                MD_EMBED_CSS => Dialect::Css,
                MD_EMBED_SCSS => Dialect::Scss,
                _ => Dialect::Less,
            };
            if default_width {
                tidy::format(
                    code.text,
                    Language::Css(dialect),
                    base_opts,
                    None,
                    &mut |req: Request<'_>| format_markup_embedded(req, base_opts),
                )
                .ok()
            } else {
                let sub_opts: Options = build_embedded_sub_options(base_opts, code.width);
                tidy::format(
                    code.text,
                    Language::Css(dialect),
                    &sub_opts,
                    None,
                    &mut |req: Request<'_>| format_markup_embedded(req, &sub_opts),
                )
                .ok()
            }
        }
        MD_EMBED_HTML => {
            if default_width {
                tidy::format(
                    code.text,
                    Language::Html,
                    base_opts,
                    None,
                    &mut |req: Request<'_>| format_markup_embedded(req, base_opts),
                )
                .ok()
            } else {
                let sub_opts: Options = build_embedded_sub_options(base_opts, code.width);
                tidy::format(
                    code.text,
                    Language::Html,
                    &sub_opts,
                    None,
                    &mut |req: Request<'_>| format_markup_embedded(req, &sub_opts),
                )
                .ok()
            }
        }
        MD_EMBED_VUE => {
            if default_width {
                tidy::format(
                    code.text,
                    Language::Vue,
                    base_opts,
                    Some(MD_HINT_VUE),
                    &mut |req: Request<'_>| format_markup_embedded(req, base_opts),
                )
                .ok()
            } else {
                let sub_opts: Options = build_embedded_sub_options(base_opts, code.width);
                tidy::format(
                    code.text,
                    Language::Vue,
                    &sub_opts,
                    Some(MD_HINT_VUE),
                    &mut |req: Request<'_>| format_markup_embedded(req, &sub_opts),
                )
                .ok()
            }
        }
        _ => None,
    }
}

/// Checks in a single byte scan whether `input` contains either `***` or `___`.
///
/// # Arguments
///
/// - `&str` - Raw Markdown text.
///
/// # Returns
///
/// - `bool` - `true` if a triple-star or triple-underscore run appears anywhere.
#[inline]
pub(crate) fn has_triple_emphasis_marker(input: &str) -> bool {
    let bytes: &[u8] = input.as_bytes();
    let len: usize = bytes.len();
    let mut i: usize = 0;
    while i + 2 < len {
        let b: u8 = bytes[i];
        if (b == MD_BYTE_STAR || b == MD_BYTE_UNDER) && bytes[i + 1] == b && bytes[i + 2] == b {
            return true;
        }
        i += 1;
    }
    false
}

/// Pre-pass rewriting triple emphasis (`***...***` and `___...___`) to `**_..._**` outside frontmatter, code blocks, thematic breaks, and inline code spans.
///
/// Preserves explicit `_**...**_` spans verbatim so `tidy::markdown` matches Prettier 3.7.4 across all four bold-italic delimiter combinations.
///
/// # Arguments
///
/// - `&str` - Raw Markdown input before `tidy::markdown`.
///
/// # Returns
///
/// - `Cow<'_, str>` - Borrowed input when unchanged, or pre-normalized Markdown ready for `tidy::markdown`.
pub(crate) fn normalize_markdown_triple_emphasis_prepass(input: &str) -> Cow<'_, str> {
    if !has_triple_emphasis_marker(input) {
        return Cow::Borrowed(input);
    }
    let has_trailing_lf: bool = input.ends_with(TEXT_LF);
    let body: &str = if has_trailing_lf {
        &input[..input.len() - 1]
    } else {
        input
    };
    let mut out: Option<String> = None;
    let mut line_start: usize = 0;
    let mut active_fence: Option<(char, usize, usize)> = None;
    let mut prev_bq_depth: usize = 0;
    let mut list_indent_stack: Vec<usize> = Vec::new();
    let mut prev_can_start_indented_code: bool = true;
    let mut indented_code_threshold: Option<usize> = None;
    let mut frontmatter_fence: Option<&str> = None;
    let mut is_first_line: bool = true;
    for line in body.split(TEXT_LF) {
        let line_len: usize = line.len();
        if is_first_line {
            is_first_line = false;
            let first_clean: &str = line.trim_end_matches(TEXT_CR);
            if first_clean == MD_FRONTMATTER_YAML || first_clean == MD_FRONTMATTER_TOML {
                let remaining: &str = body.get(line_len + 1..).unwrap_or("");
                let has_close: bool = remaining
                    .split(TEXT_LF)
                    .any(|l: &str| l.trim_end_matches(TEXT_CR) == first_clean);
                if has_close {
                    frontmatter_fence = Some(first_clean);
                    line_start += line_len + 1;
                    continue;
                }
            }
        } else if let Some(fence) = frontmatter_fence {
            if line.trim_end_matches(TEXT_CR) == fence {
                frontmatter_fence = None;
            }
            line_start += line_len + 1;
            continue;
        }
        let clean: &str = line.trim_end_matches(TEXT_CR);
        let (bq_depth, _bq_end, indent_cols, stripped): (usize, usize, usize, &str) =
            strip_blockquote_and_measure_indent(clean);
        let mut rewritten: Cow<'_, str> = Cow::Borrowed(line);
        if let Some((fence_ch, fence_len, fence_base)) = active_fence {
            if indent_cols < fence_base + 4 && is_closing_fence(stripped, fence_ch, fence_len) {
                active_fence = None;
                prev_can_start_indented_code = true;
            }
        } else {
            if bq_depth != prev_bq_depth {
                list_indent_stack.clear();
                indented_code_threshold = None;
                prev_can_start_indented_code = true;
                prev_bq_depth = bq_depth;
            }
            let in_indented_code: bool =
                indented_code_threshold.is_some_and(|threshold: usize| indent_cols >= threshold);
            if stripped.is_empty() || in_indented_code {
                prev_can_start_indented_code = true;
            } else {
                indented_code_threshold = None;
                while list_indent_stack
                    .last()
                    .is_some_and(|&col: &usize| indent_cols < col)
                {
                    list_indent_stack.pop();
                }
                let base_indent: usize = list_indent_stack.last().copied().unwrap_or(0);
                let rel_indent: usize = indent_cols.saturating_sub(base_indent);
                if rel_indent >= 4 && prev_can_start_indented_code {
                    indented_code_threshold = Some(base_indent + 4);
                    prev_can_start_indented_code = true;
                } else {
                    let (fence_base, fence_candidate): (usize, &str) = if rel_indent < 4
                        && let Some((marker_cols, after)) = parse_list_marker(stripped)
                    {
                        let next_col: usize = indent_cols + marker_cols;
                        list_indent_stack.push(next_col);
                        (next_col, after)
                    } else {
                        (base_indent, stripped)
                    };
                    if rel_indent < 4
                        && let Some((fence_ch, fence_len)) = parse_opening_fence(fence_candidate)
                    {
                        active_fence = Some((fence_ch, fence_len, fence_base));
                        prev_can_start_indented_code = false;
                    } else if rel_indent < 4 && is_thematic_break_line(stripped) {
                        prev_can_start_indented_code = true;
                    } else {
                        prev_can_start_indented_code =
                            rel_indent < 4 && is_atx_heading_or_dash_break(stripped);
                        if let Cow::Owned(mut changed) = rewrite_triple_emphasis_line(clean) {
                            if line.ends_with(TEXT_CR) {
                                changed.push(TEXT_CR);
                            }
                            rewritten = Cow::Owned(changed);
                        }
                    }
                }
            }
        }
        match (&mut out, rewritten) {
            (Some(buf), line_cow) => {
                buf.push(TEXT_LF);
                buf.push_str(&line_cow);
            }
            (None, Cow::Owned(changed)) => {
                let mut buf: String = String::with_capacity(input.len() + 16);
                buf.push_str(&input[..line_start]);
                buf.push_str(&changed);
                out = Some(buf);
            }
            (None, Cow::Borrowed(_)) => {}
        }
        line_start += line_len + 1;
    }
    match out {
        Some(mut buf) => {
            if has_trailing_lf {
                buf.push(TEXT_LF);
            }
            Cow::Owned(buf)
        }
        None => Cow::Borrowed(input),
    }
}

/// Returns `true` when `stripped` is a CommonMark thematic break made of `*` or `_`.
///
/// # Arguments
///
/// - `&str` - Line slice after container indentation and blockquote markers.
///
/// # Returns
///
/// - `bool` - Whether the line is a `*` or `_` thematic break.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn is_thematic_break_line(stripped: &str) -> bool {
    let mut marker: u8 = 0;
    let mut count: usize = 0;
    for &b in stripped.as_bytes() {
        if b == MD_BYTE_SPACE || b == MD_BYTE_TAB {
            continue;
        }
        if b != MD_BYTE_STAR && b != MD_BYTE_UNDER {
            return false;
        }
        if marker == 0 {
            marker = b;
        } else if marker != b {
            return false;
        }
        count += 1;
    }
    count >= 3
}

/// Rewrites `***...***` and `___...___` to `**_..._**` within a single Markdown line outside escapes, code spans, autolinks, and link destinations.
///
/// # Arguments
///
/// - `&str` - Single non-code Markdown line without trailing CR.
///
/// # Returns
///
/// - `Cow<'_, str>` - Borrowed line when unchanged, or rewritten line.
pub(crate) fn rewrite_triple_emphasis_line(line: &str) -> Cow<'_, str> {
    if !line.contains(MD_TRIPLE_STAR) && !line.contains(MD_TRIPLE_UNDER) {
        return Cow::Borrowed(line);
    }
    let bytes: &[u8] = line.as_bytes();
    let len: usize = bytes.len();
    let mut out: Option<String> = None;
    let mut i: usize = 0;
    while i < len {
        if bytes[i] == MD_BYTE_BACKSLASH && i + 1 < len {
            let next_len: usize = if bytes[i + 1] < 0x80 {
                1
            } else {
                line[(i + 1)..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(1)
            };
            if let Some(ref mut buf) = out {
                buf.push_str(&line[i..(i + 1 + next_len)]);
            }
            i += 1 + next_len;
            continue;
        }
        if bytes[i] == MD_BYTE_BACKTICK {
            let end_code: usize = scan_inline_code_span(bytes, i);
            if let Some(ref mut buf) = out {
                buf.push_str(&line[i..end_code]);
            }
            i = end_code;
            continue;
        }
        if bytes[i] == MD_BYTE_RBRACKET
            && i + 1 < len
            && bytes[i + 1] == MD_BYTE_LPAREN
            && let Some(end_link) = scan_inline_link_tail(bytes, i + 2)
        {
            if let Some(ref mut buf) = out {
                buf.push_str(&line[i..end_link]);
            }
            i = end_link;
            continue;
        }
        if bytes[i] == MD_BYTE_LT
            && let Some(end_angle) = scan_autolink_or_tag(bytes, i)
        {
            if let Some(ref mut buf) = out {
                buf.push_str(&line[i..end_angle]);
            }
            i = end_angle;
            continue;
        }
        if (bytes[i] == MD_BYTE_STAR || bytes[i] == MD_BYTE_UNDER)
            && i + 2 < len
            && bytes[i + 1] == bytes[i]
            && bytes[i + 2] == bytes[i]
        {
            let delim: u8 = bytes[i];
            let prev_not_delim: bool = i == 0 || bytes[i - 1] != delim;
            let next_not_delim: bool = i + 3 < len && bytes[i + 3] != delim;
            let next_not_ws: bool = i + 3 < len && !bytes[i + 3].is_ascii_whitespace();
            let under_boundary_ok: bool = delim != MD_BYTE_UNDER
                || i == 0
                || !line[..i]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
            if prev_not_delim
                && next_not_delim
                && next_not_ws
                && under_boundary_ok
                && let Some(close_idx) = find_closing_triple_emphasis(line, i + 3, delim)
            {
                let buf: &mut String = out.get_or_insert_with(|| {
                    let mut s: String = String::with_capacity(len);
                    s.push_str(&line[..i]);
                    s
                });
                buf.push_str(MD_PRETTIER_BOLD_ITALIC_OPEN);
                buf.push_str(&line[(i + 3)..close_idx]);
                buf.push_str(MD_PRETTIER_BOLD_ITALIC_CLOSE);
                i = close_idx + 3;
                continue;
            }
        }
        let ch_len: usize = if bytes[i] < 0x80 {
            1
        } else {
            line[i..].chars().next().map(char::len_utf8).unwrap_or(1)
        };
        if let Some(ref mut buf) = out {
            buf.push_str(&line[i..(i + ch_len)]);
        }
        i += ch_len;
    }
    match out {
        Some(buf) => Cow::Owned(buf),
        None => Cow::Borrowed(line),
    }
}

/// Scans past an inline link `(dest ...)` tail starting right after `](` so destinations are not rewritten.
///
/// # Arguments
///
/// - `&[u8]` - Line bytes.
/// - `usize` - Byte index immediately after `](`.
///
/// # Returns
///
/// - `Option<usize>` - Byte index right after the closing `)` if well-formed.
pub(crate) fn scan_inline_link_tail(bytes: &[u8], start: usize) -> Option<usize> {
    let len: usize = bytes.len();
    let mut i: usize = start;
    while i < len && (bytes[i] == MD_BYTE_SPACE || bytes[i] == MD_BYTE_TAB) {
        i += 1;
    }
    let after_dest: usize = scan_link_destination(bytes, i)?;
    let mut j: usize = after_dest;
    while j < len && (bytes[j] == MD_BYTE_SPACE || bytes[j] == MD_BYTE_TAB) {
        j += 1;
    }
    if j < len && bytes[j] == MD_BYTE_RPAREN {
        return Some(j + 1);
    }
    if j > after_dest
        && j < len
        && (bytes[j] == MD_BYTE_DQUOTE || bytes[j] == MD_BYTE_SQUOTE || bytes[j] == MD_BYTE_LPAREN)
    {
        let close_delim: u8 = if bytes[j] == MD_BYTE_LPAREN {
            MD_BYTE_RPAREN
        } else {
            bytes[j]
        };
        j += 1;
        while j < len {
            if bytes[j] == MD_BYTE_BACKSLASH && j + 1 < len {
                j += 2;
                continue;
            }
            if bytes[j] == close_delim {
                j += 1;
                break;
            }
            j += 1;
        }
        while j < len && (bytes[j] == MD_BYTE_SPACE || bytes[j] == MD_BYTE_TAB) {
            j += 1;
        }
        if j < len && bytes[j] == MD_BYTE_RPAREN {
            return Some(j + 1);
        }
    }
    None
}

/// Scans an angle-bracket autolink or raw HTML tag starting at `<` so inner characters are not rewritten.
///
/// # Arguments
///
/// - `&[u8]` - Line bytes.
/// - `usize` - Byte index of `<`.
///
/// # Returns
///
/// - `Option<usize>` - Byte index right after `>` when `<...>` is an autolink or tag.
pub(crate) fn scan_autolink_or_tag(bytes: &[u8], start: usize) -> Option<usize> {
    let len: usize = bytes.len();
    if start + 2 >= len {
        return None;
    }
    let next: u8 = bytes[start + 1];
    if !next.is_ascii_alphabetic() && next != MD_BYTE_SLASH && next != MD_BYTE_BANG {
        return None;
    }
    let mut i: usize = start + 2;
    while i < len {
        if bytes[i] == MD_BYTE_GT {
            return Some(i + 1);
        }
        if bytes[i] == MD_BYTE_LT {
            return None;
        }
        i += 1;
    }
    None
}

/// Finds the matching closing `***` or `___` delimiter for a triple-emphasis span starting at `start`.
///
/// # Arguments
///
/// - `&str` - Full Markdown line.
/// - `usize` - Byte index right after the opening 3-byte delimiter.
/// - `u8` - Delimiter byte (`MD_BYTE_STAR` or `MD_BYTE_UNDER`).
///
/// # Returns
///
/// - `Option<usize>` - Byte index of the matching closing 3-byte delimiter.
pub(crate) fn find_closing_triple_emphasis(line: &str, start: usize, delim: u8) -> Option<usize> {
    let bytes: &[u8] = line.as_bytes();
    let len: usize = bytes.len();
    let mut i: usize = start;
    while i + 2 < len {
        if bytes[i] == MD_BYTE_BACKSLASH {
            i += 2;
            continue;
        }
        if bytes[i] == MD_BYTE_BACKTICK {
            i = scan_inline_code_span(bytes, i);
            continue;
        }
        if bytes[i] == delim && bytes[i + 1] == delim && bytes[i + 2] == delim {
            let prev_ok: bool = bytes[i - 1] != delim && !bytes[i - 1].is_ascii_whitespace();
            let next_not_delim: bool = i + 3 >= len || bytes[i + 3] != delim;
            let under_boundary_ok: bool = delim != MD_BYTE_UNDER
                || i + 3 >= len
                || !line[(i + 3)..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric);
            if prev_ok && next_not_delim && under_boundary_ok {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Checks whether any two consecutive lines both contain `marker` (necessary condition for an empty fenced code block).
///
/// # Arguments
///
/// - `&str` - Formatted Markdown text.
/// - `&str` - Fence delimiter token (`MD_FENCE_BACKTICK` or `MD_FENCE_TILDE`).
///
/// # Returns
///
/// - `bool` - `true` if two adjacent lines both contain `marker`.
#[inline]
pub(crate) fn has_adjacent_marker_lines(input: &str, marker: &str) -> bool {
    let mut pos: usize = 0;
    while let Some(rel) = input[pos..].find(marker) {
        let after_marker: usize = pos + rel + marker.len();
        let nl_rel: usize = input[after_marker..]
            .find(TEXT_LF)
            .unwrap_or(input.len() - after_marker);
        let next_start: usize = (after_marker + nl_rel + 1).min(input.len());
        let next_end: usize = match input[next_start..].find(TEXT_LF) {
            Some(next_nl) => next_start + next_nl,
            None => input.len(),
        };
        if input[next_start..next_end].contains(marker) {
            return true;
        }
        pos = if next_end < input.len() {
            next_end + 1
        } else {
            return false;
        };
    }
    false
}

/// Applies minimal fence-safe and inline-code-safe Prettier 3.7.4 Markdown parity normalizations on top of `tidy::markdown`.
///
/// Returns the owned `input` buffer untouched with zero allocation whenever no line needs modification.
///
/// # Arguments
///
/// - `String` - Markdown output produced by `tidy::markdown`.
///
/// # Returns
///
/// - `String` - Prettier 3.7.4 aligned Markdown output.
pub(crate) fn normalize_markdown_prettier_quirks(input: String) -> String {
    let may_have_link_title: bool =
        input.contains('"') && (input.contains("](") || input.contains("]:"));
    let may_have_empty_fence: bool = has_adjacent_marker_lines(&input, MD_FENCE_BACKTICK)
        || has_adjacent_marker_lines(&input, MD_FENCE_TILDE);
    if !may_have_link_title && !may_have_empty_fence {
        return input;
    }
    let body: &str = input.strip_suffix(TEXT_LF).unwrap_or(input.as_str());
    let mut out: Option<String> = None;
    let mut line_start: usize = 0;
    let mut active_fence: Option<(char, usize, usize)> = None;
    let mut fence_just_opened: bool = false;
    let mut prev_bq_depth: usize = 0;
    let mut list_indent_stack: Vec<usize> = Vec::new();
    let mut prev_can_start_indented_code: bool = true;
    let mut indented_code_threshold: Option<usize> = None;
    let mut frontmatter_fence: Option<&str> = None;
    let mut is_first_line: bool = true;
    for line in body.split(TEXT_LF) {
        let line_len: usize = line.len();
        if is_first_line {
            is_first_line = false;
            if line == MD_FRONTMATTER_YAML || line == MD_FRONTMATTER_TOML {
                let remaining: &str = body.get(line_len + 1..).unwrap_or("");
                if remaining.split(TEXT_LF).any(|l: &str| l == line) {
                    frontmatter_fence = Some(line);
                    line_start += line_len + 1;
                    continue;
                }
            }
        } else if let Some(fence) = frontmatter_fence {
            if line == fence {
                frontmatter_fence = None;
            }
            line_start += line_len + 1;
            continue;
        }
        let (bq_depth, bq_end, indent_cols, stripped): (usize, usize, usize, &str) =
            strip_blockquote_and_measure_indent(line);
        if let Some((fence_ch, fence_len, fence_base)) = active_fence {
            let mut insert_blank: Option<&str> = None;
            if indent_cols < fence_base + 4 && is_closing_fence(stripped, fence_ch, fence_len) {
                if fence_just_opened {
                    insert_blank = Some(line[..bq_end].trim_end_matches([TEXT_SPACE, TEXT_TAB]));
                }
                active_fence = None;
                fence_just_opened = false;
                prev_can_start_indented_code = true;
            } else {
                fence_just_opened = false;
            }
            if let Some(blank_prefix) = insert_blank {
                if let Some(ref mut buf) = out {
                    buf.push(TEXT_LF);
                    buf.push_str(blank_prefix);
                    buf.push(TEXT_LF);
                    buf.push_str(line);
                } else {
                    let mut buf: String = String::with_capacity(input.len() + 16);
                    buf.push_str(&input[..line_start]);
                    buf.push_str(blank_prefix);
                    buf.push(TEXT_LF);
                    buf.push_str(line);
                    out = Some(buf);
                }
            } else if let Some(ref mut buf) = out {
                buf.push(TEXT_LF);
                buf.push_str(line);
            }
            line_start += line_len + 1;
            continue;
        }
        if bq_depth != prev_bq_depth {
            list_indent_stack.clear();
            indented_code_threshold = None;
            prev_can_start_indented_code = true;
            prev_bq_depth = bq_depth;
        }
        let mut rewritten: Cow<'_, str> = Cow::Borrowed(line);
        let in_indented_code: bool =
            indented_code_threshold.is_some_and(|threshold: usize| indent_cols >= threshold);
        if stripped.is_empty() || in_indented_code {
            prev_can_start_indented_code = true;
        } else {
            indented_code_threshold = None;
            while list_indent_stack
                .last()
                .is_some_and(|&col: &usize| indent_cols < col)
            {
                list_indent_stack.pop();
            }
            let base_indent: usize = list_indent_stack.last().copied().unwrap_or(0);
            let rel_indent: usize = indent_cols.saturating_sub(base_indent);
            if rel_indent >= 4 && prev_can_start_indented_code {
                indented_code_threshold = Some(base_indent + 4);
                prev_can_start_indented_code = true;
            } else {
                let (fence_base, fence_candidate): (usize, &str) = if rel_indent < 4
                    && let Some((marker_cols, after)) = parse_list_marker(stripped)
                {
                    let next_col: usize = indent_cols + marker_cols;
                    list_indent_stack.push(next_col);
                    (next_col, after)
                } else {
                    (base_indent, stripped)
                };
                if rel_indent < 4
                    && let Some((fence_ch, fence_len)) = parse_opening_fence(fence_candidate)
                {
                    active_fence = Some((fence_ch, fence_len, fence_base));
                    fence_just_opened = true;
                    prev_can_start_indented_code = false;
                } else {
                    prev_can_start_indented_code = rel_indent < 4
                        && (is_thematic_break_line(stripped)
                            || is_atx_heading_or_dash_break(stripped));
                    if line.contains('"') {
                        rewritten = match normalize_link_def_title(line, stripped) {
                            Cow::Borrowed(s) => normalize_inline_prettier_line(s),
                            Cow::Owned(s) => Cow::Owned(s),
                        };
                    }
                }
            }
        }
        match (&mut out, rewritten) {
            (Some(buf), line_cow) => {
                buf.push(TEXT_LF);
                buf.push_str(&line_cow);
            }
            (None, Cow::Owned(changed)) => {
                let mut buf: String = String::with_capacity(input.len() + 16);
                buf.push_str(&input[..line_start]);
                buf.push_str(&changed);
                out = Some(buf);
            }
            (None, Cow::Borrowed(_)) => {}
        }
        line_start += line_len + 1;
    }
    match out {
        Some(mut buf) => {
            buf.push_str(&input[body.len()..]);
            buf
        }
        None => input,
    }
}

/// Strips CommonMark blockquote markers (`>` with 0..=3 leading spaces and optional 1-column space) and measures remaining column indentation.
///
/// # Arguments
///
/// - `&str` - Raw Markdown line without trailing CR.
///
/// # Returns
///
/// - `(usize, usize, usize, &str)` - Blockquote depth, byte offset right after the last `>`, remaining column indentation (tab stop = 4), and content slice.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn strip_blockquote_and_measure_indent(line: &str) -> (usize, usize, usize, &str) {
    let bytes: &[u8] = line.as_bytes();
    let len: usize = bytes.len();
    let mut idx: usize = 0;
    let mut bq_depth: usize = 0;
    let mut bq_end: usize = 0;
    loop {
        let mut scan: usize = idx;
        let mut ws_cols: usize = 0;
        while scan < len {
            if bytes[scan] == MD_BYTE_SPACE {
                ws_cols += 1;
                scan += 1;
            } else if bytes[scan] == MD_BYTE_TAB {
                ws_cols += 4 - (ws_cols % 4);
                scan += 1;
            } else {
                break;
            }
        }
        if ws_cols < 4 && scan < len && bytes[scan] == MD_BYTE_GT {
            bq_depth += 1;
            scan += 1;
            bq_end = scan;
            if scan < len && bytes[scan] == MD_BYTE_SPACE {
                scan += 1;
            }
            idx = scan;
            continue;
        }
        return (bq_depth, bq_end, ws_cols, &line[scan..]);
    }
}

/// Parses a CommonMark unordered (`-`, `*`, `+`) or ordered (`1.`, `1)`) list item marker at the start of `stripped`.
///
/// # Arguments
///
/// - `&str` - Line content after container indentation and blockquote markers.
///
/// # Returns
///
/// - `Option<(usize, &str)>` - Marker content column width and remaining text on the line when `stripped` starts a list item.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn parse_list_marker(stripped: &str) -> Option<(usize, &str)> {
    let bytes: &[u8] = stripped.as_bytes();
    let len: usize = bytes.len();
    let marker_len: usize =
        if bytes[0] == MD_BYTE_DASH || bytes[0] == MD_BYTE_STAR || bytes[0] == MD_BYTE_PLUS {
            1
        } else if bytes[0].is_ascii_digit() {
            let digits: usize = bytes
                .iter()
                .take(9)
                .take_while(|&&b: &&u8| b.is_ascii_digit())
                .count();
            if digits >= len || (bytes[digits] != MD_BYTE_DOT && bytes[digits] != MD_BYTE_RPAREN) {
                return None;
            }
            digits + 1
        } else {
            return None;
        };
    if marker_len == len {
        return Some((marker_len + 1, ""));
    }
    if bytes[marker_len] != MD_BYTE_SPACE && bytes[marker_len] != MD_BYTE_TAB {
        return None;
    }
    let mut scan: usize = marker_len;
    let mut ws_cols: usize = 0;
    while scan < len {
        if bytes[scan] == MD_BYTE_SPACE {
            ws_cols += 1;
            scan += 1;
        } else if bytes[scan] == MD_BYTE_TAB {
            ws_cols += 4 - ((marker_len + ws_cols) % 4);
            scan += 1;
        } else {
            break;
        }
    }
    if scan == len || ws_cols >= 5 {
        return Some((marker_len + 1, ""));
    }
    Some((marker_len + ws_cols, &stripped[scan..]))
}

/// Returns `true` when `stripped` is an ATX heading (`#`..`######`) or a `-` thematic break that allows an indented code block on the next line.
///
/// # Arguments
///
/// - `&str` - Line slice after container indentation and blockquote markers.
///
/// # Returns
///
/// - `bool` - Whether the line terminates any paragraph and permits a following indented code block.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn is_atx_heading_or_dash_break(stripped: &str) -> bool {
    let bytes: &[u8] = stripped.as_bytes();
    if bytes[0] == MD_BYTE_HASH {
        let hashes: usize = bytes
            .iter()
            .take_while(|&&b: &&u8| b == MD_BYTE_HASH)
            .count();
        if (1..=6).contains(&hashes) {
            return hashes == bytes.len()
                || bytes[hashes] == MD_BYTE_SPACE
                || bytes[hashes] == MD_BYTE_TAB;
        }
        return false;
    }
    if bytes[0] != MD_BYTE_DASH {
        return false;
    }
    let mut dashes: usize = 0;
    for &b in bytes {
        if b == MD_BYTE_SPACE || b == MD_BYTE_TAB {
            continue;
        }
        if b != MD_BYTE_DASH {
            return false;
        }
        dashes += 1;
    }
    dashes >= 3
}

/// Parses an opening fenced code block delimiter (`` ``` `` or `~~~`) on an unquoted line slice.
///
/// # Arguments
///
/// - `&str` - Line slice after container indentation and blockquote markers.
///
/// # Returns
///
/// - `Option<(char, usize)>` - Fence character and delimiter length if an opening fence starts here.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn parse_opening_fence(stripped: &str) -> Option<(char, usize)> {
    let bytes: &[u8] = stripped.as_bytes();
    let first: u8 = *bytes.first()?;
    if first != MD_BYTE_BACKTICK && first != MD_BYTE_TILDE {
        return None;
    }
    let len: usize = bytes.iter().take_while(|&&b: &&u8| b == first).count();
    if len < 3 {
        return None;
    }
    if first == MD_BYTE_BACKTICK && bytes[len..].contains(&MD_BYTE_BACKTICK) {
        return None;
    }
    Some((first as char, len))
}

/// Returns `true` when `stripped` is a valid closing fence matching `(fence_ch, fence_len)`.
///
/// # Arguments
///
/// - `&str` - Line slice after container indentation and blockquote markers.
/// - `char` - Expected fence character (`` ` `` or `~`).
/// - `usize` - Minimum closing fence length.
///
/// # Returns
///
/// - `bool` - Whether this line closes the active fenced code block.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn is_closing_fence(stripped: &str, fence_ch: char, fence_len: usize) -> bool {
    let trimmed: &[u8] = stripped.trim_end_matches([TEXT_SPACE, TEXT_TAB]).as_bytes();
    let target: u8 = fence_ch as u8;
    let count: usize = trimmed.iter().take_while(|&&b: &&u8| b == target).count();
    count >= fence_len && count == trimmed.len()
}

/// Converts a double-quoted title on a CommonMark link reference definition (`[label]: dest "title"`) to single quotes under `singleQuote: true`.
///
/// # Arguments
///
/// - `&'a str` - Non-code Markdown line.
/// - `&str` - Line slice already stripped of blockquote markers and indentation.
///
/// # Returns
///
/// - `Cow<'a, str>` - Borrowed line when unchanged, or normalized line with single-quoted definition title.
pub(crate) fn normalize_link_def_title<'a>(line: &'a str, trimmed: &str) -> Cow<'a, str> {
    if !trimmed.starts_with('[') || trimmed.starts_with("[^") {
        return Cow::Borrowed(line);
    }
    let prefix_len: usize = line.len() - trimmed.len();
    let bytes: &[u8] = trimmed.as_bytes();
    let len: usize = bytes.len();
    let mut i: usize = 1;
    while i < len {
        if bytes[i] == MD_BYTE_BACKSLASH && i + 1 < len {
            i += 2;
            continue;
        }
        if bytes[i] == MD_BYTE_RBRACKET {
            break;
        }
        i += 1;
    }
    if i + 1 >= len || bytes[i + 1] != MD_BYTE_COLON {
        return Cow::Borrowed(line);
    }
    i += 2;
    while i < len && (bytes[i] == MD_BYTE_SPACE || bytes[i] == MD_BYTE_TAB) {
        i += 1;
    }
    let Some(after_dest) = scan_link_destination(bytes, i) else {
        return Cow::Borrowed(line);
    };
    let mut ws: usize = after_dest;
    while ws < len && (bytes[ws] == MD_BYTE_SPACE || bytes[ws] == MD_BYTE_TAB) {
        ws += 1;
    }
    if ws == after_dest || ws >= len || bytes[ws] != MD_BYTE_DQUOTE {
        return Cow::Borrowed(line);
    }
    let Some(close_quote) = scan_double_quoted_title(bytes, ws) else {
        return Cow::Borrowed(line);
    };
    if !trimmed[(close_quote + 1)..]
        .trim_matches([TEXT_SPACE, TEXT_TAB])
        .is_empty()
    {
        return Cow::Borrowed(line);
    }
    let inner: &str = &trimmed[(ws + 1)..close_quote];
    let Some((open_ch, converted, close_ch)) = convert_double_title_to_prettier(inner) else {
        return Cow::Borrowed(line);
    };
    let mut out: String = String::with_capacity(line.len());
    out.push_str(&line[..(prefix_len + ws)]);
    out.push(open_ch);
    out.push_str(&converted);
    out.push(close_ch);
    out.push_str(&trimmed[(close_quote + 1)..]);
    Cow::Owned(out)
}

/// Normalizes inline link/image `"title"` quotes outside inline code spans to match Prettier `singleQuote: true`.
///
/// # Arguments
///
/// - `&str` - Single non-code Markdown line.
///
/// # Returns
///
/// - `Cow<'_, str>` - Borrowed line when unchanged, or normalized Markdown line.
pub(crate) fn normalize_inline_prettier_line(line: &str) -> Cow<'_, str> {
    if !line.contains("](") {
        return Cow::Borrowed(line);
    }
    let bytes: &[u8] = line.as_bytes();
    let len: usize = bytes.len();
    let mut out: Option<String> = None;
    let mut i: usize = 0;
    while i < len {
        if bytes[i] == MD_BYTE_BACKSLASH && i + 1 < len {
            let next_len: usize = if bytes[i + 1] < 0x80 {
                1
            } else {
                line[(i + 1)..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(1)
            };
            if let Some(ref mut buf) = out {
                buf.push_str(&line[i..(i + 1 + next_len)]);
            }
            i += 1 + next_len;
            continue;
        }
        if bytes[i] == MD_BYTE_BACKTICK {
            let end_code: usize = scan_inline_code_span(bytes, i);
            if let Some(ref mut buf) = out {
                buf.push_str(&line[i..end_code]);
            }
            i = end_code;
            continue;
        }
        if bytes[i] == MD_BYTE_RBRACKET
            && i + 1 < len
            && bytes[i + 1] == MD_BYTE_LPAREN
            && let Some((replacement, next_i)) = try_rewrite_inline_link_title(line, i)
        {
            let buf: &mut String = out.get_or_insert_with(|| {
                let mut s: String = String::with_capacity(len);
                s.push_str(&line[..i]);
                s
            });
            buf.push_str(&replacement);
            i = next_i;
            continue;
        }
        let ch_len: usize = if bytes[i] < 0x80 {
            1
        } else {
            line[i..].chars().next().map(char::len_utf8).unwrap_or(1)
        };
        if let Some(ref mut buf) = out {
            buf.push_str(&line[i..(i + ch_len)]);
        }
        i += ch_len;
    }
    match out {
        Some(buf) => Cow::Owned(buf),
        None => Cow::Borrowed(line),
    }
}

/// Scans past a CommonMark multi-backtick inline code span starting at `start`.
///
/// # Arguments
///
/// - `&[u8]` - Line bytes.
/// - `usize` - Byte offset of the opening backtick.
///
/// # Returns
///
/// - `usize` - Byte offset immediately after the closing backtick run (or opening run if unclosed).
pub(crate) fn scan_inline_code_span(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ticks: usize = bytes[start..]
        .iter()
        .take_while(|&&b: &&u8| b == MD_BYTE_BACKTICK)
        .count();
    let mut i: usize = start + ticks;
    while i < len {
        if bytes[i] == MD_BYTE_BACKTICK {
            let run: usize = bytes[i..]
                .iter()
                .take_while(|&&b: &&u8| b == MD_BYTE_BACKTICK)
                .count();
            if run == ticks {
                return i + run;
            }
            i += run;
            continue;
        }
        i += 1;
    }
    start + ticks
}

/// Attempts to rewrite an inline link or image `](dest "title")` title to Prettier `singleQuote: true` quoting.
///
/// # Arguments
///
/// - `&str` - Full line string.
/// - `usize` - Byte offset of `]` immediately preceding `(`.
///
/// # Returns
///
/// - `Option<(String, usize)>` - Rewritten `](...)` slice and byte index after closing `)`, if rewritten.
pub(crate) fn try_rewrite_inline_link_title(
    line: &str,
    bracket_idx: usize,
) -> Option<(String, usize)> {
    let bytes: &[u8] = line.as_bytes();
    let len: usize = bytes.len();
    let mut i: usize = bracket_idx + 2;
    while i < len && (bytes[i] == MD_BYTE_SPACE || bytes[i] == MD_BYTE_TAB) {
        i += 1;
    }
    let after_dest: usize = scan_link_destination(bytes, i)?;
    let mut ws: usize = after_dest;
    while ws < len && (bytes[ws] == MD_BYTE_SPACE || bytes[ws] == MD_BYTE_TAB) {
        ws += 1;
    }
    if ws == after_dest || ws >= len || bytes[ws] != MD_BYTE_DQUOTE {
        return None;
    }
    let close_quote: usize = scan_double_quoted_title(bytes, ws)?;
    let mut tail: usize = close_quote + 1;
    while tail < len && (bytes[tail] == MD_BYTE_SPACE || bytes[tail] == MD_BYTE_TAB) {
        tail += 1;
    }
    if tail >= len || bytes[tail] != MD_BYTE_RPAREN {
        return None;
    }
    let inner: &str = &line[(ws + 1)..close_quote];
    let (open_ch, converted, close_ch): (char, String, char) =
        convert_double_title_to_prettier(inner)?;
    let mut out: String = String::with_capacity(tail + 1 - bracket_idx);
    out.push_str(&line[bracket_idx..ws]);
    out.push(open_ch);
    out.push_str(&converted);
    out.push(close_ch);
    out.push_str(&line[(close_quote + 1)..=tail]);
    Some((out, tail + 1))
}

/// Scans a CommonMark link destination (`<...>` or balanced-paren non-whitespace token) starting at `start`.
///
/// # Arguments
///
/// - `&[u8]` - Line bytes.
/// - `usize` - Starting byte offset of the destination.
///
/// # Returns
///
/// - `Option<usize>` - Byte offset immediately after the link destination.
pub(crate) fn scan_link_destination(bytes: &[u8], start: usize) -> Option<usize> {
    let len: usize = bytes.len();
    if start >= len {
        return None;
    }
    if bytes[start] == MD_BYTE_LT {
        let mut i: usize = start + 1;
        while i < len {
            if bytes[i] == MD_BYTE_BACKSLASH && i + 1 < len {
                i += 2;
                continue;
            }
            if bytes[i] == MD_BYTE_GT {
                return Some(i + 1);
            }
            if bytes[i] == MD_BYTE_LT {
                return None;
            }
            i += 1;
        }
        return None;
    }
    let mut i: usize = start;
    let mut paren_depth: usize = 0;
    while i < len {
        let b: u8 = bytes[i];
        if b == MD_BYTE_BACKSLASH && i + 1 < len {
            i += 2;
            continue;
        }
        if b == MD_BYTE_SPACE || b == MD_BYTE_TAB {
            break;
        }
        if b == MD_BYTE_LPAREN {
            paren_depth += 1;
        } else if b == MD_BYTE_RPAREN {
            if paren_depth == 0 {
                break;
            }
            paren_depth -= 1;
        }
        i += 1;
    }
    if i == start || paren_depth != 0 {
        return None;
    }
    Some(i)
}

/// Scans a double-quoted Markdown link title starting at `open_quote`.
///
/// # Arguments
///
/// - `&[u8]` - Line bytes.
/// - `usize` - Byte offset of opening `"`.
///
/// # Returns
///
/// - `Option<usize>` - Byte offset of matching closing `"`.
pub(crate) fn scan_double_quoted_title(bytes: &[u8], open_quote: usize) -> Option<usize> {
    let len: usize = bytes.len();
    let mut i: usize = open_quote + 1;
    while i < len {
        if bytes[i] == MD_BYTE_BACKSLASH && i + 1 < len {
            i += 2;
            continue;
        }
        if bytes[i] == MD_BYTE_DQUOTE {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Converts the interior of a double-quoted Markdown title to Prettier `singleQuote: true` delimiters.
///
/// Uses single quotes `'...'` whenever no `'` appears (unescaping `\"` to `"`), or parentheses `(...)` when both `'` and `\"` appear without parentheses; otherwise preserves `"..."`.
///
/// # Arguments
///
/// - `&str` - Raw inner slice between `"` delimiters.
///
/// # Returns
///
/// - `Option<(char, String, char)>` - Opening delimiter, normalized title content, and closing delimiter, or `None` to keep double quotes.
pub(crate) fn convert_double_title_to_prettier(inner: &str) -> Option<(char, String, char)> {
    let has_single: bool = inner.contains('\'');
    let has_escaped_double: bool = inner.contains('"');
    let (open_ch, close_ch): (char, char) = if !has_single {
        ('\'', '\'')
    } else if has_escaped_double && !inner.contains('(') && !inner.contains(')') {
        ('(', ')')
    } else {
        return None;
    };
    let bytes: &[u8] = inner.as_bytes();
    let len: usize = bytes.len();
    let mut out: String = String::with_capacity(len);
    let mut i: usize = 0;
    while i < len {
        if bytes[i] == MD_BYTE_BACKSLASH {
            if bytes[i + 1] == MD_BYTE_DQUOTE {
                out.push('"');
            } else {
                out.push('\\');
                let next_len: usize = if bytes[i + 1] < 0x80 {
                    1
                } else {
                    inner[(i + 1)..]
                        .chars()
                        .next()
                        .map(char::len_utf8)
                        .unwrap_or(1)
                };
                out.push_str(&inner[(i + 1)..(i + 1 + next_len)]);
                i += 1 + next_len;
                continue;
            }
            i += 2;
            continue;
        }
        let ch_len: usize = if bytes[i] < 0x80 {
            1
        } else {
            inner[i..].chars().next().map(char::len_utf8).unwrap_or(1)
        };
        out.push_str(&inner[i..(i + ch_len)]);
        i += ch_len;
    }
    Some((open_ch, out, close_ch))
}
