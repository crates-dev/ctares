<div align="center">

# token-bucket

**Zero-Dependency, Lock-Free Atomic GCRA, Fixed-Window, Token-Bucket & 64-Way Sharded Keyed Rate Limiter**

[![crates.io](https://flat.badgen.net/crates/v/token-bucket)](https://crates.io/crates/token-bucket)
[![docs.rs](https://img.shields.io/docsrs/token-bucket?style=flat-square)](https://docs.rs/token-bucket)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/token-bucket/latest/) · [Agent Engineering Rules](../AGENTS.md)

</div>

---

## Overview

Provides a standalone, zero-dependency, lock-free atomic rate-limiting engine implementing **GCRA** (Generic Cell Rate Algorithm), **Fixed-Window**, and **Token-Bucket** limiters alongside a **64-way cache-line-aligned sharded bounded keyed limiter** (`KeyedRateLimiter`). Every hot-path `check()` and `check_n()` call executes in nanoseconds with zero heap allocations and returns exact `(allowed, remaining, reset_after_ns, retry_after_ns)` timings.

This package is part of the [`ctares`](../README.md) unified Rust 2024 workspace and follows the repository's strict module purity, formatting, and dependency-ordered release standards.

## Responsibilities & Module Layout

- `clock/` — `MonotonicClock` nanosecond monotonic time source anchored at limiter creation
- `decision/` — `RateLimitDecision` outcome struct with `as_tuple()` and `Duration` helpers
- `error/` — `RateLimitError` configuration validation enum and `Display` / `Error` implementations
- `gcra/` — Single-`AtomicU64` lock-free GCRA (`GcraConfig`, `GcraCell`, `GcraLimiter`)
- `fixed_window/` — Dynamically bit-packed single-`AtomicU64` lock-free fixed window (`FixedWindowConfig`, `FixedWindowCell`, `FixedWindowLimiter`)
- `token_bucket/` — Dynamically bit-packed single-`AtomicU64` lock-free token bucket with GCD step reduction and atomic refunds (`TokenBucketConfig`, `TokenBucketCell`, `TokenBucketLimiter`)
- `hasher/` — Internal zero-dependency 64-bit word-at-a-time seeded `FastHasher` with SplitMix64 avalanche
- `keyed/` — `RateLimitPolicy` and 64-way cache-line-aligned bounded `KeyedRateLimiter<K>` with idle-first LRU eviction

## Installation & Quick Start

```sh
cargo add token-bucket
```

```rust
use token_bucket::*;

let limiter: GcraLimiter = GcraLimiter::per_second(100, 10).expect("valid config");
let decision: RateLimitDecision = limiter.check();
let (allowed, remaining, reset_after_ns, retry_after_ns): (bool, u64, u64, u64) =
    decision.as_tuple();
assert!(allowed);
assert_eq!(remaining, 9);
assert_eq!(retry_after_ns, 0);
assert!(reset_after_ns > 0);

let keyed: KeyedRateLimiter<String> =
    KeyedRateLimiter::new(RateLimitPolicy::Gcra(*limiter.get_config()), 10_000)
        .expect("valid keyed limiter");
assert!(keyed.check("203.0.113.42").is_allowed());
```

## Verification

Run crate-scoped formatting, lint, and test checks from the workspace root:

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p token-bucket --all-features --all-targets -- -D warnings
cargo test -p token-bucket --all-features
```

## Documentation & Governance

- Update this `README.md` alongside any public API, CLI flag, or module-boundary change per [`../AGENTS.md`](../AGENTS.md#4-unified-documentation--skill-maintenance-policy).
- Project-level standards and release workflows live in [`../.agents/skills/ctares/SKILL.md`](../.agents/skills/ctares/SKILL.md).

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
