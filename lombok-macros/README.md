<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="lombok-macros logo" height="120">

# lombok-macros

**Lombok-Style Rust Procedural Derive Macros for Accessors, Constructors, Debug & Display**

[![Crates.io Version](https://flat.badgen.net/crates/v/lombok-macros)](https://crates.io/crates/lombok-macros)
[![Docs.rs](https://img.shields.io/docsrs/lombok-macros?style=flat-square)](https://docs.rs/lombok-macros)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/lombok-macros/latest/)

</div>

---

## Overview

`lombok-macros` provides procedural derive macros (`Data`, `Getter`, `GetterMut`, `Setter`, `New`, `CustomDebug`, `DisplayDebug`, and `DisplayDebugFormat`) for eliminating repetitive boilerplate across Rust structs and enums in the [`ctares`](../README.md) workspace.

## Installation

```sh
cargo add lombok-macros
```

## Usage

```rust
use lombok_macros::{CustomDebug, Data, DisplayDebug, New};

#[derive(Clone, Data, New, DisplayDebug, CustomDebug)]
struct User {
    #[get(type(copy))]
    id: u64,
    name: String,
    #[debug(skip)]
    #[new(skip)]
    token: String,
}

let mut user = User::new(1, "alice".to_string());
user.set_id(2);
assert_eq!(user.get_id(), 2);
assert!(!format!("{user}").contains("token"));
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p lombok-macros --all-features --all-targets -- -D warnings
cargo test -p lombok-macros --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
