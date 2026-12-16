//! system-time
//!
//! A library for fetching the current time based on the system's locale settings.

mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
mod r#static;
mod r#struct;

pub use {r#enum::Lang, r#struct::SystemClock};

use {r#const::*, r#fn::*, r#static::*, r#struct::TimeFormatCache};

#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(not(target_arch = "aarch64"))]
use std::time::Instant;
use std::{
    cell::UnsafeCell,
    env,
    ffi::OsString,
    fmt,
    ptr::copy_nonoverlapping,
    str::FromStr,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};
