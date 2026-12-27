use super::*;

/// A concurrent, thread-safe map where keys are strings and values are broadcast channels.
pub type DashMapStringBroadcast<T> = DashMap<String, Broadcast<T>, BuildHasherDefault<XxHash3_64>>;

/// Semantic alias for [`PrehashedKey`] identifying a pre-hashed broadcast channel topic key.
pub type TopicKey = PrehashedKey;

/// Internal sharded open-addressing storage for `BroadcastMap`.
pub(super) type BroadcastMapStorage<T> = BroadcastShardedMap<T>;

/// Architecture-specialized 16-byte SIMD control group vector.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(super) type CtrlGroup = uint8x16_t;

/// Architecture-specialized 16-lane match bitmask (`trailing_zeros() >> 2` yields lane index).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(super) type CtrlMask = u64;

/// Architecture-specialized 16-byte SIMD control group vector.
#[cfg(target_arch = "x86_64")]
pub(super) type CtrlGroup = __m128i;

/// Architecture-specialized 16-lane match bitmask (`trailing_zeros()` yields lane index).
#[cfg(target_arch = "x86_64")]
pub(super) type CtrlMask = u32;

/// Portable 16-byte SWAR control group pair.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
pub(super) type CtrlGroup = (u64, u64);

/// Portable 16-lane SWAR match bitmask (`trailing_zeros() >> 3` yields lane index).
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
pub(super) type CtrlMask = u128;
