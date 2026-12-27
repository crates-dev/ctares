//! compare_version
//!
//! A Rust library for comparing semantic versioning
//! strings and checking version compatibility.

mod r#const;
mod r#enum;
mod r#impl;
mod r#static;
mod r#struct;

pub use {r#enum::*, r#struct::*};

use {r#const::*, r#static::*};

use std::{
    cell::UnsafeCell,
    cmp::Ordering,
    fmt,
    mem::MaybeUninit,
    num::ParseIntError,
    ptr::{read, write},
    slice::from_raw_parts_mut,
};
