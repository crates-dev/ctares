mod bench;
mod concurrency;
mod config;
mod lifecycle;
mod window;

use atomic_circuit_breaker::*;

use std::{
    hint::black_box,
    sync::{
        Arc, Barrier,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
