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
}
