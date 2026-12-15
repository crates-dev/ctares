<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="jwt-service logo" height="120">

# jwt-service

**High-Throughput JWT Generation, Validation & Typed Custom Claims Service**

[![Crates.io Version](https://flat.badgen.net/crates/v/jwt-service)](https://crates.io/crates/jwt-service)
[![Docs.rs](https://img.shields.io/docsrs/jwt-service?style=flat-square)](https://docs.rs/jwt-service)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/jwt-service/latest/)

</div>

---

## Overview

`jwt-service` provides ergonomic HS256 JWT token generation, signature and expiration validation, and typed custom claims serialization for Rust backend services.

## Installation

```sh
cargo add jwt-service
```

## Usage

```rust
use jwt_service::{JwtConfig, JwtService};

let config = JwtConfig::new("super-secret-key".to_string(), 3600, "ctares".to_string());
let service = JwtService::from(config);
let token = service.generate_token("user-42").unwrap();
let claims = service.validate_token(token.get_token()).unwrap();
assert_eq!(claims.get_sub(), "user-42");
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p jwt-service --all-features --all-targets -- -D warnings
cargo test -p jwt-service --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
