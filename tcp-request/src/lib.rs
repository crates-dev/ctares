//! tcp-request
//!
//! A Rust library for sending raw TCP requests, with features
//! for handling responses, managing redirects, and working
//! with compressed data over TCP connections.

mod common;
mod request;
mod response;

pub use {request::*, response::*};

use common::*;

use lombok_macros::*;

use std::{
    cell::{RefCell, RefMut},
    error::Error,
    fmt::{self, Debug, Display},
    io::{self, ErrorKind, IoSlice, Read, Write},
    mem::{MaybeUninit, take},
    net::{IpAddr, SocketAddr, TcpStream},
    ptr, slice,
    time::Duration,
};
