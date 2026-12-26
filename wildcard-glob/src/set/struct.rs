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
    /// Bitmask of branches in this block covered by the 16-bucket SIMD Teddy prefilter.
    pub(crate) teddy_mask: u64,
    /// Mapping from each of the 16 Teddy buckets (`0..16`) to its covered branch bitmask in this block.
    pub(crate) teddy_slots: [u64; 16],
}

/// Block-level 2-byte anchor summary filtering up to 64 overflow [`AnchorBlock`]s (`4,096` branches) in two L1 loads.
#[derive(Clone, Debug)]
pub(crate) struct ExtraBlockSummary {
    /// Bit `b` is set when any branch in overflow block `b` accepts leading byte `c`.
    pub(crate) first: [u64; 256],
    /// Bit `b` is set when any branch in overflow block `b` accepts trailing byte `c`.
    pub(crate) last: [u64; 256],
    /// Bit `b` is set when any branch in overflow block `b` matches a 1-byte candidate.
    pub(crate) len1: u64,
    /// Bit `b` is set when any branch in overflow block `b` matches an empty candidate.
    pub(crate) empty: u64,
}

/// Open-addressed hash slot mapping a first-segment directory prefix (e.g. `b"svc_042/"`) to a branch chain.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DirPrefixSlot {
    /// Start byte offset inside `GlobSet::dir_keys` (`u32::MAX` when empty).
    pub(crate) key_start: u32,
    /// Byte length of the key inside `GlobSet::dir_keys`.
    pub(crate) key_len: u32,
    /// Head index into `GlobSet::dir_branches` (`u32::MAX` when empty).
    pub(crate) head: u32,
    /// Tail index into `GlobSet::dir_branches` for O(1) ascending-`pat_idx` append.
    pub(crate) tail: u32,
}

/// High-throughput multi-pattern glob set with O(1) exact-literal, directory-prefix, 4-byte + SIMD slash, and 16-bucket Teddy prefiltering.
#[derive(Clone, Debug)]
pub struct GlobSet {
    /// Fast exact-literal lookup table mapping wildcard-free patterns to their earliest insertion index.
    pub(crate) exact: HashMap<String, usize, FastBuildHasher>,
    /// Minimum byte length among exact literals (`usize::MAX` when empty).
    pub(crate) min_exact_len: usize,
    /// Maximum byte length among exact literals (`0` when empty).
    pub(crate) max_exact_len: usize,
    /// Contiguous byte arena storing unique first-segment directory-prefix keys.
    pub(crate) dir_keys: Vec<u8>,
    /// Open-addressed power-of-two table mapping first-segment directory prefixes to `dir_branches` chains.
    pub(crate) dir_table: Vec<DirPrefixSlot>,
    /// 256-bit prefilter of leading bytes present among keys in `dir_table`.
    pub(crate) dir_first_bits: [u64; 4],
    /// Number of distinct directory-prefix keys stored in `dir_table`.
    pub(crate) dir_key_count: usize,
    /// Minimum byte length among keys in `dir_table` (`usize::MAX` when empty).
    pub(crate) dir_min_key_len: usize,
    /// Maximum byte length among keys in `dir_table` (`0` when empty).
    pub(crate) dir_max_key_len: usize,
    /// Case-sensitive directory-prefix wildcard branches `(branch, path_aware, pattern_index, next_in_chain)`.
    pub(crate) dir_branches: Vec<(CompiledBranch, bool, usize, u32)>,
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
    /// Bitmask of branches `0..64` covered by the 16-bucket SIMD Teddy literal prefilter.
    pub(crate) teddy_mask: u64,
    /// Number of branches registered into Teddy buckets across all blocks (used for round-robin bucket assignment).
    pub(crate) teddy_count: usize,
    /// Mapping from each of the 16 Teddy buckets (`0..16`) to its covered branch bitmask in `0..64`.
    pub(crate) teddy_slots: [u64; 16],
    /// 3-byte Teddy low-nibble masks (`[0]` = buckets `0..8`, `[1]` = buckets `8..16`) for fingerprint byte 0.
    pub(crate) teddy_lo0: [[u8; 16]; 2],
    /// 3-byte Teddy high-nibble masks (`[0]` = buckets `0..8`, `[1]` = buckets `8..16`) for fingerprint byte 0.
    pub(crate) teddy_hi0: [[u8; 16]; 2],
    /// 3-byte Teddy low-nibble masks (`[0]` = buckets `0..8`, `[1]` = buckets `8..16`) for fingerprint byte 1.
    pub(crate) teddy_lo1: [[u8; 16]; 2],
    /// 3-byte Teddy high-nibble masks (`[0]` = buckets `0..8`, `[1]` = buckets `8..16`) for fingerprint byte 1.
    pub(crate) teddy_hi1: [[u8; 16]; 2],
    /// 3-byte Teddy low-nibble masks (`[0]` = buckets `0..8`, `[1]` = buckets `8..16`) for fingerprint byte 2.
    pub(crate) teddy_lo2: [[u8; 16]; 2],
    /// 3-byte Teddy high-nibble masks (`[0]` = buckets `0..8`, `[1]` = buckets `8..16`) for fingerprint byte 2.
    pub(crate) teddy_hi2: [[u8; 16]; 2],
    /// Overflow anchor bitmask blocks covering branches `64..` in 64-branch chunks.
    pub(crate) extra_masks: Vec<AnchorBlock>,
    /// Block-level 2-byte summary tables indexing `extra_masks` in 64-block chunks (`4,096` branches per summary).
    pub(crate) extra_summaries: Vec<ExtraBlockSummary>,
}
