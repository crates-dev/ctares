/// Hash character introducing a Rust outer attribute.
pub(crate) const HASH_CHAR: char = '#';

/// Colon character used in path separators (`::`).
pub(crate) const COLON_CHAR: char = ':';

/// Equals character used in `level = "..."`.
pub(crate) const EQ_CHAR: char = '=';

/// Comma character separating attribute arguments.
pub(crate) const COMMA_CHAR: char = ',';

/// Logical NOT punctuation (`!`).
pub(crate) const BANG_CHAR: char = '!';

/// Semicolon punctuation (`;`).
pub(crate) const SEMI_CHAR: char = ';';

/// Dot punctuation (`.`).
pub(crate) const DOT_CHAR: char = '.';

/// Question mark punctuation (`?`) for tracing Debug field shorthand.
pub(crate) const QUESTION_CHAR: char = '?';

/// Crate name identifier for `::tracing::instrument`.
pub(crate) const TRACING_IDENT: &str = "tracing";

/// Attribute name identifier for `#[inline]`.
pub(crate) const INLINE_IDENT: &str = "inline";

/// Argument identifier `always` for `#[inline(always)]`.
pub(crate) const ALWAYS_IDENT: &str = "always";

/// Attribute macro name identifier for `::tracing::instrument`.
pub(crate) const INSTRUMENT_IDENT: &str = "instrument";

/// Keyword identifier `fn`.
pub(crate) const FN_IDENT: &str = "fn";

/// Keyword identifier `async`.
pub(crate) const ASYNC_IDENT: &str = "async";

/// Keyword identifier `mut`.
pub(crate) const MUT_IDENT: &str = "mut";

/// Keyword identifier `self`.
pub(crate) const SELF_IDENT: &str = "self";

/// Placeholder identifier `_`.
pub(crate) const UNDERSCORE_IDENT: &str = "_";

/// Keyword identifier `if`.
pub(crate) const IF_IDENT: &str = "if";

/// Keyword identifier `else`.
pub(crate) const ELSE_IDENT: &str = "else";

/// Keyword identifier `let`.
pub(crate) const LET_IDENT: &str = "let";

/// Guard binding identifier `_instrument_guard`.
pub(crate) const GUARD_IDENT: &str = "_instrument_guard";

/// Macro name identifier `level_enabled`.
pub(crate) const LEVEL_ENABLED_IDENT: &str = "level_enabled";

/// Type name identifier `Level`.
pub(crate) const LEVEL_TYPE_IDENT: &str = "Level";

/// Uppercase level constant `TRACE`.
pub(crate) const LEVEL_UPPER_TRACE: &str = "TRACE";

/// Uppercase level constant `DEBUG`.
pub(crate) const LEVEL_UPPER_DEBUG: &str = "DEBUG";

/// Uppercase level constant `INFO`.
pub(crate) const LEVEL_UPPER_INFO: &str = "INFO";

/// Uppercase level constant `WARN`.
pub(crate) const LEVEL_UPPER_WARN: &str = "WARN";

/// Uppercase level constant `ERROR`.
pub(crate) const LEVEL_UPPER_ERROR: &str = "ERROR";

/// Span macro name `trace_span`.
pub(crate) const TRACE_SPAN_IDENT: &str = "trace_span";

/// Span macro name `debug_span`.
pub(crate) const DEBUG_SPAN_IDENT: &str = "debug_span";

/// Span macro name `info_span`.
pub(crate) const INFO_SPAN_IDENT: &str = "info_span";

/// Span macro name `warn_span`.
pub(crate) const WARN_SPAN_IDENT: &str = "warn_span";

/// Span macro name `error_span`.
pub(crate) const ERROR_SPAN_IDENT: &str = "error_span";

/// Method name `entered`.
pub(crate) const ENTERED_IDENT: &str = "entered";

/// Parameter name identifier for the tracing level argument.
pub(crate) const LEVEL_IDENT: &str = "level";

/// Parameter name identifier for skipping all span fields.
pub(crate) const SKIP_ALL_IDENT: &str = "skip_all";

/// Tracing level value for `#[instrument_trace]`.
pub(crate) const LEVEL_TRACE: &str = "trace";

/// Tracing level value for `#[instrument_debug]`.
pub(crate) const LEVEL_DEBUG: &str = "debug";

/// Tracing level value for `#[instrument_info]`.
pub(crate) const LEVEL_INFO: &str = "info";

/// Tracing level value for `#[instrument_warn]`.
pub(crate) const LEVEL_WARN: &str = "warn";

/// Tracing level value for `#[instrument_error]`.
pub(crate) const LEVEL_ERROR: &str = "error";
