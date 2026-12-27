use super::*;

thread_local! {
    /// Per-thread 1ms-anchored wall-clock second cache accelerating `RetryAfterHeader::parse_retry_after`.
    pub(crate) static HTTP_DATE_CLOCK_CACHE: UnsafeCell<HttpDateClockCache> = const {
        UnsafeCell::new(HttpDateClockCache {
            #[cfg(target_arch = "aarch64")]
            resync_deadline_ticks: 0,
            #[cfg(not(target_arch = "aarch64"))]
            clock_origin: None,
            #[cfg(not(target_arch = "aarch64"))]
            resync_ns: 0,
            anchor_sec: 0,
        })
    };
}
