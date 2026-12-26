mod signature;
mod wire;

use std::{
    env::{remove_var, set_var},
    hint::black_box,
    time::Instant,
};
use stripe_pay_server::*;
