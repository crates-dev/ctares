mod r#const;
mod r#impl;
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
mod r#static;
mod r#struct;

pub use r#struct::*;

pub(crate) use r#const::*;
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
pub(crate) use r#static::*;

use super::*;
