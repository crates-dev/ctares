/// Per-thread cache of formatted date, datetime, and GMT timestamps keyed by Unix second/day.
pub(crate) struct TimeFormatCache {
    /// Cached UTC day index for `ymd`.
    pub(crate) ymd_day: u64,
    /// Cached `(year, month, day)` triple for `ymd_day`.
    pub(crate) ymd: (u64, u64, u64),
    /// Cached UTC day index for `date_buf`.
    pub(crate) date_day: u64,
    /// Cached `YYYY-MM-DD` ASCII buffer for `date_day`.
    pub(crate) date_buf: [u8; 10],
    /// Cached Unix second for `datetime_buf`.
    pub(crate) datetime_sec: u64,
    /// Cached `YYYY-MM-DD HH:MM:SS` ASCII buffer for `datetime_sec`.
    pub(crate) datetime_buf: [u8; 19],
    /// Cached Unix second for `gmt_buf`.
    pub(crate) gmt_sec: u64,
    /// Cached RFC 1123 GMT ASCII buffer for `gmt_sec`.
    pub(crate) gmt_buf: [u8; 29],
}
