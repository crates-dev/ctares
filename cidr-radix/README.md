<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="cidr-radix logo" height="120">

# cidr-radix

**Zero-Dependency Zero-Allocation IPv4/IPv6 CIDR Parser, Matcher & Radix Set**

[![Crates.io Version](https://flat.badgen.net/crates/v/cidr-radix)](https://crates.io/crates/cidr-radix)
[![Docs.rs](https://img.shields.io/docsrs/cidr-radix?style=flat-square)](https://docs.rs/cidr-radix)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/cidr-radix/latest/)

</div>

---

## Overview

`cidr-radix` provides zero-dependency IPv4 and IPv6 CIDR parsing, canonical masking, branchless containment checks, and a coalesced radix `IpCidrSet` for allowlists, firewalls, and trusted-proxy validation.

## Installation

```sh
cargo add cidr-radix
```

## Usage

```rust
use std::net::{IpAddr, Ipv4Addr};
use cidr_radix::{IpCidrSet, Ipv4Cidr, Ipv6Cidr};

let v4 = Ipv4Cidr::parse("192.168.1.0/24").unwrap();
let v6 = Ipv6Cidr::parse("2001:db8::/32").unwrap();
let mut builder = IpCidrSet::builder();
builder.insert_v4(v4);
builder.insert_v6(v6);
let set = builder.build();
assert!(set.contains(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42))));
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p cidr-radix --all-features --all-targets -- -D warnings
cargo test -p cidr-radix --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
