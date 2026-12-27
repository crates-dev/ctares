mod r#const;
mod r#fn;
mod r#impl;
mod r#struct;

pub use r#struct::*;

#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "avx2"))]
#[cfg(not(debug_assertions))]
pub(crate) use r#fn::has_x86_avx2;
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) use r#fn::{has_x86_aes_avx2, hash_pair_4_x86_aes};
#[cfg(target_arch = "aarch64")]
#[cfg(any(target_feature = "aes", target_os = "macos"))]
pub(crate) use r#fn::{
    hash_pair_4_aarch64_aes, hash_pair_4_regs_aarch64_aes, hash_pair_4_stride_8_16_aarch64,
    hash_pair_4_stride_17_32_aarch64,
};
pub(crate) use {
    r#const::*,
    r#fn::{
        hash_one, hash_one_4, hash_one_4_same_len_8_16, hash_one_4_same_len_17_32, hash_pair,
        hash_pair_4, mix64, validate_flat_offsets,
    },
};

use super::*;
