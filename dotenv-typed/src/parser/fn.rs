use super::*;

/// Validates an environment variable key (`[A-Za-z_][A-Za-z0-9_]*`).
///
/// # Arguments
///
/// - `&str` - Candidate variable key.
///
/// # Returns
///
/// - `bool` - `true` if syntactically valid.
fn is_valid_env_key(key: &str) -> bool {
    let bytes: &[u8] = key.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let first: u8 = bytes[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b: &u8| b.is_ascii_alphanumeric() || *b == b'_')
}

/// Expands `$VAR` and `${VAR}` references against `known` entries.
///
/// # Arguments
///
/// - `&str` - Unescaped string value.
/// - `&BTreeMap<String, String>` - Previously parsed key-value pairs.
///
/// # Returns
///
/// - `String` - Interpolated string.
fn interpolate_vars(raw: &str, known: &BTreeMap<String, String>) -> String {
    let bytes: &[u8] = raw.as_bytes();
    let Some(first_dollar) = bytes.iter().position(|b: &u8| *b == b'$') else {
        return raw.to_owned();
    };
    let len: usize = bytes.len();
    let mut out: String = String::with_capacity(len);
    let mut lit_start: usize = 0;
    let mut i: usize = first_dollar;
    while i < len {
        if bytes[i] == b'$' {
            if i + 1 < len && bytes[i + 1] == b'{' {
                if let Some(rel_end) = bytes[i + 2..].iter().position(|b: &u8| *b == b'}') {
                    out.push_str(&raw[lit_start..i]);
                    let var_name: &str = &raw[i + 2..i + 2 + rel_end];
                    if let Some(val) = known.get(var_name) {
                        out.push_str(val);
                    }
                    i = i + 2 + rel_end + 1;
                    lit_start = i;
                    continue;
                }
            } else if i + 1 < len && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_') {
                out.push_str(&raw[lit_start..i]);
                let start: usize = i + 1;
                let mut end: usize = start + 1;
                while end < len && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                    end += 1;
                }
                let var_name: &str = &raw[start..end];
                if let Some(val) = known.get(var_name) {
                    out.push_str(val);
                }
                i = end;
                lit_start = i;
                continue;
            }
        }
        i += 1;
    }
    if lit_start < len {
        out.push_str(&raw[lit_start..]);
    }
    out
}

/// Parses a double-quoted value supporting `\n`, `\r`, `\t`, `\"`, `\\`, and `$VAR` interpolation.
///
/// # Arguments
///
/// - `&str` - Slice starting after the opening `"`.
/// - `usize` - 1-based line number for error reporting.
/// - `&BTreeMap<String, String>` - Previously parsed variables for interpolation.
///
/// # Returns
///
/// - `Result<String, EnvError>` - Decoded and interpolated value.
fn parse_double_quoted(
    rest: &str,
    line_no: usize,
    known: &BTreeMap<String, String>,
) -> Result<String, EnvError> {
    let bytes: &[u8] = rest.as_bytes();
    let len: usize = bytes.len();
    let mut scan: usize = 0;
    let mut has_escape: bool = false;
    let mut has_dollar: bool = false;
    let mut close_idx: Option<usize> = None;
    while scan < len {
        let b: u8 = bytes[scan];
        if b == b'"' {
            close_idx = Some(scan);
            break;
        }
        if b == b'\\' {
            has_escape = true;
            scan += 1;
            if scan >= len {
                return Err(EnvError::InvalidSyntax {
                    line: line_no,
                    detail: ERR_UNCLOSED_QUOTE.to_owned(),
                });
            }
            let next_ch: char = rest[scan..].chars().next().unwrap_or_default();
            if next_ch == '$' {
                has_dollar = true;
            }
            scan += next_ch.len_utf8();
            continue;
        }
        if b == b'$' {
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
    let inner: &str = &rest[..end];
    if !has_escape {
        return Ok(if has_dollar {
            interpolate_vars(inner, known)
        } else {
            inner.to_owned()
        });
    }
    let mut unescaped: String = String::with_capacity(end);
    let inner_bytes: &[u8] = inner.as_bytes();
    let mut lit_start: usize = 0;
    let mut i: usize = 0;
    while i < end {
        if inner_bytes[i] == b'\\' {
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
        Ok(interpolate_vars(&unescaped, known))
    } else {
        Ok(unescaped)
    }
}

/// Parses a `.env` document into an ordered map of key-value pairs.
///
/// Supports `#` comments, optional `export ` prefix, single/double quotes, escape sequences,
/// and `${VAR}` / `$VAR` interpolation from preceding keys.
///
/// # Arguments
///
/// - `&str` - Raw `.env` text content.
///
/// # Returns
///
/// - `Result<BTreeMap<String, String>, EnvError>` - Parsed key-value map or syntax error.
pub fn parse_dotenv(content: &str) -> Result<BTreeMap<String, String>, EnvError> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let line_no: usize = idx + 1;
        let trimmed: &str = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let body: &str = trimmed
            .strip_prefix(EXPORT_PREFIX)
            .unwrap_or(trimmed)
            .trim_start();
        let Some((raw_key, raw_val)) = body.split_once('=') else {
            return Err(EnvError::InvalidSyntax {
                line: line_no,
                detail: ERR_MISSING_EQ.to_owned(),
            });
        };
        let key: &str = raw_key.trim();
        if !is_valid_env_key(key) {
            return Err(EnvError::InvalidSyntax {
                line: line_no,
                detail: ERR_INVALID_KEY.to_owned(),
            });
        }
        let val_trimmed: &str = raw_val.trim_start();
        let value: String = if let Some(after_dq) = val_trimmed.strip_prefix('"') {
            parse_double_quoted(after_dq, line_no, &map)?
        } else if let Some(after_sq) = val_trimmed.strip_prefix('\'') {
            let Some((inside, _)) = after_sq.split_once('\'') else {
                return Err(EnvError::InvalidSyntax {
                    line: line_no,
                    detail: ERR_UNCLOSED_QUOTE.to_owned(),
                });
            };
            inside.to_owned()
        } else {
            let without_comment: &str = match val_trimmed.find(" #") {
                Some(pos) => &val_trimmed[..pos],
                None => val_trimmed,
            };
            interpolate_vars(without_comment.trim_end(), &map)
        };
        map.insert(key.to_owned(), value);
    }
    Ok(map)
}
