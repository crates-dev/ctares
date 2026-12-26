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

/// Anchor bitmask block prefiltering a chunk of 64 wildcard branches beyond the inline 64-branch block.
#[derive(Clone, Debug)]
pub(crate) struct AnchorBlock {
    /// Bitmask of 64 branches compatible with each leading candidate byte (`0..256`).
    pub(crate) first: [u64; 256],
    /// Bitmask of 64 branches compatible with each second candidate byte (`0..256`).
    pub(crate) second: [u64; 256],
    /// Bitmask of 64 branches compatible with each penultimate candidate byte (`0..256`).
    pub(crate) penult: [u64; 256],
    /// Bitmask of 64 branches compatible with each trailing candidate byte (`0..256`).
    pub(crate) last: [u64; 256],
    /// Bitmask of 64 branches compatible with a 1-byte candidate string.
    pub(crate) len1: u64,
    /// Bitmask of 64 branches compatible with an empty candidate string.
    pub(crate) empty: u64,
    /// Bitmask of 64 branches requiring at least one `'/'` byte in the candidate.
    pub(crate) req_slash: u64,
}

/// High-throughput multi-pattern glob set with O(1) exact-literal and 4-byte + SIMD slash anchor prefiltering.
#[derive(Clone, Debug)]
pub struct GlobSet {
    /// Fast exact-literal lookup table mapping wildcard-free patterns to their earliest insertion index.
    pub(crate) exact: HashMap<String, usize, FastBuildHasher>,
    /// Minimum byte length among exact literals (`usize::MAX` when empty).
    pub(crate) min_exact_len: usize,
    /// Maximum byte length among exact literals (`0` when empty).
    pub(crate) max_exact_len: usize,
    /// Number of non-exact patterns inserted into this set.
    pub(crate) wildcard_count: usize,
    /// Total number of `add_pattern` calls made to assign stable pattern indices.
    pub(crate) pattern_count: usize,
    /// Contiguous flattened wildcard branches `(branch, path_aware, case_insensitive, pattern_index)`.
    pub(crate) branches: Vec<(CompiledBranch, bool, bool, usize)>,
    /// Bitmask of branches `0..64` compatible with each leading candidate byte (`0..256`).
    pub(crate) first_masks: [u64; 256],
    /// Bitmask of branches `0..64` compatible with each second candidate byte (`0..256`).
    pub(crate) second_masks: [u64; 256],
    /// Bitmask of branches `0..64` compatible with each penultimate candidate byte (`0..256`).
    pub(crate) penult_masks: [u64; 256],
    /// Bitmask of branches `0..64` compatible with each trailing candidate byte (`0..256`).
    pub(crate) last_masks: [u64; 256],
    /// Bitmask of branches `0..64` compatible with a 1-byte candidate string.
    pub(crate) len1_mask: u64,
    /// Bitmask of branches `0..64` compatible with an empty candidate string.
    pub(crate) empty_mask: u64,
    /// Bitmask of branches `0..64` requiring at least one `'/'` byte in the candidate.
    pub(crate) req_slash_mask: u64,
    /// Bitmask of branches `0..64` covered by the 2-byte SIMD Teddy literal prefilter.
    pub(crate) teddy_mask: u64,
    /// Number of branches registered into Teddy buckets (used for round-robin bucket assignment).
    pub(crate) teddy_count: usize,
    /// Mapping from each of the 8 Teddy buckets (`0..8`) to its covered branch bitmask in `0..64`.
    pub(crate) teddy_slots: [u64; 8],
    /// 2-byte Teddy low-nibble mask for byte 0 of each bucket's 2-byte fingerprint.
    pub(crate) teddy_lo0: [u8; 16],
    /// 2-byte Teddy high-nibble mask for byte 0 of each bucket's 2-byte fingerprint.
    pub(crate) teddy_hi0: [u8; 16],
    /// 2-byte Teddy low-nibble mask for byte 1 of each bucket's 2-byte fingerprint.
    pub(crate) teddy_lo1: [u8; 16],
    /// 2-byte Teddy high-nibble mask for byte 1 of each bucket's 2-byte fingerprint.
    pub(crate) teddy_hi1: [u8; 16],
    /// Overflow anchor bitmask blocks covering branches `64..` in 64-branch chunks.
    pub(crate) extra_masks: Vec<AnchorBlock>,
}
