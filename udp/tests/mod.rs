mod server;

use std::{
    io,
    net::{IpAddr, SocketAddr},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{
    net::UdpSocket,
    sync::{Notify, RwLock, RwLockReadGuard, RwLockWriteGuard},
    task::{JoinError, JoinHandle, yield_now},
    time::{sleep, timeout},
};
use udp::*;
