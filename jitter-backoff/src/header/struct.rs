#[cfg(not(target_arch = "aarch64"))]
use super::*;

/// Namespace for parsing RFC 9110 `Retry-After` HTTP header values.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RetryAfterHeader;

/// Per-thread 1ms-anchored Unix second cache avoiding per-call `SystemTime::now()` syscalls.
pub(crate) struct HttpDateClockCache {
    /// Exclusive ARM64 virtual counter deadline before re-anchoring against `SystemTime::now()`.
    #[cfg(target_arch = "aarch64")]
    pub(crate) resync_deadline_ticks: u64,
    /// Monotonic calibration anchor on non-`aarch64` targets.
    #[cfg(not(target_arch = "aarch64"))]
    pub(crate) clock_origin: Option<Instant>,
    /// Remaining nanosecond validity budget before re-anchoring on non-`aarch64` targets.
    #[cfg(not(target_arch = "aarch64"))]
    pub(crate) resync_ns: u64,
    /// Whole Unix seconds captured at the most recent anchor.
    pub(crate) anchor_sec: u64,
}
