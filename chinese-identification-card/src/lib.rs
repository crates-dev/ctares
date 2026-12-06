//! chinese-identification-card
//!
//! Validate Chinese identification card numbers (18-digit Resident Identity Card).

mod r#const;
mod r#impl;
mod r#struct;
mod r#trait;

pub use r#struct::*;

use {r#const::*, r#trait::*};

use std::{
    any::TypeId,
    borrow::Cow,
    marker::PhantomData,
    mem::{size_of, transmute},
};
