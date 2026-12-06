use super::*;

/// Computes the FNV-1a 64-bit hash continuing from an existing hash state.
///
/// # Arguments
///
/// - `u64` - Initial or intermediate FNV-1a hash state.
/// - `&[u8]` - Input byte slice to absorb.
///
/// # Returns
///
/// - `u64` - Updated FNV-1a 64-bit hash.
#[inline(always)]
pub(crate) fn hash_key_bytes_cont(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Computes the FNV-1a 64-bit hash of a key byte slice.
///
/// # Arguments
///
/// - `&[u8]` - Key bytes to hash.
///
/// # Returns
///
/// - `u64` - FNV-1a 64-bit hash.
#[inline(always)]
pub(crate) fn hash_key_bytes(bytes: &[u8]) -> u64 {
    hash_key_bytes_cont(FNV_OFFSET_BASIS, bytes)
}

/// Expands `$VAR` and `${VAR}` references directly into `cfg.arena` without intermediate allocations.
///
/// # Arguments
///
/// - `&str` - Raw or unescaped string slice to expand.
/// - `&mut EnvConfig` - Configuration arena and hash index for resolving variable references.
#[inline(always)]
fn interpolate_into_arena(raw: &str, cfg: &mut EnvConfig) {
    let bytes: &[u8] = raw.as_bytes();
    let len: usize = bytes.len();
    let mut first_dollar: usize = len;
    let mut scan: usize = 0;
    while scan < len {
        if unsafe { *bytes.get_unchecked(scan) } == BYTE_DOLLAR {
            first_dollar = scan;
            break;
        }
        scan += 1;
    }
    if first_dollar == len {
        cfg.arena.push_str(raw);
        return;
    }
    let mut lit_start: usize = 0;
    let mut i: usize = first_dollar;
    while i < len {
        if unsafe { *bytes.get_unchecked(i) } == BYTE_DOLLAR {
            if i + 1 < len && unsafe { *bytes.get_unchecked(i + 1) } == BYTE_LBRACE {
                let mut end_brace: usize = i + 2;
                let mut var_hash: u64 = FNV_OFFSET_BASIS;
                while end_brace < len {
                    let b: u8 = unsafe { *bytes.get_unchecked(end_brace) };
                    if b == BYTE_RBRACE {
                        break;
                    }
                    var_hash ^= u64::from(b);
                    var_hash = var_hash.wrapping_mul(FNV_PRIME);
                    end_brace += 1;
                }
                if end_brace < len {
                    cfg.arena
                        .push_str(unsafe { raw.get_unchecked(lit_start..i) });
                    let var_name: &str = unsafe { raw.get_unchecked(i + 2..end_brace) };
                    if let Some((vs, ve)) = cfg.lookup_value_range(var_name, var_hash) {
                        unsafe {
                            cfg.arena.as_mut_vec().extend_from_within(vs..ve);
                        }
                    }
                    i = end_brace + 1;
                    lit_start = i;
                    continue;
                }
            } else if i + 1 < len {
                let next_b: u8 = unsafe { *bytes.get_unchecked(i + 1) };
                if next_b.is_ascii_alphabetic() || next_b == BYTE_UNDERSCORE {
                    cfg.arena
                        .push_str(unsafe { raw.get_unchecked(lit_start..i) });
                    let start: usize = i + 1;
                    let mut end: usize = start + 1;
                    let mut var_hash: u64 =
                        (FNV_OFFSET_BASIS ^ u64::from(next_b)).wrapping_mul(FNV_PRIME);
                    while end < len {
                        let b: u8 = unsafe { *bytes.get_unchecked(end) };
                        if !KEY_CONT_LUT[b as usize] {
                            break;
                        }
                        var_hash ^= u64::from(b);
                        var_hash = var_hash.wrapping_mul(FNV_PRIME);
                        end += 1;
                    }
                    let var_name: &str = unsafe { raw.get_unchecked(start..end) };
                    if let Some((vs, ve)) = cfg.lookup_value_range(var_name, var_hash) {
                        unsafe {
                            cfg.arena.as_mut_vec().extend_from_within(vs..ve);
                        }
                    }
                    i = end;
                    lit_start = i;
                    continue;
                }
            }
        }
        i += 1;
    }
    if lit_start < len {
        cfg.arena
            .push_str(unsafe { raw.get_unchecked(lit_start..) });
    }
}

/// Parses a double-quoted value supporting `\n`, `\r`, `\t`, `\"`, `\\`, and `$VAR` interpolation directly into `cfg.arena`.
///
/// # Arguments
///
/// - `&str` - Slice starting after the opening `"`.
/// - `usize` - 1-based line number for error reporting.
/// - `&mut EnvConfig` - Target configuration arena and variable index.
///
/// # Returns
///
/// - `Result<(), EnvError>` - `Ok(())` on success or syntax error on unclosed quote.
#[inline(always)]
fn parse_double_quoted_into(
    rest: &str,
    line_no: usize,
    cfg: &mut EnvConfig,
) -> Result<(), EnvError> {
    let bytes: &[u8] = rest.as_bytes();
    let len: usize = bytes.len();
    let mut scan: usize = 0;
    let mut has_escape: bool = false;
    let mut has_dollar: bool = false;
    let mut close_idx: Option<usize> = None;
    while scan < len {
        let b: u8 = unsafe { *bytes.get_unchecked(scan) };
        if b == BYTE_DQUOTE {
            close_idx = Some(scan);
            break;
        }
        if b == BYTE_BSLASH {
            has_escape = true;
            scan += 1;
            if scan >= len {
                return Err(EnvError::InvalidSyntax {
                    line: line_no,
                    detail: ERR_UNCLOSED_QUOTE.to_owned(),
                });
            }
            let esc_b: u8 = unsafe { *bytes.get_unchecked(scan) };
            if esc_b < 128 {
                if esc_b == BYTE_DOLLAR {
                    has_dollar = true;
                }
                scan += 1;
            } else {
                let next_ch: char = rest[scan..].chars().next().unwrap_or_default();
                scan += next_ch.len_utf8();
            }
            continue;
        }
        if b == BYTE_DOLLAR {
            has_dollar = true;
        }
        scan += 1;
    }
    let Some(end) = close_idx else {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_UNCLOSED_QUOTE.to_owned(),
        });
    };
    let inner: &str = unsafe { rest.get_unchecked(..end) };
    if !has_escape {
        if has_dollar {
            interpolate_into_arena(inner, cfg);
        } else {
            cfg.arena.push_str(inner);
        }
        return Ok(());
    }
    let mut unescaped: String = String::with_capacity(end);
    let inner_bytes: &[u8] = inner.as_bytes();
    let mut lit_start: usize = 0;
    let mut i: usize = 0;
    while i < end {
        if inner_bytes[i] == BYTE_BSLASH {
            if lit_start < i {
                unescaped.push_str(&inner[lit_start..i]);
            }
            let esc_ch: char = inner[i + 1..].chars().next().unwrap_or_default();
            match esc_ch {
                'n' => unescaped.push('\n'),
                'r' => unescaped.push('\r'),
                't' => unescaped.push('\t'),
                '"' => unescaped.push('"'),
                '\\' => unescaped.push('\\'),
                '$' => {
                    unescaped.push('\\');
                    unescaped.push('$');
                }
                other => unescaped.push(other),
            }
            i += 1 + esc_ch.len_utf8();
            lit_start = i;
            continue;
        }
        i += 1;
    }
    if lit_start < end {
        unescaped.push_str(&inner[lit_start..end]);
    }
    if has_dollar {
        interpolate_into_arena(&unescaped, cfg);
    } else {
        cfg.arena.push_str(&unescaped);
    }
    Ok(())
}

