//! color-log
//!
//! A Rust logging library that supports both asynchronous and synchronous logging.
//! It provides multiple log levels, such as error, info, and debug.
//! Users can define custom log handling methods and configure log file paths.
//! The library supports log rotation, automatically creating a new log file
//! when the current file reaches the specified size limit.
//! It allows flexible logging configurations, making it suitable for
//! both high-performance asynchronous applications and
//! traditional synchronous logging scenarios. The asynchronous mode utilizes
//! Tokio's async channels for efficient log buffering,
//! while the synchronous mode writes logs directly to the file system.

mod r#const;
mod r#fn;
mod r#impl;
mod r#static;
mod r#struct;
mod r#trait;

pub use {r#const::*, r#struct::*, r#trait::*};

use {r#fn::*, r#static::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, vaddlvq_u8, vandq_u8, vceqq_u8, vdupq_n_u8, vget_lane_u64, vgetq_lane_u64,
    vld1q_u8, vmaxvq_u8, vorrq_u8, vpaddq_u8, vreinterpret_u64_u8, vreinterpretq_u16_u8,
    vreinterpretq_u64_u8, vshrn_n_u16, vsubq_u8,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_cvtsi128_si64, _mm_loadu_si128, _mm_movemask_epi8, _mm_sad_epu8,
    _mm_set1_epi8, _mm_setzero_si128, _mm_srli_si128, _mm_sub_epi8,
};
use std::{
    array,
    cell::UnsafeCell,
    ffi::OsString,
    fs::{File, Metadata, OpenOptions, create_dir_all, metadata, read_dir},
    io::{Error, ErrorKind, Write},
    ptr::copy_nonoverlapping,
    str::from_utf8_unchecked,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use {
    lombok_macros::*,
    system_time::*,
    tokio::task::{JoinError, spawn_blocking},
};
