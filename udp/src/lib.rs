//! udp
//!
//! A lightweight and efficient Rust library for
//! building UDP servers with request-response handling.

mod attribute;
mod common;
mod config;
mod context;
mod error;
mod hook;
mod panic;
mod response;
mod server;
mod socket;
mod utils;

pub use {
    attribute::*, common::*, config::*, context::*, error::*, hook::*, panic::*, response::*,
    server::*, socket::*, utils::*,
};

pub use tokio;

use std::{
    any::Any,
    collections::HashMap,
    error::Error,
    fmt::{self, Display},
    future::Future,
    io::{self, ErrorKind},
    net::{IpAddr, SocketAddr},
    pin::Pin,
    sync::{
        self, Arc, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::{self, Waker},
};

use {
    lombok_macros::*,
    tokio::{
        net::UdpSocket,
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
