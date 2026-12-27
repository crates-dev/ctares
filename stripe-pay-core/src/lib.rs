//! stripe-pay-core
//!
//! Shared Stripe domain types for the stripe-pay-sdk workspace: money
//! handling, typed Stripe identifiers, payment intents, charges,
//! refunds, structured errors, and Stripe's bracketed form encoding.

mod charge;
mod error;
mod form;
mod id;
mod money;
mod payment_intent;
mod payment_method;
mod r#protocol;
mod refund;

pub use r#protocol::*;

pub use {
    charge::*, error::*, form::*, id::*, money::*, payment_intent::*, payment_method::*, refund::*,
};

pub use rust_decimal::{
    Decimal,
    prelude::{FromPrimitive, ToPrimitive},
};
pub use serde::{Deserialize, Serialize};
pub use serde_json::{Value, json};

pub use lombok_macros::*;

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x8_t, uint8x16_t, vaddlvq_u8, vaddq_u8, vand_u8, vandq_u8, vbicq_u8, vbsl_u8, vbslq_u8,
    vceq_u8, vceqq_u8, vdup_n_u8, vdupq_n_u8, vget_lane_u64, vgetq_lane_u64, vld1_u8, vld1q_u8,
    vmaxvq_u8, vminv_u8, vminvq_u8, vmvnq_u8, vorrq_u8, vpaddq_u8, vqtbl1_u8, vqtbl1q_u8,
    vreinterpret_u64_u8, vreinterpretq_u16_u8, vreinterpretq_u64_u8, vshr_n_u8, vshrn_n_u16,
    vshrq_n_u8, vst1_u8, vst1q_u8, vtst_u8, vtstq_u8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_add_epi8, _mm_and_si128, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128,
    _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8, _mm_storeu_si128, _mm_sub_epi8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_cmpeq_epi8, _mm256_loadu_si256, _mm256_movemask_epi8, _mm256_or_si256,
    _mm256_set1_epi8,
};
use std::{
    fmt::{self, Display, Formatter},
    mem::MaybeUninit,
    ptr::{self, copy, copy_nonoverlapping, read_unaligned, write_unaligned},
    slice,
    str::{self, FromStr},
};
