//! utc-cron-expr
//!
//! Zero-dependency 5-field and 6-field cron expression parser, O(1) bitmask
//! matcher, and fast civil-calendar next-occurrence calculator.

mod calendar;
mod error;
mod schedule;

pub use {calendar::*, error::*, schedule::*};

use std::{
    error::Error,
    fmt,
    str::{self, FromStr, SplitAsciiWhitespace},
};
