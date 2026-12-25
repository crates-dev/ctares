mod r#const;
mod r#enum;
mod r#fn;
mod r#impl;
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
mod r#static;
mod r#struct;
mod r#trait;
mod r#type;

pub use {r#struct::*, r#trait::*, r#type::*};

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) use r#static::*;
pub(crate) use {r#const::*, r#enum::*, r#fn::*};

use super::*;
