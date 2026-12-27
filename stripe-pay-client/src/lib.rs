//! stripe-pay-client
//!
//! Browser side of the Stripe payment SDK: the payment element
//! configuration the checkout page mounts, built over the shared
//! `stripe-pay-core` request and response types.

mod r#element;
mod r#host;
mod r#mount;

pub use {r#element::*, r#host::*, r#mount::*};

pub use lombok_macros::*;

pub use std::fmt::{self, Display, Formatter};
pub use stripe_pay_core::*;

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, vceqq_u8, vcltq_u8, vdupq_n_u8, vget_lane_u64, vld1q_u8, vmaxvq_u8, vorrq_u8,
    vreinterpret_u64_u8, vreinterpretq_u16_u8, vshrn_n_u16, vst1q_u8,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_max_epu8, _mm_movemask_epi8, _mm_or_si128,
    _mm_set1_epi8, _mm_storeu_si128,
};
use std::ptr::copy_nonoverlapping;
#[cfg(target_endian = "little")]
use std::ptr::{read_unaligned, write_unaligned};
