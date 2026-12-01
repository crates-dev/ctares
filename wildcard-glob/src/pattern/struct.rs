use super::*;

/// A compiled wildcard/path glob matcher supporting `*`, `**`, `?`, `[...]`, and `{a,b}`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GlobPattern {
    /// Original source pattern string.
    pub(crate) source: String,
    /// Whether `*` and `?` do not cross `/` path separators.
    pub(crate) path_aware: bool,
    /// Expanded compiled branches (one for patterns without braces).
    pub(crate) branches: Vec<CompiledBranch>,
}
