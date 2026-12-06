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
    uint8x16_t, uint8x16x2_t, vandq_u8, vdupq_n_u8, vgetq_lane_u16, vgetq_lane_u32, vgetq_lane_u64,
    vld1q_u8, vld1q_u8_x2, vqtbl1q_u8, vqtbl2q_u8, vreinterpretq_u16_u8, vreinterpretq_u32_u8,
    vreinterpretq_u64_u8, vshrq_n_u8, vst1q_u8, vzipq_u8,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
use std::cell::Cell;
#[cfg(not(target_arch = "aarch64"))]
use std::time::Instant;
use std::{
    error::Error,
    fmt,
    ptr::copy_nonoverlapping,
    str::{FromStr, from_utf8_unchecked},
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
