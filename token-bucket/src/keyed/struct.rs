use super::*;

/// Compact per-key atomic state stored inside a `KeyedRateLimiter` shard.
#[repr(C)]
#[derive(Debug)]
pub(crate) struct KeyEntry {
    /// Algorithm-specific lock-free atomic state word.
    pub(crate) state: AtomicU64,
    /// Last monotonic access timestamp in nanoseconds for bounded LRU eviction.
    pub(crate) last_seen_ns: AtomicU64,
}

/// Cache-line-isolated per-key atomic entry eliminating false sharing in contended shards.
#[repr(align(128))]
#[derive(Debug)]
pub(crate) struct PaddedKeyEntry {
    /// Inner per-key atomic state and access timestamp.
    pub(crate) entry: KeyEntry,
}

/// Compact 24-byte SSO UTF-8 key storing keys `<= 22` bytes inline without heap allocation or pointer chasing.
#[derive(Clone)]
pub struct InlineKey {
    /// Encapsulated inline-or-heap UTF-8 storage.
    pub(crate) repr: InlineKeyRepr,
}

/// Pre-hashed rate-limit key token storing a precomputed digest, shard index, and immutable slot hint.
///
/// Eliminates repeated key hashing, shard index computation, and open-addressing probes on hot
/// [`KeyedRateLimiter`] calls while remaining safe across shard resizes, evictions, and distinct limiters.
#[derive(Clone, Debug)]
pub struct PrehashedKey<K> {
    /// Precomputed 64-bit key digest matching the originating limiter's seeded hasher.
    pub(crate) hash: u64,
    /// Precomputed shard partition index in `0..KEYED_SHARD_COUNT`.
    pub(crate) shard_idx: usize,
    /// Originating limiter's 64-bit hash seed verifying cross-limiter compatibility.
    pub(crate) limiter_seed: u64,
    /// Immutable speculative slot index (`0..2` inline, `2 + idx` overflow, or `SLOT_HINT_NONE`).
    pub(crate) slot_hint: u32,
    /// Owned key value for exact collision verification and cold insertion fallback.
    pub(crate) key: K,
}

/// Read-only key metadata stored inside a shard slot.
#[derive(Debug)]
pub(crate) struct ShardKey<K> {
    /// Precomputed 64-bit hash of `key` avoiding redundant re-hashing on probe or rehash.
    pub(crate) hash: u64,
    /// Owned key value.
    pub(crate) key: K,
}

/// Co-located key metadata and mutable atomic entry sharing one cache line on uncontended shards.
#[repr(C)]
#[derive(Debug)]
pub(crate) struct ShardSlot<K> {
    /// Precomputed hash and owned key value.
    pub(crate) key: ShardKey<K>,
    /// Per-key atomic rate-limit state and access timestamp.
    pub(crate) entry: KeyEntry,
}

/// Zero-dependency open-addressing shard map with 2 inline slots and co-located overflow entries.
#[repr(C)]
pub(crate) struct ShardMap<K> {
    /// Active power-of-two overflow slot capacity (`0` when all entries fit in `inline_slots`).
    pub(crate) cap: u32,
    /// Total number of live keys stored across `inline_slots` and overflow slots.
    pub(crate) len: u32,
    /// Number of tombstone markers currently present in overflow control metadata.
    pub(crate) tombstones: u32,
    /// Rolling clock-sweep cursor for O(1) bounded eviction on large shards.
    pub(crate) evict_cursor: u32,
    /// Number of occupied inline slots (`0`, `1`, or `2`; cleared to `0` on padded promotion).
    pub(crate) inline_len: u8,
    /// Inline 1-byte control metadata used directly whenever `cap <= SHARD_INLINE_CTRL_CAP`.
    pub(crate) inline_ctrl: [u8; SHARD_INLINE_CTRL_CAP],
    /// Two inline `(key, entry)` slots avoiding heap indirection on 1–2 key shards.
    pub(crate) inline_slots: [MaybeUninit<ShardSlot<K>>; SHARD_INLINE_SLOTS],
    /// Co-located overflow `(key, entry)` storage initialized iff `ctrl[idx] >= SLOT_OCCUPIED_BIT`.
    pub(crate) slots: Box<[MaybeUninit<ShardSlot<K>>]>,
    /// Cache-line-isolated 128-byte atomic state storage allocated on demand for contended shards.
    pub(crate) padded: Box<[PaddedKeyEntry]>,
    /// Heap-backed 1-byte per-slot control metadata used only when `cap > SHARD_INLINE_CTRL_CAP`.
    pub(crate) ctrl: Box<[u8]>,
}

