/// Byte width of a 64-bit word chunk during fast hashing.
pub(crate) const WORD_BYTES: usize = 8;

/// Primary odd golden-ratio mixing multiplier.
pub(crate) const MIX_PRIME_A: u64 = 0x9E37_79B9_7F4A_7C15;

/// Secondary WyHash mixing multiplier.
pub(crate) const MIX_PRIME_B: u64 = 0xBF58_476D_1CE4_E5B9;

/// Final WyHash avalanche multiplier.
pub(crate) const MIX_PRIME_C: u64 = 0x94D0_49BB_1331_11EB;

/// Rotation count applied when folding scalar integers into the hash accumulator.
pub(crate) const MIX_ROTATE_BITS: u32 = 27;
