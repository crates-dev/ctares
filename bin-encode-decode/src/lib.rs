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
    uint8x16_t, uint8x16x4_t, vandq_u8, vbicq_u8, vceqq_u8, vdupq_n_u8, veorq_u8, vld1q_u8,
    vld4q_u8, vmaxvq_u8, vorrq_u8, vqtbl1q_u8, vqtbl4q_u8, vshlq_n_u8, vshrq_n_u8, vst1q_u8,
    vst4q_u8, vsubq_u8,
};
use std::{cell::UnsafeCell, fmt, ptr::copy_nonoverlapping};
