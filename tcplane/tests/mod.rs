mod server;

use tcplane::*;

use std::{
    ffi::c_void,
    future::pending,
    io::{self, Error, Write, stderr},
    mem::size_of,
    net::{IpAddr, SocketAddr},
    os::fd::AsRawFd,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
    sync::{RwLock, RwLockReadGuard},
    task::{JoinHandle, yield_now},
    time::{sleep, timeout},
};
