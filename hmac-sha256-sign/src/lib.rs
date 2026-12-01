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

use std::{hint::black_box, str::from_utf8};
