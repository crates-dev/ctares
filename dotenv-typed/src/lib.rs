//! dotenv-typed
//!
//! Zero-dependency `.env` parser, typed environment configuration loader,
//! duration/list parsing helpers, and secret-redacting `SecretString`.

mod error;
mod loader;
mod parser;
mod secret;

pub use {error::*, loader::*, parser::*, secret::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, vceqq_u8, vdupq_n_u8, vget_lane_u64, vld1q_u8, vreinterpret_u64_u8,
    vreinterpretq_u16_u8, vshrn_n_u16,
};
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fmt, fs, io,
    path::Path,
    ptr::copy_nonoverlapping,
    str::{self, FromStr},
    time::Duration,
};
