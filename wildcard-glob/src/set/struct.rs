use super::*;

/// High-throughput multi-pattern glob set with O(1) length-gated exact-literal fast path.
#[derive(Clone, Debug, Default)]
pub struct GlobSet {
    /// Fast exact-literal lookup table for wildcard-free patterns.
    pub(crate) exact: HashSet<String>,
    /// Minimum byte length among exact literals (`usize::MAX` when empty).
    pub(crate) min_exact_len: usize,
    /// Maximum byte length among exact literals (`0` when empty).
    pub(crate) max_exact_len: usize,
    /// Compiled wildcard patterns evaluated when exact lookup misses.
    pub(crate) patterns: Vec<GlobPattern>,
}
