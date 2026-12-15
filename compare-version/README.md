<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="compare_version logo" height="120">

# compare_version

**Zero-Dependency Semantic Version Parsing, Ordering & Range Matching**

[![Crates.io Version](https://flat.badgen.net/crates/v/compare_version)](https://crates.io/crates/compare_version)
[![Docs.rs](https://img.shields.io/docsrs/compare_version?style=flat-square)](https://docs.rs/compare_version)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/compare_version/latest/)

</div>

---

## Overview

`compare_version` provides lightweight semantic version parsing, precedence ordering, and caret/tilde/comparator range evaluation with zero external runtime dependencies.

## Installation

```sh
cargo add compare_version
```

## Usage

```rust
use std::cmp::Ordering;
use compare_version::CompareVersion;

let ord = CompareVersion::compare_version("1.2.3-alpha.1", "1.2.3-beta.2").unwrap();
let ok = CompareVersion::matches_version_range("1.4.0", "^1.2.0").unwrap();
assert_eq!(ord, Ordering::Less);
assert!(ok);
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p compare_version --all-features --all-targets -- -D warnings
cargo test -p compare_version --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
