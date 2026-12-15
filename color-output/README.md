<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="color-output logo" height="120">

# color-output

**Atomic ANSI Colorized Console Output Builder and Contrast Utilities**

[![Crates.io Version](https://flat.badgen.net/crates/v/color-output)](https://crates.io/crates/color-output)
[![Docs.rs](https://img.shields.io/docsrs/color-output?style=flat-square)](https://docs.rs/color-output)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/color-output/latest/)

</div>

---

## Overview

`color-output` renders ANSI 16-color, 256-color, and 24-bit RGB terminal output with single-lock atomic flushing, perceptual contrast adjustment, and ergonomic builder APIs used across CLI and logging crates in [`ctares`](../README.md).

## Installation

```sh
cargo add color-output
```

## Usage

```rust
use color_output::{Color, ColorOutputBuilder, ColorType};

ColorOutputBuilder::new()
    .text("ctares ready")
    .color(ColorType::Use(Color::Green))
    .bold(true)
    .endl(true)
    .build()
    .output();
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p color-output --all-features --all-targets -- -D warnings
cargo test -p color-output --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
