/// One compiled token inside a single brace-expanded glob branch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum GlobToken {
    /// Exact literal character.
    Literal(char),
    /// Matches any single character (`?`, excluding `/` in path-aware mode).
    AnyChar,
    /// Matches zero or more characters (`*`, excluding `/` in path-aware mode).
    Star,
    /// Matches zero or more characters including path separators (`**`).
    DoubleStar,
    /// Matches one character against a negated or positive range/literal set.
    Class {
        /// Whether the match result is inverted (`[!...]`).
        negated: bool,
        /// Inclusive character ranges `(start, end)`.
        ranges: Vec<(char, char)>,
    },
}

/// Fast-path classification for a single compiled glob branch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CompiledBranch {
    /// Pure literal string with no wildcards.
    Exact(String),
    /// Literal prefix followed by `**` (or `*` in non-path mode).
    Prefix(String),
    /// `**` (or `*` in non-path mode) followed by literal suffix.
    Suffix(String),
    /// General token sequence evaluated in linear/iterative time.
    Tokens(Vec<GlobToken>),
}
