<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="ctares logo" height="140">

# ctares

**Unified Rust 2024 Workspace for CLI Tooling, Core Macros, Lock-Free Concurrency, Cryptography, Payments & Networking**

[![Crates.io Version](https://flat.badgen.net/crates/v/crate-cli)][crate]
[![Docs.rs](https://img.shields.io/docsrs/crate-cli?style=flat-square)][api]
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)][ci]
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](./LICENSE)

[Overview](#overview) · [Quick Start](#quick-start) · [Workspace Architecture](#workspace-architecture) · [Documentation](#documentation) · [Contributing](#contributing)

</div>

---

## Overview

**ctares** is the foundational Rust 2024 monorepo under the [`crates-dev`](https://github.com/crates-dev) GitHub organization. It unites **38** independently published, version-synchronized crates in a single Cargo workspace covering multi-language code formatting and release tooling, procedural and declarative macros, atomic ANSI logging, lock-free resilience and rate limiting, scheduling, data structures, zero-cost pointer utilities, sparse memory, cryptography, Stripe payment SDKs, and TCP/UDP networking.

```mermaid
flowchart TB
    CLI["Toolchain & Unified Formatter\ncrate-cli"]
    Macros["Macro Suite\nlombok-macros · instrument-level · clonelicious · future-fn · std-macro-extensions"]
    Runtime["Async, Resilience, Logging & Time\ntokio-broadcast · recoverable-spawn · recoverable-thread-pool · atomic-circuit-breaker · token-bucket · jitter-backoff · utc-cron-expr · color-log · color-output · system-time"]
    Data["Codecs, IDs, Matching, Config, Pointers, Sparse Memory, Auth & Payments\nbin-encode-decode · chunkify · compare_version · chinese-identification-card · atomic-snowflake · wildcard-glob · ketama-hash-ring · bloom-bitset · dotenv-typed · raw-ptr-cast · sparse-engram · sparse-engram-gpu · hmac-sha256-sign · jwt-service · stripe-pay-*"]
    Net["Networking & Transport\ncidr-radix · tcplane · tcp-request · udp · udp-request"]

    CLI --> Runtime
    Macros --> CLI
    Macros --> Runtime
    Macros --> Data
    Macros --> Net
    Data --> Net
```

---

## Quick Start

Install the unified workspace CLI from `crates.io`:

```sh
cargo install crate-cli
crate fmt --check
```

Or add any library crate to your project (see each sub-package `README.md` in [Workspace Architecture](#workspace-architecture) for usage examples):

```sh
cargo add lombok-macros atomic-circuit-breaker hmac-sha256-sign
```

Verify the full workspace locally:

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo test --workspace --all-features
cargo run --release -p crate-cli -- coverage --line-threshold 100 --branch-threshold 100 --inc-line-threshold 100 --inc-branch-threshold 100 --base-ref origin/master --show-missed
```

---

## Workspace Architecture

### Toolchain & Unified Formatter

| Crate                                | Path         | crates.io                                                                                      | docs.rs                                                                                            | Responsibility                                                                                                  |
| :----------------------------------- | :----------- | :--------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------- |
| [`crate-cli`](./crate-cli/README.md) | `crate-cli/` | [![crates.io](https://flat.badgen.net/crates/v/crate-cli)](https://crates.io/crates/crate-cli) | [![docs.rs](https://img.shields.io/docsrs/crate-cli?style=flat-square)](https://docs.rs/crate-cli) | Cargo lifecycle CLI (`bump`, `sync`, `publish`, `fmt`, `coverage`) with multi-format formatting & coverage gate |

### Procedural & Declarative Macros

| Crate                                                      | Path                    | crates.io                                                                                                            | docs.rs                                                                                                                  | Responsibility                                                                                      |
| :--------------------------------------------------------- | :---------------------- | :------------------------------------------------------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------- |
| [`lombok-macros`](./lombok-macros/README.md)               | `lombok-macros/`        | [![crates.io](https://flat.badgen.net/crates/v/lombok-macros)](https://crates.io/crates/lombok-macros)               | [![docs.rs](https://img.shields.io/docsrs/lombok-macros?style=flat-square)](https://docs.rs/lombok-macros)               | Derive macros for `Getter`, `GetterMut`, `Setter`, `Data`, `New`, `CustomDebug`, and `DisplayDebug` |
| [`instrument-level`](./instrument-level/README.md)         | `instrument-level/`     | [![crates.io](https://flat.badgen.net/crates/v/instrument-level)](https://crates.io/crates/instrument-level)         | [![docs.rs](https://img.shields.io/docsrs/instrument-level?style=flat-square)](https://docs.rs/instrument-level)         | Tracing instrumentation attribute macros by log level (`trace`, `debug`, `info`, `warn`, `error`)   |
| [`clonelicious`](./clonelicious/README.md)                 | `clonelicious/`         | [![crates.io](https://flat.badgen.net/crates/v/clonelicious)](https://crates.io/crates/clonelicious)                 | [![docs.rs](https://img.shields.io/docsrs/clonelicious?style=flat-square)](https://docs.rs/clonelicious)                 | Concise `clone!` macro for cloning captured state before closure invocation                         |
| [`future-fn`](./future-fn/README.md)                       | `future-fn/`            | [![crates.io](https://flat.badgen.net/crates/v/future-fn)](https://crates.io/crates/future-fn)                       | [![docs.rs](https://img.shields.io/docsrs/future-fn?style=flat-square)](https://docs.rs/future-fn)                       | Ergonomic macros for async closures capturing owned values by move                                  |
| [`std-macro-extensions`](./std-macro-extensions/README.md) | `std-macro-extensions/` | [![crates.io](https://flat.badgen.net/crates/v/std-macro-extensions)](https://crates.io/crates/std-macro-extensions) | [![docs.rs](https://img.shields.io/docsrs/std-macro-extensions?style=flat-square)](https://docs.rs/std-macro-extensions) | Standard library collection, smart pointer, sync primitive, path, and I/O helper macros             |

### Logging, Concurrency, Resilience & Scheduling

| Crate                                                            | Path                       | crates.io                                                                                                                  | docs.rs                                                                                                                        | Responsibility                                                                                          |
| :--------------------------------------------------------------- | :------------------------- | :------------------------------------------------------------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------ |
| [`color-output`](./color-output/README.md)                       | `color-output/`            | [![crates.io](https://flat.badgen.net/crates/v/color-output)](https://crates.io/crates/color-output)                       | [![docs.rs](https://img.shields.io/docsrs/color-output?style=flat-square)](https://docs.rs/color-output)                       | Atomic ANSI colored console output functions and builder API                                            |
| [`color-log`](./color-log/README.md)                             | `color-log/`               | [![crates.io](https://flat.badgen.net/crates/v/color-log)](https://crates.io/crates/color-log)                             | [![docs.rs](https://img.shields.io/docsrs/color-log?style=flat-square)](https://docs.rs/color-log)                             | Sync and Tokio-async logger with custom handlers and size-based log file rotation                       |
| [`tokio-broadcast`](./tokio-broadcast/README.md)                 | `tokio-broadcast/`         | [![crates.io](https://flat.badgen.net/crates/v/tokio-broadcast)](https://crates.io/crates/tokio-broadcast)                 | [![docs.rs](https://img.shields.io/docsrs/tokio-broadcast?style=flat-square)](https://docs.rs/tokio-broadcast)                 | High-throughput `Broadcast` and keyed `BroadcastMap` pub/sub channels over Tokio                        |
| [`recoverable-spawn`](./recoverable-spawn/README.md)             | `recoverable-spawn/`       | [![crates.io](https://flat.badgen.net/crates/v/recoverable-spawn)](https://crates.io/crates/recoverable-spawn)             | [![docs.rs](https://img.shields.io/docsrs/recoverable-spawn?style=flat-square)](https://docs.rs/recoverable-spawn)             | Panic-catching sync and async task launchers with recovery hooks                                        |
| [`recoverable-thread-pool`](./recoverable-thread-pool/README.md) | `recoverable-thread-pool/` | [![crates.io](https://flat.badgen.net/crates/v/recoverable-thread-pool)](https://crates.io/crates/recoverable-thread-pool) | [![docs.rs](https://img.shields.io/docsrs/recoverable-thread-pool?style=flat-square)](https://docs.rs/recoverable-thread-pool) | Self-healing sharded worker thread pool built atop `recoverable-spawn`                                  |
| [`atomic-circuit-breaker`](./atomic-circuit-breaker/README.md)   | `atomic-circuit-breaker/`  | [![crates.io](https://flat.badgen.net/crates/v/atomic-circuit-breaker)](https://crates.io/crates/atomic-circuit-breaker)   | [![docs.rs](https://img.shields.io/docsrs/atomic-circuit-breaker?style=flat-square)](https://docs.rs/atomic-circuit-breaker)   | Zero-dependency lock-free atomic sliding-window circuit breaker with CAS probe gating                   |
| [`token-bucket`](./token-bucket/README.md)                       | `token-bucket/`            | [![crates.io](https://flat.badgen.net/crates/v/token-bucket)](https://crates.io/crates/token-bucket)                       | [![docs.rs](https://img.shields.io/docsrs/token-bucket?style=flat-square)](https://docs.rs/token-bucket)                       | Zero-dependency lock-free atomic GCRA, Fixed-Window, Token-Bucket, and sharded keyed rate limiters      |
| [`jitter-backoff`](./jitter-backoff/README.md)                   | `jitter-backoff/`          | [![crates.io](https://flat.badgen.net/crates/v/jitter-backoff)](https://crates.io/crates/jitter-backoff)                   | [![docs.rs](https://img.shields.io/docsrs/jitter-backoff?style=flat-square)](https://docs.rs/jitter-backoff)                   | Zero-dependency exponential backoff, jitter strategies, atomic retry budgets, and `Retry-After` parsing |
| [`system-time`](./system-time/README.md)                         | `system-time/`             | [![crates.io](https://flat.badgen.net/crates/v/system-time)](https://crates.io/crates/system-time)                         | [![docs.rs](https://img.shields.io/docsrs/system-time?style=flat-square)](https://docs.rs/system-time)                         | Locale-aware system clock formatting and timestamp helpers                                              |
| [`utc-cron-expr`](./utc-cron-expr/README.md)                     | `utc-cron-expr/`           | [![crates.io](https://flat.badgen.net/crates/v/utc-cron-expr)](https://crates.io/crates/utc-cron-expr)                     | [![docs.rs](https://img.shields.io/docsrs/utc-cron-expr?style=flat-square)](https://docs.rs/utc-cron-expr)                     | Zero-dependency 5/6-field cron expression parser, bitmask matcher, and UTC next-run calculator          |

### Data Processing, IDs, Config, Auth & Payments

| Crate                                                                    | Path                           | crates.io                                                                                                                          | docs.rs                                                                                                                                | Responsibility                                                                                            |
| :----------------------------------------------------------------------- | :----------------------------- | :--------------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------------- |
| [`bin-encode-decode`](./bin-encode-decode/README.md)                     | `bin-encode-decode/`           | [![crates.io](https://flat.badgen.net/crates/v/bin-encode-decode)](https://crates.io/crates/bin-encode-decode)                     | [![docs.rs](https://img.shields.io/docsrs/bin-encode-decode?style=flat-square)](https://docs.rs/bin-encode-decode)                     | Binary encoding and decoding with customizable ASCII and Unicode alphabets beyond Base64                  |
| [`chunkify`](./chunkify/README.md)                                       | `chunkify/`                    | [![crates.io](https://flat.badgen.net/crates/v/chunkify)](https://crates.io/crates/chunkify)                                       | [![docs.rs](https://img.shields.io/docsrs/chunkify?style=flat-square)](https://docs.rs/chunkify)                                       | Deterministic byte/file chunk splitting and resumable reassembly                                          |
| [`compare_version`](./compare-version/README.md)                         | `compare-version/`             | [![crates.io](https://flat.badgen.net/crates/v/compare_version)](https://crates.io/crates/compare_version)                         | [![docs.rs](https://img.shields.io/docsrs/compare_version?style=flat-square)](https://docs.rs/compare_version)                         | Semantic version parsing, ordering, and compatibility range verification                                  |
| [`chinese-identification-card`](./chinese-identification-card/README.md) | `chinese-identification-card/` | [![crates.io](https://flat.badgen.net/crates/v/chinese-identification-card)](https://crates.io/crates/chinese-identification-card) | [![docs.rs](https://img.shields.io/docsrs/chinese-identification-card?style=flat-square)](https://docs.rs/chinese-identification-card) | GB 11643 Chinese resident ID validation and checksum verification                                         |
| [`atomic-snowflake`](./atomic-snowflake/README.md)                       | `atomic-snowflake/`            | [![crates.io](https://flat.badgen.net/crates/v/atomic-snowflake)](https://crates.io/crates/atomic-snowflake)                       | [![docs.rs](https://img.shields.io/docsrs/atomic-snowflake?style=flat-square)](https://docs.rs/atomic-snowflake)                       | Zero-dependency lock-free monotonic Snowflake ID, ULID, and RFC 9562 UUIDv7 generators with stack codecs  |
| [`wildcard-glob`](./wildcard-glob/README.md)                             | `wildcard-glob/`               | [![crates.io](https://flat.badgen.net/crates/v/wildcard-glob)](https://crates.io/crates/wildcard-glob)                             | [![docs.rs](https://img.shields.io/docsrs/wildcard-glob?style=flat-square)](https://docs.rs/wildcard-glob)                             | Zero-dependency zero-allocation compiled wildcard and path glob matcher with brace alternation & sets     |
| [`ketama-hash-ring`](./ketama-hash-ring/README.md)                       | `ketama-hash-ring/`            | [![crates.io](https://flat.badgen.net/crates/v/ketama-hash-ring)](https://crates.io/crates/ketama-hash-ring)                       | [![docs.rs](https://img.shields.io/docsrs/ketama-hash-ring?style=flat-square)](https://docs.rs/ketama-hash-ring)                       | Zero-dependency Jump Consistent Hash, weighted Ketama virtual-node rings, and Google Maglev O(1) tables   |
| [`bloom-bitset`](./bloom-bitset/README.md)                               | `bloom-bitset/`                | [![crates.io](https://flat.badgen.net/crates/v/bloom-bitset)](https://crates.io/crates/bloom-bitset)                               | [![docs.rs](https://img.shields.io/docsrs/bloom-bitset?style=flat-square)](https://docs.rs/bloom-bitset)                               | Zero-dependency cache-line-blocked Bloom filter, Counting Bloom filter, and HyperLogLog estimator         |
| [`dotenv-typed`](./dotenv-typed/README.md)                               | `dotenv-typed/`                | [![crates.io](https://flat.badgen.net/crates/v/dotenv-typed)](https://crates.io/crates/dotenv-typed)                               | [![docs.rs](https://img.shields.io/docsrs/dotenv-typed?style=flat-square)](https://docs.rs/dotenv-typed)                               | Zero-dependency `.env` parser, layered typed environment config loader, and redacting `SecretString`      |
| [`raw-ptr-cast`](./raw-ptr-cast/README.md)                               | `raw-ptr-cast/`                | [![crates.io](https://flat.badgen.net/crates/v/raw-ptr-cast)](https://crates.io/crates/raw-ptr-cast)                               | [![docs.rs](https://img.shields.io/docsrs/raw-ptr-cast?style=flat-square)](https://docs.rs/raw-ptr-cast)                               | Zero-dependency, zero-cost raw pointer, memory address, inline storage, stack buffer & spare writer APIs  |
| [`sparse-engram`](./sparse-engram/README.md)                             | `sparse-engram/`               | [![crates.io](https://flat.badgen.net/crates/v/sparse-engram)](https://crates.io/crates/sparse-engram)                             | [![docs.rs](https://img.shields.io/docsrs/sparse-engram?style=flat-square)](https://docs.rs/sparse-engram)                             | Deterministic, CPU-only Predictive Sparse Engram Cortex for continual memory, recall & `.eng` codec       |
| [`sparse-engram-gpu`](./sparse-engram-gpu/README.md)                     | `sparse-engram-gpu/`           | [![crates.io](https://flat.badgen.net/crates/v/sparse-engram-gpu)](https://crates.io/crates/sparse-engram-gpu)                     | [![docs.rs](https://img.shields.io/docsrs/sparse-engram-gpu?style=flat-square)](https://docs.rs/sparse-engram-gpu)                     | Cross-platform `wgpu` GPU bit-plane compute accelerator for `sparse-engram` with lazy init & CPU fallback |
| [`hmac-sha256-sign`](./hmac-sha256-sign/README.md)                       | `hmac-sha256-sign/`            | [![crates.io](https://flat.badgen.net/crates/v/hmac-sha256-sign)](https://crates.io/crates/hmac-sha256-sign)                       | [![docs.rs](https://img.shields.io/docsrs/hmac-sha256-sign?style=flat-square)](https://docs.rs/hmac-sha256-sign)                       | Zero-dependency pure-Rust SHA-256, midstate HMAC-SHA256, HKDF-SHA256, Base64URL, signed tokens & TOTP     |
| [`jwt-service`](./jwt-service/README.md)                                 | `jwt-service/`                 | [![crates.io](https://flat.badgen.net/crates/v/jwt-service)](https://crates.io/crates/jwt-service)                                 | [![docs.rs](https://img.shields.io/docsrs/jwt-service?style=flat-square)](https://docs.rs/jwt-service)                                 | JWT generation, verification, expiration inspection, and typed custom claims management                   |
| [`stripe-pay-core`](./stripe-pay-core/README.md)                         | `stripe-pay-core/`             | [![crates.io](https://flat.badgen.net/crates/v/stripe-pay-core)](https://crates.io/crates/stripe-pay-core)                         | [![docs.rs](https://img.shields.io/docsrs/stripe-pay-core?style=flat-square)](https://docs.rs/stripe-pay-core)                         | Shared Stripe payment domain types, money precision, and bracketed form encoding                          |
| [`stripe-pay-server`](./stripe-pay-server/README.md)                     | `stripe-pay-server/`           | [![crates.io](https://flat.badgen.net/crates/v/stripe-pay-server)](https://crates.io/crates/stripe-pay-server)                     | [![docs.rs](https://img.shields.io/docsrs/stripe-pay-server?style=flat-square)](https://docs.rs/stripe-pay-server)                     | Server-side Stripe webhook transport and constant-time HMAC-SHA256 signature verification                 |
| [`stripe-pay-client`](./stripe-pay-client/README.md)                     | `stripe-pay-client/`           | [![crates.io](https://flat.badgen.net/crates/v/stripe-pay-client)](https://crates.io/crates/stripe-pay-client)                     | [![docs.rs](https://img.shields.io/docsrs/stripe-pay-client?style=flat-square)](https://docs.rs/stripe-pay-client)                     | Browser/WASM Stripe checkout element configuration over `stripe-pay-core`                                 |

### Networking & Transport

| Crate                                    | Path           | crates.io                                                                                          | docs.rs                                                                                                | Responsibility                                                                        |
| :--------------------------------------- | :------------- | :------------------------------------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------ |
| [`cidr-radix`](./cidr-radix/README.md)   | `cidr-radix/`  | [![crates.io](https://flat.badgen.net/crates/v/cidr-radix)](https://crates.io/crates/cidr-radix)   | [![docs.rs](https://img.shields.io/docsrs/cidr-radix?style=flat-square)](https://docs.rs/cidr-radix)   | Zero-dependency zero-allocation IPv4/IPv6 CIDR parser, matcher, and radix `IpCidrSet` |
| [`tcplane`](./tcplane/README.md)         | `tcplane/`     | [![crates.io](https://flat.badgen.net/crates/v/tcplane)](https://crates.io/crates/tcplane)         | [![docs.rs](https://img.shields.io/docsrs/tcplane?style=flat-square)](https://docs.rs/tcplane)         | Lightweight Tokio async TCP server with hooks and connection lifecycle                |
| [`tcp-request`](./tcp-request/README.md) | `tcp-request/` | [![crates.io](https://flat.badgen.net/crates/v/tcp-request)](https://crates.io/crates/tcp-request) | [![docs.rs](https://img.shields.io/docsrs/tcp-request?style=flat-square)](https://docs.rs/tcp-request) | Raw synchronous TCP request client with redirect and response support                 |
| [`udp`](./udp/README.md)                 | `udp/`         | [![crates.io](https://flat.badgen.net/crates/v/udp)](https://crates.io/crates/udp)                 | [![docs.rs](https://img.shields.io/docsrs/udp?style=flat-square)](https://docs.rs/udp)                 | Lightweight Tokio async UDP datagram server with request-response hooks               |
| [`udp-request`](./udp-request/README.md) | `udp-request/` | [![crates.io](https://flat.badgen.net/crates/v/udp-request)](https://crates.io/crates/udp-request) | [![docs.rs](https://img.shields.io/docsrs/udp-request?style=flat-square)](https://docs.rs/udp-request) | Raw UDP datagram request/response client                                              |

---

## Documentation

- **[Unified CLI & Formatter Guide](./crate-cli/README.md)** — `crate bump`, `crate sync`, `crate publish`, and VS Code-aligned multi-language `crate fmt`.
- **[API Reference][api]** — Complete rustdoc documentation across all published workspace crates on docs.rs.
- **[Release History][releases]** — Tag and release changelog for every workspace release.
- **[CI Workflow][ci]** — Automated workspace formatting, Clippy, test, release build, and publish pipeline.

---

## Contributing

https://github.com/crates-dev/ctares/pulls

## License

This project is licensed under the MIT License. See the [LICENSE](./LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).

[api]: https://docs.rs/crate-cli/latest/crate_cli/
[ci]: https://github.com/crates-dev/ctares/actions/workflows/rust.yml
[crate]: https://crates.io/crates/crate-cli
[releases]: https://github.com/crates-dev/ctares/releases
