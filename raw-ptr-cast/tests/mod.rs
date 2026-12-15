mod addr;
mod cast;
mod inline;
mod pointer;
mod stack;
mod writer;

use std::{
    collections::hash_map::DefaultHasher,
    ffi::c_void,
    future::Future,
    hash::{Hash, Hasher},
    mem::{self, MaybeUninit},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll, Waker},
};

use raw_ptr_cast::*;
