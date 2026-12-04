use super::*;

/// Cached process-wide locale parsed once from the `LANG` environment variable.
pub(crate) static CACHED_LANG: OnceLock<Lang> = OnceLock::new();

thread_local! {
    /// Per-thread formatted timestamp cache avoiding repeated civil calendar and digit formatting.
    pub(crate) static TIME_FORMAT_CACHE: RefCell<TimeFormatCache> = const { RefCell::new(TimeFormatCache::new()) };
}
