use super::*;

/// Process-wide sharded cache of open append-mode log file descriptors keyed by `(base_path, dir)`.
pub(crate) static LOG_FILE_CACHE: OnceLock<Box<[LogFileCacheShard; LOG_CACHE_SHARDS]>> =
    OnceLock::new();

thread_local! {
    /// Per-thread 1-second timestamp and 1-day date string cache.
    pub(crate) static LOG_TIME_CACHE: UnsafeCell<LogTimeCache> = const {
        UnsafeCell::new(LogTimeCache {
            #[cfg(target_arch = "aarch64")]
            anchor_ticks: 0,
            #[cfg(target_arch = "aarch64")]
            resync_ticks: 0,
            #[cfg(target_arch = "aarch64")]
            utc_day: 0,
            day: u64::MAX,
            date_buf: [0u8; 10],
        })
    };

    /// Per-thread page-aligned ring buffer batching buffered log records before flushing to disk.
    pub(crate) static THREAD_LOG_RING: UnsafeCell<ThreadLogRingBuffer> = const {
        UnsafeCell::new(ThreadLogRingBuffer {
            buf: [0u8; TLS_LOG_RING_CAPACITY],
            len: 0,
            base_path: String::new(),
            dir: String::new(),
            limit_file_size: DEFAULT_LOG_FILE_SIZE,
        })
    };
}
