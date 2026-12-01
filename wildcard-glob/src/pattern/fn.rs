use super::*;

/// Expands top-level and nested `{a,b}` brace alternations into concrete branch strings.
///
/// # Arguments
///
/// - `&str` - Raw glob pattern string.
///
/// # Returns
///
/// - `Result<Vec<String>, GlobError>` - Expanded pattern strings or a syntax/limit error.
pub(crate) fn expand_braces(pattern: &str) -> Result<Vec<String>, GlobError> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut open_idx: Option<usize> = None;
    let mut close_idx: Option<usize> = None;
    let mut depth: usize = 0;
    let mut in_class: bool = false;
    let mut idx: usize = 0;
    while idx < chars.len() {
        let ch: char = chars[idx];
        if ch == '\\' {
            if idx + 1 >= chars.len() {
                return Err(GlobError::TrailingEscape);
            }
            idx += 2;
            continue;
        }
        if in_class {
            if ch == ']' {
                in_class = false;
            }
            idx += 1;
            continue;
        }
        if ch == '[' {
            in_class = true;
            idx += 1;
            continue;
        }
        if ch == '{' {
            if depth == 0 {
                open_idx = Some(idx);
            }
            depth += 1;
        } else if ch == '}' {
            if depth == 0 {
                return Err(GlobError::UnmatchedCloseBrace);
            }
            depth -= 1;
            if depth == 0 {
                close_idx = Some(idx);
                break;
            }
        }
        idx += 1;
    }
    if in_class {
        return Err(GlobError::UnclosedClass);
    }
    if depth != 0 {
        return Err(GlobError::UnclosedBrace);
    }
    let Some(start) = open_idx else {
        return Ok(vec![pattern.to_owned()]);
    };
    let Some(end) = close_idx else {
        return Err(GlobError::UnclosedBrace);
    };
    let prefix: String = chars[..start].iter().collect();
    let suffix: String = chars[end + 1..].iter().collect();
    let mut alternatives: Vec<String> = Vec::new();
    let mut current: String = String::new();
    let mut nested_depth: usize = 0;
    let mut inner_class: bool = false;
    let mut pos: usize = start + 1;
    while pos < end {
        let ch: char = chars[pos];
        if ch == '\\' {
            if pos + 1 >= end {
                return Err(GlobError::TrailingEscape);
            }
            current.push(ch);
            current.push(chars[pos + 1]);
            pos += 2;
            continue;
        }
        if inner_class {
            if ch == ']' {
                inner_class = false;
            }
            current.push(ch);
            pos += 1;
            continue;
        }
        if ch == '[' {
            inner_class = true;
            current.push(ch);
        } else if ch == '{' {
            nested_depth += 1;
            current.push(ch);
        } else if ch == '}' {
            nested_depth = nested_depth.saturating_sub(1);
            current.push(ch);
        } else if ch == ',' && nested_depth == 0 {
            alternatives.push(current);
            current = String::new();
        } else {
            current.push(ch);
        }
        pos += 1;
    }
    alternatives.push(current);
    let mut expanded: Vec<String> = Vec::new();
    for alt in alternatives {
        let combined: String = format!("{prefix}{alt}{suffix}");
        let sub: Vec<String> = expand_braces(&combined)?;
        if expanded.len().saturating_add(sub.len()) > MAX_BRACE_BRANCHES {
            return Err(GlobError::ExpansionLimitExceeded);
        }
        expanded.extend(sub);
    }
    Ok(expanded)
}

