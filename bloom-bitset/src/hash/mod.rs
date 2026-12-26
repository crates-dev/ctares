mod r#const;
mod r#fn;
mod r#impl;
mod r#struct;

pub use r#struct::*;

#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
pub(crate) use r#fn::has_x86_avx2;
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
pub(crate) use r#fn::hash_pair_4_aarch64_aes;
pub(crate) use {
    r#const::*,
    r#fn::{hash_one, hash_pair, hash_pair_4, mix64},
};

use super::*;
