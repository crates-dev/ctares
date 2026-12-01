<div align="center">

# wildcard-glob

**Zero-Dependency, Zero-Allocation Compiled Wildcard & Path Glob Matcher**

[![crates.io](https://flat.badgen.net/crates/v/wildcard-glob)](https://crates.io/crates/wildcard-glob)
[![docs.rs](https://img.shields.io/docsrs/wildcard-glob?style=flat-square)](https://docs.rs/wildcard-glob)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/wildcard-glob/latest/) · [Agent Engineering Rules](../AGENTS.md)

</div>

---

## Overview

Provides a zero-dependency compiled glob pattern and multi-pattern `GlobSet` matcher supporting `*`, `**`, `?`, character classes (`[a-z]`, `[!0-9]`), brace alternation (`{rs,toml}`), escaping, and length-gated exact-literal fast paths.

This package is part of the [`ctares`](../README.md) unified Rust 2024 workspace and follows the repository's strict module purity, formatting, and dependency-ordered release standards.

## Installation & Quick Start

```sh
cargo add wildcard-glob
```

```rust
use wildcard_glob::*;

let set: GlobSet = GlobSet::compile(["/healthz", "/api/**/users", "*.{js,ts}"])
    .expect("valid glob set");
assert!(set.is_match("/api/v2/team/users"));
assert!(set.is_match("bundle.ts"));
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.
