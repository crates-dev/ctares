# AGENTS.md — ctares Architecture & Standards

Mandatory architectural, engineering, formatting, verification, and documentation governance rules for all contributors and AI coding agents working in `ctares`.

---

## 1. Project Architecture

`ctares` is a unified Rust 2024 Cargo workspace (`Cargo.toml`) housing 35 independently publishable, version-synchronized crates spanning developer tooling, procedural and declarative macros, console logging, lock-free concurrency and resilience primitives, data processing, cryptography, Stripe payment SDKs, and asynchronous/synchronous TCP and UDP networking across Linux, macOS, and Windows.

- **Root-Cause Redesign Over Patchwork**: Fix architectural, concurrency, formatting, and correctness flaws at their source in leaf crates and shared engines rather than layering caller workarounds.

| Layer                     | Path                                                                                                                                                                                | Architectural Responsibility                                                                            |
| :------------------------ | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------ |
| Toolchain & Formatting    | `crate-cli/`                                                                                                                                                                        | Workspace lifecycle CLI (`bump`, `sync`, `publish`, `fmt`) and VS Code-aligned multi-format formatting. |
| Macro Suite               | `lombok-macros/`, `instrument-level/`, `clonelicious/`, `future-fn/`, `std-macro-extensions/`                                                                                       | Derive, tracing, closure-capture, and standard-library convenience macros with hygienic codegen.        |
| Logging & Console         | `color-output/`, `color-log/`                                                                                                                                                       | Atomic ANSI terminal rendering builders and sync/async rotating file and console logging.               |
| Concurrency & Resilience  | `tokio-broadcast/`, `recoverable-spawn/`, `recoverable-thread-pool/`, `atomic-circuit-breaker/`, `token-bucket/`, `jitter-backoff/`                                                 | Panic-safe task runners, broadcast channels, lock-free circuit breaking, rate limiting, and backoff.    |
| Scheduling & Time         | `system-time/`, `utc-cron-expr/`                                                                                                                                                    | Locale-aware wall-clock formatting and zero-dependency UTC cron parsing and scheduling.                 |
| Data, IDs & Configuration | `bin-encode-decode/`, `chunkify/`, `compare-version/`, `chinese-identification-card/`, `atomic-snowflake/`, `wildcard-glob/`, `ketama-hash-ring/`, `bloom-bitset/`, `dotenv-typed/` | Custom codecs, chunking, semver, ID generation, glob matching, consistent hashing, filters, and dotenv. |
| Security & Payments       | `hmac-sha256-sign/`, `jwt-service/`, `stripe-pay-core/`, `stripe-pay-server/`, `stripe-pay-client/`                                                                                 | Pure-Rust HMAC/SHA-256/HKDF/TOTP, JWT authentication, and Stripe core, server, and client SDKs.         |
| Networking & Transport    | `cidr-radix/`, `tcplane/`, `tcp-request/`, `udp/`, `udp-request/`                                                                                                                   | CIDR prefix lookup sets alongside Tokio async servers and raw sync clients for TCP and UDP.             |

---

## 2. Core Engineering Standards

### 2.1 Workspace, API & Formatting Standards

- **Strict Acyclic Layering**: Keep internal workspace dependencies acyclic and ordered with `[workspace] members` in `Cargo.toml` so dependency-ordered publishing always succeeds.
- **Public API Compatibility**: Preserve backward-compatible public signatures within the same major version and keep library formatting entry points stable for downstream framework CLIs.
- **Single Source of Unified Formatting**: Maintain all VS Code-aligned multi-language text, TOML, `.prettierignore`, no-op preservation, derive sorting, and Rust formatting exclusively inside `crate-cli/`.
- **Leaf Crate Purity & Macro Hygiene**: Keep zero-dependency crates strictly free of third-party dependencies, and emit hygienic macro expansions free of redundant generated documentation bloat.

### 2.2 Quality, Tooling & Hygiene Standards

- **Rust Engineering Standards**: Follow `~/.agents/skills/rust-standards` without exception.
- **Idempotent Unified Formatting**: Keep workspace formatting double-run idempotent across Rust and repository text formats via `crate fmt` and `cargo fmt`, backed by parity regression tests.
- **Pure English & Git Hygiene**: Keep all code, comments, documentation, commits, and PR text pure English per `~/.agents/skills/git-standards`, and never bypass repository git hooks.
- **Clean Artifacts & Test Hygiene**: Reclaim temporary directories, sockets, and background tasks in tests, and never commit build, log, or benchmark artifacts.

---

## 3. Governance, Skills & Verification

Keep human-facing root `README.md` and crate `README.md` files strictly free of AI/agent governance per `~/.agents/skills/agents-standards`. Project skills are centralized under `~/.agents/skills/`:

| Skill                     | Directory                                  | Domain                                                          |
| :------------------------ | :----------------------------------------- | :-------------------------------------------------------------- |
| `ctares`                  | `~/.agents/skills/ctares`                  | Workspace layering, `crate-cli` parity, Tier 1 release cascade  |
| `agents-standards`        | `~/.agents/skills/agents-standards`        | `AGENTS.md`, global skill, and `README.md` governance standards |
| `rust-standards`          | `~/.agents/skills/rust-standards`          | Mandatory Rust module layout, typing, linting & safety gates    |
| `git-standards`           | `~/.agents/skills/git-standards`           | Pure-English commits, hook compliance & branch policy           |
| `gh-pr-creation-workflow` | `~/.agents/skills/gh-pr-creation-workflow` | Pull request creation, CI verification & squash-merge delivery  |

### Mandatory Pre-Merge Gate Sequence

1. **Formatting**: Run `cargo run -p crate-cli -- fmt` twice, then verify zero diffs with `cargo run -p crate-cli -- fmt --check` and `cargo fmt --all -- --check`.
2. **Static Analysis & Tests**: Pass `cargo clippy --workspace --all-features --all-targets -- -D warnings`, `cargo test --workspace --all-features`, `cargo check --release --workspace --all-features`, and all gates in `~/.agents/skills/rust-standards`, `~/.agents/skills/agents-standards`, and `~/.agents/skills/git-standards`.
3. **Version Bump & Delivery**: Bump `[workspace.package].version` and internal `[workspace.dependencies]` pins in `Cargo.toml`, run `cargo run -p crate-cli -- sync`, synchronize affected docs (`README.md`, `<crate>/README.md`, `AGENTS.md`), and deliver per `~/.agents/skills/git-standards` and `~/.agents/skills/gh-pr-creation-workflow` before cascading Tier 2–4 upgrades.
