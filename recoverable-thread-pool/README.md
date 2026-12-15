<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="recoverable-thread-pool logo" height="120">

# recoverable-thread-pool

**Self-Healing Sharded Worker Thread Pool Built on `recoverable-spawn`**

[![Crates.io Version](https://flat.badgen.net/crates/v/recoverable-thread-pool)](https://crates.io/crates/recoverable-thread-pool)
[![Docs.rs](https://img.shields.io/docsrs/recoverable-thread-pool?style=flat-square)](https://docs.rs/recoverable-thread-pool)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/recoverable-thread-pool/latest/)

</div>

---

## Overview

`recoverable-thread-pool` provides a fixed-size, cache-line-sharded worker pool with work-stealing dispatch that automatically recovers from panicking sync and async jobs without losing worker capacity.

## Installation

```sh
cargo add recoverable-thread-pool
```

## Usage

```rust
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use recoverable_thread_pool::ThreadPool;

let pool = ThreadPool::new(4);
let counter = Arc::new(AtomicUsize::new(0));
let c = Arc::clone(&counter);
pool.execute(move || {
    c.fetch_add(1, Ordering::Relaxed);
})
.unwrap();
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p recoverable-thread-pool --all-features --all-targets -- -D warnings
cargo test -p recoverable-thread-pool --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
