mod config;
mod fallback;
mod parity;

use std::{
    collections::{BTreeSet, HashSet},
    thread::{self, Scope, ScopedJoinHandle},
};

use {sparse_engram::*, sparse_engram_gpu::*};
