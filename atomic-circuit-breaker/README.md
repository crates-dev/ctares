<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="atomic-circuit-breaker logo" height="120">

# atomic-circuit-breaker

**Zero-Dependency Lock-Free Atomic Sliding-Window Circuit Breaker**

[![Crates.io Version](https://flat.badgen.net/crates/v/atomic-circuit-breaker)](https://crates.io/crates/atomic-circuit-breaker)
[![Docs.rs](https://img.shields.io/docsrs/atomic-circuit-breaker?style=flat-square)](https://docs.rs/atomic-circuit-breaker)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/atomic-circuit-breaker/latest/)

</div>

---

## Overview

`atomic-circuit-breaker` implements a zero-dependency, lock-free atomic sliding-window circuit breaker with `Closed`/`Open`/`HalfOpen` transitions, CAS probe gating, monotonic clock support, and RAII permit guards.

## Installation

```sh
cargo add atomic-circuit-breaker
```

## Usage

```rust
use atomic_circuit_breaker::{CircuitBreaker, CircuitBreakerConfig};

let config = CircuitBreakerConfig::new()
    .with_consecutive_failure_threshold(Some(5))
    .with_failure_rate_bps(Some(5000))
    .with_minimum_calls(20);
let breaker = CircuitBreaker::new(config).unwrap();

if breaker.allow() {
    breaker.record_success();
}
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p atomic-circuit-breaker --all-features --all-targets -- -D warnings
cargo test -p atomic-circuit-breaker --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