/// Compact single-cache-line (64B for `String`/`InlineKey`) thread-private hot-key permit lease.
#[repr(C)]
pub(crate) struct LeaseState<K> {
    /// Earliest valid monotonic timestamp in nanoseconds for this lease.
    pub(crate) anchor_ns: u64,
    /// Valid monotonic timestamp span (`valid_until_ns - anchor_ns`) enabling a single-compare check.
    pub(crate) valid_span_ns: u64,
    /// Remaining global quota observed immediately after the batched debit.
    pub(crate) base_remaining: u64,
    /// Cached reset timing in nanoseconds captured at lease acquisition.
    pub(crate) reset_after_ns: u64,
    /// Packed `(exact_reset << 31) | (bound << 30) | remaining_lease` control word.
    pub(crate) lease_word: u32,
    /// Low 32 bits of limiter `global_epoch` captured at lease acquisition (`0` = invalid).
    pub(crate) global_epoch: u32,
    /// Owned copy of the leased key initialized iff `(lease_word & LEASE_WORD_BOUND) != 0`.
    pub(crate) key: MaybeUninit<K>,
}

/// 4-way inline + lazily allocated 4096-slot 4-way set-associative thread-private lease cache.
pub(crate) struct LeaseCache<K> {
    /// Bitmask of inline ways with active bindings (`bit i` set iff `slots[i].entry_addr != 0`).
    pub(crate) active_mask: u8,
    /// Compact 32-byte inline key-hash tag array eliminating cold cache-line touches across ways.
    pub(crate) hashes: [u64; LEASE_CACHE_WAYS],
    /// Four inline fully-associative hot-key lease slots for small hot sets.
    pub(crate) slots: [LeaseState<K>; LEASE_CACHE_WAYS],
    /// Lazily allocated 1024-set x 4-way extended lease table activated when >4 keys contend.
    pub(crate) ext: Option<Box<[LeaseState<K>]>>,
    /// Compact 16 KiB per-set 32-bit hash tag matrix mirroring `ext` for half-footprint L1D lookups.
    pub(crate) ext_hashes: Option<Box<[[u32; LEASE_CACHE_WAYS]]>>,
}

/// Cache-line-isolated per-thread reader slot eliminating cross-core RWLock bouncing and RMW ops.
#[repr(align(128))]
pub(crate) struct ReaderSlot<K> {
    /// Non-zero OS thread token owning exclusive store access to `active` and `leases` (`0` = unclaimed).
    pub(crate) owner_tid: AtomicU64,
    /// Active reentrant reader nesting count updated with plain `SeqCst`/`Release` stores by `owner_tid`.
    pub(crate) active: AtomicU32,
    /// Thread-private 4-way hot-key lease cache accessed exclusively by `owner_tid`.
    pub(crate) leases: UnsafeCell<LeaseCache<K>>,
}

/// Cache-line-isolated shared fallback reader counter used only when >32 threads collide on a slot.
#[repr(align(128))]
#[derive(Debug)]
pub(crate) struct OverflowReaders {
    /// Active concurrent reader count for overflow threads.
    pub(crate) readers: AtomicU32,
}

