<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="bin-encode-decode logo" height="120">

# bin-encode-decode

**High-Speed Binary Encoding and Decoding over Custom ASCII and Unicode Alphabets**

[![Crates.io Version](https://flat.badgen.net/crates/v/bin-encode-decode)](https://crates.io/crates/bin-encode-decode)
[![Docs.rs](https://img.shields.io/docsrs/bin-encode-decode?style=flat-square)](https://docs.rs/bin-encode-decode)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/bin-encode-decode/latest/)

</div>

---

## Overview

`bin-encode-decode` encodes and decodes arbitrary UTF-8 payloads using caller-supplied ASCII or Unicode 64-character alphabets with cached lookup tables and zero external runtime dependencies.

## Installation

```sh
cargo add bin-encode-decode
```

## Usage

```rust
use bin_encode_decode::{Charset, Decode, Encode};

let alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
let encoded = Encode::execute(alphabet, "ctares").unwrap();
let decoded = Decode::execute(alphabet, &encoded).unwrap();
assert_eq!(decoded, "ctares");

let mut codec = Charset::new();
let bound = codec.charset(alphabet);
assert_eq!(bound.decode(&bound.encode("hello").unwrap()).unwrap(), "hello");
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p bin-encode-decode --all-features --all-targets -- -D warnings
cargo test -p bin-encode-decode --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
