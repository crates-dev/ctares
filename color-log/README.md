<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="color-log logo" height="120">

# color-log

**Sync and Tokio-Async Structured Console and Rotating File Logger**

[![Crates.io Version](https://flat.badgen.net/crates/v/color-log)](https://crates.io/crates/color-log)
[![Docs.rs](https://img.shields.io/docsrs/color-log?style=flat-square)](https://docs.rs/color-log)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/color-log/latest/)

</div>

---

## Overview

`color-log` provides high-throughput synchronous and Tokio-asynchronous file and console logging with customizable formatting callbacks and automatic size-based daily file rotation.

## Installation

```sh
cargo add color-log
```

## Usage

```rust
use color_log::FileLogger;

let logger = FileLogger::new("./logs", 64 * 1024 * 1024);
logger.info("service started", FileLogger::common_log);
logger.error("upstream timeout", FileLogger::common_log);
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p color-log --all-features --all-targets -- -D warnings
cargo test -p color-log --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
