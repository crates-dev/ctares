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
pub(crate) fn skip_fast_json_ws(bytes: &[u8], pos: &mut usize) -> Option<bool> {
    let len: usize = bytes.len();
    let mut i: usize = *pos;
    if i < len && bytes[i] > JSON_BYTE_SPACE {
        return Some(false);
    }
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

/// Scans an escaped ASCII JSON string literal starting at `backslash_pos`, validating RFC 8259 escape sequences (`\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t`, `\uXXXX`).
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `usize` - Opening `"` byte offset of the string literal.
/// - `usize` - Byte offset of the first `\` encountered inside the string.
/// - `&mut usize` - Current byte cursor updated past the closing `"` on success.
///
/// # Returns
///
/// - `Option<(u32, u32)>` - Inclusive-start/exclusive-end byte range of the quoted string, or `None` to fall back to `tidy`.
#[inline(never)]
fn parse_fast_json_escaped_string(
    bytes: &[u8],
    start: usize,
    backslash_pos: usize,
    pos: &mut usize,
) -> Option<(u32, u32)> {
    let len: usize = bytes.len();
    let mut cur: usize = backslash_pos;
    loop {
        cur += 1;
        if cur >= len {
            return None;
        }
        match bytes[cur] {
            b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {
                cur += 1;
            }
            b'u' => {
                if cur + 4 >= len {
                    return None;
                }
                if !bytes[cur + 1].is_ascii_hexdigit()
                    || !bytes[cur + 2].is_ascii_hexdigit()
                    || !bytes[cur + 3].is_ascii_hexdigit()
                    || !bytes[cur + 4].is_ascii_hexdigit()
                {
                    return None;
                }
                cur += 5;
            }
            _ => return None,
        }
        let hit: usize = find_json_string_special_simd(bytes, cur);
        if hit >= len {
            return None;
        }
        if bytes[hit] == JSON_BYTE_QUOTE {
            *pos = hit + 1;
            return Some((start as u32, (hit + 1) as u32));
        }
        if bytes[hit] == JSON_BYTE_BACKSLASH {
            cur = hit;
            continue;
        }
        return None;
    }
}

/// Scans an ASCII JSON string literal with zero or more valid RFC 8259 backslash escapes and no unescaped control characters.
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
pub(crate) fn parse_fast_json_string(bytes: &[u8], pos: &mut usize) -> Option<(u32, u32)> {
    let len: usize = bytes.len();
    let start: usize = *pos;
    if bytes.get(start) != Some(&JSON_BYTE_QUOTE) {
        return None;
    }
    let hit: usize = find_json_string_special_simd(bytes, start + 1);
    if hit < len {
        let hit_byte: u8 = bytes[hit];
        if hit_byte == JSON_BYTE_QUOTE {
            *pos = hit + 1;
            return Some((start as u32, (hit + 1) as u32));
        }
        if hit_byte == JSON_BYTE_BACKSLASH {
            return parse_fast_json_escaped_string(bytes, start, hit, pos);
        }
    }
    None
}

/// Scans a canonical JSON primitive scalar (ASCII string with valid escapes, canonical integer or float, `true`, `false`, or `null`).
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
pub(crate) fn parse_fast_json_scalar(bytes: &[u8], pos: &mut usize) -> Option<(u32, u32)> {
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
            let leading_zero: bool = bytes[i] == JSON_BYTE_ZERO;
            if leading_zero {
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
            let mut has_frac_or_exp: bool = false;
            if i < len && bytes[i] == JSON_BYTE_DOT {
                has_frac_or_exp = true;
                i += 1;
                let frac_start: usize = i;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let frac_len: usize = i - frac_start;
                if frac_len == 0 || (frac_len > 1 && bytes[i - 1] == JSON_BYTE_ZERO) {
                    return None;
                }
            }
            if i < len && bytes[i] == JSON_BYTE_LOWER_E {
                has_frac_or_exp = true;
                i += 1;
                if i < len && bytes[i] == JSON_BYTE_MINUS {
                    i += 1;
                }
                if i >= len || !(JSON_BYTE_ZERO + 1..=JSON_BYTE_NINE).contains(&bytes[i]) {
                    return None;
                }
                i += 1;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            } else if i < len && bytes[i] == JSON_BYTE_UPPER_E {
                return None;
            }
            if negative && leading_zero && !has_frac_or_exp {
                return None;
            }
            *pos = i;
            Some((start as u32, i as u32))
        }
        _ => None,
    }
}

