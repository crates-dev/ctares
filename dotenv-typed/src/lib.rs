//! dotenv-typed
//!
//! Zero-dependency `.env` parser, typed environment configuration loader,
//! duration/list parsing helpers, and secret-redacting `SecretString`.

mod error;
mod loader;
mod parser;
mod secret;

pub use {error::*, loader::*, parser::*, secret::*};

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fmt, fs, io,
    path::Path,
    str::{Chars, FromStr},
    time::Duration,
};
