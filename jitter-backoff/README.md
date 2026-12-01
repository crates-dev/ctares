<div align="center">

# jitter-backoff

**Zero-Dependency Exponential Backoff, Jitter, Retry Budget & Retry-After Suite**

[![crates.io](https://flat.badgen.net/crates/v/jitter-backoff)](https://crates.io/crates/jitter-backoff)
[![docs.rs](https://img.shields.io/docsrs/jitter-backoff?style=flat-square)](https://docs.rs/jitter-backoff)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/jitter-backoff/latest/) · [Agent Engineering Rules](../AGENTS.md)

</div>

---

## Overview

Provides zero-dependency retry scheduling with exponential backoff, Full/Equal/Decorrelated jitter modes, lock-free `RetryBudget` storm protection, and RFC 9110 `Retry-After` header parsing.

This package is part of the [`ctares`](../README.md) unified Rust 2024 workspace and follows the repository's strict module purity, formatting, and dependency-ordered release standards.

## Installation & Quick Start

```sh
cargo add jitter-backoff
```

```rust
use jitter_backoff::*;

let policy: RetryPolicy = RetryPolicy::new(3, 50, 2_000).with_jitter(JitterMode::Full);
let mut schedule: RetrySchedule = policy.start();
assert!(schedule.next_delay().is_some());
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.
