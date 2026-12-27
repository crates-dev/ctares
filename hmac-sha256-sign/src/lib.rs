//! hmac-sha256-sign
//!
//! Zero-dependency pure-Rust SHA-256, precomputed-midstate HMAC-SHA256,
//! RFC 5869 HKDF-SHA256, constant-time equality, Base64URL, signed tokens,
//! and RFC 4226/6238 HOTP/TOTP.

mod base64url;
mod hkdf;
mod hmac;
mod sha256;
mod token;
mod totp;

pub use {base64url::*, hkdf::*, hmac::*, sha256::*, token::*, totp::*};

#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
#[cfg(not(debug_assertions))]
use std::arch::is_aarch64_feature_detected;
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "ssse3"))]
#[cfg(not(debug_assertions))]
use std::arch::x86_64::__cpuid;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_add_epi8, _mm_and_si128, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128,
    _mm_movemask_epi8, _mm_or_si128, _mm_packus_epi16, _mm_set1_epi8, _mm_set1_epi16,
    _mm_setzero_si128, _mm_slli_epi16, _mm_srli_epi16, _mm_storeu_si128, _mm_sub_epi8,
    _mm_unpackhi_epi8, _mm_unpacklo_epi8, _mm_xor_si128,
};
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi32, _mm256_and_si256, _mm256_andnot_si256, _mm256_or_si256,
    _mm256_set1_epi32, _mm256_setr_epi32, _mm256_slli_epi32, _mm256_srli_epi32,
    _mm256_storeu_si256, _mm256_xor_si256,
};
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
use std::arch::x86_64::{
    __m512i, _mm512_add_epi32, _mm512_ror_epi32, _mm512_set1_epi32, _mm512_setr_epi32,
    _mm512_srli_epi32, _mm512_storeu_si512, _mm512_ternarylogic_epi32,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm_add_epi32, _mm_alignr_epi8, _mm_blend_epi16, _mm_set_epi32, _mm_sha256msg1_epu32,
    _mm_sha256msg2_epu32, _mm_sha256rnds2_epu32, _mm_shuffle_epi32,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "ssse3", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm_madd_epi16, _mm_maddubs_epi16, _mm_mulhi_epu16, _mm_mullo_epi16, _mm_set1_epi32,
    _mm_subs_epu8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(
    target_feature = "ssse3",
    target_feature = "sha",
    not(debug_assertions)
))]
use std::arch::x86_64::{_mm_set_epi8, _mm_shuffle_epi8};
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::{
    arch::aarch64::{
        uint8x8_t, uint8x8x3_t, uint8x8x4_t, uint8x16_t, uint8x16x2_t, uint8x16x3_t, uint8x16x4_t,
        uint32x4_t, vaddq_u8, vaddq_u32, vand_u8, vandq_u8, vandq_u32, vbslq_u8, vceqq_u8,
        vcleq_u8, vcombine_u8, vcreate_u8, vdup_n_u8, vdupq_n_u8, vdupq_n_u32, vdupq_n_u64,
        veorq_u8, veorq_u32, vgetq_lane_u32, vgetq_lane_u64, vld1_u8, vld1q_u8, vld1q_u32,
        vld2q_u8, vld3_u8, vld3q_u8, vld4_u8, vld4q_u8, vmaxv_u8, vmaxvq_u8, vminvq_u8, vorr_u8,
        vorrq_u8, vorrq_u32, vpmaxq_u8, vqtbl1q_u8, vqtbl2q_u8, vqtbl4_u8, vqtbl4q_u8, vqtbx1_u8,
        vqtbx1q_u8, vqtbx4_u8, vqtbx4q_u8, vreinterpretq_u8_u32, vreinterpretq_u32_u8,
        vreinterpretq_u32_u64, vreinterpretq_u64_u8, vrev32q_u8, vsetq_lane_u32, vsetq_lane_u64,
        vsha256h2q_u32, vsha256hq_u32, vsha256su0q_u32, vsha256su1q_u32, vshlq_n_u32, vshr_n_u8,
        vshrq_n_u8, vshrq_n_u32, vsli_n_u8, vsliq_n_u8, vst1q_u8, vst1q_u32, vst2q_u8, vst3_u8,
        vst3q_u8, vst4_u8, vst4q_u8, vsub_u8, vsubq_u8,
    },
    ptr::{null, write_unaligned},
};
use std::{
    hint::black_box,
    mem::MaybeUninit,
    ptr::{copy_nonoverlapping, read_unaligned},
    slice,
};
