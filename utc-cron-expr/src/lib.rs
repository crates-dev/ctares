//! utc-cron-expr
//!
//! Zero-dependency 5-field and 6-field cron expression parser, O(1) bitmask
//! matcher, and fast civil-calendar next-occurrence calculator.

mod calendar;
mod error;
mod schedule;

pub use {calendar::*, error::*, schedule::*};

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::{
    uint8x16_t, vandq_u8, vceqzq_u8, vdupq_n_u8, vgetq_lane_u32, vld1q_u8, vmaxq_u8, vmaxvq_u8,
    vpaddq_u8, vreinterpretq_u32_u8, vsubq_u8,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_and_si128, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128, _mm_movemask_epi8,
    _mm_set1_epi8,
};
use std::{
    error::Error,
    fmt,
    str::{self, FromStr},
};