/// Asymmetric reader-zero-sharing RW lock paired with limiter-wide `ReaderSlot` counters.
#[repr(C)]
pub(crate) struct ShardRwLock<T> {
    /// Exclusive writer flag (`0` unlocked, `1` writer active or draining readers).
    pub(crate) writer_flag: AtomicU32,
    /// Protected shard map storage.
    pub(crate) data: UnsafeCell<T>,
}

/// Panic-safe RAII branchless owned-slot read guard releasing a verified thread-private `ReaderSlot`.
pub(crate) struct OwnedShardReadGuard<'a> {
    /// Target owned thread-private atomic reader counter.
    pub(crate) counter: &'a AtomicU32,
    /// Previous nesting depth restored on drop.
    pub(crate) prev: u32,
}

/// Panic-safe RAII shared read guard releasing its `ReaderSlot` (or `OverflowReaders`) on drop.
pub(crate) struct ShardReadGuard<'a, T> {
    /// Target atomic reader counter released on drop.
    pub(crate) counter: &'a AtomicU32,
    /// Previous nesting depth for owned-slot `store`, or `GUARD_SHARED_OVERFLOW` for `fetch_sub`.
    pub(crate) owned_prev: u32,
    /// Raw pointer to the protected shard map (avoids live `&T` aliasing across `Drop`).
    pub(crate) data: *const T,
}

/// Panic-safe RAII exclusive write guard clearing `writer_flag` on drop.
pub(crate) struct ShardWriteGuard<'a, T> {
    /// Parent shard lock released on drop.
    pub(crate) lock: &'a ShardRwLock<T>,
}

/// Panic-safe RAII batch write guard releasing a bitmask of locked shard `writer_flag`s on drop.
pub(crate) struct BatchShardWriteGuard<'a, K> {
    /// Owning shard slice indexed by bit positions in `mask`.
    pub(crate) shards: &'a [KeyedShard<K>],
    /// Bitmask of currently locked shard indices (`bit i` = shard `i`).
    pub(crate) mask: u64,
}

/// Panic-safe RAII batch reader-slot guard amortizing `SeqCst` fencing across `check_batch_at_ns`.
pub(crate) struct BatchReaderGuard<'a> {
    /// Owned thread-private atomic reader counter.
    pub(crate) active: &'a AtomicU32,
    /// Previous nesting count restored on release.
    pub(crate) prev: u32,
    /// Whether the batch guard currently holds the reader slot active.
    pub(crate) held: bool,
}

/// Cache-line-aligned shard protecting a partition of keyed rate-limit entries.
#[repr(C, align(128))]
#[derive(Debug)]
pub(crate) struct KeyedShard<K> {
    /// Monotonic structural mutation epoch invalidating per-thread leases on shard writes.
    pub(crate) epoch: AtomicU64,
    /// Read-mostly partition map protected by asymmetric `ShardRwLock`.
    pub(crate) map: ShardRwLock<ShardMap<K>>,
    /// Atomic live key count mirrored for O(1) empty-shard skipping during eviction and clear.
    pub(crate) count: AtomicUsize,
    /// Observed CAS contention counter triggering one-time 128-byte padded entry promotion.
    pub(crate) contention_count: AtomicU32,
}

/// Shared inner state backing a 64-way sharded bounded [`KeyedRateLimiter`].
#[derive(Debug)]
pub(crate) struct KeyedLimiterInner<K> {
    /// Shared algorithm policy applied uniformly to all keys.
    pub(crate) policy: RateLimitPolicy,
    /// Monotonic nanosecond clock shared across all shards.
    pub(crate) clock: MonotonicClock,
    /// Seeded zero-dependency hasher shared across shard selection and maps.
    pub(crate) hasher: FastBuildHasher,
    /// Requested maximum key capacity across the limiter.
    pub(crate) max_entries: usize,
    /// Hard upper bound enforced per individual shard.
    pub(crate) per_shard_capacity: usize,
    /// Atomic total live entry counter across all shards for O(1) `len` / `is_empty`.
    pub(crate) total_len: AtomicUsize,
    /// Monotonic limiter-wide structural epoch bumped alongside any shard mutation for O(1) lease checks.
    pub(crate) global_epoch: AtomicU64,
    /// Number of distinct threads that have claimed an isolated `ReaderSlot` on this limiter.
    pub(crate) claimed_readers: AtomicU32,
    /// Fixed array of 64 cache-line-isolated per-thread reader slots.
    pub(crate) reader_slots: Box<[ReaderSlot<K>]>,
    /// Shared fallback reader counter for threads colliding past 32 active slots.
    pub(crate) overflow_readers: OverflowReaders,
    /// Fixed array of 64 cache-line-aligned shards.
    pub(crate) shards: Box<[KeyedShard<K>]>,
}

