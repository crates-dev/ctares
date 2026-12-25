use super::*;

/// Compiled character class with O(1) 128-bit ASCII bitset and fallback non-ASCII ranges.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CharClass {
    /// Pre-negated bitset for ASCII codes `0..=63`.
    pub(crate) ascii_lo: u64,
    /// Pre-negated bitset for ASCII codes `64..=127`.
    pub(crate) ascii_hi: u64,
    /// Whether non-ASCII match results are inverted (`[!...]`).
    pub(crate) negated: bool,
    /// Inclusive non-ASCII character ranges `(start, end)`.
    pub(crate) non_ascii: Vec<(char, char)>,
}

/// A compiled wildcard/path glob matcher supporting `*`, `**`, `?`, `[...]`, and `{a,b}`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GlobPattern {
    /// Original source pattern string.
    pub(crate) source: String,
    /// Whether `*` and `?` do not cross `/` path separators.
    pub(crate) path_aware: bool,
    /// Whether ASCII letter matching is case-insensitive.
    pub(crate) case_insensitive: bool,
    /// Minimum byte length required by at least one compiled branch.
    pub(crate) min_len: usize,
    /// 128-bit ASCII bitset (low 64 codes) of leading candidate bytes compatible with at least one branch.
    pub(crate) first_ascii_lo: u64,
    /// 128-bit ASCII bitset (high 64 codes) of leading candidate bytes compatible with at least one branch.
    pub(crate) first_ascii_hi: u64,
    /// 128-bit ASCII bitset (low 64 codes) of trailing candidate bytes compatible with at least one branch.
    pub(crate) last_ascii_lo: u64,
    /// 128-bit ASCII bitset (high 64 codes) of trailing candidate bytes compatible with at least one branch.
    pub(crate) last_ascii_hi: u64,
    /// Expanded compiled branches (one for patterns without braces).
    pub(crate) branches: Vec<CompiledBranch>,
}
