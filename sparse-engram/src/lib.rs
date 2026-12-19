//! sparse-engram
//!
//! Deterministic, CPU-first Predictive Sparse Engram Cortex combining sparse
//! block-code encoding, active dendritic predictive coding, complementary
//! hippocampal/neocortical memory, sleep consolidation, closed-world grounded
//! retrieval, TSV/JSONL exchange, and compact binary `.eng` persistence.

mod brain;
mod codec;
mod cortex;
mod encoder;
mod exchange;
mod facade;
mod ground;
mod kernel;
mod memory;

pub use {
    brain::*, codec::*, cortex::*, encoder::*, exchange::*, facade::*, ground::*, kernel::*,
    memory::*,
};

#[cfg(not(target_arch = "wasm32"))]
use std::thread::{self, Scope, ScopedJoinHandle};
use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque},
    error::Error,
    ffi::OsStr,
    fmt::{self, Display, Formatter},
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{self, BufRead, BufReader, BufWriter, Read, Take, Write},
    mem::{size_of, take},
    num::ParseIntError,
    path::Path,
    str::{self, FromStr, from_utf8},
};

use lombok_macros::{Data, Getter, GetterMut, New};
