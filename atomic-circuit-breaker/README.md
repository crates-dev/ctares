<div align="center">

# atomic-circuit-breaker

**Zero-Dependency, Lock-Free Atomic Sliding-Window Circuit Breaker**

[![crates.io](https://flat.badgen.net/crates/v/atomic-circuit-breaker)](https://crates.io/crates/atomic-circuit-breaker)
[![docs.rs](https://img.shields.io/docsrs/atomic-circuit-breaker?style=flat-square)](https://docs.rs/atomic-circuit-breaker)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/atomic-circuit-breaker/latest/) · [Agent Engineering Rules](../AGENTS.md)

</div>

---

## Overview

Provides a standalone, zero-dependency, lock-free atomic sliding-window Circuit Breaker implementing `Closed`, `Open`, and `HalfOpen` lifecycle states with single-word atomic CAS probe gating, generation-tagged 16-bucket sliding windows, configurable consecutive failure thresholds, sliding-window failure counts and basis-point failure rates, minimum call volume guards, monotonic nanosecond clock support, and RAII `CircuitGuard` protection. Hot-path `allow()`, `record_success()`, and `record_failure()` calls perform zero heap allocations and acquire zero locks.

This package is part of the [`ctares`](../README.md) unified Rust 2024 workspace and follows the repository's strict module purity, formatting, and dependency-ordered release standards.

## Responsibilities & Module Layout

- `state/` — `CircuitState` (`Closed`, `Open`, `HalfOpen`) enum and `Display` formatting
- `config/` — `CircuitBreakerConfig` fluent builder, defaults, and invariant validator
- `error/` — `CircuitBreakerError` configuration errors and `CallError<E>` execution wrapper
- `clock/` — `CircuitClock` monotonic nanosecond clock anchored at creation
- `decision/` — `CircuitDecision`, `CircuitSnapshot`, and panic-safe RAII `CircuitGuard`
- `window/` — Internal 16-bucket lock-free generation-tagged `SlidingWindow`
- `breaker/` — `CircuitBreaker` single-`AtomicU64` state machine with generation-indexed open-cooldown slots

## Installation & Quick Start

```sh
cargo add atomic-circuit-breaker
```

```rust
use std::time::Duration;

use atomic_circuit_breaker::*;

let config: CircuitBreakerConfig = CircuitBreakerConfig::new()
    .with_consecutive_failure_threshold(Some(3))
    .with_failure_rate(0.5)
    .expect("valid rate")
    .with_minimum_calls(10)
    .with_window(Duration::from_secs(10))
    .expect("valid window")
    .with_cooldown(Duration::from_secs(5))
    .expect("valid cooldown")
    .with_half_open_max_probes(2);
let breaker: CircuitBreaker = CircuitBreaker::new(config).expect("valid config");
assert!(breaker.allow());
breaker.record_success();
```

## Verification

Run crate-scoped formatting, lint, and test checks from the workspace root:

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p atomic-circuit-breaker --all-features --all-targets -- -D warnings
cargo test -p atomic-circuit-breaker --all-features
```

## Documentation & Governance

- Update this `README.md` alongside any public API, CLI flag, or module-boundary change per [`../AGENTS.md`](../AGENTS.md#4-unified-documentation--skill-maintenance-policy).
- Project-level standards and release workflows live in [`../.agents/skills/ctares/SKILL.md`](../.agents/skills/ctares/SKILL.md).

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
