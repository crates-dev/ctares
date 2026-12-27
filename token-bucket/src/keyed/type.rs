use super::*;

/// Convenient type alias for a pre-hashed rate-limit key token bound to a [`KeyedRateLimiter`].
pub type KeyToken<K> = PrehashedKey<K>;

/// Architecture-native 16-byte control group vector loaded during SwissTable probing.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type CtrlGroup = uint8x16_t;

/// Architecture-native 16-lane match bitmask produced by ARM64 NEON control group comparisons.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) type CtrlMask = u64;

/// Architecture-native 16-byte control group vector loaded during SwissTable probing on x86_64.
#[cfg(target_arch = "x86_64")]
pub(crate) type CtrlGroup = __m128i;

/// Architecture-native 16-lane match bitmask produced by x86_64 SSE2 control group comparisons.
#[cfg(target_arch = "x86_64")]
pub(crate) type CtrlMask = u32;

/// Portable pair of 8-byte control words loaded during 16-lane SWAR probing.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
pub(crate) type CtrlGroup = (u64, u64);

/// Portable 16-lane SWAR match bitmask packing two 8-byte word masks.
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[cfg(not(target_arch = "x86_64"))]
pub(crate) type CtrlMask = u128;
