//! sparse-engram
//!
//! Deterministic, CPU-only Predictive Sparse Engram Cortex combining sparse
//! block-code encoding, active dendritic predictive coding, complementary
//! hippocampal/neocortical memory, sleep consolidation, closed-world grounded
//! retrieval, TSV/JSONL exchange, and compact binary `.eng` persistence.

mod brain;
mod codec;
mod cortex;
mod encoder;
mod exchange;
mod ground;
mod kernel;
mod memory;

pub use {brain::*, codec::*, cortex::*, encoder::*, exchange::*, ground::*, kernel::*, memory::*};

use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, VecDeque},
    error::Error,
    ffi::OsStr,
    fmt::{self, Display, Formatter},
    fs::{self, File},
    io::{self, BufRead, BufReader, BufWriter, Cursor, Read, Take, Write},
    mem::{size_of, take},
    num::ParseIntError,
    path::Path,
    str::{self, Chars, from_utf8},
};

use lombok_macros::{Data, DisplayDebug, Getter, GetterMut, New};
