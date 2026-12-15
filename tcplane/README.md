<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="tcplane logo" height="120">

# tcplane

**Lightweight Tokio Asynchronous TCP Server with Lifecycle Hooks**

[![Crates.io Version](https://flat.badgen.net/crates/v/tcplane)](https://crates.io/crates/tcplane)
[![Docs.rs](https://img.shields.io/docsrs/tcplane?style=flat-square)](https://docs.rs/tcplane)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/tcplane/latest/)

</div>

---

## Overview

`tcplane` is a lightweight Tokio-based asynchronous TCP server supporting typed request hooks, panic and read-error hooks, cached peer metadata, and graceful shutdown handles.

## Installation

```sh
cargo add tcplane
```

## Usage

```rust
use tcplane::{Context, Server, ServerConfig, ServerHook};

#[derive(Clone, Copy)]
struct EchoHook;

impl ServerHook for EchoHook {
    async fn new(_: &Context) -> Self {
        Self
    }

    async fn handle(self, ctx: &Context) {
        let req = ctx.get_request().await;
        ctx.send(req).await;
    }
}

async fn start() {
    let config = ServerConfig::new();
    config.host("127.0.0.1").await;
    config.port(8080).await;
    let server = Server::new();
    server.server_config(config).await;
    server.hook::<EchoHook>().await;
    let control = server.run().await.unwrap();
    control.shutdown().await;
}
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p tcplane --all-features --all-targets -- -D warnings
cargo test -p tcplane --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
