//! bloom-bitset
//!
//! Zero-dependency probabilistic data structures: 512-bit cache-line-blocked
//! Bloom filter, 4-bit saturating Counting Bloom filter, and HyperLogLog.

mod blocked;
mod counting;
mod hash;
mod hll;

pub use {blocked::*, counting::*, hash::*, hll::*};

pub(crate) use hash::hash_pair;

use std::{
    collections::hash_map::DefaultHasher,
    f64::consts::LN_2,
    hash::{Hash, Hasher},
};
