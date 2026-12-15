<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="instrument-level logo" height="120">

# instrument-level

**Level-Specific `tracing::instrument` Attribute Macros for Rust Functions**

[![Crates.io Version](https://flat.badgen.net/crates/v/instrument-level)](https://crates.io/crates/instrument-level)
[![Docs.rs](https://img.shields.io/docsrs/instrument-level?style=flat-square)](https://docs.rs/instrument-level)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/instrument-level/latest/)

</div>

---

## Overview

`instrument-level` provides concise procedural attribute macros (`#[instrument_trace]`, `#[instrument_debug]`, `#[instrument_info]`, `#[instrument_warn]`, and `#[instrument_error]`) that expand directly to `#[::tracing::instrument(level = ...)]` with minimal compile-time overhead.

## Installation

```sh
cargo add instrument-level tracing
```

## Usage

```rust
use instrument_level::{instrument_debug, instrument_info};

#[instrument_info]
fn compute(a: u64, b: u64) -> u64 {
    a.wrapping_add(b)
}

#[instrument_debug(skip(secret))]
fn authenticate(user: &str, secret: &str) -> bool {
    !user.is_empty() && !secret.is_empty()
}
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p instrument-level --all-features --all-targets -- -D warnings
cargo test -p instrument-level --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
