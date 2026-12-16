<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="system-time logo" height="120">

# system-time

**Locale-Aware System Wall-Clock Formatting and High-Speed Timestamp Helpers**

[![Crates.io Version](https://flat.badgen.net/crates/v/system-time)](https://crates.io/crates/system-time)
[![Docs.rs](https://img.shields.io/docsrs/system-time?style=flat-square)](https://docs.rs/system-time)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/system-time/latest/)

</div>

---

## Overview

`system-time` provides fast, zero-dependency wall-clock formatting (`SystemClock::time`, `SystemClock::date`, `SystemClock::gmt`, `SystemClock::time_millis`) and Unix timestamp helpers with cached per-second formatting shared across logging and CLI crates in [`ctares`](../README.md).

## Installation

```sh
cargo add system-time
```

## Usage

```rust
use system_time::SystemClock;

let now = SystemClock::time();
let today = SystemClock::date();
let http_date = SystemClock::gmt();
let epoch_secs = SystemClock::timestamp();
assert!(!now.is_empty() && !today.is_empty() && !http_date.is_empty() && epoch_secs > 0);
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p system-time --all-features --all-targets -- -D warnings
cargo test -p system-time --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
