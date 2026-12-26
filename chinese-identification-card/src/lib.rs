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
    uint8x8_t, uint8x16_t, uint16x8_t, vaddlvq_u8, vaddq_u16, vand_u8, vceq_u8, vdup_n_u8,
    vdup_n_u32, vdupq_n_u8, vdupq_n_u64, vget_lane_u32, vld1q_u8, vmaxq_u8, vmaxvq_u8, vmlsq_n_u16,
    vmovn_u16, vmulq_u8, vpaddlq_u8, vpaddq_u16, vqdmulhq_n_s16, vqtbl1_u8, vreinterpret_u8_u32,
    vreinterpret_u32_u8, vreinterpretq_s16_u16, vreinterpretq_u16_s16, vreinterpretq_u16_u64,
    vshlq_n_u16, vsubq_u8,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_add_epi32, _mm_cmpgt_epi8, _mm_cvtsi128_si32, _mm_loadu_si128, _mm_madd_epi16,
    _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8, _mm_setzero_si128, _mm_srli_si128,
    _mm_sub_epi8,
};
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
use std::arch::x86_64::{_mm_maddubs_epi16, _mm_set1_epi16};
#[cfg(all(target_arch = "x86_64", not(target_feature = "ssse3")))]
use std::arch::x86_64::{_mm_unpackhi_epi8, _mm_unpacklo_epi8};
use std::{
    any::TypeId,
    borrow::Cow,
    marker::PhantomData,
    mem::transmute,
    ptr::{copy_nonoverlapping, read_unaligned, write_unaligned},
};
