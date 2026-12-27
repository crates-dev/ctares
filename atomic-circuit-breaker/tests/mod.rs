mod bench;
mod concurrency;
mod config;
mod lifecycle;
mod window;

use atomic_circuit_breaker::*;

use std::{
    future::{Future, pending},
    hint::black_box,
    panic::{AssertUnwindSafe, catch_unwind},
    pin::{Pin, pin},
    sync::{
        Arc, Barrier,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll, Waker},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
