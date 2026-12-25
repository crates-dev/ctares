<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="tokio-broadcast logo" height="120">

# tokio-broadcast

**Ergonomic Typed `Broadcast` and Keyed `BroadcastMap` Channels over Tokio**

[![Crates.io Version](https://flat.badgen.net/crates/v/tokio-broadcast)](https://crates.io/crates/tokio-broadcast)
[![Docs.rs](https://img.shields.io/docsrs/tokio-broadcast?style=flat-square)](https://docs.rs/tokio-broadcast)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/tokio-broadcast/latest/)

</div>

---

## Overview

`tokio-broadcast` wraps `tokio::sync::broadcast` with ergonomic typed `Broadcast<T>` channels and a sharded concurrent `BroadcastMap<T>` registry for room-based and topic-based pub/sub fan-out.

## Installation

```sh
cargo add tokio-broadcast
```

## Usage

```rust
use tokio_broadcast::{Broadcast, BroadcastMap, BroadcastReceiver};

let channel: Broadcast<u64> = Broadcast::new(64);
let _rx: BroadcastReceiver<u64> = channel.subscribe();
let _ = channel.send(42);

let map: BroadcastMap<String> = BroadcastMap::new();
let _room_rx: BroadcastReceiver<String> = map.subscribe_or_insert("room-1", 64);
let _ = map.send("room-1", "hello".to_string());
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p tokio-broadcast --all-features --all-targets -- -D warnings
cargo test -p tokio-broadcast --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
