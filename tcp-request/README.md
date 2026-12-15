<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="tcp-request logo" height="120">

# tcp-request

**Lightweight Synchronous Raw TCP Request Client**

[![Crates.io Version](https://flat.badgen.net/crates/v/tcp-request)](https://crates.io/crates/tcp-request)
[![Docs.rs](https://img.shields.io/docsrs/tcp-request?style=flat-square)](https://docs.rs/tcp-request)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/tcp-request/latest/)

</div>

---

## Overview

`tcp-request` provides a synchronous raw TCP request builder and client with configurable buffer sizes, timeouts, and binary or UTF-8 text response accessors.

## Installation

```sh
cargo add tcp-request
```

## Usage

```rust
use tcp_request::RequestBuilder;

let mut client = RequestBuilder::new()
    .host("127.0.0.1")
    .port(8080)
    .buffer(4096)
    .timeout(5000)
    .build();
let _result = client.send(b"ping");
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p tcp-request --all-features --all-targets -- -D warnings
cargo test -p tcp-request --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
