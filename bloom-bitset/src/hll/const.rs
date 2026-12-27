/// Minimum supported HyperLogLog precision (`16` registers).
pub const HLL_MIN_PRECISION: u8 = 4;
/// Default HyperLogLog precision (`14` -> `16384` registers, ~0.81% std error).
pub const HLL_DEFAULT_PRECISION: u8 = 14;
/// Maximum supported HyperLogLog precision (`65536` registers).
pub const HLL_MAX_PRECISION: u8 = 16;

/// Software prefetch lookahead distance for batched HyperLogLog insertions (`power of two`).
pub(crate) const HLL_BATCH_PREFETCH: usize = 16;

/// Precomputed `2^(-reg)` lookup table for portable HyperLogLog harmonic mean accumulation (`0..=64`).
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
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
