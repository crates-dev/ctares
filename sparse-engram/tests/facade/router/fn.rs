use super::*;

struct MockRouterAccelerator;

impl SdrAccelerator for MockRouterAccelerator {
    fn is_available(&self) -> bool {
        true
    }

    fn is_resident(&self, _index: &InvertedBitIndex) -> bool {
        true
    }

    fn query_batch(
        &self,
        index: &InvertedBitIndex,
        queries: &[&Sdr],
        min_overlap: usize,
    ) -> Option<Vec<Vec<BitOverlap>>> {
        let rows: Vec<Vec<BitOverlap>> = queries
            .iter()
            .map(|query: &&Sdr| index.query_overlaps_min(query, min_overlap as u32))
            .collect();
        Some(rows)
    }
}

fn test_crc32_pair(first: &[u8], second: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in first.iter().chain(second.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8_u8 {
            let mask: u32 = 0_u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn frame_test_envelope(magic: [u8; 4], version: u16, flags: u16, payload: &[u8]) -> Vec<u8> {
    let mut header: [u8; 16] = [0; 16];
    header[..4].copy_from_slice(&magic);
    header[4..6].copy_from_slice(&version.to_le_bytes());
    header[6..8].copy_from_slice(&flags.to_le_bytes());
    let len_u32: u32 = payload.len() as u32;
    header[8..12].copy_from_slice(&len_u32.to_le_bytes());
    let crc: u32 = test_crc32_pair(&header[..12], payload);
    header[12..16].copy_from_slice(&crc.to_le_bytes());
    let mut out: Vec<u8> = Vec::with_capacity(16 + payload.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(payload);
    out
}

fn push_test_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let mut byte: u8 = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
            out.push(byte);
        } else {
            out.push(byte);
            break;
        }
    }
}

fn push_test_str(out: &mut Vec<u8>, text: &str) {
    push_test_varint(out, text.len() as u64);
    out.extend_from_slice(text.as_bytes());
}

fn encode_test_router_header(out: &mut Vec<u8>, width: u16, active: u16, block: u16) {
    push_test_varint(out, u64::from(width));
    push_test_varint(out, u64::from(active));
    push_test_varint(out, u64::from(block));
    out.extend_from_slice(&42_u64.to_le_bytes());
    out.push(1);
    out.push(1);
    out.push(3);
    out.push(1);
    push_test_varint(out, 2_000);
}

#[test]
fn sdr_config_compact_matches_brain_config_compact() {
    let compact: SdrConfig = SdrConfig::compact();
    let brain_compact: BrainConfig = BrainConfig::compact();
    assert_eq!(compact, *brain_compact.get_sdr());
    assert_eq!(compact.get_width(), 1024);
    assert_eq!(compact.get_target_active(), 32);
    assert_eq!(compact.get_block_size(), 32);
}

#[test]
fn sparse_search_hit_accessors_ordering_and_defaults() {
    let default_hit: SparseSearchHit = SparseSearchHit::default();
    assert!(default_hit.get_id().is_empty());
    assert_eq!(default_hit.get_overlap(), 0);
    assert_eq!(default_hit.get_score_bps(), 0);
    let mut hit: SparseSearchHit = SparseSearchHit::new("doc.alpha".to_string(), 16, 5_000);
    assert_eq!(hit.get_id(), "doc.alpha");
    assert_eq!(hit.get_overlap(), 16);
    assert_eq!(hit.get_score_bps(), 5_000);
    let _: &mut SparseSearchHit = hit
        .set_id("doc.beta".to_string())
        .set_overlap(24)
        .set_score_bps(7_500);
    hit.get_mut_id().push_str(".v2");
    *hit.get_mut_overlap() = 28;
    *hit.get_mut_score_bps() = 8_750;
    assert_eq!(hit.get_id(), "doc.beta.v2");
    assert_eq!(hit.get_overlap(), 28);
    assert_eq!(hit.get_score_bps(), 8_750);
    let set: BTreeSet<SparseSearchHit> = BTreeSet::from([default_hit, hit.clone()]);
    assert_eq!(set.len(), 2);
}

#[test]
fn text_sparse_router_upsert_update_remove_clear_and_query_boundaries() {
    let mut router: TextSparseRouter = TextSparseRouter::default();
    assert!(router.is_empty());
    assert_eq!(router.len(), 0);
    assert!(!router.contains("doc.rust"));
    assert!(router.query("rust memory", 1, 0).is_empty());
    assert!(router.query("rust memory", 1, 5).is_empty());
    router.upsert("   ", "ignored blank identifier");
    assert!(router.is_empty());
    router.upsert("doc.rust", "rust deterministic sparse engram memory");
    router.upsert("doc.gpu", "vulkan metal webgpu compute shader");
    router.upsert("doc.cjk", "深色主题 界面设置 夜间模式");
    assert!(!router.is_empty());
    assert_eq!(router.len(), 3);
    assert!(router.contains("doc.rust"));
    assert!(router.query("   ", 1, 5).is_empty());
    assert!(router.query("!!!", 1, 5).is_empty());
    let hits: Vec<SparseSearchHit> = router.query("deterministic sparse engram", 0, 1);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].get_id(), "doc.rust");
    assert!(hits[0].get_overlap() > 0);
    assert!(hits[0].get_score_bps() > 0);
    assert!(hits[0].get_score_bps() <= 10_000);
    let cjk_hits: Vec<SparseSearchHit> = router.query("深色主题", 1, 3);
    assert!(!cjk_hits.is_empty());
    assert_eq!(cjk_hits[0].get_id(), "doc.cjk");
    router.upsert("doc.rust", "quantum photonics optical lattice");
    assert_eq!(router.len(), 3);
    let updated_hits: Vec<SparseSearchHit> = router.query("quantum photonics", 1, 2);
    assert_eq!(updated_hits[0].get_id(), "doc.rust");
    assert!(!router.remove("doc.missing"));
    assert!(router.remove("doc.rust"));
    assert_eq!(router.len(), 2);
    let cloned: TextSparseRouter = router.clone();
    assert_eq!(cloned.len(), 2);
    router.clear();
    assert!(router.is_empty());
    assert_eq!(router.len(), 0);
    assert_eq!(router.slot_capacity(), 0);
    assert_eq!(router.free_slot_count(), 0);
}

