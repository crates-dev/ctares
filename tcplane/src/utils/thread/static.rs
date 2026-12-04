use super::*;

/// Cached process-wide hardware parallelism count.
pub(crate) static THREAD_COUNT_CACHE: OnceLock<usize> = OnceLock::new();
