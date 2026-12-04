//! stripe-pay-server
//!
//! Server-side transport for the Stripe payment SDK: signed webhook
//! verification over the shared `stripe-pay-core` domain types.

mod r#signature;
mod r#webhook;

pub use {r#signature::*, r#webhook::*};

pub use hmac::{Hmac, KeyInit, Mac};
pub use lombok_macros::*;
pub use sha2::{Digest, Sha256};
pub use std::fmt::{self, Display, Formatter};
pub use stripe_pay_core::*;

#[cfg(target_arch = "aarch64")]
use std::arch::{aarch64::*, is_aarch64_feature_detected};
use std::{
    cell::{RefCell, RefMut},
    env::var,
    hint::black_box,
};
