/// Minimum supported HyperLogLog precision (`16` registers).
pub const HLL_MIN_PRECISION: u8 = 4;
/// Default HyperLogLog precision (`14` -> `16384` registers, ~0.81% std error).
pub const HLL_DEFAULT_PRECISION: u8 = 14;
/// Maximum supported HyperLogLog precision (`65536` registers).
pub const HLL_MAX_PRECISION: u8 = 16;

/// Software prefetch lookahead distance for batched HyperLogLog insertions (`power of two`).
pub(crate) const HLL_BATCH_PREFETCH: usize = 16;

/// NEON lookup table mapping HLL register values `0..=7` to exact `2^(7 - r)` fixed-point weights.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
pub(crate) const HLL_LUT_HI: [u8; 16] = [128, 64, 32, 16, 8, 4, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0];

/// NEON lookup table mapping HLL register values `8..=15` to exact `2^(15 - r)` fixed-point weights.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
pub(crate) const HLL_LUT_LO: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 128, 64, 32, 16, 8, 4, 2, 1];

/// Precomputed `2^(-reg)` lookup table for HyperLogLog harmonic mean accumulation (`0..=64`).
#[cfg(not(target_arch = "x86_64"))]
pub(crate) const HLL_POW2_NEG: [f64; 65] = {
    let mut table: [f64; 65] = [0.0; 65];
    let mut i: usize = 0;
    let mut val: f64 = 1.0;
    while i < 65 {
        table[i] = val;
        val *= 0.5;
        i += 1;
    }
    table
};
