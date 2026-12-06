use super::*;

/// Skips ASCII JSON whitespace, rejecting blank lines (`>= 2` line breaks) so Prettier blank-line preservation falls back to `tidy`.
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor.
///
/// # Returns
///
/// - `Option<bool>` - `Some(saw_newline)` when no blank line occurred, or `None` to fall back to `tidy`.
#[cfg_attr(not(debug_assertions), inline(always))]
fn skip_fast_json_ws(bytes: &[u8], pos: &mut usize) -> Option<bool> {
    let len: usize = bytes.len();
    let mut i: usize = *pos;
    let mut newlines: usize = 0;
    while i < len {
        match bytes[i] {
            JSON_BYTE_SPACE | JSON_BYTE_TAB => i += 1,
            JSON_BYTE_LF => {
                newlines += 1;
                if newlines >= 2 {
                    return None;
                }
                i += 1;
            }
            JSON_BYTE_CR => {
                newlines += 1;
                if newlines >= 2 {
                    return None;
                }
                i += if i + 1 < len && bytes[i + 1] == JSON_BYTE_LF {
                    2
                } else {
                    1
                };
            }
            _ => break,
        }
    }
    *pos = i;
    Some(newlines > 0)
}

/// Scans a plain ASCII JSON string literal with no backslash escapes or control characters.
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor positioned at opening `"`.
///
/// # Returns
///
/// - `Option<(u32, u32)>` - Inclusive-start/exclusive-end byte range of the quoted string.
#[cfg_attr(not(debug_assertions), inline(always))]
fn parse_fast_json_string(bytes: &[u8], pos: &mut usize) -> Option<(u32, u32)> {
    let len: usize = bytes.len();
    let start: usize = *pos;
    if bytes.get(start) != Some(&JSON_BYTE_QUOTE) {
        return None;
    }
    let mut i: usize = start + 1;
    while i < len {
        let b: u8 = bytes[i];
        if b == JSON_BYTE_QUOTE {
            *pos = i + 1;
            return Some((start as u32, (i + 1) as u32));
        }
        if b < JSON_BYTE_SPACE || b == JSON_BYTE_BACKSLASH || b >= JSON_BYTE_DEL {
            return None;
        }
        i += 1;
    }
    None
}

/// Scans a canonical JSON primitive scalar (plain ASCII string, canonical integer, `true`, `false`, or `null`).
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor.
///
/// # Returns
///
/// - `Option<(u32, u32)>` - Byte range of the scalar token or `None` to fall back to `tidy`.
#[inline]
fn parse_fast_json_scalar(bytes: &[u8], pos: &mut usize) -> Option<(u32, u32)> {
    let len: usize = bytes.len();
    let start: usize = *pos;
    match bytes[start] {
        JSON_BYTE_QUOTE => parse_fast_json_string(bytes, pos),
        JSON_BYTE_LOWER_T => {
            if bytes[start..].starts_with(JSON_BYTES_TRUE) {
                *pos = start + JSON_BYTES_TRUE.len();
                Some((start as u32, *pos as u32))
            } else {
                None
            }
        }
        JSON_BYTE_LOWER_F => {
            if bytes[start..].starts_with(JSON_BYTES_FALSE) {
                *pos = start + JSON_BYTES_FALSE.len();
                Some((start as u32, *pos as u32))
            } else {
                None
            }
        }
        JSON_BYTE_LOWER_N => {
            if bytes[start..].starts_with(JSON_BYTES_NULL) {
                *pos = start + JSON_BYTES_NULL.len();
                Some((start as u32, *pos as u32))
            } else {
                None
            }
        }
        JSON_BYTE_MINUS | JSON_BYTE_ZERO..=JSON_BYTE_NINE => {
            let mut i: usize = start;
            let negative: bool = bytes[i] == JSON_BYTE_MINUS;
            if negative {
                i += 1;
                if i >= len {
                    return None;
                }
            }
            if bytes[i] == JSON_BYTE_ZERO {
                if negative {
                    return None;
                }
                i += 1;
                if i < len && bytes[i].is_ascii_digit() {
                    return None;
                }
            } else if (JSON_BYTE_ZERO + 1..=JSON_BYTE_NINE).contains(&bytes[i]) {
                i += 1;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            } else {
                return None;
            }
            if i < len
                && (bytes[i] == JSON_BYTE_DOT
                    || bytes[i] == JSON_BYTE_LOWER_E
                    || bytes[i] == JSON_BYTE_UPPER_E)
            {
                return None;
            }
            *pos = i;
            Some((start as u32, i as u32))
        }
        _ => None,
    }
}

