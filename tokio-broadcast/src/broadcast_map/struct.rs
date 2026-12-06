use super::*;

/// Represents a concurrent, thread-safe map of broadcast channels, keyed by string.
///
/// This struct provides a way to manage multiple broadcast channels, each identified by a unique string,
/// allowing for dynamic creation, retrieval, and management of broadcast streams.
#[derive(Clone, Debug)]
pub struct BroadcastMap<T: BroadcastTrait>(pub(super) BroadcastMapStorage<T>);

/// Single occupied entry inside a `BroadcastShardTable`.
#[derive(Clone, Debug)]
pub(super) struct BroadcastSlot<T: BroadcastTrait> {
    /// Precomputed 64-bit key hash.
    pub(super) hash: u64,
    /// Owned string channel key.
    pub(super) key: String,
    /// Broadcast channel sender wrapper.
    pub(super) value: Broadcast<T>,
}

/// Open-addressing hash table storing string-keyed broadcast channels within one shard.
#[derive(Clone, Debug)]
pub(super) struct BroadcastShardTable<T: BroadcastTrait> {
    /// 1-byte per-slot control metadata (`0` empty, `1` tombstone, `0x80|h2` occupied).
    pub(super) ctrl: Vec<u8>,
    /// Parallel slot records.
    pub(super) slots: Vec<Option<BroadcastSlot<T>>>,
    /// Number of occupied live entries.
    pub(super) len: usize,
    /// Number of tombstones in `ctrl`.
    pub(super) tombstones: usize,
}

/// Cache-line-aligned shard protecting a `BroadcastShardTable` with an inline Acquire/Release RW lock.
#[repr(align(128))]
pub(super) struct BroadcastShard<T: BroadcastTrait> {
    /// Bit 0 (`RW_WRITER_BIT`) marks an active/draining writer; upper bits count active readers.
    pub(super) state: AtomicU32,
    /// Protected open-addressing shard table.
    pub(super) table: UnsafeCell<BroadcastShardTable<T>>,
}

/// Panic-safe RAII shared read guard for `BroadcastShard`.
pub(super) struct BroadcastReadGuard<'a, T: BroadcastTrait> {
    /// Parent shard lock released on drop.
    pub(super) shard: &'a BroadcastShard<T>,
    /// Raw pointer to the protected table.
    pub(super) table: *const BroadcastShardTable<T>,
}

/// Panic-safe RAII exclusive write guard for `BroadcastShard`.
pub(super) struct BroadcastWriteGuard<'a, T: BroadcastTrait> {
    /// Parent shard lock released on drop.
    pub(super) shard: &'a BroadcastShard<T>,
}

/// Fixed 16-shard concurrent map backing `BroadcastMap<T>`.
pub(super) struct BroadcastShardedMap<T: BroadcastTrait> {
    /// Fixed array of 16 cache-line-aligned shards.
    pub(super) shards: Box<[BroadcastShard<T>]>,
}
