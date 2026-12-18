/// Half-scale fixed-point value in basis points (`0.5000`).
pub const BPS_HALF: u16 = 5_000;

/// Full-scale fixed-point value in basis points (`1.0000`).
pub const BPS_SCALE: u16 = 10_000;

/// Maximum addressable cell count (`u16::MAX`) across cortical columns and cells.
pub const MAX_CELLS: u16 = 65_535;

/// Default deterministic 64-bit seed (`"ENGRAM\x00\x01"`).
pub const DEFAULT_SEED: u64 = 0x454E_4752_414D_0001;

/// Maximum supported SDR width `N`.
pub const MAX_SDR_WIDTH: u16 = 16_384;

/// Default SDR width `N` (`32` blocks of `64` bits).
pub const DEFAULT_SDR_WIDTH: u16 = 2_048;

/// Default sparse block-code block size `L`.
pub const DEFAULT_BLOCK_SIZE: u16 = 64;

/// Default target active bit count `W` per SDR.
pub const DEFAULT_SDR_ACTIVE: u16 = 32;

/// Default surprise threshold in basis points for flagging an observation as anomalous.
pub const ANOMALY_THRESHOLD_BPS: u16 = 5_000;

/// Minimum allowed SDR width `N`.
pub(crate) const MIN_SDR_WIDTH: u16 = 64;

/// Default initial norepinephrine level in basis points.
pub(crate) const DEFAULT_NE_BPS: u16 = 2_000;

/// Minimum allowed sparse block size `L`.
pub(crate) const MIN_BLOCK_SIZE: u16 = 8;

/// Minimum allowed target active bit count `W`.
pub(crate) const MIN_SDR_ACTIVE: u16 = 8;

/// Default initial acetylcholine level in basis points.
pub(crate) const DEFAULT_ACH_BPS: u16 = BPS_HALF;
