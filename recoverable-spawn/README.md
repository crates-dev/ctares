<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="recoverable-spawn logo" height="120">

# recoverable-spawn

**Panic-Catching Synchronous and Asynchronous Task Runners with Recovery Hooks**

[![Crates.io Version](https://flat.badgen.net/crates/v/recoverable-spawn)](https://crates.io/crates/recoverable-spawn)
[![Docs.rs](https://img.shields.io/docsrs/recoverable-spawn?style=flat-square)](https://docs.rs/recoverable-spawn)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/recoverable-spawn/latest/)

</div>

---

## Overview

`recoverable-spawn` executes synchronous closures and Tokio asynchronous futures inside panic boundaries with optional error handlers and finalizers, forming the recovery foundation for `recoverable-thread-pool`.

## Installation

```sh
cargo add recoverable-spawn
```

## Usage

```rust
use recoverable_spawn::{AsyncRecoverableSpawn, RecoverableSpawn};

let _ = RecoverableSpawn::run_function(|| {
    let _ = 1 + 1;
});

let _ = RecoverableSpawn::recoverable_spawn_catch(
    || panic!("boom"),
    |err: &str| {
        assert!(err.contains("boom"));
    },
);

async fn run_async() {
    let _ = AsyncRecoverableSpawn::async_run_function(|| async {
        let _ = 2 + 2;
    })
    .await;
}
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p recoverable-spawn --all-features --all-targets -- -D warnings
cargo test -p recoverable-spawn --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
