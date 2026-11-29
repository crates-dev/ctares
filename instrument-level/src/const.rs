/// Hash character introducing a Rust outer attribute.
pub(crate) const HASH_CHAR: char = '#';

/// Colon character used in path separators (`::`).
pub(crate) const COLON_CHAR: char = ':';

/// Equals character used in `level = "..."`.
pub(crate) const EQ_CHAR: char = '=';

/// Comma character separating attribute arguments.
pub(crate) const COMMA_CHAR: char = ',';

/// Crate name identifier for `::tracing::instrument`.
pub(crate) const TRACING_IDENT: &str = "tracing";

/// Attribute macro name identifier for `::tracing::instrument`.
pub(crate) const INSTRUMENT_IDENT: &str = "instrument";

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
