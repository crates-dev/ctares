//! wildcard-glob
//!
//! Zero-dependency, zero-allocation compiled wildcard and path glob matcher
//! supporting `*`, `**`, `?`, character classes, brace alternation, and `GlobSet`.

mod error;
mod pattern;
mod set;

pub use {error::*, pattern::*, set::*};

#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
use std::arch::aarch64::{
    uint8x16_t, uint64x2_t, vandq_u8, vceqq_u8, vcleq_u8, vdupq_n_u8, vdupq_n_u64, veorq_u8,
    vextq_u8, vget_lane_u64, vgetq_lane_u64, vld1q_u8, vld1q_u64, vmaxvq_u8, vorrq_u8, vorrq_u64,
    vqtbl1q_u8, vreinterpret_u64_u8, vreinterpretq_u16_u8, vreinterpretq_u64_u8, vshrn_n_u16,
    vshrq_n_u8, vst1q_u8, vst1q_u64, vsubq_u8,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
#[cfg(target_feature = "sse2")]
#[cfg(not(target_feature = "avx2"))]
use std::arch::x86_64::_mm_set1_epi64x;
#[cfg(target_arch = "x86_64")]
#[cfg(target_feature = "sse2")]
use std::arch::x86_64::{
    __m128i, _mm_and_si128, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128, _mm_movemask_epi8,
    _mm_or_si128, _mm_set1_epi8, _mm_storeu_si128, _mm_sub_epi8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(target_feature = "avx2")]
use std::arch::x86_64::{
    __m256i, _mm256_alignr_epi8, _mm256_and_si256, _mm256_broadcastsi128_si256, _mm256_cmpeq_epi8,
    _mm256_loadu_si256, _mm256_movemask_epi8, _mm256_or_si256, _mm256_permute2x128_si256,
    _mm256_set1_epi8, _mm256_set1_epi64x, _mm256_shuffle_epi8, _mm256_srli_epi16,
    _mm256_storeu_si256, _mm256_testz_si256,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
use std::arch::x86_64::{_mm_alignr_epi8, _mm_shuffle_epi8, _mm_srli_epi16};
use std::{
    collections::HashMap,
    error::Error,
    fmt,
    hash::{BuildHasher, Hasher},
    mem::MaybeUninit,
    ptr::{copy_nonoverlapping, read_unaligned},
    slice::from_raw_parts,
    str::{FromStr, from_utf8, from_utf8_unchecked},
};
