/// FNV-1a 64-bit prime multiplier.
pub(crate) const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

/// First SplitMix64 right-shift distance.
pub(crate) const HASH_SHIFT_A: u32 = 30;

/// Second SplitMix64 right-shift distance.
pub(crate) const HASH_SHIFT_B: u32 = 27;

/// Third SplitMix64 right-shift distance.
pub(crate) const HASH_SHIFT_C: u32 = 31;

/// SplitMix64 additive Weyl sequence increment.
pub(crate) const SPLITMIX_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

/// First SplitMix64 avalanche multiplier.
pub(crate) const SPLITMIX_MUL_A: u64 = 0xBF58_476D_1CE4_E5B9;

/// Second SplitMix64 avalanche multiplier.
pub(crate) const SPLITMIX_MUL_B: u64 = 0x94D0_49BB_1331_11EB;

/// Shift used to extract the high 32 bits from a 64-bit sample.
pub(crate) const HIGH_WORD_SHIFT: u32 = 32;

/// FNV-1a 64-bit offset basis.
pub(crate) const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