#[test]
fn text_sparse_router_config_recycling_compaction_tags_and_batch_ops() {
    let default_cfg: TextSparseRouterConfig = TextSparseRouterConfig::new();
    assert_eq!(default_cfg, TextSparseRouterConfig::default());
    assert_eq!(default_cfg.get_sdr(), SdrConfig::compact());
    assert_eq!(default_cfg.get_encoder(), EncoderConfig::default());
    assert_eq!(default_cfg.get_dispatch_policy(), DispatchPolicy::new());
    let cpu_cfg: TextSparseRouterConfig = TextSparseRouterConfig::with_mode(ComputeMode::Cpu);
    assert_eq!(
        cpu_cfg.get_dispatch_policy().get_compute_mode(),
        ComputeMode::Cpu
    );
    let mut invalid_cfg: TextSparseRouterConfig = TextSparseRouterConfig::new();
    let _: &mut TextSparseRouterConfig = invalid_cfg.set_sdr(SdrConfig::new(0, 0, 0));
    assert!(TextSparseRouter::with_config(invalid_cfg).is_err());
    let custom_sdr: SdrConfig = SdrConfig::default();
    let mut custom_enc: EncoderConfig = EncoderConfig::default();
    let _: &mut EncoderConfig = custom_enc.set_seed(9_999);
    let mut custom_cfg: TextSparseRouterConfig =
        TextSparseRouterConfig::with_mode(ComputeMode::CpuSingle);
    let _: &mut TextSparseRouterConfig = custom_cfg.set_sdr(custom_sdr).set_encoder(custom_enc);
    let mut router: TextSparseRouter = TextSparseRouter::with_config(custom_cfg).unwrap();
    assert_eq!(router.get_sdr_config(), custom_sdr);
    assert_eq!(router.get_encoder_config(), custom_enc);
    assert_eq!(
        router.get_dispatch_policy().get_compute_mode(),
        ComputeMode::CpuSingle
    );
    assert_eq!(router.compact(), 0);
    assert!(router.query_with_tags("rust", &["infra"], 1, 2).is_empty());
    router.upsert_batch(&[
        ("   ", "blank id skipped"),
        ("doc.a", "rust distributed sparse memory engine"),
        ("doc.b", "rust distributed sparse memory cluster"),
        ("doc.c", "rust distributed sparse memory storage"),
    ]);
    assert_eq!(router.len(), 3);
    assert_eq!(router.slot_capacity(), 3);
    assert_eq!(router.free_slot_count(), 0);
    assert!(!router.set_tags("doc.missing", &["infra"]));
    assert!(router.get_tags("doc.missing").is_empty());
    assert!(router.get_tags("doc.a").is_empty());
    assert!(router.set_tags("doc.a", &[" ", "infra", "prod"]));
    assert_eq!(
        router.get_tags("doc.a"),
        vec!["infra".to_string(), "prod".to_string()]
    );
    router.upsert_with_tags(
        "doc.d",
        "rust distributed sparse memory cache",
        &["infra", "prod"],
    );
    assert!(router.set_tags("doc.b", &["infra"]));
    let empty_tag_hits: Vec<SparseSearchHit> =
        router.query_with_tags("rust distributed sparse", &["  "], 1, 2);
    assert_eq!(empty_tag_hits.len(), 2);
    assert!(router.query_with_tags("rust", &["infra"], 1, 0).is_empty());
    assert!(router.query_with_tags("   ", &["infra"], 1, 2).is_empty());
    assert!(router.query_with_tags("!!!", &["infra"], 1, 2).is_empty());
    let prod_one: Vec<SparseSearchHit> =
        router.query_with_tags("rust distributed sparse", &["infra", "prod"], 1, 1);
    assert_eq!(prod_one.len(), 1);
    assert!(prod_one[0].get_id() == "doc.a" || prod_one[0].get_id() == "doc.d");
    let prod_all: Vec<SparseSearchHit> =
        router.query_with_tags("rust distributed sparse", &["infra", "prod"], 1, 10);
    assert_eq!(prod_all.len(), 2);
    let filtered_hits: Vec<SparseSearchHit> =
        router.query_filtered("rust distributed sparse", 1, 5, |id: &str| {
            id.ends_with(".c")
        });
    assert_eq!(filtered_hits.len(), 1);
    assert_eq!(filtered_hits[0].get_id(), "doc.c");
    assert!(router.set_tags("doc.b", &["  "]));
    assert!(router.get_tags("doc.b").is_empty());
    assert!(router.remove("doc.b"));
    assert_eq!(router.free_slot_count(), 1);
    assert_eq!(router.slot_capacity(), 4);
    router.upsert("doc.recycled", "quantum tensor network simulation");
    assert_eq!(router.free_slot_count(), 0);
    assert_eq!(router.slot_capacity(), 4);
    assert_eq!(router.remove_batch(&["doc.missing"]), 0);
    let removed_count: usize = router.remove_batch(&["doc.recycled", "doc.missing", "doc.d"]);
    assert_eq!(removed_count, 2);
    assert_eq!(router.len(), 2);
    assert_eq!(router.free_slot_count(), 2);
    let reclaimed: usize = router.compact();
    assert_eq!(reclaimed, 2);
    assert_eq!(router.len(), 2);
    assert_eq!(router.slot_capacity(), 2);
    assert_eq!(router.free_slot_count(), 0);
    assert_eq!(
        router.get_tags("doc.a"),
        vec!["infra".to_string(), "prod".to_string()]
    );
    assert!(router.get_tags("doc.c").is_empty());
    let after_compact: Vec<SparseSearchHit> =
        router.query_with_tags("rust distributed sparse", &["prod"], 1, 5);
    assert_eq!(after_compact.len(), 1);
    assert_eq!(after_compact[0].get_id(), "doc.a");
}

