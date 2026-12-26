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

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
use std::arch::asm;
use std::{
    array::from_fn,
    error::Error,
    fmt,
    future::Future,
    mem,
    sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering, fence},
    time::{Duration, Instant},
};
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
use std::{cell::Cell, sync::atomic::AtomicUsize};
