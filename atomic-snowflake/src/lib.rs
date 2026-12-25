//! atomic-snowflake
//!
//! Zero-dependency lock-free monotonic 64-bit Snowflake ID, 128-bit ULID, and
//! RFC 9562 UUIDv7 generators with zero-allocation stack codecs.

mod error;
mod snowflake;
mod ulid;
mod uuidv7;

pub use {error::*, snowflake::*, ulid::*, uuidv7::*};

pub(crate) use snowflake::{current_unix_ms, fast_thread_token, splitmix64, wymix64};
pub(crate) use ulid::PaddedAtomicU64;

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, uint8x16x2_t, uint8x16x3_t, uint8x16x4_t, uint16x8_t, uint32x4_t, uint64x2_t,
    vaddq_u8, vaddw_high_u8, vaddw_high_u16, vaddw_high_u32, vaddw_u8, vaddw_u16, vaddw_u32,
    vandq_u8, vbslq_u8, vcgeq_u8, vcltq_u8, vcombine_u64, vcreate_u64, vdupq_n_u8, vget_low_u8,
    vget_low_u16, vget_low_u32, vgetq_lane_u8, vgetq_lane_u16, vgetq_lane_u32, vgetq_lane_u64,
    vld1q_u8, vld1q_u8_x2, vld1q_u8_x4, vld2q_u8, vminvq_u8, vorrq_u8, vqtbl1q_u8, vqtbl2q_u8,
    vqtbl3q_u8, vqtbl4q_u8, vreinterpretq_u8_u64, vreinterpretq_u16_u8, vreinterpretq_u32_u8,
    vreinterpretq_u64_u8, vshll_high_n_u8, vshll_high_n_u16, vshll_high_n_u32, vshll_n_u8,
    vshll_n_u16, vshll_n_u32, vshrq_n_u8, vsliq_n_u8, vst1q_u8, vsubq_u8, vuzp1q_u8, vuzp1q_u16,
    vuzp1q_u32, vuzp2q_u8, vuzp2q_u16, vuzp2q_u32, vzipq_u8,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
use std::cell::Cell;
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::mem::MaybeUninit;
#[cfg(not(target_arch = "aarch64"))]
use std::time::Instant;
use std::{
    error::Error,
    fmt,
    hint::spin_loop,
    mem::transmute,
    ptr::copy_nonoverlapping,
    str::{FromStr, from_utf8_unchecked},
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
