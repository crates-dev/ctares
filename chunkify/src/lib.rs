//! chunkify
//!
//! A simple and efficient chunking library for Rust.

mod r#const;
mod r#enum;
mod r#impl;
mod r#static;
mod r#struct;
mod r#trait;
mod r#type;

pub use {r#const::*, r#enum::*, r#struct::*, r#trait::*};

use {r#static::*, r#type::*};

use std::{
    cell::{self, RefCell, UnsafeCell},
    error, fmt,
    fs::{File, Metadata, OpenOptions, create_dir_all, remove_file, rename},
    hash::BuildHasherDefault,
    io::{Error, ErrorKind, Read, Write},
    mem,
    path::{Path, PathBuf},
};

use {
    dashmap::{DashMap, mapref::one::RefMut},
    lombok_macros::*,
    once_cell::sync::Lazy,
    twox_hash::XxHash3_64,
};
