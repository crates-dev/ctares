<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="raw-ptr-cast logo" height="120">

# raw-ptr-cast

**Zero-Dependency, Zero-Cost Raw Pointer, Memory Address, Inline Storage & Stack Buffer Conversions**

[![Crates.io Version](https://flat.badgen.net/crates/v/raw-ptr-cast)](https://crates.io/crates/raw-ptr-cast)
[![Docs.rs](https://img.shields.io/docsrs/raw-ptr-cast?style=flat-square)](https://docs.rs/raw-ptr-cast)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/raw-ptr-cast/latest/)

</div>

---

## Overview

`raw-ptr-cast` provides zero-dependency, `#[repr(transparent)]` and `#[inline(always)]` abstractions for high-performance conversions between raw pointers, memory addresses, typed references, FFI structs, inline pinned future storage, stack-allocated `MaybeUninit` buffers, and `Vec<u8>` spare-capacity writers.

## Installation

```sh
cargo add raw-ptr-cast
```

## Usage

```rust
use raw_ptr_cast::{RawAddr, RawPtr, StackBuf, VecSpareWriter};

let mut value: u64 = 42;
let addr: RawAddr = RawAddr::from_mut(&mut value);
let ptr: RawPtr<u64> = RawPtr::from_addr(addr.as_usize());
unsafe {
    *ptr.as_mut() = 99;
}
assert_eq!(value, 99);

let mut stack: StackBuf<u8, 16> = StackBuf::new();
assert!(stack.try_extend_from_slice(b"hello"));
assert_eq!(stack.as_slice(), b"hello");

let mut out: Vec<u8> = Vec::new();
let mut writer: VecSpareWriter<'_> = VecSpareWriter::with_reserved(&mut out, 5);
assert!(writer.try_write_bytes(b"world"));
writer.finish();
assert_eq!(out, b"world");
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p raw-ptr-cast --all-features --all-targets -- -D warnings
cargo test -p raw-ptr-cast --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
