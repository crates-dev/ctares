//! ketama-hash-ring
//!
//! Zero-dependency consistent hashing suite providing Jump Consistent Hash,
//! weighted Ketama virtual-node rings, and Google Maglev O(1) lookup tables.

mod hash;
mod maglev;
mod ring;

pub use {hash::*, maglev::*, ring::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    int64x2_t, uint8x16_t, uint16x8_t, uint32x4_t, uint64x2_t, vaddq_u32, vaddq_u64, vaddvq_u8,
    vaddvq_u16, vandq_u8, vandq_u16, vandq_u32, vbslq_u32, vceqq_u32, vcltq_u32, vcltq_u64,
    vdupq_n_s64, vdupq_n_u32, vdupq_n_u64, veorq_u32, veorq_u64, vget_low_u32, vgetq_lane_u32,
    vgetq_lane_u64, vld1q_u8, vld1q_u16, vld1q_u32, vld1q_u64, vmaxvq_u32, vmull_high_u32,
    vmull_u32, vorrq_u32, vpaddq_u32, vreinterpretq_u8_u16, vreinterpretq_u8_u64,
    vreinterpretq_u16_u32, vreinterpretq_u32_u64, vreinterpretq_u64_u8, vreinterpretq_u64_u32,
    vsetq_lane_u64, vshlq_n_u32, vshlq_u64, vst1q_u32, vst1q_u64, vuzp1q_u8, vuzp1q_u16,
    vuzp1q_u32, vuzp1q_u64, vuzp2q_u32,
};
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
use std::arch::aarch64::{vaeseq_u8, vaesmcq_u8};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
#[cfg(not(all(target_feature = "avx2", target_feature = "aes")))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _MM_HINT_T0, _mm_and_si128, _mm_andnot_si128, _mm_cmpeq_epi32, _mm_cvtsi64_si128,
    _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128, _mm_prefetch, _mm_set1_epi32,
    _mm_shuffle_epi32, _mm_slli_epi32, _mm_srl_epi64, _mm_storeu_si128,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi64, _mm256_and_si256, _mm256_cmpeq_epi32, _mm256_cmpgt_epi64,
    _mm256_loadu_si256, _mm256_min_epu32, _mm256_movemask_epi8, _mm256_set1_epi32,
    _mm256_set1_epi64x, _mm256_storeu_si256, _mm256_sub_epi32, _mm256_xor_si256,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm_aesenc_si128, _mm_cvtsi128_si64, _mm_set_epi64x, _mm_setzero_si128, _mm_xor_si128,
};
use std::{
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    mem::MaybeUninit,
    slice,
};
