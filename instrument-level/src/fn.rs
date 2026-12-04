use super::*;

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