#[test]
fn text_sparse_router_persistence_roundtrip_and_corruption_rejection() {
    let mut router: TextSparseRouter = TextSparseRouter::new();
    router.upsert_with_tags("doc.z", "rust sparse engram persistence", &["core", "v1"]);
    router.upsert("doc.a", "vulkan metal gpu shader");
    router.upsert("doc.hole", "temporary entry to vacate a slot");
    assert!(router.remove("doc.hole"));
    let bytes: Vec<u8> = router.to_bytes();
    assert!(bytes.starts_with(&ROUTER_SNAPSHOT_MAGIC));
    let restored: TextSparseRouter = TextSparseRouter::from_bytes(&bytes).unwrap();
    assert_eq!(restored.len(), 2);
    assert_eq!(restored.to_bytes(), bytes);
    assert_eq!(
        restored.get_tags("doc.z"),
        vec!["core".to_string(), "v1".to_string()]
    );
    assert!(restored.get_tags("doc.a").is_empty());
    let hits: Vec<SparseSearchHit> = restored.query("sparse engram persistence", 1, 2);
    assert_eq!(hits[0].get_id(), "doc.z");
    assert_eq!(
        TextSparseRouter::from_bytes(&[1, 2, 3]).err(),
        Some(EngramError::UnexpectedEof)
    );
    let bad_magic: Vec<u8> = frame_test_envelope(*b"XXXX", FACADE_SNAPSHOT_VERSION, 0, &[]);
    assert_eq!(
        TextSparseRouter::from_bytes(&bad_magic).err(),
        Some(EngramError::InvalidMagic)
    );
    let bad_ver: Vec<u8> = frame_test_envelope(ROUTER_SNAPSHOT_MAGIC, 9, 0, &[]);
    assert_eq!(
        TextSparseRouter::from_bytes(&bad_ver).err(),
        Some(EngramError::UnsupportedVersion(9))
    );
    let bad_flags: Vec<u8> =
        frame_test_envelope(ROUTER_SNAPSHOT_MAGIC, FACADE_SNAPSHOT_VERSION, 1, &[]);
    assert_eq!(
        TextSparseRouter::from_bytes(&bad_flags).err(),
        Some(EngramError::UnsupportedFlags(1))
    );
    let mut huge_len: [u8; 16] = [0; 16];
    huge_len[..4].copy_from_slice(&ROUTER_SNAPSHOT_MAGIC);
    huge_len[4..6].copy_from_slice(&FACADE_SNAPSHOT_VERSION.to_le_bytes());
    huge_len[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        TextSparseRouter::from_bytes(&huge_len),
        Err(EngramError::PayloadTooLarge(_))
    ));
    assert_eq!(
        TextSparseRouter::from_bytes(&bytes[..bytes.len() - 1]).err(),
        Some(EngramError::UnexpectedEof)
    );
    let mut trailing: Vec<u8> = bytes.clone();
    trailing.push(0);
    assert_eq!(
        TextSparseRouter::from_bytes(&trailing).err(),
        Some(EngramError::TrailingBytes(1))
    );
    let mut bad_crc: Vec<u8> = bytes.clone();
    let last_idx: usize = bad_crc.len() - 1;
    bad_crc[last_idx] ^= 0xFF;
    assert!(matches!(
        TextSparseRouter::from_bytes(&bad_crc),
        Err(EngramError::ChecksumMismatch { .. })
    ));
    let payload: &[u8] = &bytes[16..];
    for cut in 0..payload.len() {
        let truncated: Vec<u8> = frame_test_envelope(
            ROUTER_SNAPSHOT_MAGIC,
            FACADE_SNAPSHOT_VERSION,
            0,
            &payload[..cut],
        );
        assert!(TextSparseRouter::from_bytes(&truncated).is_err());
    }
    let mut extra_payload: Vec<u8> = payload.to_vec();
    extra_payload.push(0x42);
    let with_extra: Vec<u8> = frame_test_envelope(
        ROUTER_SNAPSHOT_MAGIC,
        FACADE_SNAPSHOT_VERSION,
        0,
        &extra_payload,
    );
    assert_eq!(
        TextSparseRouter::from_bytes(&with_extra).err(),
        Some(EngramError::TrailingBytes(1))
    );
    let mut bad_cfg_payload: Vec<u8> = Vec::new();
    encode_test_router_header(&mut bad_cfg_payload, 0, 0, 0);
    let bad_cfg_env: Vec<u8> = frame_test_envelope(
        ROUTER_SNAPSHOT_MAGIC,
        FACADE_SNAPSHOT_VERSION,
        0,
        &bad_cfg_payload,
    );
    assert!(matches!(
        TextSparseRouter::from_bytes(&bad_cfg_env),
        Err(EngramError::InvalidConfig(_))
    ));
    let mut empty_id_payload: Vec<u8> = Vec::new();
    encode_test_router_header(&mut empty_id_payload, 1024, 32, 32);
    push_test_varint(&mut empty_id_payload, 1);
    push_test_str(&mut empty_id_payload, "   ");
    let empty_id_env: Vec<u8> = frame_test_envelope(
        ROUTER_SNAPSHOT_MAGIC,
        FACADE_SNAPSHOT_VERSION,
        0,
        &empty_id_payload,
    );
    assert!(matches!(
        TextSparseRouter::from_bytes(&empty_id_env),
        Err(EngramError::CorruptData(_))
    ));
    let mut dup_id_payload: Vec<u8> = Vec::new();
    encode_test_router_header(&mut dup_id_payload, 1024, 32, 32);
    push_test_varint(&mut dup_id_payload, 2);
    push_test_str(&mut dup_id_payload, "dup");
    push_test_varint(&mut dup_id_payload, 1);
    push_test_varint(&mut dup_id_payload, 5);
    push_test_varint(&mut dup_id_payload, 1);
    push_test_str(&mut dup_id_payload, "   ");
    push_test_str(&mut dup_id_payload, "dup");
    let dup_id_env: Vec<u8> = frame_test_envelope(
        ROUTER_SNAPSHOT_MAGIC,
        FACADE_SNAPSHOT_VERSION,
        0,
        &dup_id_payload,
    );
    assert!(matches!(
        TextSparseRouter::from_bytes(&dup_id_env),
        Err(EngramError::CorruptData(_))
    ));
}

