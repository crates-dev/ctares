//! recoverable-spawn
//!
//! A thread that supports automatic recovery from panics,
//! allowing threads to restart after a panic. Useful for resilient
//! and fault-tolerant concurrency in network and web programming.

mod r#async;
mod common;
mod sync;

pub use {r#async::*, common::*, sync::*};

use std::{
    any::Any,
    borrow::Cow,
    future::Future,
    mem::{self, ManuallyDrop},
    panic::{AssertUnwindSafe, PanicHookInfo, catch_unwind, resume_unwind, set_hook},
    pin::Pin,
    sync::{
        Arc, Once,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
};

use tokio::{spawn, task::JoinError};
