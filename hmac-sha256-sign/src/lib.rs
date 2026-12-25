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
#[cfg(not(all(target_feature = "sha", target_feature = "sse4.1")))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
use std::arch::x86_64::{
    __m128i, _mm_add_epi32, _mm_alignr_epi8, _mm_blend_epi16, _mm_loadu_si128, _mm_set_epi8,
    _mm_sha256msg1_epu32, _mm_sha256msg2_epu32, _mm_sha256rnds2_epu32, _mm_shuffle_epi8,
    _mm_shuffle_epi32, _mm_storeu_si128,
};
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::{
    arch::aarch64::{
        uint8x16_t, uint8x16x2_t, uint8x16x3_t, uint8x16x4_t, uint32x4_t, vaddq_u8, vaddq_u32,
        vandq_u8, vbslq_u8, vcltq_u8, vdupq_n_u8, vdupq_n_u32, veorq_u8, veorq_u32, vld1q_u8,
        vld1q_u32, vld2q_u8, vld3q_u8, vld4q_u8, vmaxvq_u8, vminvq_u8, vorrq_u8, vqtbl1q_u8,
        vqtbl4q_u8, vreinterpretq_u8_u32, vreinterpretq_u32_u8, vrev32q_u8, vsetq_lane_u32,
        vsha256h2q_u32, vsha256hq_u32, vsha256su0q_u32, vsha256su1q_u32, vshrq_n_u8, vsliq_n_u8,
        vst1q_u8, vst1q_u32, vst2q_u8, vst3q_u8, vst4q_u8, vsubq_u8,
    },
    ptr::copy_nonoverlapping,
};
use std::{hint::black_box, slice};
