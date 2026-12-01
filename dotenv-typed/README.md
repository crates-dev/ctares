<div align="center">

# dotenv-typed

**Zero-Dependency `.env` Parser, Typed Config Loader & Secret Redaction**

[![crates.io](https://flat.badgen.net/crates/v/dotenv-typed)](https://crates.io/crates/dotenv-typed)
[![docs.rs](https://img.shields.io/docsrs/dotenv-typed?style=flat-square)](https://docs.rs/dotenv-typed)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/dotenv-typed/latest/) · [Agent Engineering Rules](../AGENTS.md)

</div>

---

## Overview

Provides a zero-dependency `.env` parser with quote/escape/interpolation support, layered `EnvConfig` typed extraction (`bool`, `Duration`, `FromStr`, lists, prefixes), and `SecretString` redaction in `Debug`/`Display`.

This package is part of the [`ctares`](../README.md) unified Rust 2024 workspace and follows the repository's strict module purity, formatting, and dependency-ordered release standards.

## Installation & Quick Start

```sh
cargo add dotenv-typed
```

```rust
use dotenv_typed::*;

let cfg: EnvConfig = EnvConfig::from_dotenv_str("PORT=8080\nDEBUG=true\n").expect("valid env");
assert_eq!(cfg.parse_or::<u16>("PORT", 3000).expect("port"), 8080);
assert!(cfg.get_bool_or("DEBUG", false).expect("bool"));
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.