#[test]
fn text_sparse_router_batch_and_accelerator_dispatch() {
    let mut router: TextSparseRouter = TextSparseRouter::new();
    let (empty_rows, empty_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&[], 1, 3);
    assert!(empty_rows.is_empty());
    assert_eq!(empty_backend, ComputeBackend::CpuSingle);
    let (zero_k_rows, zero_k_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&["rust"], 1, 0);
    assert_eq!(zero_k_rows, vec![Vec::new()]);
    assert_eq!(zero_k_backend, ComputeBackend::CpuSingle);
    let (empty_idx_rows, empty_idx_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&["rust"], 1, 3);
    assert_eq!(empty_idx_rows, vec![Vec::new()]);
    assert_eq!(empty_idx_backend, ComputeBackend::CpuSingle);
    router.upsert("d1", "rust sparse engram retrieval");
    router.upsert("d2", "vulkan metal gpu compute");
    let (rows_cpu, backend_cpu): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.query_batch(&["rust sparse engram", "!!!", "vulkan metal gpu"], 2, 2);
    assert_eq!(backend_cpu, ComputeBackend::CpuSingle);
    assert_eq!(rows_cpu.len(), 3);
    assert_eq!(rows_cpu[0][0].get_id(), "d1");
    assert!(rows_cpu[1].is_empty());
    assert_eq!(rows_cpu[2][0].get_id(), "d2");
    let mut policy: DispatchPolicy = *router.get_dispatch_policy();
    let _: &mut DispatchPolicy = policy
        .set_batch_gpu_resident_work(1)
        .set_batch_gpu_cold_min_queries(1)
        .set_batch_gpu_min_overlap(1);
    let _: &mut TextSparseRouter = router.set_dispatch_policy(policy);
    let _: &mut DispatchPolicy = router.get_mut_dispatch_policy();
    let acc: MockRouterAccelerator = MockRouterAccelerator;
    let (rows_gpu, backend_gpu): (Vec<Vec<SparseSearchHit>>, ComputeBackend) = router
        .query_batch_with_accelerator(
            &["rust sparse engram", "!!!", "vulkan metal gpu"],
            2,
            2,
            Some(&acc),
        );
    assert_eq!(backend_gpu, ComputeBackend::Gpu);
    assert_eq!(rows_gpu, rows_cpu);
    for mode in [
        ComputeMode::CpuSingle,
        ComputeMode::Cpu,
        ComputeMode::Auto,
        ComputeMode::Gpu,
    ] {
        let mut mode_router: TextSparseRouter =
            TextSparseRouter::with_config(TextSparseRouterConfig::with_mode(mode)).unwrap();
        mode_router.upsert("d1", "rust sparse engram retrieval");
        mode_router.upsert("d2", "vulkan metal gpu compute");
        let (mode_rows, mode_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
            mode_router.query_batch(&["rust sparse engram", "!!!", "vulkan metal gpu"], 2, 2);
        assert_eq!(mode_rows, rows_cpu);
        if matches!(mode, ComputeMode::CpuSingle | ComputeMode::Cpu) {
            assert_eq!(mode_backend, ComputeBackend::CpuSingle);
        } else {
            assert!(matches!(
                mode_backend,
                ComputeBackend::CpuSingle | ComputeBackend::CpuMulti | ComputeBackend::Gpu
            ));
        }
    }
}

#[test]
fn text_sparse_router_swar_prewarm_list_tags_and_batch_with_tags() {
    let mut router: TextSparseRouter = TextSparseRouter::new();
    assert!(!router.prewarm_swar_cache());
    assert!(router.list_tags().is_empty());
    assert!(
        router
            .query_batch_with_tags(&[], &["infra"], 1, 3)
            .is_empty()
    );
    assert_eq!(
        router.query_batch_with_tags(&["rust"], &["infra"], 1, 0),
        vec![Vec::new()]
    );
    assert_eq!(
        router.query_batch_with_tags(&["rust"], &["infra"], 1, 3),
        vec![Vec::new()]
    );
    router.upsert_with_tags("d1", "rust sparse engram retrieval", &["prod", "core"]);
    router.upsert_with_tags("d2", "rust sparse engram storage", &["staging", "core"]);
    router.upsert_with_tags("d3", "vulkan metal gpu shader", &["prod", "gpu"]);
    assert!(router.prewarm_swar_cache());
    assert!(router.prewarm_swar_cache());
    router.upsert_with_tags("d4", "network latency router", &["prod"]);
    assert!(router.prewarm_swar_cache());
    let mut other_router: TextSparseRouter = TextSparseRouter::new();
    other_router.upsert("o1", "rust sparse engram");
    assert!(other_router.prewarm_swar_cache());
    assert!(router.remove("d4"));
    assert_eq!(
        router.list_tags(),
        vec![
            "core".to_string(),
            "gpu".to_string(),
            "prod".to_string(),
            "staging".to_string(),
        ]
    );
    assert!(
        router
            .query_with_tags("rust sparse engram", &["missing_tag"], 1, 3)
            .is_empty()
    );
    let missing_batch: Vec<Vec<SparseSearchHit>> =
        router.query_batch_with_tags(&["rust sparse engram", "gpu"], &["missing_tag"], 1, 3);
    assert_eq!(missing_batch, vec![Vec::new(), Vec::new()]);
    let unfiltered_batch: Vec<Vec<SparseSearchHit>> =
        router.query_batch_with_tags(&["rust sparse engram", "   "], &["  "], 1, 2);
    assert_eq!(unfiltered_batch.len(), 2);
    assert!(!unfiltered_batch[0].is_empty());
    assert!(unfiltered_batch[1].is_empty());
    let filtered_batch: Vec<Vec<SparseSearchHit>> = router.query_batch_with_tags(
        &["rust sparse engram", "!!!", "vulkan metal gpu"],
        &["prod"],
        4,
        5,
    );
    assert_eq!(filtered_batch.len(), 3);
    assert_eq!(filtered_batch[0].len(), 1);
    assert_eq!(filtered_batch[0][0].get_id(), "d1");
    assert!(filtered_batch[1].is_empty());
    assert_eq!(filtered_batch[2].len(), 1);
    assert_eq!(filtered_batch[2][0].get_id(), "d3");
    let multi_tag_batch: Vec<Vec<SparseSearchHit>> =
        router.query_batch_with_tags(&["rust sparse engram"], &["prod", "core"], 1, 1);
    assert_eq!(multi_tag_batch[0].len(), 1);
    assert_eq!(multi_tag_batch[0][0].get_id(), "d1");
    assert!(router.set_tags("d2", &["prod"]));
    assert_eq!(
        router.list_tags(),
        vec!["core".to_string(), "gpu".to_string(), "prod".to_string()]
    );
    assert!(router.remove("d3"));
    assert_eq!(
        router.list_tags(),
        vec!["core".to_string(), "prod".to_string()]
    );
    let restored: TextSparseRouter = TextSparseRouter::from_bytes(&router.to_bytes()).unwrap();
    assert_eq!(
        restored.list_tags(),
        vec!["core".to_string(), "prod".to_string()]
    );
    assert_eq!(
        restored.query_batch_with_tags(&["rust sparse"], &["prod", "core"], 1, 5)[0][0].get_id(),
        "d1"
    );
}

#[test]
fn test_round78_router_from_bytes_padded_id_and_tag_coverage() {
    let mut payload: Vec<u8> = Vec::new();
    encode_test_router_header(&mut payload, 1024, 32, 32);
    push_test_varint(&mut payload, 1);
    push_test_str(&mut payload, " padded.doc ");
    push_test_varint(&mut payload, 2);
    push_test_varint(&mut payload, 1);
    push_test_varint(&mut payload, 2);
    push_test_varint(&mut payload, 2);
    push_test_str(&mut payload, " padded.tag ");
    push_test_str(&mut payload, "   ");
    let framed: Vec<u8> = frame_test_envelope(*b"SERT", 1, 0, &payload);
    let restored: TextSparseRouter = TextSparseRouter::from_bytes(&framed).unwrap();
    assert!(restored.contains("padded.doc"));
    assert_eq!(
        restored.get_tags("padded.doc"),
        vec!["padded.tag".to_string()]
    );
}
