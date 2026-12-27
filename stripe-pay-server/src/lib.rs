//! stripe-pay-server
//!
//! Server-side transport for the Stripe payment SDK: signed webhook
//! verification over the shared `stripe-pay-core` domain types.

mod r#signature;
mod r#webhook;

pub use {r#signature::*, r#webhook::*};

pub use hmac::{Hmac, KeyInit, Mac};
pub use lombok_macros::*;
pub use sha2::{Digest, Sha256};
pub use std::fmt::{self, Display, Formatter};
pub use stripe_pay_core::*;

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, uint8x16x2_t, uint32x4_t, uint64x2_t, vaddq_u32, vandq_u8, vceqq_u8, vdupq_n_u8,
    vdupq_n_u32, vdupq_n_u64, veorq_u8, vget_lane_u64, vgetq_lane_u32, vld1q_u8, vld1q_u32,
    vld2q_u8, vmaxvq_u8, vorrq_u8, vorrq_u32, vpmaxq_u8, vqtbl1q_u8, vqtbl2q_u8,
    vreinterpret_u64_u8, vreinterpretq_u8_u32, vreinterpretq_u16_u8, vreinterpretq_u32_u8,
    vreinterpretq_u32_u64, vrev32q_u8, vsetq_lane_u32, vsetq_lane_u64, vsha256h2q_u32,
    vsha256hq_u32, vsha256su0q_u32, vsha256su1q_u32, vshrn_n_u16, vshrq_n_u8, vst1q_u8, vst1q_u32,
    vst2q_u8,
};
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
#[cfg(not(debug_assertions))]
use std::arch::is_aarch64_feature_detected;
#[cfg(target_arch = "x86_64")]
#[cfg(not(all(
    target_feature = "sha",
    target_feature = "sse4.1",
    target_feature = "avx2",
    target_feature = "avx512f"
)))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi32, _mm256_and_si256, _mm256_andnot_si256, _mm256_or_si256,
    _mm256_set1_epi32, _mm256_setr_epi32, _mm256_slli_epi32, _mm256_srli_epi32,
    _mm256_storeu_si256, _mm256_xor_si256,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
use std::arch::x86_64::{
    __m512i, _mm512_add_epi32, _mm512_ror_epi32, _mm512_set1_epi32, _mm512_setr_epi32,
    _mm512_srli_epi32, _mm512_storeu_si512, _mm512_ternarylogic_epi32,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm_add_epi32, _mm_alignr_epi8, _mm_blend_epi16, _mm_set_epi8, _mm_sha256msg1_epu32,
    _mm_sha256msg2_epu32, _mm_sha256rnds2_epu32, _mm_shuffle_epi8, _mm_shuffle_epi32,
    _mm_storeu_si128,
};
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
#[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
use std::ptr::copy_nonoverlapping;
use std::{cell::UnsafeCell, env::var, hint::black_box, ptr::read_unaligned};
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::{
    mem::MaybeUninit,
    ptr::{null, write_unaligned},
};
