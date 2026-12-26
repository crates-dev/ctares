/// Default capacity for a broadcast sender.
///
/// This constant specifies the initial buffer size for messages awaiting delivery
/// to receivers in a broadcast channel.
pub const DEFAULT_BROADCAST_SENDER_CAPACITY: usize = 1024;

/// Low bit in `BroadcastInner::lock_flags` indicating at least one waiter needs wakeup.
pub(crate) const WAITER_BIT: u32 = 1;

/// Bit 1 in `BroadcastInner::lock_flags` serving as the inline exclusive ring spinlock.
pub(crate) const LOCK_BIT: u32 = 2;

/// Bit 2 in `BroadcastInner::lock_flags` permanently revoking single-producer bias on multi-producer contention.
pub(crate) const REVOKED_BIT: u32 = 4;

/// Bitmask combining `WAITER_BIT`, `LOCK_BIT`, and `REVOKED_BIT` for a single fast-path branch.
pub(crate) const FAST_BLOCK_MASK: u32 = WAITER_BIT + LOCK_BIT + REVOKED_BIT;

/// Sentinel stored in `BroadcastInner::owner_tid` before any producer claims biased ownership.
pub(crate) const OWNER_UNCLAIMED: u64 = 0;

/// Sentinel stored in `BroadcastInner::owner_tid` once biased ownership is permanently revoked.
pub(crate) const OWNER_REVOKED: u64 = 2;

/// Stack chunk size amortizing lock acquisition in [`Broadcast::send_batch`] without heap allocation.
pub(crate) const SEND_BATCH_CHUNK: usize = 64;

/// Increment applied to the lower 32 bits of `BroadcastInner::waiters` per async waiter.
pub(crate) const ASYNC_WAITER_INC: u64 = 1;

/// Mask isolating the lower 32-bit async waiter count inside `BroadcastInner::waiters`.
pub(crate) const ASYNC_WAITER_MASK: u64 = 0xFFFF_FFFF;

/// Bit shift isolating the upper 32-bit blocking waiter count inside `BroadcastInner::waiters`.
pub(crate) const SYNC_WAITER_SHIFT: u32 = 32;

/// Increment applied to the upper 32 bits of `BroadcastInner::waiters` per blocking waiter.
pub(crate) const SYNC_WAITER_INC: u64 = 1u64 << SYNC_WAITER_SHIFT;

/// Debug struct label for [`Broadcast`].
pub(crate) const DEBUG_BROADCAST_NAME: &str = "Broadcast";

/// Debug struct label for [`BroadcastReceiver`].
pub(crate) const DEBUG_RECEIVER_NAME: &str = "BroadcastReceiver";

/// Debug field name for channel capacity.
pub(crate) const DEBUG_FIELD_CAPACITY: &str = "capacity";

/// Debug field name for active receiver count.
pub(crate) const DEBUG_FIELD_RECEIVER_COUNT: &str = "receiver_count";

/// Debug field name for receiver cursor index.
pub(crate) const DEBUG_FIELD_NEXT: &str = "next";
