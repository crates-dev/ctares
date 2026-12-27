//! token-bucket
//!
//! Zero-dependency, lock-free atomic GCRA, Fixed-Window, Token-Bucket, and
//! 64-way sharded bounded keyed rate-limiting engine.

mod clock;
mod decision;
mod error;
mod fixed_window;
mod gcra;
mod hasher;
mod keyed;
mod token_bucket;

pub use {clock::*, decision::*, error::*, fixed_window::*, gcra::*, keyed::*, token_bucket::*};

pub(crate) use hasher::*;

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::aarch64::{
    uint8x16_t, uint16x8_t, vandq_u16, vceqq_u8, vceqzq_u8, vcltzq_s8, vdupq_n_u8, vdupq_n_u16,
    vget_lane_u64, vld1q_u8, vminvq_u8, vreinterpret_u64_u8, vreinterpretq_s8_u8,
    vreinterpretq_u16_u8, vshrn_n_u16,
};
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _MM_HINT_T0, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_prefetch,
    _mm_set1_epi8, _mm_setzero_si128,
};
#[cfg(target_os = "linux")]
use std::sync::atomic::AtomicBool;
use std::{
    borrow::Borrow,
    cell::{Cell, UnsafeCell},
    error::Error,
    fmt,
    hash::{BuildHasher, Hash, Hasher},
    hint::spin_loop,
    mem::{self, MaybeUninit},
    ops::{Deref, DerefMut},
    ptr, slice, str,
    sync::{
        Arc,
        atomic::{self, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    thread::yield_now,
    time::{Duration, Instant},
};
#[cfg(test)]
use std::{
    sync::Barrier,
    thread::{self, JoinHandle},
};
