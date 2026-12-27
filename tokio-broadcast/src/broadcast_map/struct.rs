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

/// Direct zero-probe cached handle to a single hot broadcast channel obtained from [`BroadcastMap`].
///
/// Eliminates repeated key hashing, reader-slot fencing, and shard probing while keeping the handle
/// compact (a single pointer) for L1-resident hot sends.
#[derive(Clone)]
pub struct TopicHandle<T: BroadcastTrait> {
    /// Underlying shared broadcast channel handle keeping the ring buffer alive.
    pub(super) channel: Broadcast<T>,
}

/// Pre-hashed topic key eliminating repeated key hashing and shard index computation on hot sends.
#[derive(Clone, Debug)]
pub struct PrehashedKey {
    /// Precomputed 64-bit hash matching [`BroadcastMap`] internal string hashing.
    pub(super) hash: u64,
    /// Precomputed shard partition index in `0..MAP_SHARD_COUNT`.
    pub(super) shard_idx: usize,
    /// Originating [`BroadcastMap`] instance ID for bound slot-hint validation (`0` when unbound).
    pub(super) map_id: u64,
    /// Structural mutation epoch of the target shard when `slot_hint` was captured (`0` when unbound).
    pub(super) shard_epoch: u64,
    /// Bound slot index (`0..2` inline, `2 + idx` overflow, or `PREHASHED_SLOT_NONE`).
    pub(super) slot_hint: u32,
    /// Compact inline-or-heap UTF-8 key bytes for exact collision verification.
    pub(super) key: SmallKey,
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

/// Open-addressing hash table stored inline inside each cache-line-aligned shard.
#[repr(C)]
pub(crate) struct BroadcastShardTable<T: BroadcastTrait> {
    /// Active power-of-two slot capacity (`0` when empty).
    pub(super) cap: u32,
    /// Number of occupied live entries.
    pub(super) len: u32,
    /// Number of tombstones in control metadata.
    pub(super) tombstones: u32,
    /// Inline 1-byte per-slot control metadata used whenever `cap <= SHARD_INLINE_CTRL_CAP`.
    pub(super) inline_ctrl: [u8; SHARD_INLINE_CTRL_CAP],
    /// Parallel slot records initialized iff `ctrl[idx] >= SLOT_OCCUPIED_BIT`.
    pub(super) slots: Box<[MaybeUninit<BroadcastSlot<T>>]>,
    /// Heap-backed 1-byte per-slot control metadata used only when `cap > SHARD_INLINE_CTRL_CAP`.
    pub(super) ctrl: Box<[u8]>,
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

/// Per-shard channel storage holding up to two channels inline on the shard cache line
/// before spilling additional entries into an open-addressing hash table.
#[repr(C)]
pub(crate) struct ShardStorage<T: BroadcastTrait> {
    /// Number of occupied entries in `inline_slots` (`0`, `1`, or `2`).
    pub(super) inline_len: u8,
    /// Two inline channel slots co-located on the shard's 128-byte cache line.
    pub(super) inline_slots: [MaybeUninit<BroadcastSlot<T>>; 2],
    /// Heap-allocated open-addressing overflow table created only when a shard holds >2 keys.
    pub(super) overflow: Option<Box<BroadcastShardTable<T>>>,
}

/// Cache-line-aligned shard protecting a `ShardStorage` with an asymmetric Dekker RW lock.
#[repr(C, align(128))]
pub(super) struct BroadcastShard<T: BroadcastTrait> {
    /// Exclusive writer flag (`0` unlocked, `1` writer active or draining readers).
    pub(super) writer_flag: AtomicU32,
    /// Atomic per-shard live channel count enabling O(1) empty-shard skipping.
    pub(super) count: AtomicUsize,
    /// Monotonic structural mutation epoch invalidating bound [`PrehashedKey`] slot hints on writes.
    pub(super) epoch: AtomicU64,
    /// Protected 2-slot inline + overflow shard storage.
    pub(super) storage: UnsafeCell<ShardStorage<T>>,
}

/// Panic-safe RAII owned-slot shared read guard releasing a thread-private `ReaderSlot` with zero branches.
pub(super) struct OwnedReadGuard<'a> {
    /// Target owned thread-private atomic reader counter.
    pub(super) counter: &'a AtomicU32,
    /// Previous nesting depth restored on drop.
    pub(super) prev: u32,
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

/// Panic-safe RAII batch write guard releasing a bitmask of locked shard `writer_flag`s on drop.
pub(super) struct BroadcastBatchWriteGuard<'a, T: BroadcastTrait> {
    /// Owning shard slice indexed by bit positions in `mask`.
    pub(super) shards: &'a [BroadcastShard<T>; MAP_SHARD_COUNT],
    /// Bitmask of currently locked shard indices (`bit i` = shard `i`).
    pub(super) mask: u128,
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
    /// Unique non-zero map instance identifier guarding bound [`PrehashedKey`] slot hints.
    pub(super) map_id: u64,
    /// Atomic total live channel count across all shards for O(1) `len` / `is_empty`.
    pub(super) total_len: AtomicUsize,
    /// Fixed array of 32 cache-line-isolated per-thread reader slots.
    pub(super) reader_slots: Box<[ReaderSlot; READER_SLOT_COUNT]>,
    /// Shared fallback reader counter for threads colliding past 32 active slots.
    pub(super) overflow_readers: OverflowReaders,
    /// Fixed thin-pointer array of 64 cache-line-aligned shards.
    pub(super) shards: Box<[BroadcastShard<T>; MAP_SHARD_COUNT]>,
}
