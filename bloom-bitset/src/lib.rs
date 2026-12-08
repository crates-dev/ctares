//! bloom-bitset
//!
//! Zero-dependency probabilistic data structures: 512-bit cache-line-blocked
//! Bloom filter, 4-bit saturating Counting Bloom filter, and HyperLogLog.

mod blocked;
mod counting;
mod hash;
mod hll;

pub use {blocked::*, counting::*, hash::*, hll::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) use hash::{ACTIVE_NIBBLE_8, ACTIVE_ONE_8, LANE_INDICES};
pub(crate) use hash::{BLOOM_SALT, hash_pair};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    int32x4_t, uint32x4_t, vaddq_u32, vandq_u32, vbicq_u32, vceqq_u32, vcltq_u32, vdupq_n_u32,
    vld1q_u32, vmaxvq_u32, vmulq_u32, vmvnq_u32, vorrq_u32, vreinterpretq_s32_u32, vshlq_n_u32,
    vshlq_u32, vshrq_n_u32, vst1q_u32, vsubq_u32, vtstq_u32,
};
use std::{
    collections::hash_map::DefaultHasher,
    f64::consts::LN_2,
    hash::{Hash, Hasher},
};
