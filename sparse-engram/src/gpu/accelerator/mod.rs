mod r#const;
mod r#enum;
mod r#impl;
mod r#static;
mod r#struct;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
mod r#type;

pub use {r#enum::*, r#struct::*};

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) use r#type::*;
pub(crate) use {r#const::*, r#static::*};

use super::*;
