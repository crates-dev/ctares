<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="sparse-engram-gpu logo" height="120">

# sparse-engram-gpu

**Cross-Platform `wgpu` GPU Compute Accelerator for `sparse-engram` with Lazy Init & Automatic CPU Fallback**

[![Crates.io Version](https://flat.badgen.net/crates/v/sparse-engram-gpu)](https://crates.io/crates/sparse-engram-gpu)
[![Docs.rs](https://img.shields.io/docsrs/sparse-engram-gpu?style=flat-square)](https://docs.rs/sparse-engram-gpu)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/sparse-engram-gpu/latest/)

</div>

---

## Overview

`sparse-engram-gpu` implements `sparse_engram::SdrAccelerator` on top of `wgpu` for Metal, Vulkan, DirectX 12, and WebGPU compute backends in pure safe Rust 2024 (`0` `unsafe`, `Send + Sync`). Construction via `WgpuSdrAccelerator::new()` is strictly lazy (zero `wgpu` calls until first use), caches transposed `BitPlaneMatrix` buffers in GPU storage memory with revision and content-probe coherence verification, evaluates exact bit-parallel vertical-adder overlaps in WGSL (supporting arbitrary query widths including `W > 63`), and falls back seamlessly to `sparse-engram`'s deterministic CPU execution whenever GPU hardware is absent, disabled, lost, or memory and hit limits are exceeded.

## Installation

```sh
cargo add sparse-engram sparse-engram-gpu
```

## Usage

### Turnkey Shared Singleton (Zero `#[cfg]`, Desktop GPU + Non-Desktop CPU Fallback)

```rust
use sparse_engram::{ComputeBackend, SparseSearchHit, TextSparseRouter};
use sparse_engram_gpu::WgpuSdrAccelerator;

fn main() {
    let mut router: TextSparseRouter = TextSparseRouter::new();
    router.upsert("doc.rust", "rust deterministic sparse engram memory");
    router.upsert("doc.gpu", "vulkan metal webgpu compute shader");

    let (rows, _backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        WgpuSdrAccelerator::query_text_batch_shared(&router, &["sparse engram", "metal gpu"], 2, 2);
    assert_eq!(rows[0][0].get_id(), "doc.rust");
    assert_eq!(rows[1][0].get_id(), "doc.gpu");
}
```

### Low-Level `SdrAccelerator`

```rust
use sparse_engram::{
    BitOverlap, ComputeBackend, DispatchPolicy, EngramBrain, EngramError, EpisodeMatch,
    InvertedBitIndex, ObservationReport, Sdr, SdrAccelerator,
};
use sparse_engram_gpu::{GpuStatus, WgpuAcceleratorConfig, WgpuSdrAccelerator};

fn main() -> Result<(), EngramError> {
    let accelerator: WgpuSdrAccelerator = WgpuSdrAccelerator::new();
    assert_eq!(accelerator.status(), GpuStatus::Uninitialized);

    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(2048);
    let doc_a: Sdr = Sdr::from_bits(2048, vec![1, 7, 19, 42, 100, 512])?;
    let doc_b: Sdr = Sdr::from_bits(2048, vec![1, 7, 19, 88, 200, 900])?;
    index.insert(0, &doc_a);
    index.insert(1, &doc_b);

    let _resident: bool = accelerator.sync_index(&index);
    let queries: [&Sdr; 2] = [&doc_a, &doc_b];
    let mut policy: DispatchPolicy = DispatchPolicy::new();
    let _: &mut DispatchPolicy = policy
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(1)
        .set_batch_gpu_min_overlap(2);

    let (rows, backend): (Vec<Vec<BitOverlap>>, ComputeBackend) =
        index.query_overlaps_batch_with_backend(&queries, 3, &policy, Some(&accelerator));
    assert_eq!(rows.len(), 2);
    assert!(matches!(
        backend,
        ComputeBackend::Gpu | ComputeBackend::CpuSingle | ComputeBackend::CpuMulti
    ));

    let disabled: WgpuSdrAccelerator =
        WgpuSdrAccelerator::with_config(WgpuAcceleratorConfig::disabled());
    assert!(!disabled.is_available());

    let mut brain: EngramBrain = EngramBrain::new();
    let _: ObservationReport = brain.observe_triple("paris", "capital_of", "france")?;
    let cue: Sdr = brain.get_encoder().encode_text("paris capital_of");
    let recalled: Vec<Vec<EpisodeMatch>> =
        brain.recall_sdr_batch(&[&cue], None, 3, 1_000, &policy, Some(&accelerator));
    assert_eq!(recalled.len(), 1);
    Ok(())
}
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p sparse-engram-gpu --all-features --all-targets -- -D warnings
cargo test -p sparse-engram-gpu --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
