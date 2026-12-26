//! tokio-broadcast
//!
//! tokio-broadcast is a lightweight
//! and ergonomic wrapper over Tokio’s broadcast channel designed
//! for easy-to-use publish-subscribe messaging in async Rust applications.
//! It simplifies the native Tokio broadcast API by providing a straightforward
//! interface for broadcasting messages to multiple subscribers with minimal boilerplate.

mod broadcast;
mod broadcast_map;

pub use {broadcast::*, broadcast_map::*};

use broadcast_map::ensure_membarrier_registered;
#[cfg(any(
    target_os = "windows",
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
use broadcast_map::issue_asymmetric_writer_barrier;
#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
use std::cell::Cell;
#[cfg(target_os = "windows")]
use std::sync::atomic::compiler_fence;
#[cfg(not(target_os = "windows"))]
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
use std::sync::atomic::fence;
#[cfg(target_os = "linux")]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use std::sync::{Once, atomic::compiler_fence};
use std::{
    array,
    cell::UnsafeCell,
    fmt::{self, Debug},
    hash::BuildHasherDefault,
    hint::spin_loop,
    mem::{self, MaybeUninit},
    ops::{Deref, DerefMut},
    pin::{Pin, pin},
    ptr, str,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    thread::{self, Thread, ThreadId, yield_now},
};
#[cfg(test)]
use std::{sync::Barrier, thread::JoinHandle, time::Duration};
use {
    dashmap::DashMap,
    tokio::sync::{
        Notify,
        broadcast::error::{RecvError, SendError, TryRecvError},
        futures::Notified,
    },
    twox_hash::XxHash3_64,
};
