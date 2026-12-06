mod instrument;

use instrument_level::*;

use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};
