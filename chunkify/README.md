<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="chunkify logo" height="120">

# chunkify

**Deterministic File Chunk Storage and Resumable Asynchronous Reassembly**

[![Crates.io Version](https://flat.badgen.net/crates/v/chunkify)](https://crates.io/crates/chunkify)
[![Docs.rs](https://img.shields.io/docsrs/chunkify?style=flat-square)](https://docs.rs/chunkify)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/chunkify/latest/)

</div>

---

## Overview

`chunkify` implements resumable chunked upload tracking, per-chunk disk persistence, and buffered file reassembly for large binary transfers in Tokio services.

## Installation

```sh
cargo add chunkify
```

## Usage

```rust
use chunkify::{ChunkStrategy, HandleStrategy};

async fn upload_and_merge(dir: &str) {
    let strategy = ChunkStrategy::new(
        0,
        dir,
        "upload-1",
        "artifact.bin",
        2,
        |id: &str, idx: usize| format!("{id}.{idx}"),
    )
    .unwrap();
    strategy.save_chunk(b"part-0", 0).await.unwrap();
    strategy.save_chunk(b"part-1", 1).await.unwrap();
    strategy.merge_chunks().await.unwrap();
}
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p chunkify --all-features --all-targets -- -D warnings
cargo test -p chunkify --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
