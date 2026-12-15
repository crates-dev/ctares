<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="clonelicious logo" height="120">

# clonelicious

**Declarative `clone!` Macro for Ergonomic Closure and Async Block Captures**

[![Crates.io Version](https://flat.badgen.net/crates/v/clonelicious)](https://crates.io/crates/clonelicious)
[![Docs.rs](https://img.shields.io/docsrs/clonelicious?style=flat-square)](https://docs.rs/clonelicious)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/clonelicious/latest/)

</div>

---

## Overview

`clonelicious` provides the zero-dependency `clone!` macro for explicitly cloning captured variables into blocks, closures, and `async move` futures without repetitive shadowing boilerplate.

## Installation

```sh
cargo add clonelicious
```

## Usage

```rust
use std::sync::Arc;
use clonelicious::clone;

let state = Arc::new(String::from("ctares"));
let value = clone!(state => { state.to_string() });
let handler = clone!(state => move |offset: usize| { state.len() + offset });
assert_eq!(value, "ctares");
assert_eq!(handler(4), 10);
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p clonelicious --all-features --all-targets -- -D warnings
cargo test -p clonelicious --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
