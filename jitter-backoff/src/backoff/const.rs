/// Default initial retry backoff delay in milliseconds (`100 ms`).
pub const DEFAULT_INITIAL_DELAY_MS: u64 = 100;
/// Default maximum retry backoff cap in milliseconds (`30_000 ms`).
pub const DEFAULT_MAX_DELAY_MS: u64 = 30_000;
/// Default maximum number of retry attempts (`3`).
pub const DEFAULT_MAX_RETRIES: u32 = 3;

pub(crate) const JITTER_MIX_INC: u64 = 0x9e37_79b9_7f4a_7c15;
pub(crate) const JITTER_MIX_M1: u64 = 0xbf58_476d_1ce4_e5b9;

/// Per-lane additive Weyl offsets initializing 4-lane NEON `xoshiro128++` bank A.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_OFF_A: [u32; 4] = [0x9e37_79b9, 0x3c6e_f372, 0xdaa6_6d2b, 0x78dd_e6e4];

/// Per-lane XOR salts initializing 4-lane NEON `xoshiro128++` bank A.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_SALT_A: [u32; 4] = [0xbf58_476d, 0x94d0_49bb, 0x517c_c1b7, 0x2722_0a95];

/// Per-lane additive Weyl offsets initializing 4-lane NEON `xoshiro128++` bank B.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_OFF_B: [u32; 4] = [0x1715_609d, 0xb54c_da56, 0x5384_540f, 0xf1bb_cdc8];

/// Per-lane XOR salts initializing 4-lane NEON `xoshiro128++` bank B.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_SALT_B: [u32; 4] = [0x6c62_272e, 0x07bb_0142, 0xe703_7ed1, 0xa0b4_28db];

/// Per-lane additive Weyl offsets initializing 4-lane NEON `xoshiro128++` bank C.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_OFF_C: [u32; 4] = [0x8ff3_4781, 0x2e2a_c13a, 0xcc62_3af3, 0x6a99_b4ac];

/// Per-lane XOR salts initializing 4-lane NEON `xoshiro128++` bank C.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_SALT_C: [u32; 4] = [0xd6e8_feb8, 0x5851_f42d, 0x2545_f491, 0x9e37_79b1];

/// Per-lane additive Weyl offsets initializing 4-lane NEON `xoshiro128++` bank D.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_OFF_D: [u32; 4] = [0x08d1_2e65, 0xa708_a81e, 0x4540_21d7, 0xe377_9b90];

/// Per-lane XOR salts initializing 4-lane NEON `xoshiro128++` bank D.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_SALT_D: [u32; 4] = [0x85eb_ca6b, 0xc2b2_ae35, 0x27d4_eb2f, 0x1656_67b1];

/// Maximum `cap` where `3 * cap < u32::MAX`, allowing 32x32->64 Lemire scaling in decorrelated jitter.
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(target_arch = "x86_64", not(debug_assertions))
))]
pub(crate) const DECORR_FAST_MAX_CAP: u64 = (u32::MAX as u64 - 1) / 3;
