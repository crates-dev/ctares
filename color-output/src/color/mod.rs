mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
mod r#struct;
mod r#trait;

pub use {r#enum::*, r#fn::*, r#struct::*, r#trait::*};

pub(crate) use {
    r#const::*,
    r#fn::{write_styled_segment, write_u8_to_bytes},
};

use super::*;
