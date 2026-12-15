<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="udp-request logo" height="120">

# udp-request

**Lightweight Synchronous Raw UDP Datagram Request Client**

[![Crates.io Version](https://flat.badgen.net/crates/v/udp-request)](https://crates.io/crates/udp-request)
[![Docs.rs](https://img.shields.io/docsrs/udp-request?style=flat-square)](https://docs.rs/udp-request)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/udp-request/latest/)

</div>

---

## Overview

`udp-request` provides a synchronous connected-socket UDP client builder supporting reusable socket descriptors, configurable datagram buffers, and timeout controls.

## Installation

```sh
cargo add udp-request
```

## Usage

```rust
use udp_request::RequestBuilder;

let mut client = RequestBuilder::new()
    .host("127.0.0.1")
    .port(60000)
    .buffer(4096)
    .timeout(5000)
    .build();
let _result = client.send(b"hello udp");
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p udp-request --all-features --all-targets -- -D warnings
cargo test -p udp-request --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
