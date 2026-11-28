<div align="center">

# cidr-radix

**Zero-Dependency, Zero-Allocation IPv4/IPv6 CIDR Parsing, Matching & Radix Set Lookup**

[![crates.io](https://flat.badgen.net/crates/v/cidr-radix)](https://crates.io/crates/cidr-radix)
[![docs.rs](https://img.shields.io/docsrs/cidr-radix?style=flat-square)](https://docs.rs/cidr-radix)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/cidr-radix/latest/) · [Agent Engineering Rules](../AGENTS.md)

</div>

---

## Overview

Provides zero-dependency, zero-allocation IPv4 and IPv6 CIDR parsing, canonicalization, branchless bitmask containment checks, subnet overlap and containment predicates, and a coalesced `/8`-radix-indexed `IpCidrSet` with branchless binary search for nanosecond-scale membership lookups across small allowlists and multi-thousand-entry prefix tables.

This package is part of the [`ctares`](../README.md) unified Rust 2024 workspace and follows the repository's strict module purity, formatting, and dependency-ordered release standards.

## Responsibilities & Module Layout

- `error/` — `IpCidrError` enum and `Display` / `Error` implementations
- `ipv4/` — `Ipv4Cidr` single-pass zero-alloc byte parser, canonicalization, and branchless `u32` bitmask operations
- `ipv6/` — `Ipv6Cidr` RFC 4291/5952 parser, canonicalization, and precomputed `u128` bitmask operations
- `cidr/` — Unified `IpCidr` enum with IPv4-mapped IPv6 matching helper (`contains_mapped`)
- `set/` — `IpCidrSet` and `IpCidrSetBuilder` with interval coalescing, fixed 256-entry `/8` radix directory indexing, branchless binary search, and whole-CIDR coverage predicates

## Installation & Quick Start

```sh
cargo add cidr-radix
```

```rust
use std::net::{IpAddr, Ipv4Addr};

use cidr_radix::*;

let cidr: Ipv4Cidr = Ipv4Cidr::parse("10.20.30.40/8").expect("valid CIDR");
assert_eq!(cidr.to_string(), "10.0.0.0/8");
assert!(cidr.contains(Ipv4Addr::new(10, 1, 2, 3)));

let set: IpCidrSet = IpCidrSet::parse_list(["10.0.0.0/8", "192.168.0.0/16", "2001:db8::/32"])
    .expect("valid CIDR list");
assert!(set.contains(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42))));
```

## Verification

Run crate-scoped formatting, lint, and test checks from the workspace root:

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p cidr-radix --all-features --all-targets -- -D warnings
cargo test -p cidr-radix --all-features
```

## Documentation & Governance

- Update this `README.md` alongside any public API, CLI flag, or module-boundary change per [`../AGENTS.md`](../AGENTS.md#4-unified-documentation--skill-maintenance-policy).
- Project-level standards and release workflows live in [`../.agents/skills/ctares/SKILL.md`](../.agents/skills/ctares/SKILL.md).

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
