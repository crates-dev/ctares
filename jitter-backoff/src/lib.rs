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
    uint32x2_t, uint32x4_t, uint64x2_t, vaddq_u32, vaddq_u64, vdupq_n_u32, vdupq_n_u64, veorq_u32,
    vget_low_u32, vgetq_lane_u32, vld1q_u32, vmull_high_u32, vmull_u32, vorrq_u32, vshlq_n_u32,
    vshrq_n_u32, vshrq_n_u64, vsriq_n_u32, vst1q_u64,
};
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi32, _mm256_add_epi64, _mm256_mul_epu32, _mm256_or_si256,
    _mm256_set_epi32, _mm256_set1_epi32, _mm256_set1_epi64x, _mm256_slli_epi32, _mm256_srli_epi32,
    _mm256_srli_epi64, _mm256_storeu_si256, _mm256_xor_si256,
};
use std::{
    str::{Split, SplitAsciiWhitespace, from_utf8},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
