<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="wildcard-glob logo" height="120">

# wildcard-glob

**Zero-Dependency Compiled Wildcard & Path Glob Matcher with Brace Alternation**

[![Crates.io Version](https://flat.badgen.net/crates/v/wildcard-glob)](https://crates.io/crates/wildcard-glob)
[![Docs.rs](https://img.shields.io/docsrs/wildcard-glob?style=flat-square)](https://docs.rs/wildcard-glob)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/wildcard-glob/latest/)

</div>

---

## Overview

`wildcard-glob` compiles path and wildcard patterns (`*`, `**`, `?`, `[...]`, `{a,b}`) into zero-allocation linear-time `GlobPattern` and multi-pattern `GlobSet` matchers without external dependencies.

## Installation

```sh
cargo add wildcard-glob
```

## Usage

```rust
use wildcard_glob::{GlobPattern, GlobSet};

let pattern = GlobPattern::compile("src/**/*.{rs,toml}").unwrap();
assert!(pattern.is_match("src/core/lib.rs"));

let set = GlobSet::compile(["/healthz", "/api/v1/**", "**/*.rs"]).unwrap();
assert!(set.is_match("/api/v1/orders/42"));
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p wildcard-glob --all-features --all-targets -- -D warnings
cargo test -p wildcard-glob --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
