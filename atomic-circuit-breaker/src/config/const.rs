/// Basis-point denominator representing 100.00% failure rate (`10_000` bps).
pub const FAILURE_RATE_BPS_SCALE: u32 = 10_000;

/// Default consecutive failure count threshold.
pub const DEFAULT_CONSECUTIVE_FAILURE_THRESHOLD: u16 = 5;

/// Default sliding-window failure rate threshold in basis points (`50.00%`).
pub const DEFAULT_FAILURE_RATE_BPS: u32 = 5_000;

/// Default minimum calls in the sliding window before rate/count evaluation trips.
pub const DEFAULT_MINIMUM_CALLS: u64 = 10;

/// Default sliding-window length in nanoseconds (`10` seconds).
pub const DEFAULT_WINDOW_NS: u64 = 10_000_000_000;

/// Default open-state cooldown duration in nanoseconds (`30` seconds).
pub const DEFAULT_COOLDOWN_NS: u64 = 30_000_000_000;

/// Default maximum probe requests permitted in `HalfOpen`.
pub const DEFAULT_HALF_OPEN_MAX_PROBES: u16 = 3;