/// Parses a standard JSON or JSONC value into flat stack pools for zero-CST Prettier formatting.
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor.
/// - `usize` - Current container nesting depth.
/// - `bool` - When `true`, accepts trailing commas inside objects and arrays (`jsonc` dialect).
/// - `&mut FastJsonArena` - Stack-allocated flat AST arena.
///
/// # Returns
///
/// - `Option<(u16, u32, bool)>` - `(node_idx, flat_len, force_break)` or `None` to fall back to `tidy`.
pub(crate) fn parse_fast_json_value(
    bytes: &[u8],
    pos: &mut usize,
    depth: usize,
    allow_trailing_comma: bool,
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
            let scratch_base: usize = arena.scratch_entry_len;
            let mut local_count: usize = 0;
            let mut flat_len: u32 = 4;
            let mut force_break: bool = saw_nl_open;
            loop {
                if scratch_base + local_count >= JSON_FAST_MAX_ENTRIES {
                    return None;
                }
                let (k_start, k_end): (u32, u32) = parse_fast_json_string(bytes, pos)?;
                let _: bool = skip_fast_json_ws(bytes, pos)?;
                if *pos >= len || bytes[*pos] != JSON_BYTE_COLON {
                    return None;
                }
                *pos += 1;
                let _: bool = skip_fast_json_ws(bytes, pos)?;
                arena.scratch_entry_len = scratch_base + local_count;
                let (val_idx, val_flat, val_break): (u16, u32, bool) =
                    parse_fast_json_value(bytes, pos, depth + 1, allow_trailing_comma, arena)?;
                if local_count > 0 {
                    flat_len = flat_len.saturating_add(2);
                }
                flat_len = flat_len.saturating_add((k_end - k_start) + 2 + val_flat);
                force_break |= val_break;
                arena.scratch_entries[scratch_base + local_count] = (k_start, k_end, val_idx);
                local_count += 1;
                let _: bool = skip_fast_json_ws(bytes, pos)?;
                if *pos >= len {
                    return None;
                }
                if bytes[*pos] == JSON_BYTE_COMMA {
                    *pos += 1;
                    let _: bool = skip_fast_json_ws(bytes, pos)?;
                    if *pos >= len {
                        return None;
                    }
                    if bytes[*pos] == JSON_BYTE_RBRACE {
                        if !allow_trailing_comma {
                            return None;
                        }
                        *pos += 1;
                        break;
                    }
                    continue;
                }
                if bytes[*pos] == JSON_BYTE_RBRACE {
                    *pos += 1;
                    break;
                }
                return None;
            }
            arena.scratch_entry_len = scratch_base;
            if arena.node_len >= JSON_FAST_MAX_NODES {
                return None;
            }
            let first_entry: usize = arena.entry_len;
            // SAFETY: Each entry owns a unique child node, so `entry_len + local_count <= node_len < JSON_FAST_MAX_NODES == JSON_FAST_MAX_ENTRIES`.
            unsafe {
                copy_nonoverlapping(
                    arena.scratch_entries.as_ptr().add(scratch_base),
                    arena.entries.as_mut_ptr().add(first_entry),
                    local_count,
                );
            }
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
                arena.nodes[idx] = FastJsonNode::Array(0, 0, 2, 0);
                arena.node_len = idx + 1;
                return Some((idx as u16, 2, false));
            }
            let scratch_base: usize = arena.scratch_item_len;
            let mut local_count: usize = 0;
            let mut flat_len: u32 = 2;
            let mut force_break: bool = false;
            let mut all_multi_obj: bool = true;
            let mut all_multi_arr: bool = true;
            let mut all_numbers: bool = true;
            loop {
                if scratch_base + local_count >= JSON_FAST_MAX_ITEMS {
                    return None;
                }
                arena.scratch_item_len = scratch_base + local_count;
                let (val_idx, val_flat, val_break): (u16, u32, bool) =
                    parse_fast_json_value(bytes, pos, depth + 1, allow_trailing_comma, arena)?;
                let (span_s, span_e): (u32, u32) = match arena.nodes[val_idx as usize] {
                    FastJsonNode::Scalar(s, e, is_num) => {
                        all_multi_obj = false;
                        all_multi_arr = false;
                        all_numbers &= is_num;
                        (s, e)
                    }
                    FastJsonNode::Object(_, c, _, _) => {
                        all_multi_obj &= c > 1;
                        all_multi_arr = false;
                        all_numbers = false;
                        (0, 0)
                    }
                    FastJsonNode::Array(_, c, _, _) => {
                        all_multi_obj = false;
                        all_multi_arr &= c > 1;
                        all_numbers = false;
                        (0, 0)
                    }
                };
                if local_count > 0 {
                    flat_len = flat_len.saturating_add(2);
                }
                flat_len = flat_len.saturating_add(val_flat);
                force_break |= val_break;
                arena.scratch_items[scratch_base + local_count] = (val_idx, span_s, span_e);
                local_count += 1;
                let _: bool = skip_fast_json_ws(bytes, pos)?;
                if *pos >= len {
                    return None;
                }
                if bytes[*pos] == JSON_BYTE_COMMA {
                    *pos += 1;
                    let _: bool = skip_fast_json_ws(bytes, pos)?;
                    if *pos >= len {
                        return None;
                    }
                    if bytes[*pos] == JSON_BYTE_RBRACKET {
                        if !allow_trailing_comma {
                            return None;
                        }
                        *pos += 1;
                        break;
                    }
                    continue;
                }
                if bytes[*pos] == JSON_BYTE_RBRACKET {
                    *pos += 1;
                    break;
                }
                return None;
            }
            arena.scratch_item_len = scratch_base;
            if arena.node_len >= JSON_FAST_MAX_NODES {
                return None;
            }
            if local_count > 1 && (all_multi_obj || all_multi_arr) {
                force_break = true;
            }
            let first_item: usize = arena.item_len;
            // SAFETY: Each item owns a unique child node, so `item_len + local_count <= node_len < JSON_FAST_MAX_NODES == JSON_FAST_MAX_ITEMS`.
            unsafe {
                copy_nonoverlapping(
                    arena.scratch_items.as_ptr().add(scratch_base),
                    arena.items.as_mut_ptr().add(first_item),
                    local_count,
                );
            }
            arena.item_len = first_item + local_count;
            let flags: u8 = u8::from(force_break) | (u8::from(all_numbers) << 1);
            let idx: usize = arena.node_len;
            arena.nodes[idx] =
                FastJsonNode::Array(first_item as u16, local_count as u16, flat_len, flags);
            arena.node_len = idx + 1;
            Some((idx as u16, flat_len, force_break))
        }
        _ => {
            let first_byte: u8 = bytes[*pos];
            let is_num: bool = first_byte == JSON_BYTE_MINUS || first_byte.is_ascii_digit();
            let (s, e): (u32, u32) = parse_fast_json_scalar(bytes, pos)?;
            let idx: usize = arena.node_len;
            arena.nodes[idx] = FastJsonNode::Scalar(s, e, is_num);
            arena.node_len = idx + 1;
            Some((idx as u16, e - s, false))
        }
    }
}

