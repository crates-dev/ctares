//! hmac-sha256-sign
//!
//! Zero-dependency pure-Rust SHA-256, precomputed-midstate HMAC-SHA256,
//! RFC 5869 HKDF-SHA256, constant-time equality, Base64URL, signed tokens,
//! and RFC 4226/6238 HOTP/TOTP.

mod base64url;
mod hkdf;
mod hmac;
mod sha256;
mod token;
mod totp;

pub use {base64url::*, hkdf::*, hmac::*, sha256::*, token::*, totp::*};

#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
use std::arch::{
    aarch64::{
        uint32x4_t, vaddq_u32, vld1q_u8, vld1q_u32, vreinterpretq_u32_u8, vrev32q_u8,
        vsha256h2q_u32, vsha256hq_u32, vsha256su0q_u32, vsha256su1q_u32, vst1q_u32,
    },
    is_aarch64_feature_detected,
};
use std::hint::black_box;
