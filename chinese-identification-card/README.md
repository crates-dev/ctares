<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="chinese-identification-card logo" height="120">

# chinese-identification-card

**GB 11643 Chinese Resident Identity Card Validation and Checksum Verification**

[![Crates.io Version](https://flat.badgen.net/crates/v/chinese-identification-card)](https://crates.io/crates/chinese-identification-card)
[![Docs.rs](https://img.shields.io/docsrs/chinese-identification-card?style=flat-square)](https://docs.rs/chinese-identification-card)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/chinese-identification-card/latest/)

</div>

---

## Overview

`chinese-identification-card` validates 18-digit GB 11643 Chinese resident identity card numbers using official ISO 7064 MOD 11-2 weighted checksums with zero external dependencies.

## Installation

```sh
cargo add chinese-identification-card
```

## Usage

```rust
use chinese_identification_card::ChineseIdCard;

assert!(ChineseIdCard::is_valid_id_number("11010519491231002X"));
assert!(!ChineseIdCard::is_valid_id_number("110105194912310020"));
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p chinese-identification-card --all-features --all-targets -- -D warnings
cargo test -p chinese-identification-card --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