/// Compiles one brace-free glob pattern string into an optimized [`CompiledBranch`].
///
/// # Arguments
///
/// - `&str` - Brace-free pattern string.
/// - `bool` - Whether `*` and `?` stop at path separators (`/`).
///
/// # Returns
///
/// - `Result<CompiledBranch, GlobError>` - Compiled branch representation or syntax error.
pub(crate) fn compile_branch(pattern: &str, path_aware: bool) -> Result<CompiledBranch, GlobError> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens: Vec<GlobToken> = Vec::with_capacity(chars.len());
    let mut idx: usize = 0;
    while idx < chars.len() {
        let ch: char = chars[idx];
        match ch {
            '\\' => {
                if idx + 1 >= chars.len() {
                    return Err(GlobError::TrailingEscape);
                }
                tokens.push(GlobToken::Literal(chars[idx + 1]));
                idx += 2;
            }
            '?' => {
                tokens.push(GlobToken::AnyChar);
                idx += 1;
            }
            '*' => {
                let mut is_double: bool = false;
                while idx + 1 < chars.len() && chars[idx + 1] == '*' {
                    is_double = true;
                    idx += 1;
                }
                let tok: GlobToken = if is_double || !path_aware {
                    GlobToken::DoubleStar
                } else {
                    GlobToken::Star
                };
                if tokens.last() != Some(&tok) {
                    tokens.push(tok);
                }
                idx += 1;
            }
            '[' => {
                idx += 1;
                if idx >= chars.len() {
                    return Err(GlobError::UnclosedClass);
                }
                let negated: bool = chars[idx] == '!' || chars[idx] == '^';
                if negated {
                    idx += 1;
                }
                let mut ranges: Vec<(char, char)> = Vec::new();
                let mut closed: bool = false;
                let mut first_in_class: bool = true;
                while idx < chars.len() {
                    if chars[idx] == ']' && !first_in_class {
                        closed = true;
                        idx += 1;
                        break;
                    }
                    first_in_class = false;
                    let start_ch: char = if chars[idx] == '\\' {
                        if idx + 1 >= chars.len() {
                            return Err(GlobError::TrailingEscape);
                        }
                        idx += 1;
                        chars[idx]
                    } else {
                        chars[idx]
                    };
                    idx += 1;
                    if idx + 1 < chars.len() && chars[idx] == '-' && chars[idx + 1] != ']' {
                        idx += 1;
                        let end_ch: char = if chars[idx] == '\\' {
                            if idx + 1 >= chars.len() {
                                return Err(GlobError::TrailingEscape);
                            }
                            idx += 1;
                            chars[idx]
                        } else {
                            chars[idx]
                        };
                        if start_ch > end_ch {
                            return Err(GlobError::InvalidRange);
                        }
                        ranges.push((start_ch, end_ch));
                        idx += 1;
                    } else {
                        ranges.push((start_ch, start_ch));
                    }
                }
                if !closed {
                    return Err(GlobError::UnclosedClass);
                }
                tokens.push(GlobToken::Class { negated, ranges });
            }
            other => {
                tokens.push(GlobToken::Literal(other));
                idx += 1;
            }
        }
    }
    if tokens
        .iter()
        .all(|t: &GlobToken| matches!(t, GlobToken::Literal(_)))
    {
        let exact: String = tokens
            .iter()
            .filter_map(|t: &GlobToken| match t {
                GlobToken::Literal(c) => Some(*c),
                _ => None,
            })
            .collect();
        return Ok(CompiledBranch::Exact(exact));
    }
    if let Some((GlobToken::DoubleStar, init)) = tokens.split_last()
        && init
            .iter()
            .all(|t: &GlobToken| matches!(t, GlobToken::Literal(_)))
    {
        let prefix: String = init
            .iter()
            .filter_map(|t: &GlobToken| match t {
                GlobToken::Literal(c) => Some(*c),
                _ => None,
            })
            .collect();
        return Ok(CompiledBranch::Prefix(prefix));
    }
    if let Some((GlobToken::DoubleStar, tail)) = tokens.split_first()
        && tail
            .iter()
            .all(|t: &GlobToken| matches!(t, GlobToken::Literal(_)))
    {
        let suffix: String = tail
            .iter()
            .filter_map(|t: &GlobToken| match t {
                GlobToken::Literal(c) => Some(*c),
                _ => None,
            })
            .collect();
        return Ok(CompiledBranch::Suffix(suffix));
    }
    Ok(CompiledBranch::Tokens(tokens))
}

/// Evaluates whether a token slice matches `text` without heap allocations or exponential blowup.
///
/// # Arguments
///
/// - `&[GlobToken]` - Compiled glob tokens.
/// - `&str` - Candidate string to test.
/// - `bool` - Whether single-segment wildcards exclude `/`.
///
/// # Returns
///
/// - `bool` - `true` if `text` matches `tokens`.
#[inline]
pub(crate) fn match_tokens(tokens: &[GlobToken], text: &str, path_aware: bool) -> bool {
    if text.is_ascii() {
        return match_tokens_ascii(tokens, text.as_bytes(), path_aware);
    }
    let chars: Vec<char> = text.chars().collect();
    match_tokens_slice(tokens, &chars, path_aware)
}

