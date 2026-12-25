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

#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
use std::cell::Cell;
#[cfg(target_os = "linux")]
use std::sync::atomic::AtomicBool;
use std::{
    borrow::Borrow,
    cell::UnsafeCell,
    error::Error,
    fmt,
    hash::{BuildHasher, Hash, Hasher},
    hint::spin_loop,
    mem::{self, MaybeUninit},
    ops::{Deref, DerefMut},
    sync::atomic::{self, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    thread::yield_now,
    time::{Duration, Instant},
};
