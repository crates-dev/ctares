use super::*;

/// Global map tracking upload status of file chunks.
///
/// Uses DashMap with XxHash3_64 for low-contention concurrent chunk tracking.
pub(crate) static UPLOADING_FILES: Lazy<ChunkStatusMap> =
    Lazy::new(|| DashMap::with_hasher(BuildHasherDefault::default()));

thread_local! {
    /// Reusable thread-local merge buffer eliminating per-merge heap and stack buffer init.
    pub(crate) static MERGE_SCRATCH_BUF: RefCell<Vec<u8>> =
        RefCell::new(Vec::with_capacity(MERGE_WRITER_CAPACITY));
    /// Reusable thread-local sequential upload cache avoiding per-file large `Vec` alloc/free churn.
    pub(crate) static SEQ_CACHE_POOL: UnsafeCell<Vec<u8>> = const { UnsafeCell::new(Vec::new()) };
    /// Reusable thread-local path buffer avoiding per-chunk `PathBuf` heap allocations.
    pub(crate) static CHUNK_PATH_SCRATCH: UnsafeCell<PathBuf> =
        const { UnsafeCell::new(PathBuf::new()) };
}
