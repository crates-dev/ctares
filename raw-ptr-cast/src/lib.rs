//! raw-ptr-cast
//!
//! Zero-dependency, zero-cost raw pointer, memory address, inline pinned storage,
//! stack buffer, and Vec spare-capacity writer conversions for high-performance Rust.

mod addr;
mod cast;
mod inline;
mod pointer;
mod stack;
mod writer;

pub use {addr::*, cast::*, inline::*, pointer::*, stack::*, writer::*};

use std::{
    ffi::c_void,
    fmt,
    future::Future,
    hash::{Hash, Hasher},
    marker::PhantomData,
    mem::{self, MaybeUninit},
    pin::Pin,
    ptr, slice,
    sync::Arc,
    task::{Context, Poll},
};
