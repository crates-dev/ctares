//! chunkify
//!
//! A simple and efficient chunking library for Rust.

mod r#const;
mod r#enum;
mod r#impl;
mod r#static;
mod r#struct;
mod r#trait;
mod r#type;

pub use {r#const::*, r#enum::*, r#struct::*, r#trait::*};

use {r#static::*, r#type::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    int8x16_t, uint8x16_t, vaddlvq_s8, vaddlvq_u8, vaddq_s8, vaddv_u8, vandq_u8, vcgtq_s8,
    vdupq_n_s8, vdupq_n_u8, vget_high_u8, vget_low_u8, vgetq_lane_u64, vld1q_s8, vld1q_u8,
    vmaxvq_u8, vorrq_u8, vpaddq_u8, vreinterpretq_s8_u8, vreinterpretq_u64_u8, vsubq_u8,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_add_epi8, _mm_cmpgt_epi8, _mm_cvtsi128_si64, _mm_loadu_si128, _mm_movemask_epi8,
    _mm_or_si128, _mm_sad_epu8, _mm_set1_epi8, _mm_setzero_si128, _mm_srli_si128, _mm_sub_epi8,
};
use std::{
    cell::{self, RefCell, UnsafeCell},
    error, fmt,
    fs::{File, Metadata, OpenOptions, create_dir_all, remove_file, rename},
    hash::BuildHasherDefault,
    io::{Error, ErrorKind, Read, Write},
    mem,
    path::{Path, PathBuf},
    ptr::read_unaligned,
};

use {
    dashmap::{DashMap, mapref::one::RefMut},
    lombok_macros::*,
    once_cell::sync::Lazy,
    twox_hash::XxHash3_64,
};
