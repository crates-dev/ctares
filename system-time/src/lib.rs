//! system-time
//!
//! A library for fetching the current time based on the system's locale settings.

mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
mod r#static;
mod r#struct;

pub use r#fn::*;

use {r#const::*, r#enum::*, r#static::*, r#struct::*};

use std::{
    cell::{RefCell, RefMut},
    env,
    ffi::OsString,
    fmt::{self, Write},
    str::{FromStr, from_utf8_unchecked},
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
