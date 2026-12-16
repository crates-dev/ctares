/// Consumes a `--flag=value` inline suffix or advances the index for `--flag value`.
///
/// # Arguments
///
/// - `&str` - Current argument token.
/// - `&str` - Expected flag prefix (without `=`).
/// - `&[String]` - Complete argument slice.
/// - `&mut usize` - Mutable argument cursor.
///
/// # Returns
///
/// - `Option<String>` - Extracted flag value if present.
pub(crate) fn take_flag_value(
    arg: &str,
    flag: &str,
    raw_args: &[String],
    idx: &mut usize,
) -> Option<String> {
    if let Some(rest) = arg.strip_prefix(flag) {
        if let Some(inline_val) = rest.strip_prefix('=') {
            return Some(inline_val.to_owned());
        }
        if rest.is_empty() {
            *idx += 1;
            if *idx < raw_args.len() {
                return Some(raw_args[*idx].clone());
            }
        }
    }
    None
}

/// Parses an optional numeric `--flag`, `--flag=N`, or `--flag N` (where `N` is a `usize`).
///
/// Leaves subsequent non-numeric flag tokens untouched when used as a bare flag.
///
/// # Arguments
///
/// - `&str` - Current argument token.
/// - `&str` - Expected flag name.
/// - `&[String]` - Complete argument slice.
/// - `&mut usize` - Mutable argument cursor.
/// - `usize` - Default value when passed as a bare flag.
///
/// # Returns
///
/// - `Option<usize>` - Parsed or default count when matched, otherwise `None`.
pub(crate) fn take_optional_usize_flag(
    arg: &str,
    flag: &str,
    raw_args: &[String],
    idx: &mut usize,
    default_val: usize,
) -> Option<usize> {
    let rest: &str = arg.strip_prefix(flag)?;
    if let Some(inline_val) = rest.strip_prefix('=') {
        return inline_val.parse::<usize>().ok().or(Some(default_val));
    }
    if rest.is_empty() {
        if *idx + 1 < raw_args.len()
            && let Ok(parsed) = raw_args[*idx + 1].parse::<usize>()
        {
            *idx += 1;
            return Some(parsed);
        }
        return Some(default_val);
    }
    None
}
