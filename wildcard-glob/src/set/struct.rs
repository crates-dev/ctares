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

/// Deferred unconstrained (`None`) anchor bitmask accumulators used during batch [`GlobSet::compile`].
#[derive(Debug, Default)]
pub(crate) struct DeferredWildMasks {
    /// Deferred `(first, second, penult, last)` wild masks for inline block 0.
    pub(crate) block0: [u64; 4],
    /// Deferred wild masks per overflow [`AnchorBlock`].
    pub(crate) extra: Vec<[u64; 4]>,
    /// Deferred `(first, last)` wild masks per [`ExtraBlockSummary`].
    pub(crate) summary: Vec<[u64; 2]>,
}

/// Open-addressed hash slot mapping a static directory prefix (1-segment or 2-segment) to an inline matcher or branch chain.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DirPrefixSlot {
    /// Inline directory-prefix key bytes for keys of length `<= 16`, eliminating `keys` arena chases.
    pub(crate) inline_key: [u8; 16],
    /// Inline suffix bytes for single-branch fast matching (`<= 8` bytes), eliminating `String` heap chases.
    pub(crate) inline_suf: [u8; 8],
    /// Start byte offset inside `DirPrefixIndex::keys` (`u32::MAX` when empty).
    pub(crate) key_start: u32,
    /// Byte length of the key inside `DirPrefixIndex::keys`.
    pub(crate) key_len: u32,
    /// Head index into `DirPrefixIndex::branches` (`u32::MAX` when empty).
    pub(crate) head: u32,
    /// Tail index into `DirPrefixIndex::branches` for O(1) ascending-`pat_idx` append.
    pub(crate) tail: u32,
    /// 64-bit folded bitmask (`byte & 63`) of allowed trailing bytes across branches in this slot.
    pub(crate) last_mask: u64,
    /// 64-bit folded bitmask (`byte & 63`) of allowed penultimate bytes across branches in this slot.
    pub(crate) penult_mask: u64,
    /// Inline fast-match tag (`0` = fallback to `branches`, `1..=5` = direct single-branch matcher).
    pub(crate) fast_kind: u8,
    /// Byte length of `inline_suf` (`0..=8`) when `fast_kind != 0`.
    pub(crate) suf_len: u8,
}

/// Reusable O(1) open-addressed static directory-prefix dispatch table (1-segment or 2-segment).
#[derive(Clone, Debug)]
pub(crate) struct DirPrefixIndex {
    /// Contiguous byte arena storing unique directory-prefix keys.
    pub(crate) keys: Vec<u8>,
    /// Open-addressed power-of-two table mapping directory prefixes to inline slots and `branches` chains.
    pub(crate) table: Vec<DirPrefixSlot>,
    /// 256-bit prefilter of leading bytes present among keys in `table`.
    pub(crate) first_bits: [u64; 4],
    /// 256-bit prefilter of second bytes present among keys in `table`.
    pub(crate) second_bits: [u64; 4],
    /// 256-bit 2-byte trailing suffix-pair hash prefilter across all branches in `table`.
    pub(crate) all_last2_bits: [u64; 4],
    /// Union 64-bit folded bitmask (`byte & 63`) of allowed trailing bytes across all branches in `table`.
    pub(crate) all_last_mask: u64,
    /// Union 64-bit folded bitmask (`byte & 63`) of allowed penultimate bytes across all branches in `table`.
    pub(crate) all_penult_mask: u64,
    /// Number of distinct directory-prefix keys stored in `table`.
    pub(crate) key_count: usize,
    /// Minimum byte length among keys in `table` (`usize::MAX` when empty).
    pub(crate) min_key_len: usize,
    /// Maximum byte length among keys in `table` (`0` when empty).
    pub(crate) max_key_len: usize,
    /// Case-sensitive directory-prefix wildcard branches `(branch, path_aware, pattern_index, next_in_chain)`.
    pub(crate) branches: Vec<(CompiledBranch, bool, usize, u32)>,
}

