use super::*;

/// Extracts simple `ident: Type` parameter names from a function parameter list token stream.
///
/// Returns `None` when any parameter uses `self` or a non-identifier pattern so callers
/// can fall back to `#[::tracing::instrument]`.
///
/// # Arguments
///
/// - `TokenStream` - Parenthesized parameter list token stream.
///
/// # Returns
///
/// - `Option<Vec<Ident>>` - Extracted parameter identifiers to record as Debug fields, or `None`.
#[inline(always)]
fn extract_simple_param_idents(params: TokenStream) -> Option<Vec<Ident>> {
    let tokens: Vec<TokenTree> = params.into_iter().collect();
    let mut idents: Vec<Ident> = Vec::new();
    let mut pos: usize = 0;
    let len: usize = tokens.len();
    while pos < len {
        if let TokenTree::Ident(first) = &tokens[pos]
            && first.to_string() == MUT_IDENT
        {
            pos += 1;
        }
        let Some(TokenTree::Ident(param_ident)) = tokens.get(pos) else {
            return None;
        };
        if !matches!(tokens.get(pos + 1), Some(TokenTree::Punct(p)) if p.as_char() == COLON_CHAR) {
            return None;
        }
        let name: String = param_ident.to_string();
        if name == SELF_IDENT {
            return None;
        }
        if name != UNDERSCORE_IDENT {
            idents.push(param_ident.clone());
        }
        pos += 2;
        let mut angle_depth: usize = 0;
        let mut prev_dash: bool = false;
        while pos < len {
            let mut is_dash: bool = false;
            if let TokenTree::Punct(p) = &tokens[pos] {
                let ch: char = p.as_char();
                if ch == '-' {
                    is_dash = true;
                } else if ch == '<' {
                    angle_depth += 1;
                } else if ch == '>' && !prev_dash {
                    angle_depth = angle_depth.saturating_sub(1);
                } else if ch == COMMA_CHAR && angle_depth == 0 {
                    pos += 1;
                    break;
                }
            }
            prev_dash = is_dash;
            pos += 1;
        }
    }
    Some(idents)
}

