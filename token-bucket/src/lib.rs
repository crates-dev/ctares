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

use std::{
    borrow::Borrow,
    collections::HashMap,
    error::Error,
    fmt,
    hash::{BuildHasher, Hash, Hasher},
    sync::{
        RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
