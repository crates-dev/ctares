//! cidr-radix
//!
//! Zero-dependency, zero-allocation IPv4/IPv6 CIDR parsing, bitmask matching,
//! canonicalization, and radix-indexed `IpCidrSet` lookup.

mod cidr;
mod error;
mod ipv4;
mod ipv6;
mod set;

pub use {cidr::*, error::*, ipv4::*, ipv6::*, set::*};

use std::{
    error::Error,
    fmt, mem,
    net::{AddrParseError, IpAddr, Ipv4Addr, Ipv6Addr},
    str::FromStr,
};
