use super::*;

/// Attempts to rewrite a synchronous `#[instrument_trace]` function with empty `attr`
/// into an `#[inline]` function guarded by `::tracing::level_enabled!(::tracing::Level::TRACE)`.
///
/// # Arguments
///
/// - `&[TokenTree]` - Collected tokens of the target item.
///
/// # Returns
///
/// - `Option<TokenStream>` - Fast-path expanded token stream when eligible, or `None`.
#[inline(always)]
fn try_build_fast_sync_trace(tokens: &[TokenTree]) -> Option<TokenStream> {
    let mut fn_name: Option<String> = None;
    let mut body: Option<(usize, TokenStream)> = None;
    let mut expect_name: bool = false;
    let mut idx: usize = 0;
    while idx < tokens.len() {
        match &tokens[idx] {
            TokenTree::Ident(ident) => {
                if expect_name {
                    fn_name = Some(ident.to_string());
                    expect_name = false;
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
            _ => {}
        }
        idx += 1;
    }
    let span_name: String = fn_name?;
    let (last_idx, orig_body): (usize, TokenStream) = body?;
    let span: Span = Span::call_site();
    let inline_inner: TokenStream =
        TokenStream::from_iter([TokenTree::Ident(Ident::new(INLINE_IDENT, span))]);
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
        TokenTree::Ident(Ident::new(LEVEL_UPPER_TRACE, span)),
    ]);
    let span_args: TokenStream =
        TokenStream::from_iter([TokenTree::Literal(Literal::string(&span_name))]);
    let mut else_tokens: TokenStream = TokenStream::from_iter([
        TokenTree::Ident(Ident::new(LET_IDENT, span)),
        TokenTree::Ident(Ident::new(GUARD_IDENT, span)),
        TokenTree::Punct(Punct::new(EQ_CHAR, Spacing::Alone)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(TRACING_IDENT, span)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Joint)),
        TokenTree::Punct(Punct::new(COLON_CHAR, Spacing::Alone)),
        TokenTree::Ident(Ident::new(TRACE_SPAN_IDENT, span)),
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
    skip_all: bool,
    attr: TokenStream,
    item: TokenStream,
) -> TokenStream {
    if skip_all && attr.is_empty() {
        let tokens: Vec<TokenTree> = item.into_iter().collect();
        if let Some(fast) = try_build_fast_sync_trace(&tokens) {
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
    build_instrument_attr(LEVEL_TRACE, true, attr, item)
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
    build_instrument_attr(LEVEL_DEBUG, false, attr, item)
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
    build_instrument_attr(LEVEL_INFO, false, attr, item)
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
    build_instrument_attr(LEVEL_WARN, false, attr, item)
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
    build_instrument_attr(LEVEL_ERROR, false, attr, item)
}
