mod coverage_gaps;
mod currency;
mod error;
mod form;
mod identifier;
mod money;
mod payment;

use std::{hint::black_box, time::Instant};

use stripe_pay_core::*;
