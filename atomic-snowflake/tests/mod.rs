mod id;

use atomic_snowflake::*;

use std::{
    collections::HashSet,
    str::FromStr,
    sync::{
        Arc, Barrier,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
};
