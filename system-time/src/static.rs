use super::*;

/// Cached process-wide locale parsed once from the `LANG` environment variable.
pub(crate) static CACHED_LANG: OnceLock<Lang> = OnceLock::new();

/// Lazily calibrated x86_64 TSC frequency in Hz shared across threads (`0` until calibrated).
#[cfg(target_arch = "x86_64")]
pub(crate) static X86_TSC_FREQ_HZ: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// Per-thread formatted timestamp cache avoiding repeated civil calendar and digit formatting.
    pub(crate) static TIME_FORMAT_CACHE: UnsafeCell<TimeFormatCache> = const {
        UnsafeCell::new(TimeFormatCache {
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            resync_deadline_ticks: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            ms_deadline_ticks: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            us_deadline_ticks: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            rfc3339_us_deadline_ticks: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            anchor_ticks: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            resync_ticks: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            ticks_to_ns_mul: 0,
            #[cfg(target_arch = "aarch64")]
            ns_bias_q32: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            ticks_to_ms_mul: 0,
            #[cfg(target_arch = "aarch64")]
            ms_bias_q32: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            anchor_subsec_ms_q32: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            ticks_to_us_mul: 0,
            #[cfg(target_arch = "aarch64")]
            us_bias_q32: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            anchor_subsec_us_q32: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            ms_to_ticks_q32: 0,
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            us_to_ticks_q32: 0,
            #[cfg(not(target_arch = "aarch64"))]
            clock_origin: None,
            #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
            resync_ns: 0,
            anchor_sec: 0,
            anchor_subsec_ns: 0,
            anchor_unix_ns: 0,
            anchor_unix_ms: 0,
            anchor_unix_us: 0,
            anchor_local_sec: 0,
            anchor_local_ms: 0,
            anchor_local_us: 0,
            formatted_sec: u64::MAX,
            tz_offset: 0,
            local_hour: 0,
            minute: 0,
            second: 0,
            ymd: (0, 0, 0),
            datetime_dot_buf: AlignedBuf {
                bytes: [0u8; DATETIME_DOT_BUF_LEN],
            },
            datetime_millis_buf: AlignedBuf {
                bytes: [0u8; DATETIME_MILLIS_BUF_LEN],
            },
            datetime_micros_buf: AlignedBuf {
                bytes: [0u8; DATETIME_MICROS_BUF_LEN],
            },
            rfc3339_micros_buf: AlignedBuf {
                bytes: [0u8; RFC3339_MICROS_BUF_LEN],
            },
            #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
            cached_ms: u64::MAX,
            #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
            cached_us: u64::MAX,
            #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
            cached_rfc_us: u64::MAX,
            rfc3339_buf: AlignedBuf {
                bytes: [0u8; RFC3339_BUF_LEN],
            },
            gmt_buf: AlignedBuf {
                bytes: [0u8; GMT_BUF_LEN],
            },
        })
    };
}
