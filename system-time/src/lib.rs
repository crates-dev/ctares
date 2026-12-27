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

use {
    r#const::*,
    r#fn::*,
    r#static::*,
    r#struct::{AlignedBuf, TimeFormatCache},
};

#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::_rdtsc;
#[cfg(target_arch = "x86_64")]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "aarch64"))]
use std::time::Instant;
use std::{
    cell::UnsafeCell,
    env,
    ffi::OsString,
    fmt,
    mem::MaybeUninit,
    ptr::copy_nonoverlapping,
    str::FromStr,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};
