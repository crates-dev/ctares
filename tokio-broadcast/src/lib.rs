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

#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
use std::cell::Cell;
use std::{
    array,
    cell::UnsafeCell,
    fmt::{self, Debug},
    hash::BuildHasherDefault,
    hint::spin_loop,
    mem,
    ops::{Deref, DerefMut},
    str,
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    thread::yield_now,
};
use {
    dashmap::DashMap,
    tokio::sync::broadcast::{
        error::{RecvError, SendError, TryRecvError},
        {Receiver, Sender},
    },
    twox_hash::XxHash3_64,
};
