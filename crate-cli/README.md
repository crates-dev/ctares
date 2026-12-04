<div align="center">

<img src="https://devhub.vip/pages/docs/img/logo.png" alt="crate-cli logo" height="120">

# crate-cli

**Cargo Workspace Lifecycle CLI and VS Code-Aligned Unified Formatter**

[![Crates.io Version](https://flat.badgen.net/crates/v/crate-cli)](https://crates.io/crates/crate-cli)
[![Docs.rs](https://img.shields.io/docsrs/crate-cli?style=flat-square)](https://docs.rs/crate-cli)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/crate-cli/latest/)

</div>

---

## Overview

`crate-cli` is the workspace management CLI and reusable formatting library of the [`ctares`](../README.md) workspace. It automates version bumping (`bump`), workspace dependency synchronization (`sync`), dependency-ordered publishing (`publish`), and VS Code Prettier/Taplo-aligned multi-language text and Rust formatting (`fmt`).

## Installation

```sh
cargo install crate-cli
```

Or depend on it as a library in downstream CLI tools:

```sh
cargo add crate-cli
```

## Usage

```sh
crate fmt
crate fmt --check
crate bump minor
crate sync
crate publish
```

```rust
use std::path::Path;
use crate_cli::{format_text_by_path, format_workspace_text_files};

let formatted = format_text_by_path(Path::new("data.json"), "{\"a\":1,\"b\":[2,3]}\n");
let report = format_workspace_text_files(Path::new("."), true).unwrap();
assert!(report.get_files_scanned() >= 1);
assert!(!formatted.is_empty());
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p crate-cli --all-features --all-targets -- -D warnings
cargo test -p crate-cli --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
