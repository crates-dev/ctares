use super::*;

/// Per-thread cache of formatted date, datetime, GMT buffers, and 1ms-calibrated clock anchor.
pub(crate) struct TimeFormatCache {
    /// Hardware tick counter captured at last wall-clock calibration (`aarch64`).
    #[cfg(target_arch = "aarch64")]
    pub(crate) anchor_ticks: u64,
    /// Hardware tick budget (`<= 1ms` and within `anchor_sec`) before re-anchoring.
    #[cfg(target_arch = "aarch64")]
    pub(crate) resync_ticks: u64,
    /// Q32.32 fixed-point multiplier converting hardware tick deltas into nanoseconds.
    #[cfg(target_arch = "aarch64")]
    pub(crate) ticks_to_ns_mul: u64,
    /// Monotonic instant anchor for non-`aarch64` targets.
    #[cfg(not(target_arch = "aarch64"))]
    pub(crate) clock_origin: Option<Instant>,
    /// Wall-clock Unix epoch nanoseconds captured at calibration anchor.
    #[cfg(not(target_arch = "aarch64"))]
    pub(crate) anchor_unix_ns: u64,
    /// Whole Unix seconds at calibration anchor.
    pub(crate) anchor_sec: u64,
    /// Sub-second nanoseconds (`0..999_999_999`) at calibration anchor.
    pub(crate) anchor_subsec_ns: u64,
    /// Cached UTC day index for `ymd`.
    pub(crate) ymd_day: u64,
    /// Cached `(year, month, day)` triple for `ymd_day`.
    pub(crate) ymd: (u64, u64, u64),
    /// Cached UTC day index for `date_buf`.
    pub(crate) date_day: u64,
    /// Cached `YYYY-MM-DD` ASCII buffer for `date_day`.
    pub(crate) date_buf: [u8; DATE_BUF_LEN],
    /// Cached Unix second for `datetime_buf`.
    pub(crate) datetime_sec: u64,
    /// Cached `YYYY-MM-DD HH:MM:SS` ASCII buffer for `datetime_sec`.
    pub(crate) datetime_buf: [u8; DATETIME_BUF_LEN],
    /// Cached Unix second for `gmt_buf`.
    pub(crate) gmt_sec: u64,
    /// Cached RFC 1123 GMT ASCII buffer for `gmt_buf`.
    pub(crate) gmt_buf: [u8; GMT_BUF_LEN],
}
