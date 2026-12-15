<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="std-macro-extensions logo" height="120">

# std-macro-extensions

**Zero-Dependency Standard Library Collection, Smart Pointer, Path & I/O Macros**

[![Crates.io Version](https://flat.badgen.net/crates/v/std-macro-extensions)](https://crates.io/crates/std-macro-extensions)
[![Docs.rs](https://img.shields.io/docsrs/std-macro-extensions?style=flat-square)](https://docs.rs/std-macro-extensions)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/std-macro-extensions/latest/)

</div>

---

## Overview

`std-macro-extensions` offers zero-dependency declarative macros for constructing standard library collections (`hash_map!`, `b_tree_map!`, `hash_set!`), synchronization wrappers (`arc!`, `mutex!`, `rw_lock!`), normalized path joining (`join_paths!`), and flushed console output (`cout!`, `cout_endl!`).

## Installation

```sh
cargo add std-macro-extensions
```

## Usage

```rust
use std_macro_extensions::{hash_map, join_paths};

let map = hash_map!("env" => "prod", "region" => "us-east");
let path = join_paths!("/var/www/app/", "\\static\\css", "main.css");
assert_eq!(map.get("env"), Some(&"prod"));
assert_eq!(path, "/var/www/app/static/css/main.css");
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p std-macro-extensions --all-features --all-targets -- -D warnings
cargo test -p std-macro-extensions --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
