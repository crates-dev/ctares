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
    int8x16_t, uint8x16_t, uint64x2_t, vaddlvq_u8, vaddq_u64, vaddv_u8, vandq_u8, vcgtq_s8,
    vdupq_n_s8, vdupq_n_u8, vdupq_n_u64, vget_high_u8, vget_low_u8, vgetq_lane_u64, vld1q_s8,
    vld1q_u8, vld1q_u64, vshlq_n_u64, vsubq_u8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
use std::arch::is_x86_feature_detected;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_cmpgt_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_set1_epi8,
};
#[cfg(target_arch = "x86_64")]
#[cfg(any(target_feature = "avx2", not(debug_assertions)))]
use std::arch::x86_64::{
    __m256i, _mm256_add_epi64, _mm256_set_epi64x, _mm256_setzero_si256, _mm256_slli_epi64,
    _mm256_storeu_si256,
};
use std::{
    cell::{self, RefCell, UnsafeCell},
    error, fmt,
    fs::{File, Metadata, OpenOptions, create_dir_all, remove_file, rename},
    hash::BuildHasherDefault,
    io::{Error, ErrorKind, Read, Write},
    mem,
    path::{Path, PathBuf},
};

use {
    dashmap::{DashMap, mapref::one::RefMut},
    lombok_macros::*,
    once_cell::sync::Lazy,
    twox_hash::XxHash3_64,
};
