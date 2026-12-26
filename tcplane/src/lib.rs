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

use std::{
    any::Any,
    cell::UnsafeCell,
    collections::HashMap,
    error::Error,
    fmt::{self, Display},
    future::Future,
    io::{self, ErrorKind, IoSlice},
    mem::{ManuallyDrop, MaybeUninit},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    num::NonZeroUsize,
    panic::{AssertUnwindSafe, catch_unwind},
    pin::Pin,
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
