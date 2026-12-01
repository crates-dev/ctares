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
    if !raw.contains('$') {
        return raw.to_owned();
    }
    let bytes: &[u8] = raw.as_bytes();
    let mut out: String = String::with_capacity(raw.len());
    let mut i: usize = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                if let Some(rel_end) = raw[i + 2..].find('}') {
                    let var_name: &str = &raw[i + 2..i + 2 + rel_end];
                    if let Some(val) = known.get(var_name) {
                        out.push_str(val);
                    }
                    i = i + 2 + rel_end + 1;
                    continue;
                }
            } else if i + 1 < bytes.len()
                && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_')
            {
                let start: usize = i + 1;
                let mut end: usize = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                let var_name: &str = &raw[start..end];
                if let Some(val) = known.get(var_name) {
                    out.push_str(val);
                }
                i = end;
                continue;
            }
        }
        let ch: char = raw[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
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
    let mut unescaped: String = String::with_capacity(rest.len());
    let mut chars: Chars<'_> = rest.chars();
    let mut closed: bool = false;
    while let Some(ch) = chars.next() {
        if ch == '"' {
            closed = true;
            break;
        }
        if ch == '\\' {
            match chars.next() {
                Some('n') => unescaped.push('\n'),
                Some('r') => unescaped.push('\r'),
                Some('t') => unescaped.push('\t'),
                Some('"') => unescaped.push('"'),
                Some('\\') => unescaped.push('\\'),
                Some('$') => {
                    unescaped.push('\\');
                    unescaped.push('$');
                }
                Some(other) => unescaped.push(other),
                None => {
                    return Err(EnvError::InvalidSyntax {
                        line: line_no,
                        detail: ERR_UNCLOSED_QUOTE.to_owned(),
                    });
                }
            }
        } else {
            unescaped.push(ch);
        }
    }
    if !closed {
        return Err(EnvError::InvalidSyntax {
            line: line_no,
            detail: ERR_UNCLOSED_QUOTE.to_owned(),
        });
    }
    Ok(interpolate_vars(&unescaped, known))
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
