mod r#const;
mod r#impl;
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
mod r#static;
mod r#struct;

pub(crate) use {r#const::*, r#struct::*};

#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) use r#static::*;

use super::*;
