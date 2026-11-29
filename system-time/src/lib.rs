//! system-time
//!
//! A library for fetching the current time based on the system's locale settings.

mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;

pub use r#fn::*;

use {r#const::*, r#enum::*};

use std::{
    env,
    ffi::OsString,
    fmt::{self, Write},
    str::{FromStr, from_utf8_unchecked},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
