/// Default prime Maglev lookup table size (`65537` offers < 1% imbalance).
pub const DEFAULT_MAGLEV_TABLE_SIZE: usize = 65_537;

/// Maximum supported prime Maglev lookup table size (`2^31 - 1`, Mersenne prime fitting signed 32-bit math).
pub(crate) const MAX_MAGLEV_TABLE_SIZE: usize = i32::MAX as usize;
pub(crate) const MAGLEV_SEED_OFFSET: u64 = 0x517c_c1b7_2722_0a95;
pub(crate) const MAGLEV_SEED_SKIP: u64 = 0x9e37_79b9_7f4a_7c15;

/// Lookahead distance for prefetching Maglev lookup slots during batch routing.
pub(crate) const MAGLEV_BATCH_PREFETCH: usize = 16;

/// Maximum Maglev table byte size resolved directly in registers without a prefetch ring.
pub(crate) const MAGLEV_DIRECT_MAX_BYTES: usize = 131_072;
