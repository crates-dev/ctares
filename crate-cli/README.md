<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="crate-cli logo" height="120">

# crate-cli

**Cargo Workspace Lifecycle CLI, Coverage Gate & VS Code-Aligned Unified Formatter**

[![Crates.io Version](https://flat.badgen.net/crates/v/crate-cli)](https://crates.io/crates/crate-cli)
[![Docs.rs](https://img.shields.io/docsrs/crate-cli?style=flat-square)](https://docs.rs/crate-cli)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/crate-cli/latest/)

</div>

---

## Overview

`crate-cli` is the workspace management CLI and reusable formatting and coverage library of the [`ctares`](../README.md) workspace. It automates version bumping (`bump`), workspace dependency synchronization (`sync`), dependency-ordered publishing (`publish`), VS Code Prettier/Taplo-aligned multi-language text and Rust formatting (`fmt`), and full plus incremental LLVM line and branch coverage gating (`coverage` / `cov`).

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
crate coverage
crate coverage \
  --line-threshold 100 \
  --branch-threshold 100 \
  --inc-line-threshold 100 \
  --inc-branch-threshold 100 \
  --base-ref origin/master \
  --show-missed
crate coverage -p compare_version --region-threshold 100 --function-threshold 100 --cargo-arg=--locked -- --nocapture
crate bump --minor
crate sync
crate publish
```

Omitted metric thresholds are not gated by default; pass any combination of `--line-threshold`, `--branch-threshold`, `--region-threshold`, `--function-threshold`, `--instantiation-threshold`, `--inc-line-threshold`, `--inc-branch-threshold`, `--inc-region-threshold`, and `--inc-function-threshold` to enforce gates. Unrecognized flags before `--` and arguments after `--` are forwarded directly to `cargo llvm-cov`.

```rust
use std::path::Path;
use crate_cli::WorkspaceFormatter;

let formatted = WorkspaceFormatter::format_text_by_path(Path::new("data.json"), "{\"a\":1,\"b\":[2,3]}\n");
let report = WorkspaceFormatter::format_workspace_text_files(Path::new("."), true).unwrap();
assert!(report.get_files_scanned() >= 1);
assert!(!formatted.is_empty());
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p crate-cli --all-features --all-targets -- -D warnings
cargo test -p crate-cli --all-features
cargo run --release -p crate-cli -- coverage --line-threshold 100 --branch-threshold 100 --inc-line-threshold 100 --inc-branch-threshold 100 --base-ref origin/master --show-missed
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