/// Hoisted 8-bucket folded 3-byte SIMD Teddy prefilter loaded once across an entire candidate batch.
pub(crate) struct HoistedTeddy8<'a> {
    /// Scalar low-nibble mask for fingerprint byte 0.
    pub(crate) lo0: &'a [u8; 16],
    /// Scalar high-nibble mask for fingerprint byte 0.
    pub(crate) hi0: &'a [u8; 16],
    /// Scalar low-nibble mask for fingerprint byte 1.
    pub(crate) lo1: &'a [u8; 16],
    /// Scalar high-nibble mask for fingerprint byte 1.
    pub(crate) hi1: &'a [u8; 16],
    /// Scalar low-nibble mask for fingerprint byte 2.
    pub(crate) lo2: &'a [u8; 16],
    /// Scalar high-nibble mask for fingerprint byte 2.
    pub(crate) hi2: &'a [u8; 16],
    /// Hoisted NEON low-nibble vector for byte 0.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    pub(crate) vlo0: uint8x16_t,
    /// Hoisted NEON high-nibble vector for byte 0.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    pub(crate) vhi0: uint8x16_t,
    /// Hoisted NEON low-nibble vector for byte 1.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    pub(crate) vlo1: uint8x16_t,
    /// Hoisted NEON high-nibble vector for byte 1.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    pub(crate) vhi1: uint8x16_t,
    /// Hoisted NEON low-nibble vector for byte 2.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    pub(crate) vlo2: uint8x16_t,
    /// Hoisted NEON high-nibble vector for byte 2.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    pub(crate) vhi2: uint8x16_t,
    /// Hoisted AVX2 low-nibble vector for byte 0.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    pub(crate) vlo0_256: __m256i,
    /// Hoisted AVX2 high-nibble vector for byte 0.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    pub(crate) vhi0_256: __m256i,
    /// Hoisted AVX2 low-nibble vector for byte 1.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    pub(crate) vlo1_256: __m256i,
    /// Hoisted AVX2 high-nibble vector for byte 1.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    pub(crate) vhi1_256: __m256i,
    /// Hoisted AVX2 low-nibble vector for byte 2.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    pub(crate) vlo2_256: __m256i,
    /// Hoisted AVX2 high-nibble vector for byte 2.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    pub(crate) vhi2_256: __m256i,
    /// Hoisted SSSE3 low-nibble vector for byte 0.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    pub(crate) vlo0_128: __m128i,
    /// Hoisted SSSE3 high-nibble vector for byte 0.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    pub(crate) vhi0_128: __m128i,
    /// Hoisted SSSE3 low-nibble vector for byte 1.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    pub(crate) vlo1_128: __m128i,
    /// Hoisted SSSE3 high-nibble vector for byte 1.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    pub(crate) vhi1_128: __m128i,
    /// Hoisted SSSE3 low-nibble vector for byte 2.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    pub(crate) vlo2_128: __m128i,
    /// Hoisted SSSE3 high-nibble vector for byte 2.
    #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
    pub(crate) vhi2_128: __m128i,
}

/// High-throughput multi-pattern glob set with O(1) exact-literal, 1/2-segment directory-prefix, 4-byte + SIMD slash, and hoisted 16-bucket Teddy prefiltering.
#[derive(Clone, Debug)]
pub struct GlobSet {
    /// Fast exact-literal lookup table mapping wildcard-free patterns to their earliest insertion index.
    pub(crate) exact: HashMap<String, usize, FastBuildHasher>,
    /// Minimum byte length among exact literals (`usize::MAX` when empty).
    pub(crate) min_exact_len: usize,
    /// Maximum byte length among exact literals (`0` when empty).
    pub(crate) max_exact_len: usize,
    /// O(1) dispatch table for 1-segment static directory prefixes (e.g. `b"svc_042/"`).
    pub(crate) dir1: DirPrefixIndex,
    /// O(1) dispatch table for 2-segment static directory prefixes (e.g. `b"svc_042/api/"`).
    pub(crate) dir2: DirPrefixIndex,
    /// 256-bit union 2-byte trailing suffix-pair hash filter across `exact`, `dir1`, and `dir2`.
    pub(crate) dir_exact_last2: [u64; 4],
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
    /// Folded 8-bucket Teddy union (`group 0 | group 1`) low-nibble mask for byte 0.
    pub(crate) teddy_fold_lo0: [u8; 16],
    /// Folded 8-bucket Teddy union (`group 0 | group 1`) high-nibble mask for byte 0.
    pub(crate) teddy_fold_hi0: [u8; 16],
    /// Folded 8-bucket Teddy union (`group 0 | group 1`) low-nibble mask for byte 1.
    pub(crate) teddy_fold_lo1: [u8; 16],
    /// Folded 8-bucket Teddy union (`group 0 | group 1`) high-nibble mask for byte 1.
    pub(crate) teddy_fold_hi1: [u8; 16],
    /// Folded 8-bucket Teddy union (`group 0 | group 1`) low-nibble mask for byte 2.
    pub(crate) teddy_fold_lo2: [u8; 16],
    /// Folded 8-bucket Teddy union (`group 0 | group 1`) high-nibble mask for byte 2.
    pub(crate) teddy_fold_hi2: [u8; 16],
    /// Overflow anchor bitmask blocks covering branches `64..` in 64-branch chunks.
    pub(crate) extra_masks: Vec<AnchorBlock>,
    /// Block-level 2-byte summary tables indexing `extra_masks` in 64-block chunks (`4,096` branches per summary).
    pub(crate) extra_summaries: Vec<ExtraBlockSummary>,
}
