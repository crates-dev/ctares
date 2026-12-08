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
    uint8x16_t, uint16x8_t, vaddlvq_u16, vdupq_n_u8, vget_low_u8, vld1q_u8, vmaxvq_u8,
    vmlal_high_u8, vmull_u8, vsubq_u8,
};
use std::{any::TypeId, borrow::Cow, marker::PhantomData, mem::transmute};
