mod r#const;
mod r#fn;
mod r#static;
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
mod r#type;

#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", not(debug_assertions)))]
pub(crate) use r#type::*;
pub(crate) use {r#const::*, r#fn::*, r#static::*};

use super::*;
