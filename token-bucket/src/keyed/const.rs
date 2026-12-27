/// Number of cache-line-aligned shards in `KeyedRateLimiter`.
pub const KEYED_SHARD_COUNT: usize = 64;

/// Bitmask mapping shifted hash bits to a shard index in `0..64`.
pub(crate) const KEYED_SHARD_MASK: usize = KEYED_SHARD_COUNT - 1;

/// Bit shift selecting shard bits independent of table index and H2 tag bits.
pub(crate) const KEYED_SHARD_SHIFT: u32 = 50;

/// Secondary mixing salt combined with instance address to seed per-limiter hashing.
pub(crate) const SEED_MIX_SALT: u64 = 0x517C_C1B7_2722_0A95;

/// Number of cache-line-isolated per-thread reader slots eliminating cross-core lock bouncing.
pub(crate) const READER_SLOT_COUNT: usize = 64;

/// Fibonacci golden-ratio multiplier distributing thread TLS pointers uniformly across `ReaderSlot`s.
#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
pub(crate) const READER_SLOT_HASH_MUL: u64 = 0x9E37_79B9_7F4A_7C15;

/// Right shift extracting the top 6 bits (`0..64`) from a 64-bit Fibonacci thread-slot hash.
#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
pub(crate) const READER_SLOT_HASH_SHIFT: u32 = 58;

/// Bitmask mapping thread slot indices into `0..READER_SLOT_COUNT`.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const READER_SLOT_MASK: usize = READER_SLOT_COUNT - 1;

/// Uninitialized sentinel for zero-overhead `const` thread-local reader slot storage.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const READER_SLOT_UNINIT: usize = usize::MAX;

/// Linux `SYS_membarrier` syscall number on x86_64.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const SYS_MEMBARRIER: isize = 324;

/// Linux `SYS_membarrier` syscall number on aarch64.
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(crate) const SYS_MEMBARRIER: isize = 283;

/// Linux `membarrier` command issuing an expedited process-wide memory barrier.
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) const MEMBARRIER_CMD_PRIVATE_EXPEDITED: i32 = 8;

/// Linux `membarrier` command registering the process for expedited private barriers.
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) const MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED: i32 = 16;

/// Sentinel stored in `ShardReadGuard::owned_prev` indicating a shared `overflow_readers` release.
pub(crate) const GUARD_SHARED_OVERFLOW: u32 = u32::MAX;

/// Number of `spin_loop` iterations before yielding to the OS scheduler under write contention.
pub(crate) const RW_SPIN_LIMIT: u32 = 32;

/// Control tag marking an unused open-addressing slot.
pub(crate) const SLOT_EMPTY: u8 = 0;

/// Control tag marking a previously occupied deleted slot.
pub(crate) const SLOT_TOMBSTONE: u8 = 1;

/// High bit set on occupied slot tags (`0x80..=0xFF`).
pub(crate) const SLOT_OCCUPIED_BIT: u8 = 0x80;

/// Right shift extracting the 7-bit H2 fingerprint from a 64-bit key hash.
pub(crate) const SLOT_H2_SHIFT: u32 = 57;

/// Minimum power-of-two slot capacity allocated when a shard map receives its first entry.
pub(crate) const SHARD_MAP_MIN_CAP: usize = 16;

/// Maximum shard slot capacity whose control bytes are stored inline inside `ShardMap` without heap indirection.
pub(crate) const SHARD_INLINE_CTRL_CAP: usize = 32;

/// Number of `(key, entry)` slots stored inline on each shard cache line before touching overflow storage.
pub(crate) const SHARD_INLINE_SLOTS: usize = 2;

/// Non-zero tag bit set on bound inline lease hashes, orthogonal to `EXT_LEASE_SET_MASK` and `ext_tag`.
pub(crate) const INLINE_TAG_BOUND_BIT: u64 = 1u64 << 16;

/// Sentinel bit stored in `LeaseCache::active_mask` when the lazily allocated extended lease table is active.
pub(crate) const LEASE_MODE_EXT: u8 = 0x80;

/// Timestamp coarsening threshold (`~1ms`) avoiding redundant cache-line writes in `KeyEntry::touch`.
pub(crate) const TOUCH_COARSEN_NS: u64 = 1 << 20;

/// Maximum shard table capacity using full-table LRU scan before switching to bounded clock sampling.
pub(crate) const EVICT_FULL_SCAN_THRESHOLD: usize = 32;

/// Number of occupied slots sampled per bounded clock-sweep eviction on large shard tables.
pub(crate) const EVICT_SAMPLE_LIMIT: usize = 16;

/// SWAR broadcast constant with the lowest bit set in every byte lane.
#[cfg(not(any(
    all(target_arch = "aarch64", target_endian = "little"),
    target_arch = "x86_64"
)))]
pub(crate) const SWAR_LO_BYTES: u64 = 0x0101_0101_0101_0101;

