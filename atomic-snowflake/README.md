<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="atomic-snowflake logo" height="120">

# atomic-snowflake

**Zero-Dependency Lock-Free Monotonic Snowflake ID, ULID & RFC 9562 UUIDv7 Generators**

[![Crates.io Version](https://flat.badgen.net/crates/v/atomic-snowflake)](https://crates.io/crates/atomic-snowflake)
[![Docs.rs](https://img.shields.io/docsrs/atomic-snowflake?style=flat-square)](https://docs.rs/atomic-snowflake)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/atomic-snowflake/latest/)

</div>

---

## Overview

`atomic-snowflake` provides wait-free/lock-free monotonic 64-bit Snowflake ID, 128-bit Crockford Base32 ULID, and RFC 9562 UUIDv7 generators with zero-allocation stack codecs and Base62 serialization.

## Installation

```sh
cargo add atomic-snowflake
```

## Usage

```rust
use atomic_snowflake::{SnowflakeGenerator, SnowflakeId, Ulid, UlidGenerator, UuidV7Generator};

let sf = SnowflakeGenerator::new(7).unwrap();
let id = sf.next_id();
assert_eq!(SnowflakeId::from_base62(&id.to_base62()).unwrap(), id);

let ulid = UlidGenerator::with_seed(42).next_ulid();
let encoded = ulid.encode_stack();
assert_eq!(Ulid::parse(std::str::from_utf8(&encoded).unwrap()).unwrap(), ulid);

let _uuid = UuidV7Generator::with_seed(42).next_uuid();
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p atomic-snowflake --all-features --all-targets -- -D warnings
cargo test -p atomic-snowflake --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
