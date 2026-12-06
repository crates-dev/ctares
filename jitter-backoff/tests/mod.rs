mod retry;

use jitter_backoff::*;

use std::{
    sync::{Arc, Barrier},
    thread::{self, JoinHandle},
    time::Duration,
};