/// Parses a standard JSON value into flat stack pools for zero-CST Prettier formatting.
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor.
/// - `usize` - Current container nesting depth.
/// - `&mut FastJsonArena` - Stack-allocated flat AST arena.
///
/// # Returns
///
/// - `Option<(u16, u32, bool)>` - `(node_idx, flat_len, force_break)` or `None` to fall back to `tidy`.
fn parse_fast_json_value(
    bytes: &[u8],
    pos: &mut usize,
    depth: usize,
    arena: &mut FastJsonArena,
) -> Option<(u16, u32, bool)> {
    let len: usize = bytes.len();
    if *pos >= len || arena.node_len >= JSON_FAST_MAX_NODES {
        return None;
    }
    match bytes[*pos] {
        JSON_BYTE_LBRACE => {
            if depth >= JSON_FAST_MAX_DEPTH {
                return None;
            }
            *pos += 1;
            let saw_nl_open: bool = skip_fast_json_ws(bytes, pos)?;
            if *pos >= len {
                return None;
            }
            if bytes[*pos] == JSON_BYTE_RBRACE {
                if saw_nl_open {
                    return None;
                }
                *pos += 1;
                let idx: usize = arena.node_len;
                arena.nodes[idx] = FastJsonNode::Object(0, 0, 2, false);
                arena.node_len = idx + 1;
                return Some((idx as u16, 2, false));
            }
            let mut local_entries: [(u32, u32, u16); JSON_FAST_MAX_ENTRIES] =
                [(0, 0, 0); JSON_FAST_MAX_ENTRIES];
            let mut local_count: usize = 0;
            let mut flat_len: u32 = 4;
            let mut force_break: bool = saw_nl_open;
            loop {
                if local_count >= JSON_FAST_MAX_ENTRIES {
                    return None;
                }
                let (k_start, k_end): (u32, u32) = parse_fast_json_string(bytes, pos)?;
                let _: bool = skip_fast_json_ws(bytes, pos)?;
                if *pos >= len || bytes[*pos] != JSON_BYTE_COLON {
                    return None;
                }
                *pos += 1;
                let _: bool = skip_fast_json_ws(bytes, pos)?;
                let (val_idx, val_flat, val_break): (u16, u32, bool) =
                    parse_fast_json_value(bytes, pos, depth + 1, arena)?;
                if local_count > 0 {
                    flat_len = flat_len.saturating_add(2);
                }
                flat_len = flat_len.saturating_add((k_end - k_start) + 2 + val_flat);
                force_break |= val_break;
                local_entries[local_count] = (k_start, k_end, val_idx);
                local_count += 1;
                let _: bool = skip_fast_json_ws(bytes, pos)?;
                if *pos >= len {
                    return None;
                }
                if bytes[*pos] == JSON_BYTE_COMMA {
                    *pos += 1;
                    let _: bool = skip_fast_json_ws(bytes, pos)?;
                    if *pos >= len || bytes[*pos] == JSON_BYTE_RBRACE {
                        return None;
                    }
                    continue;
                }
                if bytes[*pos] == JSON_BYTE_RBRACE {
                    *pos += 1;
                    break;
                }
                return None;
            }
            if arena.node_len >= JSON_FAST_MAX_NODES {
                return None;
            }
            let first_entry: usize = arena.entry_len;
            arena.entries[first_entry..(first_entry + local_count)]
                .copy_from_slice(&local_entries[..local_count]);
            arena.entry_len = first_entry + local_count;
            let idx: usize = arena.node_len;
            arena.nodes[idx] = FastJsonNode::Object(
                first_entry as u16,
                local_count as u16,
                flat_len,
                force_break,
            );
            arena.node_len = idx + 1;
            Some((idx as u16, flat_len, force_break))
        }
        JSON_BYTE_LBRACKET => {
            if depth >= JSON_FAST_MAX_DEPTH {
                return None;
            }
            *pos += 1;
            let saw_nl_open: bool = skip_fast_json_ws(bytes, pos)?;
            if *pos >= len {
                return None;
            }
            if bytes[*pos] == JSON_BYTE_RBRACKET {
                if saw_nl_open {
                    return None;
                }
                *pos += 1;
                let idx: usize = arena.node_len;
                arena.nodes[idx] = FastJsonNode::Array(0, 0, 2);
                arena.node_len = idx + 1;
                return Some((idx as u16, 2, false));
            }
            let first_item: usize = arena.item_len;
            let mut count: usize = 0;
            let mut flat_len: u32 = 2;
            loop {
                if arena.item_len >= JSON_FAST_MAX_ITEMS {
                    return None;
                }
                let (s, e): (u32, u32) = parse_fast_json_scalar(bytes, pos)?;
                if count > 0 {
                    flat_len = flat_len.saturating_add(2);
                }
                flat_len = flat_len.saturating_add(e - s);
                arena.items[arena.item_len] = (s, e);
                arena.item_len += 1;
                count += 1;
                let _: bool = skip_fast_json_ws(bytes, pos)?;
                if *pos >= len {
                    return None;
                }
                if bytes[*pos] == JSON_BYTE_COMMA {
                    *pos += 1;
                    let _: bool = skip_fast_json_ws(bytes, pos)?;
                    if *pos >= len || bytes[*pos] == JSON_BYTE_RBRACKET {
                        return None;
                    }
                    continue;
                }
                if bytes[*pos] == JSON_BYTE_RBRACKET {
                    *pos += 1;
                    break;
                }
                return None;
            }
            let idx: usize = arena.node_len;
            arena.nodes[idx] = FastJsonNode::Array(first_item as u16, count as u16, flat_len);
            arena.node_len = idx + 1;
            Some((idx as u16, flat_len, false))
        }
        _ => {
            let (s, e): (u32, u32) = parse_fast_json_scalar(bytes, pos)?;
            let idx: usize = arena.node_len;
            arena.nodes[idx] = FastJsonNode::Scalar(s, e);
            arena.node_len = idx + 1;
            Some((idx as u16, e - s, false))
        }
    }
}

