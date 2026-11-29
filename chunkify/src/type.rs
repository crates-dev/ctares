use super::*;

/// Type alias for chunk status tracking map.
///
/// Uses DashMap with XxHash3_64 for concurrent chunk status tracking.
pub(crate) type ChunkStatusMap = DashMap<String, ChunkUploadState, BuildHasherDefault<XxHash3_64>>;
