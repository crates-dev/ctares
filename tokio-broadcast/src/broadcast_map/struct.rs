use super::*;

/// Represents a concurrent, thread-safe map of broadcast channels, keyed by string.
///
/// This struct provides a way to manage multiple broadcast channels, each identified by a unique string,
/// allowing for dynamic creation, retrieval, and management of broadcast streams.
#[derive(Clone, Debug)]
pub struct BroadcastMap<T: BroadcastTrait>(pub(super) BroadcastMapStorage<T>);

/// Pinned zero-probe handle to a single hot broadcast channel obtained from [`BroadcastMap`].
///
/// Eliminates repeated key hashing, reader-slot fencing, and shard table probing for long-lived
/// high-frequency topics while sharing the exact underlying [`Broadcast`] ring buffer.
#[derive(Clone, Debug)]
pub struct BroadcastTopic<T: BroadcastTrait> {
    /// Underlying broadcast channel handle shared with the owning map.
    pub(super) channel: Broadcast<T>,
}

/// Single occupied entry inside a shard or open-addressing table.
#[derive(Clone, Debug)]
pub(crate) struct BroadcastSlot<T: BroadcastTrait> {
    /// Precomputed 64-bit key hash.
    pub(super) hash: u64,
    /// Compact inline-or-heap string channel key.
    pub(super) key: SmallKey,
    /// Broadcast channel sender wrapper.
    pub(super) value: Broadcast<T>,
}

/// Open-addressing hash table storing string-keyed broadcast channels within one shard.
#[derive(Clone, Debug)]
pub(crate) struct BroadcastShardTable<T: BroadcastTrait> {
    /// Active power-of-two slot capacity.
    pub(super) cap: usize,
    /// Inline 1-byte per-slot control metadata used whenever `cap <= SHARD_INLINE_CTRL_CAP`.
    pub(super) inline_ctrl: [u8; SHARD_INLINE_CTRL_CAP],
    /// Heap-backed 1-byte per-slot control metadata used only when `cap > SHARD_INLINE_CTRL_CAP`.
    pub(super) ctrl: Vec<u8>,
    /// Parallel slot records.
    pub(super) slots: Vec<Option<BroadcastSlot<T>>>,
    /// Number of occupied live entries.
    pub(super) len: usize,
    /// Number of tombstones in control metadata.
    pub(super) tombstones: usize,
}

/// Cache-line-isolated per-thread reader slot eliminating cross-core RW lock bouncing and RMW ops.
#[repr(align(128))]
pub(super) struct ReaderSlot {
    /// Non-zero OS thread token owning exclusive store access to `active` (`0` = unclaimed).
    pub(super) owner_tid: AtomicU64,
    /// Active reentrant reader nesting count updated with plain `SeqCst`/`Release` stores by `owner_tid`.
    pub(super) active: AtomicU32,
}

/// Cache-line-isolated shared fallback reader counter used only when >32 threads collide on a slot.
#[repr(align(128))]
pub(super) struct OverflowReaders {
    /// Active concurrent reader count for overflow threads.
    pub(super) readers: AtomicU32,
}

/// Cache-line-aligned shard protecting a `ShardStorage` with an asymmetric Dekker RW lock.
#[repr(align(128))]
pub(super) struct BroadcastShard<T: BroadcastTrait> {
    /// Exclusive writer flag (`0` unlocked, `1` writer active or draining readers).
    pub(super) writer_flag: AtomicU32,
    /// Atomic per-shard live channel count enabling O(1) empty-shard skipping.
    pub(super) count: AtomicUsize,
    /// Protected inline-or-table shard storage.
    pub(super) storage: UnsafeCell<ShardStorage<T>>,
}

/// Panic-safe RAII shared read guard releasing its `ReaderSlot` or `OverflowReaders` on drop.
pub(super) struct BroadcastReadGuard<'a, T: BroadcastTrait> {
    /// Target atomic reader counter released on drop.
    pub(super) counter: &'a AtomicU32,
    /// Previous nesting depth for owned-slot `store`, or `GUARD_SHARED_OVERFLOW` for `fetch_sub`.
    pub(super) owned_prev: u32,
    /// Raw pointer to the protected shard storage.
    pub(super) storage: *const ShardStorage<T>,
}

/// Panic-safe RAII exclusive write guard clearing `writer_flag` on drop.
pub(super) struct BroadcastWriteGuard<'a, T: BroadcastTrait> {
    /// Parent shard lock released on drop.
    pub(super) shard: &'a BroadcastShard<T>,
}

/// Panic-safe RAII amortized batch reader guard holding an owned `ReaderSlot` across multiple sends.
pub(super) struct BroadcastBatchGuard<'a> {
    /// Owned thread-private atomic reader nesting counter.
    pub(super) active: &'a AtomicU32,
    /// Previous nesting depth restored on release.
    pub(super) prev: u32,
    /// Whether the batch guard currently holds the reader slot active.
    pub(super) held: bool,
}

/// Fixed 64-shard concurrent map with cache-line-isolated per-thread reader slots.
pub(super) struct BroadcastShardedMap<T: BroadcastTrait> {
    /// Atomic total live channel count across all shards for O(1) `len` / `is_empty`.
    pub(super) total_len: AtomicUsize,
    /// Fixed array of 32 cache-line-isolated per-thread reader slots.
    pub(super) reader_slots: Box<[ReaderSlot; READER_SLOT_COUNT]>,
    /// Shared fallback reader counter for threads colliding past 32 active slots.
    pub(super) overflow_readers: OverflowReaders,
    /// Fixed thin-pointer array of 64 cache-line-aligned shards.
    pub(super) shards: Box<[BroadcastShard<T>; MAP_SHARD_COUNT]>,
}
