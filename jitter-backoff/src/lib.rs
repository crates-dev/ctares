//! jitter-backoff
//!
//! Zero-dependency exponential backoff, full/equal/decorrelated jitter,
//! deadline retry budgets, `Retry-After` parsing, and retry execution helpers.

mod backoff;
mod budget;
mod header;

pub use {backoff::*, budget::*, header::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    int32x4_t, uint32x2_t, uint32x4_t, uint64x2_t, vaddq_u32, vaddw_high_u32, vaddw_u32,
    vcombine_u64, vcreate_u64, vdupq_n_s32, vdupq_n_u32, vdupq_n_u64, veorq_u32, vget_low_u32,
    vgetq_lane_u64, vld1q_u32, vmlsl_high_u32, vmlsl_u32, vmlsq_u32, vmull_high_u32, vmull_u32,
    vmulq_u32, vqdmulhq_s32, vreinterpretq_s32_u32, vreinterpretq_u32_s32, vreinterpretq_u32_u64,
    vreinterpretq_u64_u32, vshrq_n_u32, vshrq_n_u64, vsraq_n_u64, vst1q_u64,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(all(target_arch = "x86_64", target_endian = "little"))]
use std::arch::x86_64::{
    __m128i, _mm_cvtsi128_si64, _mm_mul_epu32, _mm_set_epi32, _mm_set1_epi32, _mm_srli_epi64,
    _mm_srli_si128, _mm_sub_epi64,
};
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi32, _mm256_add_epi64, _mm256_mul_epu32, _mm256_mullo_epi32,
    _mm256_set_epi32, _mm256_set1_epi32, _mm256_set1_epi64x, _mm256_srli_epi32, _mm256_srli_epi64,
    _mm256_storeu_si256, _mm256_xor_si256,
};
#[cfg(all(
    any(target_arch = "aarch64", target_arch = "x86_64"),
    target_endian = "little"
))]
use std::hint::assert_unchecked;
use std::{
    cell::{Cell, UnsafeCell},
    slice,
    str::{Split, SplitAsciiWhitespace, from_utf8},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
