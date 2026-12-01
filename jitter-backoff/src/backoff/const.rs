/// Default initial retry backoff delay in milliseconds (`100 ms`).
pub const DEFAULT_INITIAL_DELAY_MS: u64 = 100;
/// Default maximum retry backoff cap in milliseconds (`30_000 ms`).
pub const DEFAULT_MAX_DELAY_MS: u64 = 30_000;
/// Default maximum number of retry attempts (`3`).
pub const DEFAULT_MAX_RETRIES: u32 = 3;

pub(crate) const JITTER_MIX_INC: u64 = 0x9e37_79b9_7f4a_7c15;
pub(crate) const JITTER_MIX_M1: u64 = 0xbf58_476d_1ce4_e5b9;
pub(crate) const JITTER_MIX_M2: u64 = 0x94d0_49bb_1331_11eb;
