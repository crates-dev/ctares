# AGENTS.md — ctares Architecture & Standards

Mandatory architectural, formatting, coverage, verification, and documentation rules for `ctares`.

---

## 1. Project Architecture

`ctares` is a Rust 2024 Cargo workspace (`Cargo.toml`) housing 38 independently publishable, version-synchronized crates spanning CLI tooling, macros, logging, lock-free concurrency, resilience, time, data codecs, memory/pointer utilities, sparse memory, cryptography, Stripe SDKs, and TCP/UDP networking.

- **Root-Cause Redesign Over Patchwork**: Fix architectural, concurrency, performance, and formatting flaws at their source in leaf crates rather than adding caller workarounds.

| Layer                     | Path                                                                                                                                                                                                                                         | Architectural Responsibility                                                                                                       |
| :------------------------ | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------- |
| Toolchain & Formatting    | `crate-cli/`                                                                                                                                                                                                                                 | Workspace CLI (`bump`, `sync`, `publish`, `fmt`, `coverage`) and multi-format tool.                                                |
| Macro Suite               | `lombok-macros/`, `instrument-level/`, `clonelicious/`, `future-fn/`, `std-macro-extensions/`                                                                                                                                                | Derive, tracing, closure-capture, and standard-library hygienic macros.                                                            |
| Logging & Console         | `color-output/`, `color-log/`                                                                                                                                                                                                                | Atomic ANSI console builders and sync/async rotating file and console logging.                                                     |
| Concurrency & Resilience  | `tokio-broadcast/`, `recoverable-spawn/`, `recoverable-thread-pool/`, `atomic-circuit-breaker/`, `token-bucket/`, `jitter-backoff/`                                                                                                          | Panic-safe runners, broadcast maps, circuit breaking, rate limiting, and backoff.                                                  |
| Scheduling & Time         | `system-time/`, `utc-cron-expr/`                                                                                                                                                                                                             | Wall-clock formatting and zero-dependency UTC cron parsing and scheduling.                                                         |
| Data, IDs & Configuration | `bin-encode-decode/`, `chunkify/`, `compare-version/`, `chinese-identification-card/`, `atomic-snowflake/`, `wildcard-glob/`, `ketama-hash-ring/`, `bloom-bitset/`, `dotenv-typed/`, `raw-ptr-cast/`, `sparse-engram/`, `sparse-engram-gpu/` | Codecs, chunking, semver, IDs, globs, consistent hashing, filters, dotenv, raw pointer conversions, and sparse associative memory. |
| Security & Payments       | `hmac-sha256-sign/`, `jwt-service/`, `stripe-pay-core/`, `stripe-pay-server/`, `stripe-pay-client/`                                                                                                                                          | Pure-Rust SHA-256/HMAC/HKDF/TOTP, JWT service, and Stripe SDK crates.                                                              |
| Networking & Transport    | `cidr-radix/`, `tcplane/`, `tcp-request/`, `udp/`, `udp-request/`                                                                                                                                                                            | CIDR prefix trees plus Tokio async servers and sync clients for TCP and UDP.                                                       |

---

## 2. Core Engineering Standards

### 2.1 Workspace, API & Tooling Standards

- **Acyclic Layering & API Compatibility**: Keep internal crate dependencies acyclic in `[workspace] members` order and preserve backward-compatible public APIs within the same major version.
- **Unified Formatting & Coverage Engine**: Keep multi-format formatting and LLVM line/branch coverage gating (`crate coverage` / `crate cov`, forwarding extra cargo flags via passthrough or `--cargo-arg` and test args after `--`, with all omitted threshold flags ungated) inside `crate-cli/`.
- **Leaf Purity & Macro Hygiene**: Keep leaf crates free of unnecessary dependencies and emit hygienic macro expansions without redundant doc bloat.

### 2.2 Quality, Coverage & Hygiene Standards

- **Rust & Testing Standards**: Follow `~/.agents/skills/rust-standards` and `~/.agents/skills/unit-testing-standards` without exception; add `<crate>/tests/` unit tests first for new behavior.
- **100% Coverage & Lowercase CI**: Enforce 100% full and incremental line and branch coverage in CI and `.githooks/pre-commit`, keep `crate fmt` / `cargo fmt` double-run idempotent, and keep all GitHub Actions workflow, job, and step names lowercase.
- **Pure English & Hook Parity**: Keep code, docs, commits, and PR text pure English per `~/.agents/skills/git-standards`, reclaim test resources, and never bypass `.githooks/`.

---

## 3. Governance, Skills & Verification

Keep human-facing `README.md` files strictly free of AI/agent governance per `~/.agents/skills/agents-standards`, and apply required global skills under `~/.agents/skills/`:

| Skill                    | Directory                                 | Domain                                                          |
| :----------------------- | :---------------------------------------- | :-------------------------------------------------------------- |
| `ctares`                 | `~/.agents/skills/ctares`                 | Workspace layering, `crate-cli` parity, Tier 1 release cascade  |
| `agents-standards`       | `~/.agents/skills/agents-standards`       | `AGENTS.md`, global skill, and `README.md` governance standards |
| `rust-standards`         | `~/.agents/skills/rust-standards`         | Mandatory Rust module layout, typing, linting & safety gates    |
| `unit-testing-standards` | `~/.agents/skills/unit-testing-standards` | Test-first delivery and evidence-based correctness gates        |
| `git-standards`          | `~/.agents/skills/git-standards`          | Pure-English commits, hooks, PR lifecycle & merge gates         |

### Mandatory Pre-Merge Gate Sequence

1. **README & Benchmark Freshness**: Before every commit, update all root and sub-package `README.md` code examples to the latest syntax, keep content current, and re-run release benchmarks to refresh any published performance figures.
2. **Formatting**: Run `cargo run -p crate-cli -- fmt` twice, then pass `cargo run -p crate-cli -- fmt --check` and `cargo fmt --all -- --check`.
3. **Static Analysis, Tests & Coverage**: Pass `cargo clippy --workspace --all-features --all-targets -- -D warnings`, `cargo test --workspace --all-features`, `cargo check --release --workspace --all-features`, `cargo run --release -p crate-cli -- coverage --line-threshold 100 --branch-threshold 100 --inc-line-threshold 100 --inc-branch-threshold 100 --base-ref origin/master --show-missed`, plus `~/.agents/skills/rust-standards` and `~/.agents/skills/unit-testing-standards` gates.
4. **Version Bump & PR Delivery**: Bump `[workspace.package].version`, run `cargo run -p crate-cli -- sync`, verify docs, and deliver via PR per `~/.agents/skills/git-standards` before cascading Tier 2–4 upgrades.
