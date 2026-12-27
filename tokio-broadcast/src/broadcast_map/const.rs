/// Primary 64-bit mixing secret for `BroadcastMap` string hashing.
pub(crate) const HASH_SECRET_0: u64 = 0x2d35_8dcc_aa6c_78a5;

/// Secondary 64-bit mixing secret for `BroadcastMap` string hashing.
pub(crate) const HASH_SECRET_1: u64 = 0x8bb8_4b93_962e_acc9;

/// Tertiary 64-bit mixing secret for `BroadcastMap` string hashing.
pub(crate) const HASH_SECRET_2: u64 = 0x4b33_a62e_d433_d4a3;

/// Number of cache-line-aligned shards inside `BroadcastMap`.
pub(crate) const MAP_SHARD_COUNT: usize = 128;

/// Bitmask mapping shifted hash bits into `0..MAP_SHARD_COUNT`.
pub(crate) const MAP_SHARD_MASK: usize = MAP_SHARD_COUNT - 1;

/// Bit shift selecting shard bits independent of table index and H2 tag bits.
pub(crate) const MAP_SHARD_SHIFT: u32 = 49;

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

/// Linux `membarrier(2)` syscall number on `x86_64`.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const SYS_MEMBARRIER: isize = 324;

/// Linux `membarrier(2)` syscall number on `aarch64`.
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(crate) const SYS_MEMBARRIER: isize = 283;

/// Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED` command flag for asymmetric writer barriers.
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) const MEMBARRIER_CMD_PRIVATE_EXPEDITED: i32 = 8;

/// Linux `MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED` command flag executed once per process.
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) const MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED: i32 = 16;

/// Uninitialized sentinel for zero-overhead `const` thread-local reader slot storage.
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const READER_SLOT_UNINIT: usize = usize::MAX;

/// Sentinel stored in `BroadcastReadGuard::owned_prev` indicating a shared overflow release.
pub(crate) const GUARD_SHARED_OVERFLOW: u32 = u32::MAX;

/// Number of `spin_loop` iterations before yielding to the OS scheduler under contention.
pub(crate) const RW_SPIN_LIMIT: u32 = 32;

/// Control byte marking an empty open-addressing slot.
pub(crate) const SLOT_EMPTY: u8 = 0;

/// Control byte marking a previously occupied deleted slot.
pub(crate) const SLOT_TOMBSTONE: u8 = 1;

/// High bit set on occupied slot tags (`0x80..=0xFF`).
pub(crate) const SLOT_OCCUPIED_BIT: u8 = 0x80;

/// Right shift extracting the 7-bit H2 fingerprint from a 64-bit hash.
pub(crate) const SLOT_H2_SHIFT: u32 = 57;

/// Minimum power-of-two capacity allocated when a shard receives its first entry.
pub(crate) const SHARD_TABLE_MIN_CAP: usize = 16;

/// Maximum shard table capacity whose control bytes live inline without a separate heap allocation.
pub(crate) const SHARD_INLINE_CTRL_CAP: usize = 32;

/// Maximum UTF-8 byte length stored inline inside `SmallKey` without heap allocation.
pub(crate) const SMALL_KEY_CAP: usize = 22;

/// SWAR broadcast constant with the lowest bit set in every byte lane.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
pub(crate) const SWAR_LO_BYTES: u64 = 0x0101_0101_0101_0101;

/// SWAR broadcast constant with the highest bit set in every byte lane.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
pub(crate) const SWAR_HI_BYTES: u64 = 0x8080_8080_8080_8080;

/// Number of 1-byte control slots inspected in parallel per SIMD/SWAR probe group.
pub(crate) const CTRL_GROUP_WIDTH: usize = 16;

/// Bitmask for aligning a slot index to a 16-byte SIMD/SWAR control group boundary.
pub(crate) const CTRL_GROUP_MASK: usize = CTRL_GROUP_WIDTH - 1;

/// NEON 16-bit lane bitmask compressing 16 byte-equality flags into 1 bit per nibble.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_BITMASK_16: u16 = 0x0110;

/// Right shift converting `trailing_zeros()` of `CtrlMask` into a lane offset `0..16`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const CTRL_LANE_SHIFT: u32 = 2;

/// Right shift converting `trailing_zeros()` of `CtrlMask` into a lane offset `0..16`.
#[cfg(target_arch = "x86_64")]
pub(crate) const CTRL_LANE_SHIFT: u32 = 0;

/// Right shift converting `trailing_zeros()` of `CtrlMask` into a lane offset `0..16`.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
pub(crate) const CTRL_LANE_SHIFT: u32 = 3;

/// Minimum slice length activating 2-stage cross-shard prefetching in `try_send_slice`.
pub(crate) const BATCH_PREFETCH_MIN_LEN: usize = 16;

/// Stage-1 lookahead distance for prefetching upcoming shards in `try_send_slice`.
pub(crate) const BATCH_SHARD_PREFETCH: usize = 8;

/// Stage-2 lookahead distance for prefetching upcoming slot entries and channels in `try_send_slice`.
pub(crate) const BATCH_ENTRY_PREFETCH: usize = 4;

/// Sentinel indicating no speculative slot index was resolved during Stage-2 prefetch.
pub(crate) const SLOT_HINT_NONE: usize = usize::MAX;

/// Sentinel indicating a [`PrehashedKey`] does not hold a bound shard slot hint.
pub(super) const PREHASHED_SLOT_NONE: u32 = u32::MAX;

/// Debug struct name used by `TopicHandle` formatting.
pub(crate) const DEBUG_TOPIC_HANDLE_NAME: &str = "TopicHandle";

/// Debug field name for the underlying channel inside `TopicHandle`.
pub(crate) const DEBUG_FIELD_CHANNEL: &str = "channel";