/// SWAR broadcast constant with the highest bit set in every byte lane.
#[cfg(not(any(
    all(target_arch = "aarch64", target_endian = "little"),
    target_arch = "x86_64"
)))]
pub(crate) const SWAR_HI_BYTES: u64 = 0x8080_8080_8080_8080;

/// Packed 16-bit lane mask mapping each NEON byte comparison lane to one unique bit in `vshrn_n_u16::<4>`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_BITMASK_16: u16 = 0x0110;

/// Number of 1-byte control slots inspected in parallel per SIMD/SWAR probe group.
pub(crate) const CTRL_GROUP_WIDTH: usize = 16;

/// Bitmask for aligning a slot index to a 16-byte control group boundary.
pub(crate) const CTRL_GROUP_MASK: usize = CTRL_GROUP_WIDTH - 1;

/// Bit shift converting `trailing_zeros()` of a NEON 16-lane match bitmask into a lane index (`0..16`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const CTRL_LANE_SHIFT: u32 = 2;

/// Bit shift converting `trailing_zeros()` of an SSE2 16-lane match bitmask into a lane index (`0..16`).
#[cfg(target_arch = "x86_64")]
pub(crate) const CTRL_LANE_SHIFT: u32 = 0;

/// Bit shift converting `trailing_zeros()` of a portable 16-lane SWAR match bitmask into a lane index (`0..16`).
#[cfg(not(any(
    all(target_arch = "aarch64", target_endian = "little"),
    target_arch = "x86_64"
)))]
pub(crate) const CTRL_LANE_SHIFT: u32 = 3;

/// Number of fully-associative thread-private lease slots stored inside each `ReaderSlot`.
pub(crate) const LEASE_CACHE_WAYS: usize = 4;

/// Number of 4-way sets in the lazily allocated thread-private extended lease table (`1024 * 4 = 4096` slots).
pub(crate) const EXT_LEASE_SETS: usize = 1024;

/// Bitmask mapping key hashes into extended lease sets (`0..EXT_LEASE_SETS`).
pub(crate) const EXT_LEASE_SET_MASK: usize = EXT_LEASE_SETS - 1;

/// Total slots in the lazily allocated thread-private extended lease table (`4096 * 64B = 256 KiB`).
pub(crate) const EXT_LEASE_SLOTS: usize = EXT_LEASE_SETS * LEASE_CACHE_WAYS;

/// CAS contention events before a compact shard auto-promotes its entries to 128-byte cache-line isolation.
pub(crate) const SHARD_PAD_PROMOTE_THRESHOLD: u32 = 4;

/// Maximum entries in a shard eligible for 128-byte cache-line-isolated entry promotion.
pub(crate) const SHARD_PAD_MAX_ENTRIES: usize = 64;

/// Minimum configured policy limit required before contention-triggered per-thread leasing activates.
pub(crate) const LEASE_MIN_CAPACITY: u64 = 1_024;

/// Minimum unit-cost tokens debited per atomic batch into a thread-private lease under hot-key contention.
pub(crate) const LEASE_BATCH_SIZE: u64 = 32;

/// Maximum adaptive unit-cost tokens debited per lease batch on high-capacity limiters.
pub(crate) const LEASE_MAX_BATCH_SIZE: u64 = 512;

/// Bit 31 of `LeaseState::lease_word` indicating dynamic FixedWindow reset calculation.
pub(crate) const LEASE_WORD_EXACT_RESET: u32 = 1u32 << 31;

/// Bit 30 of `LeaseState::lease_word` indicating `LeaseState::key` is initialized.
pub(crate) const LEASE_WORD_BOUND: u32 = 1u32 << 30;

/// Bitmask extracting remaining unit-cost permits (`0..2^30`) from `LeaseState::lease_word`.
pub(crate) const LEASE_WORD_REM_MASK: u32 = (1u32 << 30) - 1;

/// Maximum forward timestamp drift (`1ms`) permitted while serving a cached TokenBucket or GCRA lease.
pub(crate) const LEASE_MAX_DRIFT_NS: u64 = 1_000_000;

/// Maximum UTF-8 byte length stored inline inside `InlineKey` without heap allocation.
pub(crate) const INLINE_KEY_CAP: usize = 22;

/// Minimum batch length required to enable 2-stage cross-shard software prefetching.
pub(crate) const BATCH_PREFETCH_MIN_LEN: usize = 32;

/// Stage-1 lookahead distance for prefetching upcoming `KeyedShard` headers on large batches.
pub(crate) const BATCH_SHARD_PREFETCH: usize = 8;

/// Stage-2 lookahead distance for prefetching upcoming `keys` and `entries` slots on large batches.
pub(crate) const BATCH_ENTRY_PREFETCH: usize = 4;

/// Sentinel indicating no speculative shard slot index was recorded in [`PrehashedKey`].
pub(crate) const SLOT_HINT_NONE: u32 = u32::MAX;
