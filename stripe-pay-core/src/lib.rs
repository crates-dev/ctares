//! stripe-pay-core
//!
//! Shared Stripe domain types for the stripe-pay-sdk workspace: money
//! handling, typed Stripe identifiers, payment intents, charges,
//! refunds, structured errors, and Stripe's bracketed form encoding.

mod charge;
mod error;
mod form;
mod id;
mod money;
mod payment_intent;
mod payment_method;
mod r#protocol;
mod refund;

pub use r#protocol::*;

pub use {
    charge::*, error::*, form::*, id::*, money::*, payment_intent::*, payment_method::*, refund::*,
};

pub use rust_decimal::{
    Decimal,
    prelude::{FromPrimitive, ToPrimitive},
};
pub use serde::{Deserialize, Serialize};
pub use serde_json::{Value, json};

pub use lombok_macros::*;

use std::{
    fmt::{self, Display, Formatter},
    mem::MaybeUninit,
    ptr::{self, copy, copy_nonoverlapping, write_unaligned},
    slice,
    str::{self, FromStr},
};
