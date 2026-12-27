mod retry;

use jitter_backoff::*;

use std::{
    hint::black_box,
    sync::{Arc, Barrier},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
