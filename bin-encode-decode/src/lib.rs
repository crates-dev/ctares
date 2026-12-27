//! bin-encode-decode
//!
//! A high-performance binary encode and decode library
//! that supports customizable character sets beyond Base64.

mod common;
mod decode;
mod encode;

pub use {common::*, decode::*, encode::*};

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::{
    uint8x8_t, uint8x8x4_t, uint8x16_t, uint8x16x2_t, uint8x16x3_t, uint8x16x4_t, uint16x8_t,
    vaddq_u8, vand_u8, vandq_u8, vbic_u8, vbslq_u8, vceq_u8, vceqq_u8, vcleq_u8, vcltq_u8,
    vdup_n_u8, vdupq_n_u8, veor_u8, veorq_u8, vld1_u8, vld1q_u8, vld2q_u8, vld3q_u8, vld4_u8,
    vld4q_u8, vmaxv_u8, vmaxvq_u8, vmin_u8, vminq_u8, vminv_u8, vminvq_u8, vmvnq_u8, vorr_u8,
    vorrq_u8, vqtbl1_u8, vqtbl1q_u8, vqtbl4_u8, vqtbl4q_u8, vqtbx1_u8, vqtbx1q_u8,
    vreinterpretq_u8_u16, vreinterpretq_u16_u8, vshl_n_u8, vshlq_n_u8, vshr_n_u8, vshrq_n_u8,
    vsli_n_u8, vsliq_n_u8, vst1_u8, vst1q_u8, vst2q_u8, vst3q_u8, vst4_u8, vst4q_u8, vsub_u8,
    vsubq_u8, vuzp1q_u8, vuzp1q_u16, vuzp2q_u8, vuzp2q_u16, vzip1q_u8, vzip1q_u16, vzip2q_u8,
    vzip2q_u16,
};
#[cfg(target_arch = "x86_64")]
#[cfg(not(all(
    target_feature = "avx2",
    target_feature = "avx512vbmi",
    target_feature = "ssse3"
)))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_add_epi8, _mm_and_si128, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8,
    _mm_or_si128, _mm_packs_epi32, _mm_packus_epi16, _mm_set1_epi8, _mm_set1_epi16, _mm_set1_epi32,
    _mm_setzero_si128, _mm_slli_epi16, _mm_srli_epi16, _mm_srli_epi32, _mm_storeu_si128,
    _mm_sub_epi8, _mm_unpackhi_epi8, _mm_unpackhi_epi16, _mm_unpacklo_epi8, _mm_unpacklo_epi16,
    _mm_xor_si128,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi8, _mm256_and_si256, _mm256_andnot_si256, _mm256_blendv_epi8,
    _mm256_broadcastsi128_si256, _mm256_cmpeq_epi8, _mm256_cmpgt_epi8, _mm256_loadu_si256,
    _mm256_min_epu8, _mm256_movemask_epi8, _mm256_or_si256, _mm256_permute2x128_si256,
    _mm256_permutevar8x32_epi32, _mm256_set1_epi8, _mm256_set1_epi32, _mm256_setr_epi8,
    _mm256_setr_epi32, _mm256_setzero_si256, _mm256_shuffle_epi8, _mm256_slli_epi16,
    _mm256_srli_epi16, _mm256_storeu_si256, _mm256_sub_epi8, _mm256_unpackhi_epi8,
    _mm256_unpackhi_epi16, _mm256_unpacklo_epi8, _mm256_unpacklo_epi16, _mm256_xor_si256,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx512vbmi", not(debug_assertions)))]
use std::arch::x86_64::{
    __m512i, _mm512_add_epi8, _mm512_and_si512, _mm512_andnot_si512, _mm512_cmpeq_epi8_mask,
    _mm512_loadu_si512, _mm512_maskz_mov_epi8, _mm512_min_epu8, _mm512_or_si512,
    _mm512_permutex2var_epi8, _mm512_permutex2var_epi64, _mm512_permutexvar_epi8, _mm512_set1_epi8,
    _mm512_set1_epi32, _mm512_setr_epi64, _mm512_setzero_si512, _mm512_slli_epi16,
    _mm512_srli_epi16, _mm512_storeu_si512, _mm512_sub_epi8, _mm512_test_epi8_mask,
    _mm512_xor_si512,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "ssse3", not(debug_assertions)))]
use std::arch::x86_64::{_mm_cmpgt_epi8, _mm_shuffle_epi8};
use std::{cell::UnsafeCell, fmt, ptr::copy_nonoverlapping, str::from_utf8};
