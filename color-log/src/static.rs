use super::*;

/// Process-wide cache of open append-mode log file descriptors keyed by `(base_path, dir)`.
pub(crate) static LOG_FILE_CACHE: OnceLock<Mutex<Vec<CachedLogFile>>> = OnceLock::new();

thread_local! {
    /// Per-thread 1-second timestamp and 1-day date string cache.
    pub(crate) static LOG_TIME_CACHE: UnsafeCell<LogTimeCache> = const {
        UnsafeCell::new(LogTimeCache {
            sec: u64::MAX,
            ts_buf: [0u8; 20],
            day: u64::MAX,
            date_buf: [0u8; 10],
        })
    };
}
