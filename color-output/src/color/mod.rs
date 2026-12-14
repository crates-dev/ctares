mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
mod r#static;
mod r#struct;
mod r#trait;

pub use {r#enum::*, r#fn::*, r#struct::*, r#trait::*};

pub(crate) use {
    r#const::*,
    r#fn::{
        with_output_scratch, write_styled_segment, write_styled_segment_owned, write_u8_to_bytes,
    },
    r#static::*,
};

use super::*;
