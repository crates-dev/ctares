mod r#const;

use std::{
    hint::black_box,
    time::{Duration, Instant},
};

use sparse_engram::*;

use r#const::*;

/// Runs stdlib-harness throughput and latency benchmarks for `sparse-engram` facades.
fn main() {
    bench_text_sparse_router();
    bench_grounded_memory();
    bench_alias_router();
    bench_ultra_large_uncorrelated_swar();
}

/// Benchmarks `TextSparseRouter` batch indexing, single/batch top-k query, compaction, and snapshot roundtrip.
fn bench_text_sparse_router() {
    let owned_docs: Vec<(String, String)> = (0..BENCH_DOC_COUNT)
        .map(|idx: usize| {
            let topic: &str = BENCH_TOPICS[idx % BENCH_TOPICS.len()];
            (format!("doc.{idx:04}"), format!("{topic} shard_{idx}"))
        })
        .collect();
    let doc_refs: Vec<(&str, &str)> = owned_docs
        .iter()
        .map(|(id, text): &(String, String)| (id.as_str(), text.as_str()))
        .collect();
    let start_index: Instant = Instant::now();
    let mut router: TextSparseRouter = TextSparseRouter::new();
    router.upsert_batch(&doc_refs);
    for idx in 0..BENCH_DOC_COUNT {
        let tag: &str = BENCH_TAGS[idx % BENCH_TAGS.len()];
        let _: bool = router.set_tags(doc_refs[idx].0, &[tag]);
    }
    let index_elapsed: Duration = start_index.elapsed();
    let owned_queries: Vec<String> = (0..BENCH_QUERY_COUNT)
        .map(|idx: usize| {
            let topic: &str = BENCH_TOPICS[idx % BENCH_TOPICS.len()];
            format!("{topic} shard_{idx}")
        })
        .collect();
    let query_refs: Vec<&str> = owned_queries.iter().map(String::as_str).collect();
    let start_single: Instant = Instant::now();
    let mut single_hits: usize = 0;
    for _ in 0..BENCH_ITERS {
        for &query in &query_refs {
            let hits: Vec<SparseSearchHit> = router.query(query, BENCH_MIN_OVERLAP, BENCH_TOP_K);
            single_hits = single_hits.saturating_add(black_box(hits.len()));
        }
    }
    let single_elapsed: Duration = start_single.elapsed();
    let start_batch: Instant = Instant::now();
    let mut batch_hits: usize = 0;
    let mut last_backend: ComputeBackend = ComputeBackend::CpuSingle;
    for _ in 0..BENCH_ITERS {
        let (rows, backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
            router.query_batch(&query_refs, BENCH_MIN_OVERLAP, BENCH_TOP_K);
        last_backend = backend;
        batch_hits = batch_hits.saturating_add(black_box(rows.len()));
    }
    let batch_elapsed: Duration = start_batch.elapsed();
    let start_codec: Instant = Instant::now();
    let bytes: Vec<u8> = router.to_bytes();
    let restored_len: usize = TextSparseRouter::from_bytes(&bytes)
        .map(|restored: TextSparseRouter| restored.len())
        .unwrap_or(0);
    let codec_elapsed: Duration = start_codec.elapsed();
    let remove_ids: Vec<&str> = doc_refs
        .iter()
        .step_by(2)
        .map(|(id, _): &(&str, &str)| *id)
        .collect();
    let start_compact: Instant = Instant::now();
    let removed: usize = router.remove_batch(&remove_ids);
    let reclaimed: usize = router.compact();
    let compact_elapsed: Duration = start_compact.elapsed();
    println!(
        "[router] docs={} index={:?} single_q={} ({:?}) batch_q={} ({:?}, {:?}) codec={}B->{} ({:?}) remove+compact={}/{} ({:?})",
        BENCH_DOC_COUNT,
        index_elapsed,
        single_hits,
        single_elapsed,
        batch_hits,
        batch_elapsed,
        last_backend,
        bytes.len(),
        restored_len,
        codec_elapsed,
        removed,
        reclaimed,
        compact_elapsed
    );
}

/// Benchmarks `GroundedMemory` observation, batch grounded queries, batch recall, and snapshot roundtrip.
fn bench_grounded_memory() {
    let mut memory: GroundedMemory = GroundedMemory::new();
    let start_obs: Instant = Instant::now();
    for idx in 0..BENCH_MEMORY_ENTRIES {
        let key: String = format!("svc_{idx:03}");
        let content: String = format!("service_{idx} port is {}", 5_000 + idx);
        let _: Option<String> = memory.observe_entry(&key, BENCH_CATEGORY_INFRA, &content);
    }
    let obs_elapsed: Duration = start_obs.elapsed();
    let ask_queries: Vec<String> = (0..BENCH_QUERY_COUNT)
        .map(|idx: usize| format!("service_{idx} port is ?"))
        .collect();
    let ask_refs: Vec<&str> = ask_queries.iter().map(String::as_str).collect();
    let start_ask: Instant = Instant::now();
    let verdicts: Vec<GroundedMemoryResult> = memory.ask_grounded_batch(&ask_refs);
    let ask_elapsed: Duration = start_ask.elapsed();
    let recall_queries: Vec<String> = (0..BENCH_QUERY_COUNT)
        .map(|idx: usize| format!("service_{idx} port {}", 5_000 + idx))
        .collect();
    let recall_refs: Vec<&str> = recall_queries.iter().map(String::as_str).collect();
    let start_recall: Instant = Instant::now();
    let recalled: Vec<Vec<MemoryRecallHit>> = memory.recall_text_batch(&recall_refs, BENCH_TOP_K);
    let recall_elapsed: Duration = start_recall.elapsed();
    let start_codec: Instant = Instant::now();
    let snapshot: Vec<u8> = memory.to_bytes().unwrap_or_default();
    let restored_len: usize = GroundedMemory::from_bytes(&snapshot)
        .map(|restored: GroundedMemory| restored.len())
        .unwrap_or(0);
    let codec_elapsed: Duration = start_codec.elapsed();
    println!(
        "[memory] entries={} observe={:?} ask_batch={} ({:?}) recall_batch={} ({:?}) codec={}B->{} ({:?})",
        memory.len(),
        obs_elapsed,
        black_box(verdicts.len()),
        ask_elapsed,
        black_box(recalled.len()),
        recall_elapsed,
        snapshot.len(),
        restored_len,
        codec_elapsed
    );
}

/// Benchmarks `AliasRouter` token-indexed query expansion and batch matching.
fn bench_alias_router() {
    let mut router: AliasRouter = AliasRouter::new();
    for idx in 0..BENCH_ALIAS_RULES {
        let trigger: String = format!("tok_{idx:03}");
        router.add_alias(&trigger, BENCH_ALIAS_EXPANSION);
        let id: String = format!("cmd.{idx:03}");
        let label: String = format!("Command {idx}");
        let keywords: String = format!("tok_{idx:03} action_{idx}");
        router.register(&id, &label, &keywords);
    }
    let queries: Vec<String> = (0..BENCH_QUERY_COUNT)
        .map(|idx: usize| format!("{BENCH_ALIAS_QUERY_PREFIX} tok_{idx:03}"))
        .collect();
    let query_refs: Vec<&str> = queries.iter().map(String::as_str).collect();
    let start_match: Instant = Instant::now();
    let mut total_hits: usize = 0;
    for _ in 0..BENCH_ITERS {
        let (rows, _): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
            router.match_batch(&query_refs, BENCH_TOP_K);
        total_hits = total_hits.saturating_add(black_box(rows.len()));
    }
    let match_elapsed: Duration = start_match.elapsed();
    println!(
        "[alias] rules={} items={} batch_rows={} ({:?})",
        router.alias_count(),
        router.len(),
        total_hits,
        match_elapsed
    );
}

/// Benchmarks `BitPlaneMatrix::query_overlaps_batch_swar` on a 64K-doc, 2048-plane corpus with 512 uncorrelated queries.
fn bench_ultra_large_uncorrelated_swar() {
    let mut rng: SeededRng = SeededRng::new(0xC0FF_EE42);
    let mut index: InvertedBitIndex = InvertedBitIndex::with_width(BENCH_SWAR_LARGE_WIDTH);
    let mut id: u32 = 0;
    while id < BENCH_SWAR_LARGE_DOCS {
        let Ok(sdr) =
            Sdr::random_block_code(BENCH_SWAR_LARGE_WIDTH, BENCH_SWAR_LARGE_ACTIVE, &mut rng)
        else {
            return;
        };
        index.insert(id, &sdr);
        id += 1;
    }
    let Ok(matrix) = BitPlaneMatrix::from_index(&index) else {
        return;
    };
    let mut queries: Vec<Sdr> = Vec::with_capacity(BENCH_SWAR_LARGE_QUERIES);
    for _ in 0..BENCH_SWAR_LARGE_QUERIES {
        let Ok(sdr) =
            Sdr::random_block_code(BENCH_SWAR_LARGE_WIDTH, BENCH_SWAR_LARGE_ACTIVE, &mut rng)
        else {
            return;
        };
        queries.push(sdr);
    }
    let q_refs: Vec<&Sdr> = queries.iter().collect();
    let start: Instant = Instant::now();
    let mut total_hits: usize = 0;
    for _ in 0..3usize {
        let rows: Vec<Vec<BitOverlap>> =
            matrix.query_overlaps_batch_swar(black_box(&q_refs), 5, Some(10));
        total_hits += black_box(rows.len());
    }
    let elapsed: Duration = start.elapsed();
    let qps: f64 = (3 * BENCH_SWAR_LARGE_QUERIES) as f64 / elapsed.as_secs_f64();
    println!(
        "[swar_64k_2048x512] total_rows={} elapsed={:?} throughput={:.1}q/s",
        total_hits, elapsed, qps
    );
    let mut clustered: Vec<Sdr> = Vec::with_capacity(BENCH_SWAR_LARGE_QUERIES);
    let mut centroids: Vec<Vec<u16>> = Vec::with_capacity(32);
    for _ in 0..32usize {
        let Ok(base) =
            Sdr::random_block_code(BENCH_SWAR_LARGE_WIDTH, BENCH_SWAR_LARGE_ACTIVE, &mut rng)
        else {
            return;
        };
        centroids.push(base.get_bits()[..24].to_vec());
    }
    for q_idx in 0..BENCH_SWAR_LARGE_QUERIES {
        let mut bits: Vec<u16> = centroids[q_idx & 31].clone();
        let mut extra: usize = 0;
        while extra < 8 {
            let candidate: u16 =
                ((rng.next_u64() as usize) % usize::from(BENCH_SWAR_LARGE_WIDTH)) as u16;
            if !bits.contains(&candidate) {
                bits.push(candidate);
                extra += 1;
            }
        }
        bits.sort_unstable();
        let Ok(sdr) = Sdr::from_bits(BENCH_SWAR_LARGE_WIDTH, bits) else {
            return;
        };
        clustered.push(sdr);
    }
    let c_refs: Vec<&Sdr> = clustered.iter().collect();
    let start_c: Instant = Instant::now();
    let mut c_hits: usize = 0;
    for _ in 0..3usize {
        let rows: Vec<Vec<BitOverlap>> =
            matrix.query_overlaps_batch_swar(black_box(&c_refs), 5, Some(10));
        c_hits += black_box(rows.len());
    }
    let c_elapsed: Duration = start_c.elapsed();
    let c_qps: f64 = (3 * BENCH_SWAR_LARGE_QUERIES) as f64 / c_elapsed.as_secs_f64();
    println!(
        "[swar_64k_2048x512_clustered] total_rows={} elapsed={:?} throughput={:.1}q/s",
        c_hits, c_elapsed, c_qps
    );
}
