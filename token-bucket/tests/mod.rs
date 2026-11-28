mod bench;
mod bucket;
mod fixed_window;
mod gcra;
mod keyed;

use token_bucket::*;

use std::{
    hint::black_box,
    sync::{
        Arc, Barrier,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
