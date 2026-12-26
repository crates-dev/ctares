//! recoverable-thread-pool
//!
//! A thread pool that supports automatic recovery from panics,
//! allowing threads to restart after a panic. Useful for resilient
//! and fault-tolerant concurrency in network and web programming.

mod thread_pool;
mod worker;

pub use {thread_pool::*, worker::*};

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
use std::arch::asm;
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use std::arch::asm;
#[cfg(target_os = "windows")]
use std::sync::atomic::compiler_fence;
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use std::sync::atomic::compiler_fence;
use std::{
    any::Any,
    cell::{Cell, OnceCell, UnsafeCell},
    fmt::{self, Debug, Formatter},
    future::Future,
    hint::spin_loop,
    mem::{self, ManuallyDrop, MaybeUninit, align_of, size_of},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicIsize, AtomicPtr, AtomicUsize, Ordering, fence},
        mpsc::{Receiver, RecvError, SendError},
    },
    thread::{self, Thread, spawn},
    vec::IntoIter,
};

use {
    lombok_macros::*,
    recoverable_spawn::*,
    tokio::runtime::{Builder, Runtime},
};

#[cfg(test)]
use std::{
    sync::{
        Barrier, BarrierWaitResult,
        mpsc::{Sender, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
