/// Minimum supported HyperLogLog precision (`16` registers).
pub const HLL_MIN_PRECISION: u8 = 4;
/// Default HyperLogLog precision (`14` -> `16384` registers, ~0.81% std error).
pub const HLL_DEFAULT_PRECISION: u8 = 14;
/// Maximum supported HyperLogLog precision (`65536` registers).
pub const HLL_MAX_PRECISION: u8 = 16;
