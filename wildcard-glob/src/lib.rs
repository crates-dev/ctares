//! wildcard-glob
//!
//! Zero-dependency, zero-allocation compiled wildcard and path glob matcher
//! supporting `*`, `**`, `?`, character classes, brace alternation, and `GlobSet`.

mod error;
mod pattern;
mod set;

pub use {error::*, pattern::*, set::*};

use std::{
    collections::HashSet,
    error::Error,
    fmt,
    hash::{BuildHasher, Hasher},
    str::FromStr,
};