/// Attempts to rewrite a synchronous instrumented function with empty `attr`
/// into an `#[inline(always)]` function guarded by `::tracing::level_enabled!`.
///
/// # Arguments
///
/// - `&str` - Uppercase `tracing::Level` constant name (`TRACE`, `DEBUG`, `INFO`, `WARN`, `ERROR`).
/// - `&str` - Tracing span macro name (`trace_span`, `debug_span`, `info_span`, `warn_span`, `error_span`).
/// - `bool` - Whether all parameters are skipped (`skip_all`).
/// - `&[TokenTree]` - Collected tokens of the target item.
///
/// # Returns
///
/// - `Option<TokenStream>` - Fast-path expanded token stream when eligible, or `None`.
#[inline(always)]
fn try_build_fast_sync(
    level_upper: &str,
    span_macro: &str,
    skip_all: bool,
    tokens: &[TokenTree],
) -> Option<TokenStream> {
    let mut fn_name: Option<String> = None;
    let mut params_stream: Option<TokenStream> = None;
    let mut body: Option<(usize, TokenStream)> = None;
    let mut expect_name: bool = false;
    let mut expect_params: bool = false;
    let mut idx: usize = 0;
    while idx < tokens.len() {
        match &tokens[idx] {
            TokenTree::Ident(ident) => {
                if expect_name {
                    fn_name = Some(ident.to_string());
                    expect_name = false;
                    expect_params = true;
                } else if fn_name.is_none() {
                    let text: String = ident.to_string();
                    if text == ASYNC_IDENT {
                        return None;
                    }
                    if text == FN_IDENT {
                        expect_name = true;
                    }
                }
            }
            TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                body = Some((idx, group.stream()));
            }
            TokenTree::Group(group)
                if expect_params && group.delimiter() == Delimiter::Parenthesis =>
            {
                params_stream = Some(group.stream());
                expect_params = false;
            }
            _ => {}
        }
        idx += 1;
    }
    let span_name: String = fn_name?;
    let (last_idx, orig_body): (usize, TokenStream) = body?;
    let field_idents: Vec<Ident> = if skip_all {
        Vec::new()
    } else {
        extract_simple_param_idents(params_stream?)?
    };
    let span: Span = Span::call_site();
    let inline_always_args: TokenStream =
        TokenStream::from_iter([TokenTree::Ident(Ident::new(ALWAYS_IDENT, span))]);
    let inline_inner: TokenStream = TokenStream::from_iter([
        TokenTree::Ident(Ident::new(INLINE_IDENT, span)),
        TokenTree::Group(Group::new(Delimiter::Parenthesis, inline_always_args)),
    ]);
    let mut out: TokenStream = TokenStream::from_iter([
        TokenTree::Punct(Punct::new(HASH_CHAR, Spacing::Alone)),
        TokenTree::Group(Group::new(Delimiter::Bracket, inline_inner)),
    ]);
    out.extend(tokens[..last_idx].iter().cloned());
    let level_arg: TokenStream = TokenStream::from_iter([
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(TRACING_IDENT, span)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(LEVEL_TYPE_IDENT, span)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(level_upper, span)),
    ]);
    let mut span_args: TokenStream =
        TokenStream::from_iter([TokenTree::Literal(Literal::string(&span_name))]);
    for param_ident in field_idents {
        span_args.extend([
            TokenTree::Punct(Punct::new(COMMA_CHAR, Spacing::Alone)),
            TokenTree::Punct(Punct::new(QUESTION_CHAR, Spacing::Alone)),
            TokenTree::Ident(param_ident),
        ]);
    }
    let mut else_tokens: TokenStream = TokenStream::from_iter([
        TokenTree::Ident(Ident::new(LET_IDENT, span)),
        TokenTree::Ident(Ident::new(GUARD_IDENT, span)),
        TokenTree::Punct(Punct::new(EQ_CHAR, Spacing::Alone)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(TRACING_IDENT, span)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(span_macro, span)),
        TokenTree::Punct(Punct::new(BANG_CHAR, Spacing::Alone)),
        TokenTree::Group(Group::new(Delimiter::Parenthesis, span_args)),
        TokenTree::Punct(Punct::new(DOT_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(ENTERED_IDENT, span)),
        TokenTree::Group(Group::new(Delimiter::Parenthesis, TokenStream::new())),
        TokenTree::Punct(Punct::new(SEMI_CHAR, Spacing::Alone)),
    ]);
    else_tokens.extend(orig_body.clone());
    let wrapper_body: TokenStream = TokenStream::from_iter([
        TokenTree::Ident(Ident::new(IF_IDENT, span)),
        TokenTree::Punct(Punct::new(BANG_CHAR, Spacing::Alone)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(TRACING_IDENT, span)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(LEVEL_ENABLED_IDENT, span)),
        TokenTree::Punct(Punct::new(BANG_CHAR, Spacing::Alone)),
        TokenTree::Group(Group::new(Delimiter::Parenthesis, level_arg)),
        TokenTree::Group(Group::new(Delimiter::Brace, orig_body)),
        TokenTree::Ident(Ident::new(ELSE_IDENT, span)),
        TokenTree::Group(Group::new(Delimiter::Brace, else_tokens)),
    ]);
    out.extend([TokenTree::Group(Group::new(Delimiter::Brace, wrapper_body))]);
    Some(out)
}

/// Prepends `#[::tracing::instrument(level = <level>, ...)]` directly in front of `item`
/// without parsing or re-tokenizing the decorated function body.
///
/// # Arguments
///
/// - `&str` - The tracing level string (`trace`, `debug`, `info`, `warn`, or `error`).
/// - `&str` - Uppercase `tracing::Level` constant name.
/// - `&str` - Tracing span macro name.
/// - `bool` - Whether to include `skip_all` automatically.
/// - `TokenStream` - Additional tracing instrument parameters.
/// - `TokenStream` - The decorated item token stream.
///
/// # Returns
///
/// - `TokenStream` - The expanded token stream with the tracing attribute prepended.
#[inline(always)]
fn build_instrument_attr(
    level: &str,
    level_upper: &str,
    span_macro: &str,
    skip_all: bool,
    attr: TokenStream,
    item: TokenStream,
) -> TokenStream {
    if attr.is_empty() {
        let tokens: Vec<TokenTree> = item.into_iter().collect();
        if let Some(fast) = try_build_fast_sync(level_upper, span_macro, skip_all, &tokens) {
            return fast;
        }
        return build_standard_instrument_attr(
            level,
            skip_all,
            attr,
            TokenStream::from_iter(tokens),
        );
    }
    build_standard_instrument_attr(level, skip_all, attr, item)
}

