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

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint64x2_t, vaddq_u64, vaddvq_u64, vandq_u64, vcgtq_u64, vcombine_u64, vdupq_n_u64, veorq_u64,
    vget_low_u64, vld1q_u64,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::{
    arch::x86_64::{
        __m128i, _mm_add_epi64, _mm_and_si128, _mm_cmpeq_epi32, _mm_cvtsi128_si64, _mm_loadu_si128,
        _mm_set_epi64x, _mm_set1_epi64x, _mm_setzero_si128, _mm_shuffle_epi32, _mm_srli_epi64,
        _mm_srli_si128, _rdtsc,
    },
    cell::UnsafeCell,
    sync::OnceLock,
};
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
