mod r#const;
mod r#fn;
mod r#impl;
mod r#struct;

pub use r#struct::*;

pub(crate) use {
    r#const::*,
    r#fn::{hash_one, hash_pair, mix64},
};

use super::*;