/// Evaluates a token sequence against an ASCII byte slice with zero heap allocation.
///
/// # Arguments
///
/// - `&[GlobToken]` - Compiled glob tokens.
/// - `&[u8]` - ASCII input bytes.
/// - `bool` - Whether single-segment wildcards exclude `/`.
///
/// # Returns
///
/// - `bool` - `true` when matched.
fn match_tokens_ascii(tokens: &[GlobToken], bytes: &[u8], path_aware: bool) -> bool {
    let mut ti: usize = 0;
    let mut bi: usize = 0;
    let mut star_ti: Option<usize> = None;
    let mut star_bi: usize = 0;
    let mut star_is_double: bool = false;
    let mut dstar_ti: Option<usize> = None;
    let mut dstar_bi: usize = 0;
    while bi < bytes.len() {
        let ch: char = char::from(bytes[bi]);
        if ti < tokens.len() {
            match &tokens[ti] {
                GlobToken::DoubleStar => {
                    dstar_ti = Some(ti);
                    dstar_bi = bi;
                    star_ti = None;
                    ti += 1;
                    continue;
                }
                GlobToken::Star => {
                    star_ti = Some(ti);
                    star_bi = bi;
                    star_is_double = !path_aware;
                    ti += 1;
                    continue;
                }
                GlobToken::AnyChar if !path_aware || ch != PATH_SEP => {
                    ti += 1;
                    bi += 1;
                    continue;
                }
                GlobToken::Literal(expected) if *expected == ch => {
                    ti += 1;
                    bi += 1;
                    continue;
                }
                GlobToken::Class { negated, ranges } if !path_aware || ch != PATH_SEP => {
                    let in_set: bool = ranges
                        .iter()
                        .any(|(lo, hi): &(char, char)| ch >= *lo && ch <= *hi);
                    if in_set != *negated {
                        ti += 1;
                        bi += 1;
                        continue;
                    }
                }
                _ => {}
            }
        }
        if let Some(s_ti) = star_ti
            && (star_is_double || bytes[star_bi] != PATH_SEP as u8)
        {
            star_bi += 1;
            bi = star_bi;
            ti = s_ti + 1;
            continue;
        }
        if let Some(ds_ti) = dstar_ti {
            dstar_bi += 1;
            bi = dstar_bi;
            ti = ds_ti + 1;
            star_ti = None;
            continue;
        }
        return false;
    }
    while ti < tokens.len() && matches!(tokens[ti], GlobToken::Star | GlobToken::DoubleStar) {
        ti += 1;
    }
    ti == tokens.len()
}

/// Evaluates a token sequence against Unicode `char` slices with iterative backtracking.
///
/// # Arguments
///
/// - `&[GlobToken]` - Compiled glob tokens.
/// - `&[char]` - Unicode characters of input.
/// - `bool` - Whether single-segment wildcards exclude `/`.
///
/// # Returns
///
/// - `bool` - `true` when matched.
fn match_tokens_slice(tokens: &[GlobToken], chars: &[char], path_aware: bool) -> bool {
    let mut ti: usize = 0;
    let mut ci: usize = 0;
    let mut star_ti: Option<usize> = None;
    let mut star_ci: usize = 0;
    let mut star_is_double: bool = false;
    let mut dstar_ti: Option<usize> = None;
    let mut dstar_ci: usize = 0;
    while ci < chars.len() {
        let ch: char = chars[ci];
        if ti < tokens.len() {
            match &tokens[ti] {
                GlobToken::DoubleStar => {
                    dstar_ti = Some(ti);
                    dstar_ci = ci;
                    star_ti = None;
                    ti += 1;
                    continue;
                }
                GlobToken::Star => {
                    star_ti = Some(ti);
                    star_ci = ci;
                    star_is_double = !path_aware;
                    ti += 1;
                    continue;
                }
                GlobToken::AnyChar if !path_aware || ch != PATH_SEP => {
                    ti += 1;
                    ci += 1;
                    continue;
                }
                GlobToken::Literal(expected) if *expected == ch => {
                    ti += 1;
                    ci += 1;
                    continue;
                }
                GlobToken::Class { negated, ranges } if !path_aware || ch != PATH_SEP => {
                    let in_set: bool = ranges
                        .iter()
                        .any(|(lo, hi): &(char, char)| ch >= *lo && ch <= *hi);
                    if in_set != *negated {
                        ti += 1;
                        ci += 1;
                        continue;
                    }
                }
                _ => {}
            }
        }
        if let Some(s_ti) = star_ti
            && (star_is_double || chars[star_ci] != PATH_SEP)
        {
            star_ci += 1;
            ci = star_ci;
            ti = s_ti + 1;
            continue;
        }
        if let Some(ds_ti) = dstar_ti {
            dstar_ci += 1;
            ci = dstar_ci;
            ti = ds_ti + 1;
            star_ti = None;
            continue;
        }
        return false;
    }
    while ti < tokens.len() && matches!(tokens[ti], GlobToken::Star | GlobToken::DoubleStar) {
        ti += 1;
    }
    ti == tokens.len()
}
