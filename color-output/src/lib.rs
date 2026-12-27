//! color-output
//!
//! An atomic output library based on Rust that supports output
//! functionalities through functions, builders, and other methods.
//! It allows customization of text and background colors.

mod color;
mod task;
mod text;
mod utils;

pub use {color::*, task::*, text::*, utils::*};

pub use system_time::*;

use lombok_macros::*;

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, vandq_u8, vceqq_u8, vcleq_u8, vdupq_n_u8, vget_lane_u64, vgetq_lane_u64, vld1q_u8,
    vmaxvq_u8, vorrq_u8, vpaddq_u8, vreinterpret_u64_u8, vreinterpretq_u16_u8,
    vreinterpretq_u64_u8, vshrn_n_u16, vst1q_u8, vsubq_u8,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_and_si128, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128, _mm_movemask_epi8,
    _mm_or_si128, _mm_set1_epi8, _mm_storeu_si128,
};
use std::{
    borrow::Cow,
    cell::UnsafeCell,
    fmt::{self, Display},
    io::{self, StdoutLock, Write, stdout},
    mem::MaybeUninit,
    ops::Deref,
    ptr::{copy_nonoverlapping, read_unaligned, write_unaligned},
    slice::{Iter, from_raw_parts},
    str::{Lines, from_utf8_unchecked},
};
