/// Error returned when compiling an invalid glob pattern.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum GlobError {
    /// Character class `[...]` was opened without a matching `]`.
    UnclosedClass,
    /// Brace alternation `{...}` was opened without a matching `}`.
    UnclosedBrace,
    /// Unexpected closing `}` without an open `{`.
    UnmatchedCloseBrace,
    /// Trailing `\` escape with no following character.
    TrailingEscape,
    /// Character class range `start-end` had `start > end`.
    InvalidRange,
    /// Brace expansion generated more alternative branches than the safety cap.
    ExpansionLimitExceeded,
}
