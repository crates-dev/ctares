mod id;

use atomic_snowflake::*;

use std::{
    collections::HashSet,
    fmt::Write,
    hint::black_box,
    str::FromStr,
    sync::{
        Arc, Barrier,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::Instant,
};
