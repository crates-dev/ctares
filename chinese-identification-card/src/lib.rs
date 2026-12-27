//! chinese-identification-card
//!
//! Validate Chinese identification card numbers (18-digit Resident Identity Card).

mod r#const;
mod r#impl;
mod r#struct;
mod r#trait;
mod r#type;

pub use r#struct::*;

use {r#const::*, r#trait::*, r#type::*};

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::{
    uint8x8_t, uint8x16_t, uint8x16x2_t, uint16x4_t, uint16x8_t, uint32x4_t, vaddlvq_u8, vaddq_u16,
    vand_u8, vandq_u8, vbic_u8, vbicq_u8, vbslq_u8, vceq_u8, vceqq_u8, vcgt_u8, vcgtq_u8, vcle_u8,
    vcle_u16, vcleq_u8, vcleq_u16, vcombine_u8, vcombine_u16, vdup_n_u8, vdup_n_u16, vdup_n_u32,
    vdup_n_u64, vdupq_n_u8, vdupq_n_u16, vdupq_n_u64, vext_u8, vget_high_u8, vget_high_u16,
    vget_lane_u32, vget_lane_u64, vget_low_u8, vget_low_u16, vgetq_lane_u64, vld1q_u8, vmaxq_u8,
    vmaxvq_u8, vminv_u8, vminvq_u8, vmla_n_u16, vmlal_n_u16, vmlaq_n_u16, vmlsq_n_u16, vmovl_u8,
    vmovl_u16, vmovn_u16, vmulq_u8, vorr_u8, vorrq_u8, vpaddlq_u8, vpaddq_u8, vpaddq_u16,
    vqdmulhq_n_s16, vqtbl1_u8, vqtbl1q_u8, vqtbl2q_u8, vreinterpret_u8_u16, vreinterpret_u8_u32,
    vreinterpret_u8_u64, vreinterpret_u16_u8, vreinterpret_u32_u8, vreinterpret_u64_u8,
    vreinterpretq_s16_u16, vreinterpretq_u8_u16, vreinterpretq_u8_u32, vreinterpretq_u8_u64,
    vreinterpretq_u16_s16, vreinterpretq_u16_u8, vreinterpretq_u16_u64, vreinterpretq_u32_u8,
    vreinterpretq_u32_u16, vreinterpretq_u64_u8, vsetq_lane_u64, vshl_n_u8, vshlq_n_u8,
    vshlq_n_u16, vst1q_u8, vsub_u8, vsub_u16, vsubq_u8, vsubq_u16, vtst_u8, vtstq_u8, vuzp1_u8,
    vuzp1q_u8, vuzp2_u8, vuzp2q_u8, vzip1_u8, vzip1_u16, vzip1q_u8, vzip1q_u16, vzip1q_u32,
    vzip2_u8, vzip2_u16, vzip2q_u8, vzip2q_u16, vzip2q_u32,
};
#[cfg(target_arch = "x86_64")]
#[cfg(not(all(target_feature = "avx2", target_feature = "avx512bw")))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
use std::arch::x86_64::_mm_maddubs_epi16;
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "ssse3", not(debug_assertions)))]
use std::arch::x86_64::_mm_set1_epi16;
#[cfg(all(target_arch = "x86_64", not(target_feature = "ssse3")))]
use std::arch::x86_64::_mm_unpackhi_epi8;
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "ssse3"))]
#[cfg(not(target_feature = "avx2"))]
#[cfg(debug_assertions)]
use std::arch::x86_64::_mm_unpacklo_epi8;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_add_epi32, _mm_cmpgt_epi8, _mm_cvtsi128_si32, _mm_loadu_si128, _mm_madd_epi16,
    _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8, _mm_setzero_si128, _mm_srli_si128,
    _mm_sub_epi8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm_add_epi16, _mm_and_si128, _mm_andnot_si128, _mm_cmpeq_epi8, _mm_cmpgt_epi16,
    _mm_cvtsi128_si64, _mm_mulhi_epi16, _mm_mullo_epi16, _mm_packs_epi16, _mm_packus_epi16,
    _mm_set_epi16, _mm_set_epi64x, _mm_shuffle_epi8, _mm_slli_epi16, _mm_storeu_si128,
    _mm_sub_epi16, _mm_unpackhi_epi16, _mm_unpackhi_epi32, _mm_unpackhi_epi64, _mm_unpacklo_epi8,
    _mm_unpacklo_epi16, _mm_unpacklo_epi32, _mm_unpacklo_epi64, _mm256_castsi256_si128,
    _mm256_cmpgt_epi8, _mm256_extracti128_si256, _mm256_hadd_epi16, _mm256_maddubs_epi16,
    _mm256_movemask_epi8, _mm256_or_si256, _mm256_packus_epi16, _mm256_set_m128i, _mm256_set1_epi8,
    _mm256_setzero_si256, _mm256_sub_epi8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx512bw", not(debug_assertions)))]
use std::arch::x86_64::{
    __m512i, _mm256_add_epi16, _mm256_and_si256, _mm256_cmpgt_epi16, _mm256_mulhi_epi16,
    _mm256_mullo_epi16, _mm256_set1_epi16, _mm256_setr_epi16, _mm256_slli_epi16,
    _mm256_storeu_si256, _mm256_sub_epi16, _mm512_add_epi32, _mm512_castsi512_si128,
    _mm512_cmpgt_epu8_mask, _mm512_cvtepi16_epi8, _mm512_cvtepi32_epi16, _mm512_inserti32x4,
    _mm512_madd_epi16, _mm512_maddubs_epi16, _mm512_permutexvar_epi32, _mm512_set1_epi8,
    _mm512_set1_epi16, _mm512_setr_epi32, _mm512_setzero_si512, _mm512_shuffle_epi32,
    _mm512_sub_epi8,
};
use std::{
    any::TypeId,
    borrow::Cow,
    fmt::{Debug, Formatter, Result},
    marker::PhantomData,
    mem::{align_of, size_of, transmute},
    num::NonZeroU64,
    ptr::{read_unaligned, write_unaligned},
};