/// Writes a parsed fast-path JSON node into `out` matching Prettier 3.7.4 (`json`, `json-stringify`, or `jsonc` dialect).
///
/// # Arguments
///
/// - `&str` - Original JSON source text.
/// - `u16` - Node index in `arena.nodes`.
/// - `(usize, usize, usize)` - Layout tuple `(indent, col, avail_width)`.
/// - `bool` - When `true`, expands every non-empty object and array (`json-stringify` dialect).
/// - `bool` - When `true`, emits trailing commas on expanded objects and arrays (`jsonc` dialect).
/// - `&FastJsonArena` - Stack-allocated flat AST arena.
/// - `&mut String` - Destination formatted buffer.
pub(crate) fn write_fast_json_node(
    input: &str,
    node_idx: u16,
    layout: (usize, usize, usize),
    always_expand: bool,
    trailing_comma: bool,
    arena: &FastJsonArena,
    out: &mut String,
) {
    let (indent, col, avail_width): (usize, usize, usize) = layout;
    match arena.nodes[node_idx as usize] {
        FastJsonNode::Scalar(s, e, _) => out.push_str(&input[(s as usize)..(e as usize)]),
        FastJsonNode::Array(first, count, flat_len, flags) => {
            if count == 0 {
                out.push_str(JSON_EMPTY_ARRAY);
                return;
            }
            let force_break: bool = (flags & 1) != 0;
            let all_numbers: bool = (flags & 2) != 0;
            let slice: &[(u16, u32, u32)] =
                &arena.items[(first as usize)..(first as usize + count as usize)];
            if !always_expand && !force_break && col + (flat_len as usize) <= avail_width {
                out.push('[');
                for (i, &(child_idx, _, _)) in slice.iter().enumerate() {
                    if i > 0 {
                        out.push_str(JSON_COMMA_SPACE);
                    }
                    write_fast_json_node(
                        input,
                        child_idx,
                        (indent, col, usize::MAX),
                        false,
                        trailing_comma,
                        arena,
                        out,
                    );
                }
                out.push(']');
                return;
            }
            let child_indent: usize = indent + PRETTIER_TAB_WIDTH;
            out.push_str(JSON_EXPANDED_ARR_OPEN);
            let last_idx: usize = slice.len() - 1;
            if !always_expand && all_numbers {
                push_spaces(out, child_indent);
                let mut line_col: usize = child_indent;
                for (i, &(_, s, e)) in slice.iter().enumerate() {
                    let token: &str = &input[(s as usize)..(e as usize)];
                    let emit_comma: bool = i < last_idx || trailing_comma;
                    let needed: usize = token.len() + usize::from(emit_comma);
                    if i > 0 {
                        if line_col + 1 + needed <= PRETTIER_PRINT_WIDTH {
                            out.push(' ');
                            line_col += 1;
                        } else {
                            out.push(TEXT_LF);
                            push_spaces(out, child_indent);
                            line_col = child_indent;
                        }
                    }
                    out.push_str(token);
                    if emit_comma {
                        out.push(',');
                    }
                    line_col += needed;
                }
                out.push(TEXT_LF);
                push_spaces(out, indent);
                out.push(']');
                return;
            }
            for (i, &(child_idx, _, _)) in slice.iter().enumerate() {
                push_spaces(out, child_indent);
                let emit_comma: bool = i < last_idx || trailing_comma;
                let child_avail: usize = PRETTIER_PRINT_WIDTH - usize::from(emit_comma);
                write_fast_json_node(
                    input,
                    child_idx,
                    (child_indent, child_indent, child_avail),
                    always_expand,
                    trailing_comma,
                    arena,
                    out,
                );
                if emit_comma {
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
            if !always_expand && !force_break && col + (flat_len as usize) <= avail_width {
                out.push_str(JSON_INLINE_OBJ_OPEN);
                for (i, &(ks, ke, val_idx)) in slice.iter().enumerate() {
                    if i > 0 {
                        out.push_str(JSON_COMMA_SPACE);
                    }
                    out.push_str(&input[(ks as usize)..(ke as usize)]);
                    out.push_str(JSON_COLON_SPACE);
                    write_fast_json_node(
                        input,
                        val_idx,
                        (indent, col, usize::MAX),
                        false,
                        trailing_comma,
                        arena,
                        out,
                    );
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
                let emit_comma: bool = i < last_idx || trailing_comma;
                let child_avail: usize = PRETTIER_PRINT_WIDTH - usize::from(emit_comma);
                write_fast_json_node(
                    input,
                    val_idx,
                    (child_indent, child_col, child_avail),
                    always_expand,
                    trailing_comma,
                    arena,
                    out,
                );
                if emit_comma {
                    out.push(',');
                }
                out.push(TEXT_LF);
            }
            push_spaces(out, indent);
            out.push('}');
        }
    }
}

/// Matches a 2-byte literal sequence at `*pos` and advances `*pos` by 2 on match.
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor.
/// - `[u8; 2]` - Required 2-byte sequence.
///
/// # Returns
///
/// - `bool` - `true` when both bytes matched and `*pos` advanced.
#[cfg_attr(not(debug_assertions), inline(always))]
fn match_json_pair(bytes: &[u8], pos: &mut usize, expected: [u8; 2]) -> bool {
    let start: usize = *pos;
    if start + 2 <= bytes.len()
        && unsafe { *bytes.get_unchecked(start) == expected[0] }
        && unsafe { *bytes.get_unchecked(start + 1) == expected[1] }
    {
        *pos = start + 2;
        return true;
    }
    false
}

/// Matches exactly `count` consecutive ASCII spaces at `*pos`, advancing `*pos` on match.
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor.
/// - `usize` - Required space count.
///
/// # Returns
///
/// - `bool` - `true` when `count` spaces were matched and consumed.
#[cfg_attr(not(debug_assertions), inline(always))]
fn match_json_spaces(bytes: &[u8], pos: &mut usize, count: usize) -> bool {
    let start: usize = *pos;
    let end: usize = start + count;
    if end > bytes.len() {
        return false;
    }
    let ptr: *const u8 = unsafe { bytes.as_ptr().add(start) };
    let mut i: usize = 0;
    while i + 8 <= count {
        // SAFETY: `start + i + 8 <= end <= bytes.len()`.
        let word: u64 = unsafe { ptr.add(i).cast::<u64>().read_unaligned() };
        if word != 0x2020_2020_2020_2020u64 {
            return false;
        }
        i += 8;
    }
    while i + 2 <= count {
        // SAFETY: `start + i + 2 <= end <= bytes.len()`.
        let pair: u16 = unsafe { ptr.add(i).cast::<u16>().read_unaligned() };
        if pair != 0x2020u16 {
            return false;
        }
        i += 2;
    }
    *pos = end;
    true
}

/// Checks whether a validated child layout matches Prettier 3.7.4 wrapping rules at `(col, avail_width)`.
///
/// # Arguments
///
/// - `u8` - Child layout tag (`0` = scalar/empty, `1` = inline non-empty container, `2` = expanded container).
/// - `u32` - Single-line flat width of the child.
/// - `bool` - Whether the child forces multi-line expansion.
/// - `usize` - Starting column of the child.
/// - `usize` - Available print width on the current line.
/// - `bool` - Whether `json-stringify` forced expansion is active.
///
/// # Returns
///
/// - `bool` - `true` when the child's existing inline/expanded form is canonical.
#[inline]
fn check_canonical_json_layout(
    layout_tag: u8,
    flat_len: u32,
    force_break: bool,
    col: usize,
    avail_width: usize,
    always_expand: bool,
) -> bool {
    if layout_tag == 0 {
        return true;
    }
    let forced: bool = always_expand || force_break;
    let should_expand: bool = forced || col + (flat_len as usize) > avail_width;
    (layout_tag == 2) == should_expand
}

/// Matches the delimiter following one expanded object entry or array item (`",\n"` for non-last, `"\n"` for last).
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor.
///
/// # Returns
///
/// - `Option<bool>` - `Some(true)` for non-last (`",\n"`), `Some(false)` for last (`"\n"`), or `None` on mismatch.
#[inline]
fn match_json_expanded_sep(bytes: &[u8], pos: &mut usize) -> Option<bool> {
    if match_json_pair(bytes, pos, [JSON_BYTE_COMMA, JSON_BYTE_LF]) {
        return Some(true);
    }
    if bytes.get(*pos) == Some(&JSON_BYTE_LF) {
        *pos += 1;
        return Some(false);
    }
    None
}

/// Validates in place that a JSON or JSONC value at `*pos` is already formatted identically to Prettier 3.7.4.
///
/// # Arguments
///
/// - `&[u8]` - JSON input bytes.
/// - `&mut usize` - Current byte cursor.
/// - `usize` - Current indentation column in spaces.
/// - `bool` - When `true`, enforces `json-stringify` forced expansion.
/// - `bool` - When `true`, enforces `jsonc` trailing commas on expanded containers.
/// - `usize` - Current container nesting depth.
///
/// # Returns
///
/// - `Option<(u32, bool, u8, u8)>` - `(flat_len, force_break, layout_tag, shape_tag)` where `layout_tag` is `0` (scalar/empty), `1` (inline), or `2` (expanded), and `shape_tag` is `0` (other), `1` (multi-key object), `2` (multi-item array), or `3` (number scalar).
fn validate_canonical_json_value(
    bytes: &[u8],
    pos: &mut usize,
    indent: usize,
    always_expand: bool,
    trailing_comma: bool,
    depth: usize,
) -> Option<(u32, bool, u8, u8)> {
    let &first_byte: &u8 = bytes.get(*pos)?;
    match first_byte {
        JSON_BYTE_LBRACE => {
            if depth >= JSON_FAST_MAX_DEPTH {
                return None;
            }
            let &next: &u8 = bytes.get(*pos + 1)?;
            if next == JSON_BYTE_RBRACE {
                *pos += 2;
                return Some((2, false, 0, 0));
            }
            if !always_expand && next == JSON_BYTE_SPACE {
                *pos += 2;
                let mut count: usize = 0;
                let mut flat_len: u32 = 4;
                loop {
                    let (ks, ke): (u32, u32) = parse_fast_json_string(bytes, pos)?;
                    if !match_json_pair(bytes, pos, [JSON_BYTE_COLON, JSON_BYTE_SPACE]) {
                        return None;
                    }
                    let (vf, _, vlay, _): (u32, bool, u8, u8) = validate_canonical_json_value(
                        bytes,
                        pos,
                        indent,
                        false,
                        trailing_comma,
                        depth + 1,
                    )?;
                    if vlay == 2 {
                        return None;
                    }
                    if count > 0 {
                        flat_len = flat_len.saturating_add(2);
                    }
                    flat_len = flat_len.saturating_add((ke - ks) + 2 + vf);
                    count += 1;
                    if match_json_pair(bytes, pos, [JSON_BYTE_COMMA, JSON_BYTE_SPACE]) {
                        continue;
                    }
                    if match_json_pair(bytes, pos, [JSON_BYTE_SPACE, JSON_BYTE_RBRACE]) {
                        break;
                    }
                    return None;
                }
                return Some((flat_len, false, 1, u8::from(count > 1)));
            }
            if next != JSON_BYTE_LF {
                return None;
            }
            *pos += 2;
            let child_indent: usize = indent + PRETTIER_TAB_WIDTH;
            let mut count: usize = 0;
            let mut flat_len: u32 = 4;
            loop {
                if !match_json_spaces(bytes, pos, child_indent) {
                    return None;
                }
                let (ks, ke): (u32, u32) = parse_fast_json_string(bytes, pos)?;
                if !match_json_pair(bytes, pos, [JSON_BYTE_COLON, JSON_BYTE_SPACE]) {
                    return None;
                }
                let child_col: usize = child_indent + ((ke - ks) as usize) + 2;
                let (vf, vb, vlay, _): (u32, bool, u8, u8) = validate_canonical_json_value(
                    bytes,
                    pos,
                    child_indent,
                    always_expand,
                    trailing_comma,
                    depth + 1,
                )?;
                if count > 0 {
                    flat_len = flat_len.saturating_add(2);
                }
                flat_len = flat_len.saturating_add((ke - ks) + 2 + vf);
                count += 1;
                if trailing_comma {
                    if !match_json_pair(bytes, pos, [JSON_BYTE_COMMA, JSON_BYTE_LF]) {
                        return None;
                    }
                    if !check_canonical_json_layout(
                        vlay,
                        vf,
                        vb,
                        child_col,
                        PRETTIER_PRINT_WIDTH - 1,
                        always_expand,
                    ) {
                        return None;
                    }
                    if bytes.get(*pos + indent) == Some(&JSON_BYTE_RBRACE) {
                        break;
                    }
                } else {
                    let is_non_last: bool = match_json_expanded_sep(bytes, pos)?;
                    let child_avail: usize = PRETTIER_PRINT_WIDTH - usize::from(is_non_last);
                    if !check_canonical_json_layout(
                        vlay,
                        vf,
                        vb,
                        child_col,
                        child_avail,
                        always_expand,
                    ) {
                        return None;
                    }
                    if !is_non_last {
                        break;
                    }
                }
            }
            if !match_json_spaces(bytes, pos, indent) || bytes.get(*pos) != Some(&JSON_BYTE_RBRACE)
            {
                return None;
            }
            *pos += 1;
            Some((flat_len, true, 2, u8::from(count > 1)))
        }
        JSON_BYTE_LBRACKET => {
            if depth >= JSON_FAST_MAX_DEPTH {
                return None;
            }
            let &next: &u8 = bytes.get(*pos + 1)?;
            if next == JSON_BYTE_RBRACKET {
                *pos += 2;
                return Some((2, false, 0, 0));
            }
            if !always_expand && next != JSON_BYTE_LF {
                *pos += 1;
                let mut count: usize = 0;
                let mut flat_len: u32 = 2;
                let mut all_multi_obj: bool = true;
                let mut all_multi_arr: bool = true;
                loop {
                    let (vf, _, vlay, vshape): (u32, bool, u8, u8) = validate_canonical_json_value(
                        bytes,
                        pos,
                        indent,
                        false,
                        trailing_comma,
                        depth + 1,
                    )?;
                    if vlay == 2 {
                        return None;
                    }
                    all_multi_obj &= vshape == 1;
                    all_multi_arr &= vshape == 2;
                    if count > 0 {
                        flat_len = flat_len.saturating_add(2);
                    }
                    flat_len = flat_len.saturating_add(vf);
                    count += 1;
                    if match_json_pair(bytes, pos, [JSON_BYTE_COMMA, JSON_BYTE_SPACE]) {
                        continue;
                    }
                    if bytes.get(*pos) == Some(&JSON_BYTE_RBRACKET) {
                        *pos += 1;
                        break;
                    }
                    return None;
                }
                if count > 1 && (all_multi_obj || all_multi_arr) {
                    return None;
                }
                return Some((flat_len, false, 1, if count > 1 { 2 } else { 0 }));
            }
            if next != JSON_BYTE_LF {
                return None;
            }
            *pos += 2;
            let child_indent: usize = indent + PRETTIER_TAB_WIDTH;
            let mut count: usize = 0;
            let mut flat_len: u32 = 2;
            let mut force_break: bool = false;
            let mut all_multi_obj: bool = true;
            let mut all_multi_arr: bool = true;
            let mut all_numbers: bool = true;
            loop {
                if !match_json_spaces(bytes, pos, child_indent) {
                    return None;
                }
                let (vf, vb, vlay, vshape): (u32, bool, u8, u8) = validate_canonical_json_value(
                    bytes,
                    pos,
                    child_indent,
                    always_expand,
                    trailing_comma,
                    depth + 1,
                )?;
                all_multi_obj &= vshape == 1;
                all_multi_arr &= vshape == 2;
                all_numbers &= vshape == 3;
                force_break |= vb;
                if count > 0 {
                    flat_len = flat_len.saturating_add(2);
                }
                flat_len = flat_len.saturating_add(vf);
                count += 1;
                if trailing_comma {
                    if !match_json_pair(bytes, pos, [JSON_BYTE_COMMA, JSON_BYTE_LF]) {
                        return None;
                    }
                    if !check_canonical_json_layout(
                        vlay,
                        vf,
                        vb,
                        child_indent,
                        PRETTIER_PRINT_WIDTH - 1,
                        always_expand,
                    ) {
                        return None;
                    }
                    if bytes.get(*pos + indent) == Some(&JSON_BYTE_RBRACKET) {
                        break;
                    }
                } else {
                    let is_non_last: bool = match_json_expanded_sep(bytes, pos)?;
                    let child_avail: usize = PRETTIER_PRINT_WIDTH - usize::from(is_non_last);
                    if !check_canonical_json_layout(
                        vlay,
                        vf,
                        vb,
                        child_indent,
                        child_avail,
                        always_expand,
                    ) {
                        return None;
                    }
                    if !is_non_last {
                        break;
                    }
                }
            }
            if !always_expand && all_numbers {
                return None;
            }
            if !match_json_spaces(bytes, pos, indent)
                || bytes.get(*pos) != Some(&JSON_BYTE_RBRACKET)
            {
                return None;
            }
            *pos += 1;
            if count > 1 && (all_multi_obj || all_multi_arr) {
                force_break = true;
            }
            Some((flat_len, force_break, 2, if count > 1 { 2 } else { 0 }))
        }
        _ => {
            let is_num: bool = first_byte == JSON_BYTE_MINUS || first_byte.is_ascii_digit();
            let (s, e): (u32, u32) = parse_fast_json_scalar(bytes, pos)?;
            Some((e - s, false, 0, if is_num { 3 } else { 0 }))
        }
    }
}

/// Returns `true` when `bytes` is already formatted identically to Prettier 3.7.4 (`json`, `json-stringify`, or `jsonc`).
///
/// # Arguments
///
/// - `&[u8]` - Raw JSON bytes.
/// - `bool` - When `true`, enforces `json-stringify` forced expansion.
/// - `bool` - When `true`, enforces `jsonc` trailing commas on expanded containers.
///
/// # Returns
///
/// - `bool` - `true` when `input` can be returned directly without arena construction or re-emission.
#[inline(never)]
fn is_canonical_json_fast(bytes: &[u8], always_expand: bool, trailing_comma: bool) -> bool {
    let len: usize = bytes.len();
    let mut pos: usize = 0;
    let Some((flat_len, force_break, layout_tag, _)) =
        validate_canonical_json_value(bytes, &mut pos, 0, always_expand, trailing_comma, 0)
    else {
        return false;
    };
    pos + 1 == len
        && check_canonical_json_layout(
            layout_tag,
            flat_len,
            force_break,
            0,
            PRETTIER_PRINT_WIDTH,
            always_expand,
        )
}

/// Attempts zero-CST Prettier 3.7.4 formatting for clean ASCII JSON or comment-free JSONC, returning `Cow::Borrowed` with zero allocation when already canonical.
///
/// # Arguments
///
/// - `&'a str` - Raw JSON or JSONC source text.
/// - `bool` - When `true`, always expands non-empty containers (`json-stringify` dialect).
/// - `bool` - When `true`, accepts and emits trailing commas on expanded containers (`jsonc` dialect).
///
/// # Returns
///
/// - `Option<Cow<'a, str>>` - Borrowed or newly formatted output on fast-path hit, or `None` to fall back to `tidy::json::format`.
pub(crate) fn try_format_json_fast_cow<'a>(
    input: &'a str,
    always_expand: bool,
    trailing_comma: bool,
) -> Option<Cow<'a, str>> {
    let bytes: &[u8] = input.as_bytes();
    if bytes.is_empty() || bytes.len() > JSON_FAST_MAX_BYTES {
        return None;
    }
    if bytes.len() >= 2
        && bytes[bytes.len() - 1] == JSON_BYTE_LF
        && is_canonical_json_fast(bytes, always_expand, trailing_comma)
    {
        return Some(Cow::Borrowed(input));
    }
    let mut pos: usize = 0;
    let _: bool = skip_fast_json_ws(bytes, &mut pos)?;
    FAST_JSON_ARENA.with(|cell: &RefCell<FastJsonArena>| {
        let mut arena: RefMut<'_, FastJsonArena> = cell.borrow_mut();
        arena.node_len = 0;
        arena.entry_len = 0;
        arena.item_len = 0;
        arena.scratch_entry_len = 0;
        arena.scratch_item_len = 0;
        let (root_idx, _, _): (u16, u32, bool) =
            parse_fast_json_value(bytes, &mut pos, 0, trailing_comma, &mut arena)?;
        let _: bool = skip_fast_json_ws(bytes, &mut pos)?;
        if pos != bytes.len() {
            return None;
        }
        let mut out: String = String::with_capacity(input.len() + (input.len() >> 1) + 32);
        write_fast_json_node(
            input,
            root_idx,
            (0, 0, PRETTIER_PRINT_WIDTH),
            always_expand,
            trailing_comma,
            &arena,
            &mut out,
        );
        out.push(TEXT_LF);
        Some(Cow::Owned(out))
    })
}

/// Attempts zero-CST Prettier 3.7.4 formatting for clean standard ASCII JSON or comment-free JSONC.
///
/// # Arguments
///
/// - `&str` - Raw JSON or JSONC source text.
/// - `bool` - When `true`, always expands non-empty containers (`json-stringify` dialect).
/// - `bool` - When `true`, accepts and emits trailing commas on expanded containers (`jsonc` dialect).
///
/// # Returns
///
/// - `Option<String>` - Formatted output on fast-path hit, or `None` to fall back to `tidy::json::format`.
#[inline]
pub(crate) fn try_format_json_fast(
    input: &str,
    always_expand: bool,
    trailing_comma: bool,
) -> Option<String> {
    try_format_json_fast_cow(input, always_expand, trailing_comma).map(Cow::into_owned)
}
