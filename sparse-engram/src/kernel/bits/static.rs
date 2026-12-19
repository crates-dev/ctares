use super::*;

/// Monotonic atomic counter assigning a process-unique instance ID to every [`InvertedBitIndex`].
pub(crate) static NEXT_INDEX_INSTANCE_ID: AtomicU64 = AtomicU64::new(1);
