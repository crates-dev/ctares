<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="stripe-pay-client logo" height="120">

# stripe-pay-client

**Browser and WASM Stripe Checkout Element Configuration over `stripe-pay-core`**

[![Crates.io Version](https://flat.badgen.net/crates/v/stripe-pay-client)](https://crates.io/crates/stripe-pay-client)
[![Docs.rs](https://img.shields.io/docsrs/stripe-pay-client?style=flat-square)](https://docs.rs/stripe-pay-client)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/stripe-pay-client/latest/)

</div>

---

## Overview

`stripe-pay-client` builds browser and WebAssembly Stripe Payment Element option payloads on top of the shared `stripe-pay-core` domain types.

## Installation

```sh
cargo add stripe-pay-client
```

## Usage

```rust
use stripe_pay_client::ElementConfig;

let config = ElementConfig::new("pi_3abc_secret_xyz".to_string())
    .with_locale("en-US".to_string());
let options_json = config.build_options().unwrap();
assert!(options_json.contains("pi_3abc_secret_xyz"));
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p stripe-pay-client --all-features --all-targets -- -D warnings
cargo test -p stripe-pay-client --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
