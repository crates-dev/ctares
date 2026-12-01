<div align="center">

# ketama-hash-ring

**Zero-Dependency Jump Hash, Weighted Ketama Ring & Google Maglev Lookup Suite**

[![crates.io](https://flat.badgen.net/crates/v/ketama-hash-ring)](https://crates.io/crates/ketama-hash-ring)
[![docs.rs](https://img.shields.io/docsrs/ketama-hash-ring?style=flat-square)](https://docs.rs/ketama-hash-ring)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/ketama-hash-ring/latest/) · [Agent Engineering Rules](../AGENTS.md)

</div>

---

## Overview

Provides zero-dependency consistent hashing primitives: Lamping-Veach `jump_ketama_hash_ring`, weighted `ConsistentHashRing` with replica selection, and Google `MaglevHash` O(1) lookup tables.

This package is part of the [`ctares`](../README.md) unified Rust 2024 workspace and follows the repository's strict module purity, formatting, and dependency-ordered release standards.

## Installation & Quick Start

```sh
cargo add ketama-hash-ring
```

```rust
use ketama_hash_ring::*;

let bucket: u32 = jump_ketama_hash_ring(hash_bytes(b"tenant-42"), 16);
assert!(bucket < 16);

let mut ring: ConsistentHashRing<&str> = ConsistentHashRing::default();
ring.add_node("node-1", "10.0.0.1");
ring.add_node("node-2", "10.0.0.2");
assert!(ring.get(b"session-abc").is_some());
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.
