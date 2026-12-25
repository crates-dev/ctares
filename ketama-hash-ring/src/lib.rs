//! ketama-hash-ring
//!
//! Zero-dependency consistent hashing suite providing Jump Consistent Hash,
//! weighted Ketama virtual-node rings, and Google Maglev O(1) lookup tables.

mod hash;
mod maglev;
mod ring;

pub use {hash::*, maglev::*, ring::*};

use std::{
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
};