/// Strips an inline `" #..."` comment and trailing ASCII whitespace from an unquoted `.env` value.
///
/// # Arguments
///
/// - `&str` - Trimmed-start unquoted value slice.
///
/// # Returns
///
/// - `&str` - Trimmed value slice before any `" #"` inline comment.
#[inline(always)]
fn strip_inline_comment_and_trim(val: &str) -> &str {
    let bytes: &[u8] = val.as_bytes();
    let len: usize = bytes.len();
    let mut end: usize = len;
    let mut i: usize = 1;
    while i < len {
        if unsafe { *bytes.get_unchecked(i) } == BYTE_HASH
            && unsafe { *bytes.get_unchecked(i - 1) } == BYTE_SPACE
        {
            end = i - 1;
            break;
        }
        i += 1;
    }
    while unsafe { *bytes.get_unchecked(end - 1) }.is_ascii_whitespace() {
        end -= 1;
    }
    if unsafe { *bytes.get_unchecked(end - 1) } >= 0x80 {
        return unsafe { val.get_unchecked(..end) }.trim_end();
    }
    unsafe { val.get_unchecked(..end) }
}

/// Parses `.env` content directly into `cfg`'s single-allocation arena and open-addressing index.
///
/// # Arguments
///
/// - `&str` - Raw `.env` text content.
/// - `&mut EnvConfig` - Destination configuration to populate or merge into.
///
/// # Returns
///
/// - `Result<(), EnvError>` - `Ok(())` on success or syntax error.
pub(crate) fn parse_dotenv_into(content: &str, cfg: &mut EnvConfig) -> Result<(), EnvError> {
    let bytes: &[u8] = content.as_bytes();
    let total_len: usize = bytes.len();
    let mut line_start: usize = 0;
    let mut line_no: usize = 0;
    while line_start < total_len {
        line_no += 1;
        let mut line_end: usize = line_start;
        while line_end < total_len && unsafe { *bytes.get_unchecked(line_end) } != BYTE_LF {
            line_end += 1;
        }
        let next_line_start: usize = line_end + 1;
        if line_end > line_start && unsafe { *bytes.get_unchecked(line_end - 1) } == BYTE_CR {
            line_end -= 1;
        }
        let mut s: usize = line_start;
        while s < line_end && unsafe { *bytes.get_unchecked(s) }.is_ascii_whitespace() {
            s += 1;
        }
        line_start = next_line_start;
        if s >= line_end || unsafe { *bytes.get_unchecked(s) } == BYTE_HASH {
            continue;
        }
        let rem_len: usize = line_end - s;
        if rem_len >= EXPORT_PREFIX.len()
            && unsafe { *bytes.get_unchecked(s) } == BYTE_LOWER_E
            && unsafe { bytes.get_unchecked(s..s + EXPORT_PREFIX.len()) }
                == EXPORT_PREFIX.as_bytes()
        {
            s += EXPORT_PREFIX.len();
            while s < line_end && unsafe { *bytes.get_unchecked(s) }.is_ascii_whitespace() {
                s += 1;
            }
        }
        if s >= line_end {
            return Err(EnvError::InvalidSyntax {
                line: line_no,
                detail: ERR_MISSING_EQ.to_owned(),
            });
        }
        let key_start: usize = s;
        let first_b: u8 = unsafe { *bytes.get_unchecked(s) };
        let mut key_valid: bool = first_b.is_ascii_alphabetic() || first_b == BYTE_UNDERSCORE;
        let mut key_hash: u64 = FNV_OFFSET_BASIS;
        let mut key_end: usize = key_start;
        let mut eq_pos: usize = line_end;
        if key_valid {
            key_hash = (key_hash ^ u64::from(first_b)).wrapping_mul(FNV_PRIME);
            let mut k: usize = s + 1;
            while k < line_end {
                let b: u8 = unsafe { *bytes.get_unchecked(k) };
                if KEY_CONT_LUT[b as usize] {
                    key_hash = (key_hash ^ u64::from(b)).wrapping_mul(FNV_PRIME);
                    k += 1;
                    continue;
                }
                if b == BYTE_EQ {
                    key_end = k;
                    eq_pos = k;
                    break;
                }
                key_end = k;
                while k < line_end && unsafe { *bytes.get_unchecked(k) }.is_ascii_whitespace() {
                    k += 1;
                }
                if k < line_end && unsafe { *bytes.get_unchecked(k) } == BYTE_EQ {
                    eq_pos = k;
                } else {
                    key_valid = false;
                    while k < line_end {
                        if unsafe { *bytes.get_unchecked(k) } == BYTE_EQ {
                            eq_pos = k;
                            break;
                        }
                        k += 1;
                    }
                }
                break;
            }
        } else {
            let mut k: usize = s;
            while k < line_end {
                if unsafe { *bytes.get_unchecked(k) } == BYTE_EQ {
                    eq_pos = k;
                    break;
                }
                k += 1;
            }
        }
        if eq_pos == line_end {
            return Err(EnvError::InvalidSyntax {
                line: line_no,
                detail: ERR_MISSING_EQ.to_owned(),
            });
        }
        if !key_valid {
            return Err(EnvError::InvalidSyntax {
                line: line_no,
                detail: ERR_INVALID_KEY.to_owned(),
            });
        }
        let key: &str = unsafe { content.get_unchecked(key_start..key_end) };
        let mut val_pos: usize = eq_pos + 1;
        while val_pos < line_end && unsafe { *bytes.get_unchecked(val_pos) }.is_ascii_whitespace() {
            val_pos += 1;
        }
        let val_start: usize = cfg.arena.len();
        if val_pos < line_end {
            let lead: u8 = unsafe { *bytes.get_unchecked(val_pos) };
            if lead == BYTE_DQUOTE {
                let after_dq: &str = unsafe { content.get_unchecked(val_pos + 1..line_end) };
                parse_double_quoted_into(after_dq, line_no, cfg)?;
            } else if lead == BYTE_SQUOTE {
                let mut close_sq: usize = val_pos + 1;
                while close_sq < line_end
                    && unsafe { *bytes.get_unchecked(close_sq) } != BYTE_SQUOTE
                {
                    close_sq += 1;
                }
                if close_sq == line_end {
                    return Err(EnvError::InvalidSyntax {
                        line: line_no,
                        detail: ERR_UNCLOSED_QUOTE.to_owned(),
                    });
                }
                cfg.arena
                    .push_str(unsafe { content.get_unchecked(val_pos + 1..close_sq) });
            } else {
                let raw_val: &str = unsafe { content.get_unchecked(val_pos..line_end) };
                let clean: &str = strip_inline_comment_and_trim(raw_val);
                interpolate_into_arena(clean, cfg);
            }
        }
        let val_end: usize = cfg.arena.len();
        cfg.upsert_arena_value(key, key_hash, val_start, val_end);
    }
    Ok(())
}

/// Parses a `.env` document into an ordered map of key-value pairs.
///
/// # Arguments
///
/// - `&str` - Raw `.env` text content.
///
/// # Returns
///
/// - `Result<BTreeMap<String, String>, EnvError>` - Parsed key-value map or syntax error.
pub fn parse_dotenv(content: &str) -> Result<BTreeMap<String, String>, EnvError> {
    let cfg: EnvConfig = EnvConfig::from_dotenv_str(content)?;
    Ok(cfg.to_btree_map())
}
