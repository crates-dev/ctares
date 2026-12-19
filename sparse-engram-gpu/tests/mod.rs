mod config;
mod fallback;
mod parity;
mod shared;

use std::{
    collections::{BTreeSet, HashSet},
    ptr,
    thread::{self, Scope, ScopedJoinHandle},
};

use {sparse_engram::*, sparse_engram_gpu::*};
