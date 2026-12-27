use super::*;

/// Compact 8-byte compiled token inside a single brace-expanded glob branch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GlobToken {
    /// Exact literal character.
    Literal(char),
    /// Matches any single character (`?`, excluding `/` in path-aware mode).
    AnyChar,
    /// Matches zero or more characters (`*`, excluding `/` in path-aware mode).
    Star,
    /// Matches zero or more characters including path separators (`**`).
    DoubleStar,
    /// Index into the branch's side [`CharClass`] table.
    Class(u16),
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
    /// Literal prefix followed by single-segment `*` (no `/` in remaining tail).
    StarPrefix(String),
    /// Single-segment `*` followed by literal suffix (no `/` in leading head).
    StarSuffix(String),
    /// Literal prefix + single-segment `*` + literal suffix (no `/` in middle).
    PrefixStarSuffix {
        /// Leading literal prefix.
        prefix: String,
        /// Trailing literal suffix.
        suffix: String,
    },
    /// Literal prefix + `**` + literal suffix.
    PrefixDoubleStarSuffix {
        /// Leading literal prefix.
        prefix: String,
        /// Trailing literal suffix.
        suffix: String,
    },
    /// `**` + literal + `**` substring search.
    Contains(String),
    /// `**/*<suffix>` where `<suffix>` contains no `/` (must end with suffix and have `/` before it).
    DoubleStarSlashStarSuffix(String),
    /// `<prefix>**/*<suffix>` where `<suffix>` contains no `/` (path-aware).
    PrefixDoubleStarSlashStarSuffix {
        /// Leading literal prefix.
        prefix: String,
        /// Trailing literal suffix.
        suffix: String,
    },
    /// `**<mid>**/*<suffix>` where `<suffix>` contains no `/` (path-aware).
    DoubleStarMidDoubleStarSlashStarSuffix {
        /// Required middle literal substring.
        mid: String,
        /// Trailing literal suffix.
        suffix: String,
    },
    /// `<prefix>*<mid>*<suffix>` where `<mid>` contains `/` at byte offset `slash_offset` (path-aware).
    PrefixStarSlashMidStarSuffix {
        /// Leading literal prefix.
        prefix: String,
        /// Middle literal containing at least one `/`.
        mid: String,
        /// Byte offset of the first `/` inside `mid`.
        slash_offset: usize,
        /// Trailing literal suffix.
        suffix: String,
    },
    /// Multi-wildcard literal-anchor sequence `<prefix> (W_0 L_0 ... W_k) <suffix>` without `?` or `[...]`.
    WildAnchors {
        /// Mandatory leading literal prefix (empty when none).
        prefix: String,
        /// Mandatory trailing literal suffix (empty when none).
        suffix: String,
        /// Minimum candidate byte length required by all fixed literals.
        min_len: usize,
        /// Pre-extracted `(crosses_slash, literal, first_slash_offset)` anchor steps.
        steps: Vec<(bool, String, Option<usize>)>,
        /// Whether the trailing wildcard crosses `/` (`true` for `**`, `false` for `*`).
        tail_dstar: bool,
        /// Index of a `**` step whose literal ends with `/` followed solely by single-segment `*` non-`/` steps (`usize::MAX` when absent).
        tail_split_idx: usize,
    },
    /// General token sequence with pre-extracted literal prefix/suffix guards and precomputed anchors.
    Tokens {
        /// Mandatory leading literal prefix (empty when none).
        prefix: String,
        /// Mandatory trailing literal suffix (empty when none).
        suffix: String,
        /// Minimum candidate byte length required by fixed literals.
        min_len: usize,
        /// Remaining middle token slice after stripping `prefix` and `suffix`.
        tokens: Vec<GlobToken>,
        /// Side table of compiled character classes referenced by `GlobToken::Class`.
        classes: Vec<CharClass>,
        /// Compact fixed-width ASCII opcodes when `tokens` has no `*`/`**` and only ASCII literals (`0..128` literal, `128` any, `129 + cls` class).
        fixed_ops: Vec<u16>,
        /// Whether `fixed_ops` contains an `AnyChar` or character class capable of matching non-ASCII UTF-8 scalars.
        fixed_non_ascii_capable: bool,
        /// Pre-extracted `(token_idx, len, bytes)` ASCII literal anchors (`len <= 13`) following `Star`/`DoubleStar` tokens.
        wild_anchors: Vec<(u16, u8, [u8; 13])>,
    },
}
