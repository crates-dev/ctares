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

#[cfg(target_arch = "aarch64")]
use std::arch::asm;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
use std::{
    error::Error,
    fmt, mem,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    ptr::null,
    str::{self, FromStr},
};