/// Writes a parsed fast-path JSON node into `out` matching Prettier 3.7.4 (`tabWidth: 2`, `bracketSpacing: true`, `objectWrap: "preserve"`).
///
/// # Arguments
///
/// - `&str` - Original JSON source text.
/// - `u16` - Node index in `arena.nodes`.
/// - `usize` - Current indentation column width.
/// - `usize` - Current line column at the start of this value.
/// - `usize` - Effective maximum print width (`width - 1` when followed by a same-line comma).
/// - `&FastJsonArena` - Stack-allocated flat AST arena.
/// - `&mut String` - Destination formatted buffer.
fn write_fast_json_node(
    input: &str,
    node_idx: u16,
    indent: usize,
    col: usize,
    avail_width: usize,
    arena: &FastJsonArena,
    out: &mut String,
) {
    match arena.nodes[node_idx as usize] {
        FastJsonNode::Scalar(s, e) => out.push_str(&input[(s as usize)..(e as usize)]),
        FastJsonNode::Array(first, count, flat_len) => {
            if count == 0 {
                out.push_str(JSON_EMPTY_ARRAY);
                return;
            }
            let slice: &[(u32, u32)] =
                &arena.items[(first as usize)..(first as usize + count as usize)];
            if col + (flat_len as usize) <= avail_width {
                out.push('[');
                for (i, &(s, e)) in slice.iter().enumerate() {
                    if i > 0 {
                        out.push_str(JSON_COMMA_SPACE);
                    }
                    out.push_str(&input[(s as usize)..(e as usize)]);
                }
                out.push(']');
                return;
            }
            let child_indent: usize = indent + PRETTIER_TAB_WIDTH;
            out.push_str(JSON_EXPANDED_ARR_OPEN);
            let last_idx: usize = slice.len() - 1;
            for (i, &(s, e)) in slice.iter().enumerate() {
                push_spaces(out, child_indent);
                out.push_str(&input[(s as usize)..(e as usize)]);
                if i < last_idx {
                    out.push(',');
                }
                out.push(TEXT_LF);
            }
            push_spaces(out, indent);
            out.push(']');
        }
        FastJsonNode::Object(first, count, flat_len, force_break) => {
            if count == 0 {
                out.push_str(JSON_EMPTY_OBJECT);
                return;
            }
            let slice: &[(u32, u32, u16)] =
                &arena.entries[(first as usize)..(first as usize + count as usize)];
            if !force_break && col + (flat_len as usize) <= avail_width {
                out.push_str(JSON_INLINE_OBJ_OPEN);
                for (i, &(ks, ke, val_idx)) in slice.iter().enumerate() {
                    if i > 0 {
                        out.push_str(JSON_COMMA_SPACE);
                    }
                    out.push_str(&input[(ks as usize)..(ke as usize)]);
                    out.push_str(JSON_COLON_SPACE);
                    write_fast_json_node(input, val_idx, indent, col, usize::MAX, arena, out);
                }
                out.push_str(JSON_INLINE_OBJ_CLOSE);
                return;
            }
            let child_indent: usize = indent + PRETTIER_TAB_WIDTH;
            out.push_str(JSON_EXPANDED_OBJ_OPEN);
            let last_idx: usize = slice.len() - 1;
            for (i, &(ks, ke, val_idx)) in slice.iter().enumerate() {
                push_spaces(out, child_indent);
                let key_slice: &str = &input[(ks as usize)..(ke as usize)];
                out.push_str(key_slice);
                out.push_str(JSON_COLON_SPACE);
                let child_col: usize = child_indent + key_slice.len() + JSON_COLON_SPACE.len();
                let is_non_last: bool = i < last_idx;
                let child_avail: usize = PRETTIER_PRINT_WIDTH - usize::from(is_non_last);
                write_fast_json_node(
                    input,
                    val_idx,
                    child_indent,
                    child_col,
                    child_avail,
                    arena,
                    out,
                );
                if is_non_last {
                    out.push(',');
                }
                out.push(TEXT_LF);
            }
            push_spaces(out, indent);
            out.push('}');
        }
    }
}

