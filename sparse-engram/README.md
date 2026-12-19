<div align="center">

<img src="https://devhub.vip/pages/docs/img/crates.png" alt="sparse-engram logo" height="120">

# sparse-engram

**Deterministic, CPU-First Predictive Sparse Engram Cortex for Continual Online Learning & Recall**

[![Crates.io Version](https://flat.badgen.net/crates/v/sparse-engram)](https://crates.io/crates/sparse-engram)
[![Docs.rs](https://img.shields.io/docsrs/sparse-engram?style=flat-square)](https://docs.rs/sparse-engram)
[![CI Status](https://img.shields.io/github/actions/workflow/status/crates-dev/ctares/rust.yml?branch=master&style=flat-square&label=CI)](https://github.com/crates-dev/ctares/actions/workflows/rust.yml)
[![Rust 2024](https://img.shields.io/badge/edition-2024-orange.svg?style=flat-square)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](../LICENSE)

[Workspace Overview](../README.md) · [API Docs](https://docs.rs/sparse-engram/latest/)

</div>

---

## Overview

`sparse-engram` is a deterministic, CPU-first sparse memory and learning library implementing the Predictive Sparse Engram Cortex (PSEC) in exact integer and basis-point fixed-point arithmetic. It combines stateless sparse block-code encoding (with Unicode-aware text, compound-ID, and overlapping CJK/Kana bigram tokenization), active dendritic predictive coding, neuromodulated three-factor plasticity, complementary hippocampal episodic and neocortical semantic memory, NREM/REM sleep consolidation (preserving `EpisodePayload::Text` notes across `sleep()`), explicit forgetting (`forget_episode`, `forget_fact`), closed-world zero-fabrication retrieval with strict abstention (`GroundedQuery`, `EngramBrain::ask_grounded`, `EngramBrain::check_claim`, and `GroundPolicy::inferred`), bounded TSV/JSONL batch exchange (`import_str`, `export_string`, reader/writer, and file helpers), and a canonical, bit-exact `.eng` v1 binary snapshot codec with IEEE CRC32 integrity checks. It is not a language model or AGI, never generates unconstrained prose, abstains when evidence is missing, negated, or conflicting, and cannot recall facts beyond what it has observed.

The library has zero runtime third-party dependencies (`std` only, plus the compile-time procedural macro crate `lombok-macros`), zero `unsafe` code, and `Send + Sync` public engine types. For large batch overlap and episodic retrieval workloads, it provides empirical three-tier dispatch (`DispatchPolicy`, `ComputeBackend`), a bounded transposed `BitPlaneMatrix` layout, and a pluggable `SdrAccelerator` trait via `InvertedBitIndex::query_overlaps_batch`, `Hippocampus::recall_batch`, and `EngramBrain::recall_sdr_batch`, automatically falling back to multi-threaded (`std::thread::scope`) or single-threaded CPU execution when no GPU accelerator is installed, available, or resident (and single-threaded CPU on `wasm32-unknown-unknown`). It supports desktop, mobile, and `wasm32-unknown-unknown` targets via portable in-memory APIs (filesystem helpers use `std::fs` and return `Unsupported` on `wasm32-unknown-unknown`); because it relies on `std`, it does not target bare-metal `#![no_std]` environments.

## Installation

```sh
cargo add sparse-engram
```

## Usage

### Turnkey Facades

```rust
use sparse_engram::{
    AliasRouter, DataFormat, GroundedMemory, GroundedMemoryResult, GroundedVerdictKind,
    SparseSearchHit, TextSparseRouter,
};

fn main() {
    let mut router: TextSparseRouter = TextSparseRouter::new();
    router.upsert("doc.rust", "rust deterministic sparse engram memory");
    let hits: Vec<SparseSearchHit> = router.query("sparse engram", 1, 3);
    assert_eq!(hits[0].get_id(), "doc.rust");

    let mut aliases: AliasRouter = AliasRouter::with_aliases(&[("night", "dark theme")]);
    aliases.register("cmd.dark", "Dark Theme", "appearance toggle");
    assert_eq!(aliases.match_query("night", 1)[0].get_id(), "cmd.dark");

    let mut memory: GroundedMemory = GroundedMemory::new();
    assert_eq!(memory.observe_entry("db", "infra", "port = 5432"), None);
    assert!(memory.observe_entry("db", "infra", "port = 3306").is_some());
    assert_eq!(memory.observe_fact("france", "has_capital", "paris"), None);
    let verdict: GroundedMemoryResult = memory.ask_grounded("france has_capital ?");
    assert_eq!(verdict.get_verdict(), GroundedVerdictKind::Grounded);
    assert_eq!(verdict.get_answer(), "paris");

    let bytes: Vec<u8> = memory.to_bytes();
    let restored: Option<GroundedMemory> = GroundedMemory::from_bytes(&bytes);
    assert!(restored.is_some());
    assert!(memory.export_exchange_string(DataFormat::Jsonl).is_some());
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

## Verification

```sh
cargo run -p crate-cli -- fmt --check
cargo clippy -p sparse-engram --all-features --all-targets -- -D warnings
cargo test -p sparse-engram --all-features
```

## License

This project is licensed under the MIT License. See the [LICENSE](../LICENSE) file for details.

## Contact

For inquiries, please contact the author at [root@devhub.vip](mailto:root@devhub.vip).
