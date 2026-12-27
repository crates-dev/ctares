//! jwt-service
//!
//! A high-performance async library for JWT (JSON Web Token) authentication
//! and authorization. Supports token generation, validation, and custom
//! claims with optimized memory usage, ideal for HTTP clients/servers and
//! web applications.

mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
mod r#macro;
mod r#static;
mod r#struct;
mod r#type;

pub use {r#enum::*, r#struct::*};

use {r#const::*, r#fn::*, r#static::*, r#type::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    int8x16_t, int16x8_t, uint8x16_t, uint8x16x2_t, uint8x16x3_t, uint8x16x4_t, uint16x8_t,
    uint32x4_t, uint64x2_t, vaddq_u32, vandq_u8, vandq_u32, vceqq_u8, vcltq_s8, vcltq_u8,
    vdupq_n_s8, vdupq_n_u8, vdupq_n_u32, vdupq_n_u64, veorq_u8, veorq_u32, vextq_u8, vget_lane_u64,
    vld1q_s16, vld1q_u8, vld1q_u32, vld3q_u8, vld4q_u8, vmaxvq_u8, vminq_u8, vminvq_u8, vorrq_u8,
    vorrq_u32, vqtbl1q_u8, vqtbl2q_u8, vqtbl4q_u8, vreinterpret_u64_u8, vreinterpretq_s8_u8,
    vreinterpretq_u8_u16, vreinterpretq_u8_u32, vreinterpretq_u16_u8, vreinterpretq_u16_u32,
    vreinterpretq_u32_u8, vreinterpretq_u32_u64, vrev32q_u8, vsetq_lane_u32, vsetq_lane_u64,
    vsha256h2q_u32, vsha256hq_u32, vsha256su0q_u32, vsha256su1q_u32, vshlq_u16, vshrn_n_u16,
    vshrq_n_u8, vsliq_n_u8, vst1q_u8, vst1q_u32, vst3q_u8, vst4q_u8, vsubq_u8,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
#[cfg(not(debug_assertions))]
use std::arch::is_aarch64_feature_detected;
#[cfg(target_arch = "x86_64")]
#[cfg(not(all(target_feature = "sha", target_feature = "avx2")))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
#[cfg(any(
    target_feature = "sha",
    target_feature = "ssse3",
    target_feature = "avx2",
    not(debug_assertions)
))]
use std::arch::x86_64::{__m128i, _mm_loadu_si128, _mm_shuffle_epi8, _mm_storeu_si128};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi8, _mm256_and_si256, _mm256_broadcastsi128_si256,
    _mm256_castsi256_si128, _mm256_cmpeq_epi8, _mm256_cmpgt_epi8, _mm256_extracti128_si256,
    _mm256_loadu_si256, _mm256_madd_epi16, _mm256_maddubs_epi16, _mm256_movemask_epi8,
    _mm256_or_si256, _mm256_set1_epi8, _mm256_set1_epi32, _mm256_shuffle_epi8, _mm256_srli_epi16,
};
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
use std::arch::x86_64::{
    _mm_add_epi8, _mm_and_si128, _mm_cmpeq_epi8, _mm_madd_epi16, _mm_maddubs_epi16,
    _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8, _mm_set1_epi32, _mm_srli_epi16,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "sha", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm_add_epi32, _mm_alignr_epi8, _mm_blend_epi16, _mm_set_epi8, _mm_set_epi32,
    _mm_sha256msg1_epu32, _mm_sha256msg2_epu32, _mm_sha256rnds2_epu32, _mm_shuffle_epi32,
};
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "sha"))]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    _mm256_add_epi32, _mm256_andnot_si256, _mm256_setr_epi32, _mm256_slli_epi32, _mm256_srli_epi32,
    _mm256_storeu_si256, _mm256_xor_si256,
};
use std::{
    borrow::Cow,
    cell::UnsafeCell,
    collections::{HashMap, HashSet},
    error::Error,
    fmt::{self, Display, Formatter},
    hint::black_box,
    io::{self, Write},
    mem::MaybeUninit,
    ops::Range,
    ptr::{copy_nonoverlapping, read_unaligned, write_unaligned},
    slice,
    str::{from_utf8, from_utf8_unchecked},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use {
    jsonwebtoken::{
        Algorithm, AlgorithmFamily, DecodingKey, DecodingKeyKind, EncodingKey, Header, TokenData,
        Validation, decode, encode, errors,
    },
    lombok_macros::*,
    serde::{
        Deserialize, Deserializer, Serialize,
        de::{self, DeserializeSeed, IgnoredAny, MapAccess, Visitor},
    },
    serde_json::{self, Value, de::SliceRead},
};
