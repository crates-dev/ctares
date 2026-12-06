mod bench;
mod cidr;
mod ipv4;
mod ipv6;
mod set;

use cidr_radix::*;

use std::{
    hint::black_box,
    iter,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    str::FromStr,
    time::Instant,
};
