//! recoverable-thread-pool
//!
//! A thread pool that supports automatic recovery from panics,
//! allowing threads to restart after a panic. Useful for resilient
//! and fault-tolerant concurrency in network and web programming.

mod thread_pool;
mod worker;

pub use {thread_pool::*, worker::*};

use std::{
    any::Any,
    cell::OnceCell,
    collections::VecDeque,
    fmt::{self, Debug, Formatter},
    future::Future,
    hint::spin_loop,
    mem,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, RecvError, SendError},
    },
    thread::spawn,
};

use {
    lombok_macros::*,
    recoverable_spawn::*,
    tokio::runtime::{Builder, Runtime},
};
