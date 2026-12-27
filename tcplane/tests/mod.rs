mod server;

use tcplane::*;

use std::{
    ffi::c_void,
    future::pending,
    io::{self, Error, ErrorKind, IoSlice, Write, stderr},
    mem::size_of,
    net::{IpAddr, SocketAddr},
    os::fd::AsRawFd,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    task::{self, Poll},
    thread,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
    sync::{RwLock, RwLockReadGuard, RwLockWriteGuard},
    task::{JoinHandle, yield_now},
    time::{sleep, timeout},
};
