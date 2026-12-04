mod r#const;
mod r#fn;

pub use r#fn::hash_key_pair;

pub(crate) use {
    r#const::*,
    r#fn::{hash_one, hash_pair},
};

use super::*;
