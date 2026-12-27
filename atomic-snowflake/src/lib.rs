//! atomic-snowflake
//!
//! Zero-dependency lock-free monotonic 64-bit Snowflake ID, 128-bit ULID, and
//! RFC 9562 UUIDv7 generators with zero-allocation stack codecs.

mod error;
mod snowflake;
mod ulid;
mod uuidv7;

pub use {error::*, snowflake::*, ulid::*, uuidv7::*};

pub(crate) use snowflake::{
    NEXT_GENERATOR_ID, THREAD_ID_CACHE, ThreadIdCache, current_unix_ms, current_unix_ms_in_cache,
    splitmix64, wymix64,
};
pub(crate) use ulid::PaddedAtomicU64;

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    int16x8_t, int32x4_t, uint8x8_t, uint8x16_t, uint8x16x2_t, uint8x16x3_t, uint8x16x4_t,
    uint16x4_t, uint16x8_t, uint32x2_t, uint32x4_t, uint64x2_t, uint64x2x2_t, vaddq_u8, vaddq_u64,
    vaddw_high_u8, vaddw_high_u16, vaddw_high_u32, vaddw_u8, vaddw_u16, vaddw_u32, vandq_u8,
    vbslq_u8, vbslq_u64, vcgeq_u8, vcleq_u8, vcombine_u64, vcreate_u64, vdup_n_u8, vdup_n_u16,
    vdup_n_u32, vdupq_n_s16, vdupq_n_s32, vdupq_n_u8, vdupq_n_u16, vdupq_n_u32, vdupq_n_u64,
    vextq_u8, vget_high_u16, vget_high_u32, vget_low_u8, vget_low_u16, vget_low_u32, vgetq_lane_u8,
    vgetq_lane_u16, vgetq_lane_u64, vld1q_s16, vld1q_u8, vld1q_u8_x2, vld1q_u8_x3, vld1q_u8_x4,
    vld2q_u8, vmaxq_u8, vmaxvq_u8, vminvq_u8, vmlal_high_u8, vmlal_high_u16, vmlal_high_u32,
    vmlal_u8, vmlal_u16, vmlal_u32, vmlaq_u8, vmlsq_u16, vmlsq_u32, vmovl_high_u8, vmovl_high_u16,
    vmovl_high_u32, vmovl_u8, vmovl_u16, vmovl_u32, vmull_u8, vmull_u32, vorrq_u8, vpaddlq_u16,
    vqdmulhq_s16, vqdmulhq_s32, vqtbl1q_u8, vqtbl2q_u8, vqtbl3q_u8, vqtbl4q_u8,
    vreinterpret_u8_u16, vreinterpret_u16_u8, vreinterpret_u32_u16, vreinterpretq_s16_u16,
    vreinterpretq_s32_u32, vreinterpretq_s32_u64, vreinterpretq_u8_u16, vreinterpretq_u8_u32,
    vreinterpretq_u8_u64, vreinterpretq_u16_s16, vreinterpretq_u16_u8, vreinterpretq_u16_u32,
    vreinterpretq_u32_s32, vreinterpretq_u32_u8, vreinterpretq_u32_u64, vreinterpretq_u64_u8,
    vreinterpretq_u64_u32, vrev32_u16, vrev64q_u8, vshll_high_n_u8, vshll_high_n_u16,
    vshll_high_n_u32, vshll_n_u8, vshll_n_u16, vshll_n_u32, vshlq_n_u64, vshlq_u16, vshlq_u32,
    vshr_n_u16, vshrq_n_u8, vshrq_n_u16, vshrq_n_u32, vsliq_n_u8, vsliq_n_u16, vsriq_n_u64,
    vst1_lane_u32, vst1q_u8, vst1q_u64, vst2q_u64, vsubq_u8, vtrn1q_u8, vtrn1q_u16, vuzp1_u16,
    vuzp1_u32, vuzp1q_u8, vuzp1q_u16, vuzp1q_u32, vuzp2_u16, vuzp2_u32, vuzp2q_u8, vuzp2q_u16,
    vuzp2q_u32, vzip1_u8, vzip1q_u16, vzip2q_u16,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "ssse3", not(debug_assertions)))]
use std::arch::x86_64::{
    __m128i, _mm_cvtsi128_si32, _mm_loadu_si128, _mm_srli_si128, _mm_storeu_si128,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_and_si256, _mm256_broadcastsi128_si256, _mm256_castsi256_si128,
    _mm256_cmpgt_epi8, _mm256_extracti128_si256, _mm256_or_si256, _mm256_set_m128i,
    _mm256_set1_epi8, _mm256_shuffle_epi8, _mm256_srli_epi16, _mm256_unpackhi_epi8,
    _mm256_unpacklo_epi8,
};
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
use std::arch::x86_64::{
    _mm_and_si128, _mm_andnot_si128, _mm_cmpgt_epi8, _mm_cmplt_epi8, _mm_movemask_epi8,
    _mm_mulhi_epu16, _mm_mullo_epi16, _mm_or_si128, _mm_set1_epi8, _mm_set1_epi16,
    _mm_shuffle_epi8, _mm_slli_epi16, _mm_srli_epi16, _mm_sub_epi8, _mm_unpackhi_epi8,
    _mm_unpacklo_epi8, _mm_unpacklo_epi64,
};
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm256_add_epi8, _mm256_blendv_epi8, _mm256_madd_epi16, _mm256_maddubs_epi16, _mm256_max_epu8,
    _mm256_movemask_epi8, _mm256_mulhi_epu16, _mm256_mullo_epi16, _mm256_set_epi64x,
    _mm256_set1_epi16, _mm256_set1_epi32, _mm256_slli_epi16, _mm256_storeu_si256, _mm256_sub_epi8,
    _mm256_sub_epi16, _mm256_subs_epu8, _mm256_testz_si256, _mm256_unpackhi_epi16,
    _mm256_unpacklo_epi16,
};
#[cfg(all(target_arch = "x86_64", target_feature = "avx2", debug_assertions))]
use std::arch::x86_64::{
    _mm256_blendv_epi8, _mm256_mulhi_epu16, _mm256_mullo_epi16, _mm256_set1_epi16,
};
#[cfg(not(target_arch = "aarch64"))]
use std::time::Instant;
use std::{
    cell::UnsafeCell,
    error::Error,
    fmt,
    mem::{MaybeUninit, swap, transmute},
    ptr::copy_nonoverlapping,
    slice,
    str::{FromStr, from_utf8_unchecked},
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
