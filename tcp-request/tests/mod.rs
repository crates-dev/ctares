mod request_builder;

use std::{
    io::{self, ErrorKind, IoSlice, Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard},
    thread::{JoinHandle, sleep, spawn},
    time::{Duration, Instant},
};
use tcp_request::*;
