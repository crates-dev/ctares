//! atomic-circuit-breaker
//!
//! Zero-dependency, lock-free atomic sliding-window circuit breaker with CAS
//! probe gating, monotonic clock support, and RAII permit guards.

mod breaker;
mod clock;
mod config;
mod decision;
mod error;
mod state;
mod window;

pub use {breaker::*, clock::*, config::*, decision::*, error::*, state::*};

pub(crate) use window::*;

use std::{
    error::Error,
    fmt, mem,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
