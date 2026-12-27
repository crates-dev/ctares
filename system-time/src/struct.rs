use super::*;

/// Namespace for cached wall-clock formatting and Unix timestamp helpers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SystemClock;

/// 16-byte aligned fixed-width ASCII byte buffer enabling non-overlapping aligned `u128` reads.
#[repr(align(16))]
pub(crate) struct AlignedBuf<const N: usize> {
    /// Underlying ASCII byte array.
    pub(crate) bytes: [u8; N],
}

/// Per-thread cache of formatted date, datetime, GMT buffers, and 1ms-calibrated clock anchor.
#[repr(C)]
pub(crate) struct TimeFormatCache {
    /// Exclusive hardware tick deadline before re-anchoring (`aarch64`/`x86_64`).
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) resync_deadline_ticks: u64,
    /// Exclusive hardware tick deadline for the cached millisecond buffer (`aarch64`/`x86_64`).
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) ms_deadline_ticks: u64,
    /// Exclusive hardware tick deadline for the cached datetime microsecond buffer (`aarch64`/`x86_64`).
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) us_deadline_ticks: u64,
    /// Exclusive hardware tick deadline for the cached RFC 3339 microsecond buffer (`aarch64`/`x86_64`).
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) rfc3339_us_deadline_ticks: u64,
    /// Q32.32 fixed-point multiplier converting hardware tick deltas into nanoseconds.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) ticks_to_ns_mul: u64,
    /// Folded Q32.32 nanosecond tick bias (`-(anchor_ticks * ticks_to_ns_mul) mod 2^64`) on `aarch64`.
    #[cfg(target_arch = "aarch64")]
    pub(crate) ns_bias_q32: u64,
    /// Q32.32 fixed-point multiplier converting hardware tick deltas directly into milliseconds.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) ticks_to_ms_mul: u64,
    /// Folded Q32.32 millisecond tick bias (`anchor_subsec_ms_q32 - anchor_ticks * ticks_to_ms_mul`) on `aarch64`.
    #[cfg(target_arch = "aarch64")]
    pub(crate) ms_bias_q32: u64,
    /// Q32.32 fixed-point multiplier converting hardware tick deltas directly into microseconds.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) ticks_to_us_mul: u64,
    /// Folded Q32.32 microsecond tick bias (`anchor_subsec_us_q32 - anchor_ticks * ticks_to_us_mul`) on `aarch64`.
    #[cfg(target_arch = "aarch64")]
    pub(crate) us_bias_q32: u64,
    /// Hardware tick counter captured at last wall-clock calibration (`aarch64`/`x86_64`).
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) anchor_ticks: u64,
    /// Hardware tick budget (`<= 1ms` and within `anchor_sec`) before re-anchoring.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) resync_ticks: u64,
    /// Q32.32 fixed-point sub-second millisecond anchor avoiding chained division on millisecond calls.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) anchor_subsec_ms_q32: u64,
    /// Q32.32 fixed-point sub-second microsecond anchor avoiding chained division on microsecond calls.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) anchor_subsec_us_q32: u64,
    /// Whole Unix seconds at calibration anchor.
    pub(crate) anchor_sec: u64,
    /// Precomputed UTC Unix timestamp in nanoseconds at calibration anchor (`anchor_sec * 1e9 + anchor_subsec_ns`).
    pub(crate) anchor_unix_ns: u64,
    /// Precomputed UTC Unix timestamp in whole-second milliseconds (`anchor_sec * 1_000`).
    pub(crate) anchor_unix_ms: u64,
    /// Precomputed UTC Unix timestamp in whole-second microseconds (`anchor_sec * 1_000_000`).
    pub(crate) anchor_unix_us: u64,
    /// Precomputed local Unix timestamp in whole seconds (`anchor_sec.saturating_add(tz_offset)`).
    pub(crate) anchor_local_sec: u64,
    /// Precomputed local Unix timestamp in whole-second milliseconds (`anchor_local_sec * 1_000`).
    pub(crate) anchor_local_ms: u64,
    /// Precomputed local Unix timestamp in whole-second microseconds (`anchor_local_sec * 1_000_000`).
    pub(crate) anchor_local_us: u64,
    /// Cached `(year, month, day)` triple for `anchor_sec`.
    pub(crate) ymd: (u64, u64, u64),
    /// Cached local hour (`0..=23`) for `formatted_sec`.
    pub(crate) local_hour: u64,
    /// Cached minute (`0..=59`) for `formatted_sec`.
    pub(crate) minute: u64,
    /// Cached second (`0..=59`) for `formatted_sec`.
    pub(crate) second: u64,
    /// Cached `YYYY-MM-DD HH:MM:SS.` ASCII prefix buffer for `anchor_sec` (first 10 bytes serve as `YYYY-MM-DD`).
    pub(crate) datetime_dot_buf: AlignedBuf<DATETIME_DOT_BUF_LEN>,
    /// Cached RFC 1123 GMT ASCII buffer for `anchor_sec`.
    pub(crate) gmt_buf: AlignedBuf<GMT_BUF_LEN>,
    /// Cached RFC 3339 UTC `YYYY-MM-DDTHH:MM:SSZ` ASCII buffer for `anchor_sec`.
    pub(crate) rfc3339_buf: AlignedBuf<RFC3339_BUF_LEN>,
    /// Cached `YYYY-MM-DD HH:MM:SS.sss` ASCII buffer for the active millisecond.
    pub(crate) datetime_millis_buf: AlignedBuf<DATETIME_MILLIS_BUF_LEN>,
    /// Cached `YYYY-MM-DD HH:MM:SS.ssssss` ASCII buffer for the active microsecond.
    pub(crate) datetime_micros_buf: AlignedBuf<DATETIME_MICROS_BUF_LEN>,
    /// Cached RFC 3339 UTC `YYYY-MM-DDTHH:MM:SS.ssssssZ` ASCII buffer for the active microsecond.
    pub(crate) rfc3339_micros_buf: AlignedBuf<RFC3339_MICROS_BUF_LEN>,
    /// Q32.32 fixed-point ticks-per-millisecond multiplier avoiding 64-bit hardware division on refresh.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) ms_to_ticks_q32: u64,
    /// Q32.32 fixed-point ticks-per-microsecond multiplier avoiding 64-bit hardware division on refresh.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    pub(crate) us_to_ticks_q32: u64,
    /// Monotonic instant anchor for calibration on non-`aarch64` targets.
    #[cfg(not(target_arch = "aarch64"))]
    pub(crate) clock_origin: Option<Instant>,
    /// Nanosecond budget (`<= 1ms` and within `anchor_sec`) before re-anchoring on fallback targets.
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    pub(crate) resync_ns: u64,
    /// Sub-second nanoseconds (`0..999_999_999`) at calibration anchor.
    pub(crate) anchor_subsec_ns: u64,
    /// Unix second for which formatted buffers and H/M/S fields were populated.
    pub(crate) formatted_sec: u64,
    /// Cached UTC timezone offset in seconds for the active locale.
    pub(crate) tz_offset: u64,
    /// Sub-second millisecond (`0..=999`) currently formatted in `datetime_millis_buf` on non-HW-counter targets.
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    pub(crate) cached_ms: u64,
    /// Sub-second microsecond (`0..=999_999`) currently formatted in `datetime_micros_buf` on fallback targets.
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    pub(crate) cached_us: u64,
    /// Sub-second microsecond (`0..=999_999`) currently formatted in `rfc3339_micros_buf` on fallback targets.
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    pub(crate) cached_rfc_us: u64,
}
