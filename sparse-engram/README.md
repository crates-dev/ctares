<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="sparse-engram logo" height="120">

# sparse-engram

**Deterministic, CPU-First Predictive Sparse Engram Cortex for Continual Online Learning & Recall**

[![Crates.io Version](https://flat.badgen.net/crates/v/sparse-engram)](https://crates.io/crates/sparse-engram)
[![Docs.rs](https://img.shields.io/docsrs/sparse-engram?style=flat-square)](https://docs.rs/sparse-engram)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflow/status/crates-dev/ctares/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/sparse-engram/latest/)

</div>

---

## Overview

`sparse-engram` is a deterministic, CPU-first sparse memory and learning library implementing the Predictive Sparse Engram Cortex (PSEC) in exact integer and basis-point fixed-point arithmetic. It combines stateless sparse block-code encoding (with Unicode-aware text, compound-ID, and overlapping CJK/Kana bigram tokenization), active dendritic predictive coding, neuromodulated three-factor plasticity, complementary hippocampal episodic and neocortical semantic memory, NREM/REM sleep consolidation (preserving `EpisodePayload::Text` notes across `sleep()`), explicit forgetting (`forget_episode`, `forget_fact`, `forget_entry`, `update_entry`), closed-world zero-fabrication retrieval with strict abstention (`GroundedQuery`, `EngramBrain::ask_grounded`, `EngramBrain::check_claim`, and `GroundPolicy::inferred`), bounded TSV/JSONL batch exchange (`import_str`, `export_string`, reader/writer, and file helpers), and canonical IEEE CRC32-verified binary persistence (`.eng` snapshots plus `SERT`/`GMEN`/`SEAL` turnkey facade snapshots). It is not a language model or AGI, never generates unconstrained prose, abstains when evidence is missing, negated, or conflicting, and cannot recall facts beyond what it has observed.

It has zero `unsafe` code, `Send + Sync` public engine types, and automatically includes `wgpu` batch GPU acceleration on desktop targets (`macos`, `windows`, `linux`) while keeping `wasm32-unknown-unknown`, `android`, and `ios` completely zero-`wgpu`. For large batch overlap and episodic retrieval workloads, startup configurations select execution policy via **`ComputeMode`** (`Auto`, `CpuSingle`, `Cpu`, `Gpu`) wired into `BrainConfig`, `TextSparseRouterConfig`, `DispatchPolicy`, and `WgpuAcceleratorConfig` — combining empirical three-tier dispatch (`DispatchPolicy`, `ComputeBackend`), top-k pushdown (`InvertedBitIndex::query_top_k_min`, `query_top_k_batch_with_backend`), a bounded transposed `BitPlaneMatrix` layout, and `WgpuSdrAccelerator::shared()` with deterministic fallback to multi-threaded (`std::thread::scope`) or single-threaded CPU execution when no GPU accelerator is available or resident (and single-threaded CPU on `wasm32-unknown-unknown`). It supports desktop, mobile, and `wasm32-unknown-unknown` targets via portable in-memory APIs (filesystem helpers use `std::fs` and return `Unsupported` on `wasm32-unknown-unknown`); because it relies on `std`, it does not target bare-metal `#![no_std]` environments.

## Installation

```sh
cargo add sparse-engram
```

No Cargo feature flags are required — choose `ComputeMode::Auto`, `ComputeMode::CpuSingle`, `ComputeMode::Cpu`, or `ComputeMode::Gpu` directly inside your startup configuration (`TextSparseRouterConfig`, `BrainConfig`, `DispatchPolicy`, or `WgpuAcceleratorConfig`).

## Turnkey Facades

- **`TextSparseRouter`**: O(1) slot-mapped inverted-bit SDR router with free-list slot recycling, `compact()`, startup config (`TextSparseRouterConfig` + `ComputeMode` via `with_config`), batch indexing/removal (`upsert_batch`, `remove_batch`), metadata tag and predicate filtering (`upsert_with_tags`, `set_tags`, `get_tags`, `query_with_tags`, `query_filtered`), `ComputeMode`-driven batch dispatch (`query_batch`), and CRC32-verified `SERT` binary persistence (`to_bytes`, `from_bytes`).
- **`GroundedMemory`**: Turnkey associative memory wrapping `EngramBrain` with `BrainConfig` + `ComputeMode` (`with_config`), structured triple extraction, contradiction detection, keyed lifecycle (`observe_entry`, `update_entry`, `forget_entry`, `observe_fact`, `forget_fact`), category-filtered and batch recall (`recall_text_with_category`, `recall_text_batch`), batch grounded queries (`ask_grounded_batch`), TSV/JSONL exchange, and CRC32-verified `GMEN` persistence (`to_bytes`, `from_bytes`) preserving custom categories and logical keys.
- **`AliasRouter`**: Token-indexed synonym and bilingual query router supporting `with_config`, `add_alias`, `remove_alias`, `register`, `remove`, `match_query`, `match_batch`, and CRC32-verified `SEAL` binary persistence.

## Usage

### Turnkey Facades

```rust
use sparse_engram::{
    AliasRouter, BrainConfig, ComputeMode, DataFormat, EngramError, GroundedMemory,
    GroundedMemoryResult, GroundedVerdictKind, MemoryRecallHit, SparseSearchHit, TextSparseRouter,
    TextSparseRouterConfig,
};

fn main() -> Result<(), EngramError> {
    let mut router: TextSparseRouter =
        TextSparseRouter::with_config(TextSparseRouterConfig::with_mode(ComputeMode::Auto))?;
    router.upsert_with_tags(
        "doc.rust",
        "rust deterministic sparse engram memory",
        &["core", "prod"],
    );
    let hits: Vec<SparseSearchHit> =
        router.query_with_tags("sparse engram", &["core", "prod"], 1, 3);
    assert_eq!(hits[0].get_id(), "doc.rust");
    let router_bytes: Vec<u8> = router.to_bytes();
    assert!(TextSparseRouter::from_bytes(&router_bytes).is_ok());

    let mut aliases: AliasRouter =
        AliasRouter::with_config(TextSparseRouterConfig::with_mode(ComputeMode::Cpu))?;
    aliases.add_alias("night", "dark theme");
    aliases.register("cmd.dark", "Dark Theme", "appearance toggle");
    assert_eq!(aliases.match_query("night", 1)[0].get_id(), "cmd.dark");

    let mut memory: GroundedMemory =
        GroundedMemory::with_config(BrainConfig::with_compute_mode(ComputeMode::Auto))?;
    assert_eq!(memory.observe_entry("db", "infra", "port = 5432"), None);
    assert_eq!(memory.update_entry("db", "infra", "port = 6432"), None);
    assert_eq!(memory.observe_fact("france", "has_capital", "paris"), None);
    let verdict: GroundedMemoryResult = memory.ask_grounded("port is ?");
    assert_eq!(verdict.get_verdict(), GroundedVerdictKind::Grounded);
    assert_eq!(verdict.get_answer(), "6432");

    let bytes: Vec<u8> = memory.to_bytes()?;
    let restored: GroundedMemory = GroundedMemory::from_bytes(&bytes)?;
    let infra_hits: Vec<MemoryRecallHit> =
        restored.recall_text_with_category("port 6432", "infra", 3);
    assert!(!infra_hits.is_empty());
    assert!(restored.export_exchange_string(DataFormat::Jsonl).is_some());
    Ok(())
}
```

### Low-Level Engine

```rust
use sparse_engram::{
    DataExporter, DataImporter, EngramBrain, EngramError, ExportOptions, FeedbackReport,
    GroundPolicy, GroundVerdict, GroundedQuery, ImportOptions, ImportReport, ObservationReport,
    Prediction, SleepConfig, SleepReport,
};

fn main() -> Result<(), EngramError> {
    let mut brain: EngramBrain = EngramBrain::new();
    let _: ObservationReport = brain.observe_triple("dog", "is_a", "mammal")?;
    let _: ObservationReport = brain.observe_triple("mammal", "has_trait", "warm_blooded")?;
    let note: ObservationReport = brain.observe_text("database port is 5432")?;
    let _: ImportReport = DataImporter::import_str(
        &mut brain,
        "triple\tfrance\thas_capital\tparis\n",
        ImportOptions::default(),
    )?;
    let _: ObservationReport = brain.observe_symbol("cue")?;
    let _: ObservationReport = brain.observe_symbol("target")?;
    let _: FeedbackReport = brain.feedback(8_000);
    brain.reset_sequence();
    let _: ObservationReport = brain.step_symbol("cue", false)?;
    let _predictions: Vec<Prediction> = brain.predict(3);
    let direct: GroundVerdict = brain.ask_grounded("france has_capital ?");
    assert_eq!(direct.get_answer(), Some("paris"));
    assert!(brain.check_claim("france", "has_capital", "paris").is_grounded());
    assert!(brain.ask_grounded("france has_capital berlin").is_abstained());
    let inferred: GroundVerdict =
        GroundedQuery::new(GroundPolicy::inferred()).answer(&brain, "dog has_trait ?");
    assert_eq!(inferred.get_answer(), Some("warm_blooded"));
    let exported: String = DataExporter::export_string(&brain, ExportOptions::default())?;
    assert!(exported.contains("database port is 5432"));
    let _: SleepReport = brain.sleep(SleepConfig::default())?;
    if let Some(episode_id) = note.get_episode_id() {
        assert!(brain.forget_episode(episode_id));
    }
    assert!(brain.forget_fact("france", "has_capital", "paris"));
    let bytes: Vec<u8> = brain.to_bytes()?;
    let reloaded: EngramBrain = EngramBrain::from_bytes(&bytes)?;
    assert_eq!(reloaded.to_bytes()?, bytes);
    Ok(())
}
```

## Examples & Benchmarks

Run the bundled examples:

```sh
cargo run -p sparse-engram --example sparse_router
cargo run -p sparse-engram --example turnkey_memory
```

Run the stdlib-harness throughput benchmark:

```sh
cargo bench -p sparse-engram --bench sparse_engram_bench
```

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p sparse-engram --all-targets -- -D warnings
cargo test -p sparse-engram
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
