//! atomic-circuit-breaker
//!
//! Lock-free, zero-allocation state-machine circuit breaker (`Closed` / `Open` / `HalfOpen`)
//! with striped sliding-window failure-rate tracking, consecutive-failure tripping,
//! cooldown recovery, and atomic `HalfOpen` probe gating.

mod breaker;
mod clock;
mod config;
mod decision;
mod error;
mod state;
mod window;

pub use {breaker::*, clock::*, config::*, decision::*, error::*, state::*};

pub(crate) use window::*;

#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::{arch::x86_64::_rdtsc, cell::UnsafeCell, sync::OnceLock};
use std::{
    array::from_fn,
    error::Error,
    fmt,
    future::Future,
    mem,
    sync::atomic::{AtomicU32, AtomicU64, Ordering, fence},
    time::{Duration, Instant},
};
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
use std::{cell::Cell, sync::atomic::AtomicUsize};
