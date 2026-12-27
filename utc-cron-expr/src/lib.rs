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
    int64x2_t, uint8x16_t, vaddq_s64, vandq_u8, vceqzq_u8, vdupq_n_s64, vdupq_n_u8, vgetq_lane_u32,
    vgetq_lane_u64, vld1q_s64, vld1q_u8, vmaxq_u8, vmaxvq_u8, vpaddq_u8, vreinterpretq_u32_u8,
    vreinterpretq_u64_u8, vst1q_s64, vsubq_u8,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_add_epi64, _mm_and_si128, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128,
    _mm_movemask_epi8, _mm_set_epi64x, _mm_set1_epi8, _mm_set1_epi64x, _mm_storeu_si128,
};
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi64, _mm256_loadu_si256, _mm256_set_epi64x, _mm256_set1_epi64x,
    _mm256_storeu_si256,
};
use std::{
    error::Error,
    fmt,
    mem::MaybeUninit,
    ptr::{copy_nonoverlapping, read_unaligned},
    slice::from_raw_parts,
    str::{self, FromStr},
};
