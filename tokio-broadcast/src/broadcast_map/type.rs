use super::*;

/// A concurrent, thread-safe map where keys are strings and values are broadcast channels.
pub type DashMapStringBroadcast<T> = DashMap<String, Broadcast<T>, BuildHasherDefault<XxHash3_64>>;

/// Internal sharded open-addressing storage for `BroadcastMap`.
pub(super) type BroadcastMapStorage<T> = BroadcastShardedMap<T>;
