use super::*;

/// Lightweight non-cryptographic 8-byte WyHash hasher for fast exact-literal lookups.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FastHasher {
    /// Running 64-bit hash state.
    pub(crate) state: u64,
}

/// Zero-size [`BuildHasher`] producing [`FastHasher`] instances.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FastBuildHasher;

/// High-throughput multi-pattern glob set with O(1) exact-literal and 64-way anchor bitmask prefiltering.
#[derive(Clone, Debug)]
pub struct GlobSet {
    /// Fast exact-literal lookup table for wildcard-free patterns.
    pub(crate) exact: HashSet<String, FastBuildHasher>,
    /// Minimum byte length among exact literals (`usize::MAX` when empty).
    pub(crate) min_exact_len: usize,
    /// Maximum byte length among exact literals (`0` when empty).
    pub(crate) max_exact_len: usize,
    /// Number of non-exact patterns inserted into this set.
    pub(crate) wildcard_count: usize,
    /// Contiguous flattened wildcard branches `(branch, path_aware)`.
    pub(crate) branches: Vec<(CompiledBranch, bool)>,
    /// Bitmask of branches `0..64` compatible with each leading candidate byte (`0..256`).
    pub(crate) first_masks: [u64; 256],
    /// Bitmask of branches `0..64` compatible with each trailing candidate byte (`0..256`).
    pub(crate) last_masks: [u64; 256],
    /// Bitmask of branches `0..64` compatible with an empty candidate string.
    pub(crate) empty_mask: u64,
}
