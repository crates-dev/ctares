<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="hmac-sha256-sign logo" height="120">

# hmac-sha256-sign

**Zero-Dependency Pure-Rust SHA-256, HMAC-SHA256, HKDF-SHA256, Signed Tokens & TOTP**

[![Crates.io Version](https://flat.badgen.net/crates/v/hmac-sha256-sign)](https://crates.io/crates/hmac-sha256-sign)
[![Docs.rs](https://img.shields.io/docsrs/hmac-sha256-sign?style=flat-square)](https://docs.rs/hmac-sha256-sign)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/hmac-sha256-sign/latest/)

</div>

---

## Overview

`hmac-sha256-sign` delivers zero-dependency pure-Rust SHA-256 (with ARMv8 hardware acceleration when available), precomputed-midstate HMAC-SHA256, RFC 5869 HKDF-SHA256, constant-time equality, Hex/Base64URL codecs, expiring signed tokens, and HOTP/TOTP verification.

## Installation

```sh
cargo add hmac-sha256-sign
```

## Usage

```rust
use hmac_sha256_sign::{HmacSha256Key, SignedTokenCodec, constant_time_eq};

let key = HmacSha256Key::new(b"secret-key");
let tag = key.sign(b"payload");
assert!(constant_time_eq(&tag, &key.sign(b"payload")));

let codec = SignedTokenCodec::new(b"secret-key");
let token = codec.sign(b"user:42", 2_000_000_000);
assert_eq!(codec.verify_utf8(&token, 1_700_000_000).unwrap(), "user:42");
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p hmac-sha256-sign --all-features --all-targets -- -D warnings
cargo test -p hmac-sha256-sign --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
