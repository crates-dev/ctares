//! tcplane
//!
//! tcplane is a lightweight and high-performance Rust TCP server
//! library designed to simplify network service development.
//! It supports TCP communication, data stream management,
//! and connection handling, focusing on providing efficient
//! low-level network connections and data transmission capabilities,
//! making it ideal for building modern network services.

mod common;
mod config;
mod context;
mod error;
mod handler;
mod response;
mod server;
mod stream;
mod utils;

pub use {
    common::*, config::*, context::*, error::*, handler::*, response::*, server::*, stream::*,
    utils::*,
};

pub use tokio;

#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
use std::arch::aarch64::{
    uint8x16_t, vceqzq_u8, vget_lane_u64, vld1q_u8, vmaxvq_u8, vmvnq_u8, vorrq_u8,
    vreinterpret_u64_u8, vreinterpretq_u16_u8, vshrn_n_u16,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128, _mm_setzero_si128,
};
use std::{
    any::Any,
    cell::UnsafeCell,
    collections::HashMap,
    error::Error,
    fmt::{self, Display},
    future::Future,
    io::{self, ErrorKind, IoSlice},
    mem::{ManuallyDrop, MaybeUninit},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    num::NonZeroUsize,
    panic::{AssertUnwindSafe, catch_unwind},
    pin::Pin,
    ptr::{copy_nonoverlapping, write_unaligned},
    slice,
    sync::{
        self, Arc, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::{self, Poll, Waker},
    thread::available_parallelism,
};

use {
    lombok_macros::*,
    tokio::{
        io::{AsyncReadExt, AsyncWrite, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        spawn,
        sync::{
            RwLock, RwLockReadGuard, RwLockWriteGuard,
            watch::{
                Receiver, Sender, channel,
                error::{RecvError, SendError},
            },
        },
        task::JoinHandle,
    },
};

#[cfg(test)]
use std::{net, time::Duration};
#[cfg(test)]
use tokio::{
    runtime::{Builder, Runtime},
    time::sleep,
};
