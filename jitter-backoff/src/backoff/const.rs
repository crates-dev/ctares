/// Default initial retry backoff delay in milliseconds (`100 ms`).
pub const DEFAULT_INITIAL_DELAY_MS: u64 = 100;
/// Default maximum retry backoff cap in milliseconds (`30_000 ms`).
pub const DEFAULT_MAX_DELAY_MS: u64 = 30_000;
/// Default maximum number of retry attempts (`3`).
pub const DEFAULT_MAX_RETRIES: u32 = 3;

pub(crate) const JITTER_MIX_INC: u64 = 0x9e37_79b9_7f4a_7c15;
pub(crate) const JITTER_MIX_M1: u64 = 0xbf58_476d_1ce4_e5b9;

/// Per-lane additive Weyl offsets initializing 4-lane NEON Weyl-Murmur3 bank A.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_OFF_A: [u32; 4] = [0x9e37_79b9, 0x3c6e_f372, 0xdaa6_6d2b, 0x78dd_e6e4];

/// Per-lane additive Weyl offsets initializing 4-lane NEON Weyl-Murmur3 bank B.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_OFF_B: [u32; 4] = [0x1715_609d, 0xb54c_da56, 0x5384_540f, 0xf1bb_cdc8];

/// Per-lane additive Weyl offsets initializing 4-lane NEON Weyl-Murmur3 bank C.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_OFF_C: [u32; 4] = [0x8ff3_4781, 0x2e2a_c13a, 0xcc62_3af3, 0x6a99_b4ac];

/// Per-lane additive Weyl offsets initializing 4-lane NEON Weyl-Murmur3 bank D.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_SEED_OFF_D: [u32; 4] = [0x08d1_2e65, 0xa708_a81e, 0x4540_21d7, 0xe377_9b90];

/// 32-bit golden-ratio odd Weyl step for SIMD batch jitter generation (`0x9e37_79b9`).
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(target_arch = "x86_64", not(debug_assertions))
))]
pub(crate) const SIMD_WEYL_STEP_U32: u32 = 0x9e37_79b9;

/// Odd Murmur3 fmix32 avalanche multiplier for 32-bit SIMD jitter generation (`0x85eb_ca6b`).
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(target_arch = "x86_64", not(debug_assertions))
))]
pub(crate) const SIMD_MIX_MUL_U32: u32 = 0x85eb_ca6b;

/// Maximum `cap` where `3 * cap < u32::MAX`, allowing 32x32->64 Lemire scaling in decorrelated jitter.
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(target_arch = "x86_64", not(debug_assertions))
))]
pub(crate) const DECORR_FAST_MAX_CAP: u64 = (u32::MAX as u64 - 1) / 3;

/// Exact NEON `vqdmulhq_s32` magic multiplier for `ms / 1000` (`>> 9`, exact for `0..=i32::MAX`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_DIV_1000_MAGIC: i32 = 1_099_511_628;

/// Exact SSE2 `_mm_mul_epu32` magic multiplier for `ms / 1000` (`>> 38`, exact for all `u32`).
#[cfg(all(target_arch = "x86_64", target_endian = "little"))]
pub(crate) const SSE2_DIV_1000_MAGIC: u32 = 274_877_907;

/// Milliseconds per second constant for SIMD `Duration::from_millis` vectorization.
#[cfg(all(
    any(target_arch = "aarch64", target_arch = "x86_64"),
    target_endian = "little"
))]
pub(crate) const MILLIS_PER_SEC_U32: u32 = 1_000;

/// Nanoseconds per millisecond constant for SIMD `Duration::from_millis` vectorization.
#[cfg(all(
    any(target_arch = "aarch64", target_arch = "x86_64"),
    target_endian = "little"
))]
pub(crate) const NANOS_PER_MILLI_U32: u32 = 1_000_000;

/// Nanoseconds per second upper bound for branchless `Duration::new` construction.
#[cfg(all(
    any(target_arch = "aarch64", target_arch = "x86_64"),
    target_endian = "little"
))]
pub(crate) const NANOS_PER_SEC_U32: u32 = 1_000_000_000;
