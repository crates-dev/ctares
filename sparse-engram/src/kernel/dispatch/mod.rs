mod matrix;
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
mod neon;
mod policy;
#[cfg(not(target_arch = "wasm32"))]
mod pool;
mod shared;
#[cfg(target_arch = "x86_64")]
mod x86;

pub use {matrix::*, policy::*};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use pool::*;
pub(crate) use shared::*;

use super::*;
