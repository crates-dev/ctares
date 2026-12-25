//! ketama-hash-ring
//!
//! Zero-dependency consistent hashing suite providing Jump Consistent Hash,
//! weighted Ketama virtual-node rings, and Google Maglev O(1) lookup tables.

mod hash;
mod maglev;
mod ring;

pub use {hash::*, maglev::*, ring::*};

#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
use std::{
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
};
