//! wildcard-glob
//!
//! Zero-dependency, zero-allocation compiled wildcard and path glob matcher
//! supporting `*`, `**`, `?`, character classes, brace alternation, and `GlobSet`.

mod error;
mod pattern;
mod set;

pub use {error::*, pattern::*, set::*};

use std::{
    collections::HashMap,
    error::Error,
    fmt,
    hash::{BuildHasher, Hasher},
    mem::MaybeUninit,
    slice::from_raw_parts,
    str::{FromStr, from_utf8, from_utf8_unchecked},
};
