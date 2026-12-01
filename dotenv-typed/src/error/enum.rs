/// Error returned by `.env` parsing and typed environment configuration lookups.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EnvError {
    /// Required environment key was absent or empty.
    MissingKey(String),
    /// Existing value failed typed parsing (`key`, `detail`).
    ParseError {
        /// Environment key name.
        key: String,
        /// Human-readable parse failure message.
        detail: String,
    },
    /// `.env` document contained malformed syntax at a 1-based line number.
    InvalidSyntax {
        /// 1-based line number.
        line: usize,
        /// Diagnostic message.
        detail: String,
    },
    /// Underlying filesystem read failure.
    Io(String),
}
