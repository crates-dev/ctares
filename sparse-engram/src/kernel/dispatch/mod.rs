mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
mod r#static;
mod r#struct;
mod r#trait;
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
mod r#type;

pub use {r#enum::*, r#struct::*, r#trait::*};

#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) use r#type::*;
pub(crate) use {r#const::*, r#fn::*, r#static::*};

use super::*;
