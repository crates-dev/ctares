mod request_builder;

use std::{
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{Arc, Mutex, MutexGuard},
    thread::{JoinHandle, sleep, spawn},
    time::{Duration, Instant},
};
use tcp_request::*;
