<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="stripe-pay-core logo" height="120">

# stripe-pay-core

**Shared Stripe Payment Domain Types, Money Precision & Bracketed Form Encoding**

[![Crates.io Version](https://flat.badgen.net/crates/v/stripe-pay-core)](https://crates.io/crates/stripe-pay-core)
[![Docs.rs](https://img.shields.io/docsrs/stripe-pay-core?style=flat-square)](https://docs.rs/stripe-pay-core)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/stripe-pay-core/latest/)

</div>

---

## Overview

`stripe-pay-core` defines shared Stripe SDK domain models (`Currency`, `Money`, typed identifiers, `PaymentIntent`, `Charge`, `Refund`) and URL-encoded `FormParams` serialization shared by `stripe-pay-server` and `stripe-pay-client`.

## Installation

```sh
cargo add stripe-pay-core
```

## Usage

```rust
use stripe_pay_core::{Currency, FormField, FormParams, Money};

let currency: Currency = "usd".parse().unwrap();
let amount = Money::from_minor(2599, currency);
let body = FormParams::new()
    .with("currency".to_string(), "usd".to_string())
    .with("amount".to_string(), "2599".to_string())
    .with(FormField::metadata_key("order_id"), "ord_42".to_string())
    .encode();
assert_eq!(format!("{amount}"), "25.99");
assert!(body.contains("amount=2599"));
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p stripe-pay-core --all-features --all-targets -- -D warnings
cargo test -p stripe-pay-core --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
