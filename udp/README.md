<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="udp logo" height="120">

# udp

**Lightweight Tokio Asynchronous UDP Server with Datagram Hooks**

[![Crates.io Version](https://flat.badgen.net/crates/v/udp)](https://crates.io/crates/udp)
[![Docs.rs](https://img.shields.io/docsrs/udp?style=flat-square)](https://docs.rs/udp)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/udp/latest/)

</div>

---

## Overview

`udp` is a lightweight Tokio-based asynchronous UDP server offering hook-based datagram request-response handling, context attributes, and graceful shutdown control.

## Installation

```sh
cargo add udp
```

## Usage

```rust
use udp::{Context, Server, ServerConfig, ServerHook};

#[derive(Clone, Copy)]
struct EchoUdp;

impl ServerHook for EchoUdp {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let req = ctx.get_request().await;
        let _ = ctx.send(req).await;
    }
}

async fn start() {
    let config = ServerConfig::new().await;
    config.host("127.0.0.1").await;
    config.port(60000).await;
    let server = Server::new().await;
    server.server_config(config).await;
    server.hook::<EchoUdp>().await;
    let control = server.run().await.unwrap();
    control.shutdown().await;
}
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p udp --all-features --all-targets -- -D warnings
cargo test -p udp --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
