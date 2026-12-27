//! bloom-bitset
//!
//! Zero-dependency probabilistic data structures: 512-bit cache-line-blocked
//! Bloom filter, 4-bit saturating Counting Bloom filter, and HyperLogLog.

mod blocked;
mod counting;
mod hash;
mod hll;

pub use {blocked::*, counting::*, hash::*, hll::*};

#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
pub(crate) use hash::has_x86_avx2;
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) use hash::{AES_KEY0, AES_KEY1, has_x86_aes_avx2, hash_pair_4_x86_aes};
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
pub(crate) use hash::{AES_KEY0, AES_KEY1, hash_pair_4_aarch64_aes, hash_pair_4_regs_aarch64_aes};
pub(crate) use hash::{
    BLOOM_SALT, hash_one_4_same_len_8_16, hash_one_4_same_len_17_32, hash_pair, hash_pair_4,
    validate_flat_offsets,
};
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) use hash::{
    CBF_INSERT_ACTIVE_U32, CBF_INSERT_SHIFT_LUT_8, CBF_LANE_BASE_16, LANE_INDICES,
    SUB64_BIT_TABLE_16, SUB64_INACTIVE_FF_16, SUB128_ACTIVE_MASK_16,
};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    float64x2_t, int32x4_t, uint8x8_t, uint8x16_t, uint8x16x2_t, uint16x8_t, uint32x4_t,
    uint64x2_t, vaddlvq_u8, vaddq_f64, vaddq_u8, vaddq_u16, vaddq_u32, vaddvq_f64, vaddvq_u64,
    vand_u8, vandq_u8, vandq_u32, vandq_u64, vbic_u8, vbicq_u8, vbicq_u32, vbsl_u8, vceq_u8,
    vceqq_u8, vceqq_u32, vceqzq_u64, vcltq_u32, vcntq_u8, vcombine_u8, vdup_n_u8, vdup_n_u64,
    vdupq_n_f64, vdupq_n_u8, vdupq_n_u16, vdupq_n_u32, vdupq_n_u64, veor_u8, veorq_u8, veorq_u32,
    vget_high_u8, vget_high_u16, vget_lane_u64, vget_low_u8, vget_low_u16, vgetq_lane_u32,
    vgetq_lane_u64, vld1_u8, vld1q_u8, vld1q_u32, vld1q_u64, vmaxq_u8, vmaxvq_u32, vminq_u8,
    vminv_u8, vmovl_u8, vmovl_u16, vmulq_u32, vmvn_u8, vmvnq_u32, vorr_u8, vorrq_u8, vorrq_u32,
    vorrq_u64, vpadalq_u32, vpaddlq_u8, vpaddlq_u16, vqtbl1q_u8, vqtbl2_u8, vreinterpret_u8_u64,
    vreinterpret_u64_u8, vreinterpretq_f64_u32, vreinterpretq_s32_u32, vreinterpretq_u8_u16,
    vreinterpretq_u8_u64, vreinterpretq_u16_u32, vreinterpretq_u32_u8, vreinterpretq_u32_u16,
    vreinterpretq_u32_u64, vreinterpretq_u64_u8, vshlq_n_u16, vshlq_n_u32, vshlq_u32, vshr_n_u8,
    vshrq_n_u8, vshrq_n_u32, vst1q_u8, vst1q_u32, vst1q_u64, vsub_u8, vsubq_u8, vsubq_u32,
    vsubw_u8, vtbl1_u8, vtst_u8, vtstq_u8, vuzp1q_u8, vuzp1q_u16, vuzp1q_u32, vuzp2q_u64,
    vzip1q_u16, vzip1q_u32, vzip2q_u16, vzip2q_u32,
};
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
use std::arch::aarch64::{vaeseq_u8, vaesmcq_u8, veorq_u64, vsetq_lane_u64};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
#[cfg(not(debug_assertions))]
#[cfg(any(
    not(target_feature = "avx2"),
    not(target_feature = "aes"),
    not(target_feature = "sse4.1")
))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", target_feature = "aes", not(debug_assertions)))]
use std::arch::x86_64::_mm_cvtsi64_si128;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128d, __m128i, _MM_HINT_T0, _mm_add_pd, _mm_castsi128_pd, _mm_cmpeq_epi8, _mm_cvtsd_f64,
    _mm_loadu_si128, _mm_max_epu8, _mm_min_epu8, _mm_movemask_epi8, _mm_prefetch, _mm_set1_epi8,
    _mm_set1_epi16, _mm_setzero_pd, _mm_setzero_si128, _mm_slli_epi16, _mm_storeu_si128,
    _mm_sub_epi16, _mm_unpackhi_epi8, _mm_unpackhi_epi16, _mm_unpackhi_epi32, _mm_unpackhi_pd,
    _mm_unpacklo_epi8, _mm_unpacklo_epi16, _mm_unpacklo_epi32,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256d, __m256i, _mm256_add_pd, _mm256_and_si256, _mm256_castpd256_pd128, _mm256_castsi256_pd,
    _mm256_cmpeq_epi8, _mm256_cmpeq_epi32, _mm256_extractf128_pd, _mm256_loadu_si256,
    _mm256_max_epu8, _mm256_min_epu8, _mm256_min_epu32, _mm256_movemask_epi8, _mm256_or_si256,
    _mm256_set1_epi8, _mm256_set1_epi16, _mm256_set1_epi32, _mm256_setzero_pd,
    _mm256_setzero_si256, _mm256_slli_epi16, _mm256_storeu_si256, _mm256_sub_epi16,
    _mm256_sub_epi32, _mm256_unpackhi_epi8, _mm256_unpackhi_epi16, _mm256_unpackhi_epi32,
    _mm256_unpacklo_epi8, _mm256_unpacklo_epi16, _mm256_unpacklo_epi32,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "aes", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm_aesenc_si128, _mm_cvtsi128_si64, _mm_extract_epi64, _mm_loadl_epi64, _mm_unpacklo_epi64,
    _mm_xor_si128,
};
#[cfg(target_endian = "little")]
use std::mem::size_of;
#[cfg(target_endian = "little")]
use std::ptr::copy_nonoverlapping;
use std::{
    collections::hash_map::DefaultHasher,
    f64::consts::LN_2,
    hash::{Hash, Hasher},
    slice,
};
