use super::*;

/// Cached process-wide locale parsed once from the `LANG` environment variable.
pub(crate) static CACHED_LANG: OnceLock<Lang> = OnceLock::new();

thread_local! {
    /// Per-thread formatted timestamp cache avoiding repeated civil calendar and digit formatting.
    pub(crate) static TIME_FORMAT_CACHE: UnsafeCell<TimeFormatCache> = const {
        UnsafeCell::new(TimeFormatCache {
            #[cfg(target_arch = "aarch64")]
            anchor_ticks: 0,
            #[cfg(target_arch = "aarch64")]
            resync_ticks: 0,
            #[cfg(target_arch = "aarch64")]
            ticks_to_ns_mul: 0,
            #[cfg(not(target_arch = "aarch64"))]
            clock_origin: None,
            #[cfg(not(target_arch = "aarch64"))]
            resync_ns: 0,
            anchor_sec: 0,
            anchor_subsec_ns: 0,
            formatted_sec: u64::MAX,
            tz_offset: 0,
            local_hour: 0,
            minute: 0,
            second: 0,
            ymd: (0, 0, 0),
            date_buf: [0u8; DATE_BUF_LEN],
            datetime_buf: [0u8; DATETIME_BUF_LEN],
            gmt_buf: [0u8; GMT_BUF_LEN],
        })
    };
}
