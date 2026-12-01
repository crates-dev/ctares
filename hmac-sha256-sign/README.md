<div align="center">

# hmac-sha256-sign

**Zero-Dependency Pure-Rust SHA-256, HMAC-SHA256, HKDF-SHA256, Signed Tokens & RFC 6238 TOTP**

[![crates.io](https://flat.badgen.net/crates/v/hmac-sha256-sign)](https://crates.io/crates/hmac-sha256-sign)
[![docs.rs](https://img.shields.io/docsrs/hmac-sha256-sign?style=flat-square)](https://docs.rs/hmac-sha256-sign)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/hmac-sha256-sign/latest/) · [Agent Engineering Rules](../AGENTS.md)

</div>

---

## Overview

Provides zero-dependency pure-Rust cryptographic primitives verified against FIPS 180-4, RFC 4231, RFC 5869, and RFC 6238 test vectors: streaming `Sha256`, precomputed-midstate `HmacSha256Key`, `hkdf_sha256`, `constant_time_eq`, Base64URL, expiring `SignedTokenCodec`, and `hotp_sha256` / `totp_sha256`.

This package is part of the [`ctares`](../README.md) unified Rust 2024 workspace and follows the repository's strict module purity, formatting, and dependency-ordered release standards.

## Installation & Quick Start

```sh
cargo add hmac-sha256-sign
```

```rust
use hmac_sha256_sign::*;

let codec: SignedTokenCodec = SignedTokenCodec::new(b"my-secret");
let token: String = codec.sign(b"session:1", 2_000_000_000);
assert_eq!(codec.verify_utf8(&token, 1_900_000_000).as_deref(), Some("session:1"));
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.
