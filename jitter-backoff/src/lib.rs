//! jitter-backoff
//!
//! Zero-dependency exponential backoff, full/equal/decorrelated jitter,
//! deadline retry budgets, `Retry-After` parsing, and retry execution helpers.

mod backoff;
mod budget;
mod header;

pub use {backoff::*, budget::*, header::*};

use std::{
    str::{Split, SplitAsciiWhitespace, from_utf8},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