/// 64-way cache-line-aligned sharded, bounded, lock-free-CAS keyed rate limiter.
pub struct KeyedRateLimiter<K> {
    /// Shared reference-counted limiter storage enabling zero-lifetime owned [`KeyHandle`] handles.
    pub(crate) inner: Arc<KeyedLimiterInner<K>>,
    /// Cached direct pointer to `inner.shards` eliminating double indirection on hot lookups.
    pub(crate) shards_ptr: *const KeyedShard<K>,
    /// Cached direct pointer to `inner.reader_slots` eliminating double indirection on hot lookups.
    pub(crate) reader_slots_ptr: *const ReaderSlot<K>,
}

/// Direct owned shard-pinned handle to a hot key inside [`KeyedRateLimiter`].
///
/// Bypasses key hashing, open-addressing probes, reader-slot fencing, and key-equality checks on
/// hot checks via an inline epoch-validated permit lease packed in the first 64-byte cache line
/// while falling back safely across eviction, removal, or shard rehashing.
#[repr(C)]
pub struct KeyHandle<K> {
    /// Direct pointer to shared limiter inner state for single-cache-line ownership and epoch checks.
    pub(crate) inner_ptr: *const KeyedLimiterInner<K>,
    /// Earliest valid monotonic timestamp in nanoseconds for the inline permit lease.
    pub(crate) anchor_ns: Cell<u64>,
    /// Valid monotonic timestamp span (`valid_until_ns - anchor_ns`) enabling a single-compare check.
    pub(crate) valid_span_ns: Cell<u64>,
    /// Remaining global quota observed immediately after the last batched lease debit.
    pub(crate) base_remaining: Cell<u64>,
    /// Cached reset timing in nanoseconds captured at lease acquisition.
    pub(crate) reset_after_ns: Cell<u64>,
    /// Precomputed policy burst or window limit copied inline for zero-indirection fast decisions.
    pub(crate) policy_limit: u64,
    /// Low 32 bits of limiter-wide structural epoch captured at lease acquisition (`0` when unpinned).
    pub(crate) global_epoch: Cell<u32>,
    /// Whether `reset_after_ns` is computed dynamically as `valid_span_ns - (now_ns - anchor_ns)`.
    pub(crate) exact_window_reset: Cell<bool>,
    /// Remaining pre-debited unit-cost permits owned exclusively by this handle, isolated in qword 7.
    pub(crate) remaining_lease: Cell<u32>,
    /// Direct pointer to the owning shard eliminating `Arc` and `Box` dereferences on cold refills.
    pub(crate) shard_ptr: *const KeyedShard<K>,
    /// Shard structural epoch captured when `entry_ptr` was pinned (`0` when unpinned).
    pub(crate) shard_epoch: Cell<u64>,
    /// Direct pointer to the pinned `KeyEntry` valid while `shard.epoch == shard_epoch` under a read guard.
    pub(crate) entry_ptr: Cell<*const KeyEntry>,
    /// Precomputed 64-bit hash matching the originating limiter's seeded hasher.
    pub(crate) hash: u64,
    /// Shared owning handle keeping the originating limiter and shard storage alive.
    pub(crate) limiter: KeyedRateLimiter<K>,
    /// Owned key value retained for exact fallback after eviction or shard rehash.
    pub(crate) key: K,
}
