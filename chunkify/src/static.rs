use super::*;

/// Global map tracking upload status of file chunks.
///
/// Uses DashMap with XxHash3_64 for low-contention concurrent chunk tracking.
pub(crate) static UPLOADING_FILES: Lazy<ChunkStatusMap> =
    Lazy::new(|| DashMap::with_hasher(BuildHasherDefault::default()));
