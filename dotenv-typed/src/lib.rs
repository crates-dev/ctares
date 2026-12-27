//! dotenv-typed
//!
//! Zero-dependency `.env` parser, typed environment configuration loader,
//! duration/list parsing helpers, and secret-redacting `SecretString`.

mod error;
mod loader;
mod parser;
mod secret;

pub use {error::*, loader::*, parser::*, secret::*};

#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
use std::arch::aarch64::{
    uint8x16_t, uint64x2_t, vandq_u8, vbicq_u8, vceqq_u8, vdupq_n_u8, vget_lane_u64,
    vgetq_lane_u64, vld1q_u8, vmaxvq_u8, vminvq_u8, vorrq_u8, vpaddq_u8, vqtbl1q_u8,
    vreinterpret_u64_u8, vreinterpretq_s8_u8, vreinterpretq_u16_u8, vreinterpretq_u64_u8, vshlq_u8,
    vshrn_n_u16, vshrq_n_u8, vst1q_u8, vtstq_u8,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_and_si128, _mm_andnot_si128, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128,
    _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8, _mm_storeu_si128,
};
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fmt, fs, io,
    mem::MaybeUninit,
    path::Path,
    ptr::{copy_nonoverlapping, read_unaligned},
    slice::from_raw_parts,
    str::{self, FromStr},
    sync::OnceLock,
    time::Duration,
};
