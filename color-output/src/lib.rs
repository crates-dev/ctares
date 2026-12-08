//! color-output
//!
//! An atomic output library based on Rust that supports output
//! functionalities through functions, builders, and other methods.
//! It allows customization of text and background colors.

mod color;
mod task;
mod text;
mod utils;

pub use {color::*, task::*, text::*, utils::*};

pub use system_time::*;

use lombok_macros::*;

use std::{
    borrow::Cow,
    cell::UnsafeCell,
    fmt::{self, Display},
    io::{self, StdoutLock, Write, stdout},
    mem::MaybeUninit,
    ops::Deref,
    ptr::{copy_nonoverlapping, write_unaligned},
    slice::{Iter, from_raw_parts},
    str::{Lines, from_utf8_unchecked},
};
