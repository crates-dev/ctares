<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="stripe-pay-server logo" height="120">

# stripe-pay-server

**Server-Side Stripe Webhook Verification and Constant-Time HMAC-SHA256 Signing**

[![Crates.io Version](https://flat.badgen.net/crates/v/stripe-pay-server)](https://crates.io/crates/stripe-pay-server)
[![Docs.rs](https://img.shields.io/docsrs/stripe-pay-server?style=flat-square)](https://docs.rs/stripe-pay-server)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/stripe-pay-server/latest/)

</div>

---

## Overview

`stripe-pay-server` implements server-side Stripe webhook header parsing, timestamp tolerance enforcement, and constant-time HMAC-SHA256 signature verification layered over `stripe-pay-core`.

## Installation

```sh
cargo add stripe-pay-server
```

## Usage

```rust
use stripe_pay_server::WebhookEvent;

let secret = "whsec_test_secret";
let payload = r#"{"id":"evt_1","type":"payment_intent.succeeded"}"#;
let digest = WebhookEvent::new(payload.to_string(), 1_700_000_000, String::new())
    .compute_signature(secret)
    .unwrap();
let header = format!("t=1700000000,v1={digest}");
let event = WebhookEvent::parse_signature_header(&header, payload).unwrap();
assert!(event.verify_signature(secret).is_ok());
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p stripe-pay-server --all-features --all-targets -- -D warnings
cargo test -p stripe-pay-server --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
