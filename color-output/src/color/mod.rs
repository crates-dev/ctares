mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
mod r#static;
mod r#struct;
mod r#trait;

pub use {r#enum::*, r#struct::*, r#trait::*};

pub(crate) use {
    r#const::*,
    r#fn::{
        format_rgb_sgr, rgb_to_256_color_index, with_output_scratch, write_styled_list,
        write_styled_segment, write_styled_segment_owned, write_u8_to_bytes,
    },
    r#static::*,
};

use super::*;
