//! udp-request
//!
//! A simple UDP request library for sending and receiving UDP packets,
//! designed to handle network communication in Rust applications.

mod common;
mod request;
mod response;

pub use {request::*, response::*};

use {common::*, response::InlineResponse};

use lombok_macros::*;

use std::{
    error::Error,
    fmt::{self, Debug, Display},
    io,
    mem::take,
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
    time::Duration,
};