/// Emits standard `#[::tracing::instrument(level = ..., ...)]` wrapper tokens.
///
/// # Arguments
///
/// - `&str` - The tracing level string.
/// - `bool` - Whether `skip_all` is automatically included.
/// - `TokenStream` - Additional attribute parameters.
/// - `TokenStream` - Decorated item tokens.
///
/// # Returns
///
/// - `TokenStream` - Standard `#[::tracing::instrument]` expanded tokens.
#[inline(always)]
fn build_standard_instrument_attr(
    level: &str,
    skip_all: bool,
    attr: TokenStream,
    item: TokenStream,
) -> TokenStream {
    let span: Span = Span::call_site();
    let mut args: TokenStream = TokenStream::from_iter([
        TokenTree::Ident(Ident::new(LEVEL_IDENT, span)),
        TokenTree::Punct(Punct::new(EQ_CHAR, Spacing::Alone)),
        TokenTree::Literal(Literal::string(level)),
    ]);
    if skip_all {
        args.extend([
            TokenTree::Punct(Punct::new(COMMA_CHAR, Spacing::Alone)),
            TokenTree::Ident(Ident::new(SKIP_ALL_IDENT, span)),
        ]);
    }
    if !attr.is_empty() {
        args.extend([TokenTree::Punct(Punct::new(COMMA_CHAR, Spacing::Alone))]);
        args.extend([attr]);
    }
    let attr_inner: TokenStream = TokenStream::from_iter([
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(TRACING_IDENT, span)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(INSTRUMENT_IDENT, span)),
        TokenTree::Group(Group::new(Delimiter::Parenthesis, args)),
    ]);
    let mut output: TokenStream = TokenStream::from_iter([
        TokenTree::Punct(Punct::new(HASH_CHAR, Spacing::Alone)),
        TokenTree::Group(Group::new(Delimiter::Bracket, attr_inner)),
    ]);
    output.extend([item]);
    output
}

/// Macro for adding trace-level instrumentation to functions.
///
/// This macro instruments functions with trace-level logging and automatically includes `skip_all`
/// to exclude all function arguments from the span fields.
///
/// # Arguments
///
/// - `TokenStream` - Additional tracing instrument parameters (optional): target, name, skip, fields, etc.
/// - `TokenStream` - The function to instrument
///
/// # Returns
///
/// - `TokenStream` - The instrumented function with trace-level logging and skip_all enabled
#[inline(always)]
pub(crate) fn instrument_trace_macro(attr: TokenStream, item: TokenStream) -> TokenStream {
    build_instrument_attr(
        LEVEL_TRACE,
        LEVEL_UPPER_TRACE,
        TRACE_SPAN_IDENT,
        true,
        attr,
        item,
    )
}

/// Macro for adding debug-level instrumentation to functions.
///
/// # Arguments
///
/// - `TokenStream` - Additional tracing instrument parameters (optional): target, name, skip, fields, etc.
/// - `TokenStream` - The function to instrument
///
/// # Returns
///
/// - `TokenStream` - The instrumented function with debug-level logging
#[inline(always)]
pub(crate) fn instrument_debug_macro(attr: TokenStream, item: TokenStream) -> TokenStream {
    build_instrument_attr(
        LEVEL_DEBUG,
        LEVEL_UPPER_DEBUG,
        DEBUG_SPAN_IDENT,
        false,
        attr,
        item,
    )
}

/// Macro for adding info-level instrumentation to functions.
///
/// # Arguments
///
/// - `TokenStream` - Additional tracing instrument parameters (optional): target, name, skip, fields, etc.
/// - `TokenStream` - The function to instrument
///
/// # Returns
///
/// - `TokenStream` - The instrumented function with info-level logging
#[inline(always)]
pub(crate) fn instrument_info_macro(attr: TokenStream, item: TokenStream) -> TokenStream {
    build_instrument_attr(
        LEVEL_INFO,
        LEVEL_UPPER_INFO,
        INFO_SPAN_IDENT,
        false,
        attr,
        item,
    )
}

/// Macro for adding warn-level instrumentation to functions.
///
/// # Arguments
///
/// - `TokenStream` - Additional tracing instrument parameters (optional): target, name, skip, fields, etc.
/// - `TokenStream` - The function to instrument
///
/// # Returns
///
/// - `TokenStream` - The instrumented function with warn-level logging
#[inline(always)]
pub(crate) fn instrument_warn_macro(attr: TokenStream, item: TokenStream) -> TokenStream {
    build_instrument_attr(
        LEVEL_WARN,
        LEVEL_UPPER_WARN,
        WARN_SPAN_IDENT,
        false,
        attr,
        item,
    )
}

/// Macro for adding error-level instrumentation to functions.
///
/// # Arguments
///
/// - `TokenStream` - Additional tracing instrument parameters (optional): target, name, skip, fields, etc.
/// - `TokenStream` - The function to instrument
///
/// # Returns
///
/// - `TokenStream` - The instrumented function with error-level logging
#[inline(always)]
pub(crate) fn instrument_error_macro(attr: TokenStream, item: TokenStream) -> TokenStream {
    build_instrument_attr(
        LEVEL_ERROR,
        LEVEL_UPPER_ERROR,
        ERROR_SPAN_IDENT,
        false,
        attr,
        item,
    )
}