/// Attempts zero-CST Prettier 3.7.4 formatting for clean standard ASCII JSON without comments, trailing commas, or escapes.
///
/// # Arguments
///
/// - `&str` - Raw JSON source text.
///
/// # Returns
///
/// - `Option<String>` - Formatted JSON output on fast-path hit, or `None` to fall back to `tidy::json::format`.
pub(crate) fn try_format_json_fast(input: &str) -> Option<String> {
    let bytes: &[u8] = input.as_bytes();
    if bytes.is_empty() || bytes.len() > JSON_FAST_MAX_BYTES {
        return None;
    }
    let mut pos: usize = 0;
    let _: bool = skip_fast_json_ws(bytes, &mut pos)?;
    let mut arena: FastJsonArena = FastJsonArena {
        nodes: [FastJsonNode::Scalar(0, 0); JSON_FAST_MAX_NODES],
        node_len: 0,
        entries: [(0, 0, 0); JSON_FAST_MAX_ENTRIES],
        entry_len: 0,
        items: [(0, 0); JSON_FAST_MAX_ITEMS],
        item_len: 0,
    };
    let (root_idx, _, _): (u16, u32, bool) = parse_fast_json_value(bytes, &mut pos, 0, &mut arena)?;
    let _: bool = skip_fast_json_ws(bytes, &mut pos)?;
    if pos != bytes.len() {
        return None;
    }
    let mut out: String = String::with_capacity(input.len() + (input.len() >> 1) + 32);
    write_fast_json_node(
        input,
        root_idx,
        0,
        0,
        PRETTIER_PRINT_WIDTH,
        &arena,
        &mut out,
    );
    out.push(TEXT_LF);
    Some(out)
}

/// Formats JSON (`.json`, `tsconfig.json`, `.vscode/*.json`) matching VS Code Prettier 3.7.4 `json` parser (`tabWidth: 2`, `printWidth: 80`, `objectWrap: "preserve"`, allows comments, strips trailing commas).
///
/// # Arguments
///
/// - `&str` - Raw JSON source text.
///
/// # Returns
///
/// - `Result<String, io::Error>` - Formatted JSON text, or an invalid-data I/O error on syntax failure.
#[inline]
pub fn format_json(input: &str) -> Result<String, io::Error> {
    if let Some(fast) = try_format_json_fast(input) {
        return Ok(fast);
    }
    tidy::json::format(input, &VSCODE_JSON_OPTIONS)
        .map_err(|_: tidy::Error| io::Error::new(ErrorKind::InvalidData, ERROR_JSON_PARSE_FAILED))
}

/// Formats JSON manifests (`package.json`, `package-lock.json`, `composer.json`) matching VS Code Prettier 3.7.4 `json-stringify` parser.
///
/// # Arguments
///
/// - `&str` - Raw JSON manifest text.
///
/// # Returns
///
/// - `Result<String, io::Error>` - Expanded JSON text, or an invalid-data I/O error on syntax failure.
#[inline]
pub fn format_json_stringify(input: &str) -> Result<String, io::Error> {
    tidy::json::format(input, &VSCODE_JSON_STRINGIFY_OPTIONS)
        .map_err(|_: tidy::Error| io::Error::new(ErrorKind::InvalidData, ERROR_JSON_PARSE_FAILED))
}

/// Formats JSONC (`.jsonc`, `.cjson`) matching VS Code Prettier 3.7.4 `jsonc` parser (preserving comments and `trailingComma: "all"`).
///
/// # Arguments
///
/// - `&str` - Raw JSONC source text.
///
/// # Returns
///
/// - `String` - Formatted JSONC text, or unchanged input if syntax errors occur.
#[inline]
pub fn format_jsonc(input: &str) -> String {
    tidy::json::format(input, &VSCODE_JSONC_OPTIONS)
        .unwrap_or_else(|_: tidy::Error| input.to_string())
}
