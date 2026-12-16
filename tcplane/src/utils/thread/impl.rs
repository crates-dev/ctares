use super::*;

/// Thread-count helpers for [`ThreadUtils`].
impl ThreadUtils {
    /// Gets the number of available threads for parallel processing.
    ///
    /// This function returns the number of threads that the system can execute simultaneously,
    /// which is useful for determining optimal parallelism levels.
    ///
    /// # Returns
    ///
    /// - `usize` - The number of available threads, or 1 if the value cannot be determined.
    #[inline(always)]
    pub fn get_thread_count() -> usize {
        *THREAD_COUNT_CACHE.get_or_init(|| available_parallelism().map_or(1, NonZeroUsize::get))
    }
}
