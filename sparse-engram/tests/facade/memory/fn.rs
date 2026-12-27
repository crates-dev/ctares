use super::*;

fn mem_crc32_pair(first: &[u8], second: &[u8]) -> u32 {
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

fn frame_mem_envelope(payload: &[u8]) -> Vec<u8> {
    let mut header: [u8; 16] = [0; 16];
    header[..4].copy_from_slice(&MEMORY_SNAPSHOT_MAGIC);
    header[4..6].copy_from_slice(&FACADE_SNAPSHOT_VERSION.to_le_bytes());
    let len_u32: u32 = payload.len() as u32;
    header[8..12].copy_from_slice(&len_u32.to_le_bytes());
    let crc: u32 = mem_crc32_pair(&header[..12], payload);
    header[12..16].copy_from_slice(&crc.to_le_bytes());
    let mut out: Vec<u8> = Vec::with_capacity(16 + payload.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(payload);
    out
}

#[test]
fn grounded_memory_dto_accessors_defaults_and_verdict_kinds() {
    assert_eq!(GroundedVerdictKind::default(), GroundedVerdictKind::Unknown);
    let kinds: BTreeSet<GroundedVerdictKind> = BTreeSet::from([
        GroundedVerdictKind::Grounded,
        GroundedVerdictKind::Uncertain,
        GroundedVerdictKind::Unknown,
        GroundedVerdictKind::Contradicted,
    ]);
    assert_eq!(kinds.len(), 4);
    let mut res: GroundedMemoryResult = GroundedMemoryResult::default();
    assert_eq!(res.get_verdict(), GroundedVerdictKind::Unknown);
    assert!(res.get_answer().is_empty());
    assert_eq!(res.get_confidence_bps(), 0);
    assert!(res.get_citations().is_empty());
    assert!(res.get_abstain_reason().is_empty());
    assert!(res.get_conflict_detail().is_empty());
    let _: &mut GroundedMemoryResult = res
        .set_verdict(GroundedVerdictKind::Grounded)
        .set_answer("paris".to_string())
        .set_confidence_bps(9_500)
        .set_citations(vec!["cite".to_string()])
        .set_abstain_reason("none".to_string())
        .set_conflict_detail("none".to_string());
    *res.get_mut_verdict() = GroundedVerdictKind::Uncertain;
    res.get_mut_answer().push('!');
    *res.get_mut_confidence_bps() = 4_000;
    res.get_mut_citations().push("cite2".to_string());
    res.get_mut_abstain_reason().push('!');
    res.get_mut_conflict_detail().push('!');
    assert_eq!(res.get_verdict(), GroundedVerdictKind::Uncertain);
    assert_eq!(res.get_citations().len(), 2);
    let mut recall: MemoryRecallHit = MemoryRecallHit::default();
    let _: &mut MemoryRecallHit = recall
        .set_episode_id(7)
        .set_text("hello".to_string())
        .set_score_bps(8_000)
        .set_tag("note".to_string());
    *recall.get_mut_episode_id() = 8;
    recall.get_mut_text().push_str(" world");
    *recall.get_mut_score_bps() = 8_500;
    recall.get_mut_tag().push('s');
    assert_eq!(recall.get_episode_id(), 8);
    assert_eq!(recall.get_text(), "hello world");
    assert_eq!(recall.get_score_bps(), 8_500);
    assert_eq!(recall.get_tag(), "notes");
    let mut rec: MemoryExchangeRecord = MemoryExchangeRecord::default();
    let _: &mut MemoryExchangeRecord = rec
        .set_subject("s".to_string())
        .set_relation("r".to_string())
        .set_object("o".to_string())
        .set_text("t".to_string())
        .set_tag("g".to_string());
    rec.get_mut_subject().push('1');
    rec.get_mut_relation().push('1');
    rec.get_mut_object().push('1');
    rec.get_mut_text().push('1');
    rec.get_mut_tag().push('1');
    assert_eq!(rec.get_subject(), "s1");
    assert_eq!(rec.get_relation(), "r1");
    assert_eq!(rec.get_object(), "o1");
    assert_eq!(rec.get_text(), "t1");
    assert_eq!(rec.get_tag(), "g1");
}

#[test]
fn grounded_memory_triple_extraction_conflict_detection_and_verdicts() {
    let mut mem: GroundedMemory = GroundedMemory::default();
    assert!(mem.is_empty());
    assert_eq!(mem.len(), 0);
    assert_eq!(mem.observe_entry("k", "cat", "   "), None);
    assert_eq!(mem.observe_fact(" ", "is", "val"), None);
    assert_eq!(mem.observe_fact("s", " ", "val"), None);
    assert_eq!(mem.observe_fact("s", "is", " "), None);
    assert_eq!(mem.check_claim_conflict("", "is", "v"), None);
    assert_eq!(mem.check_claim_conflict("s", "", "v"), None);
    assert_eq!(mem.check_claim_conflict("s", "is", ""), None);
    assert_eq!(mem.observe_entry("k1", "cfg", "port = 5432"), None);
    assert_eq!(mem.observe_entry("k2", "", "host：localhost"), None);
    assert_eq!(mem.observe_entry("", "", "region: us-west-2."), None);
    assert_eq!(mem.observe_entry("k3", "zh", "默认语言是Rust。"), None);
    assert_eq!(mem.observe_entry("k4", "zh", "核心引擎为稀疏印迹"), None);
    assert_eq!(
        mem.observe_entry("k5", "en", "Cache Mode IS writeback!"),
        None
    );
    assert_eq!(
        mem.observe_entry("k6", "url", "https://example.com/docs"),
        None
    );
    assert_eq!(mem.observe_entry("k7", "multi", "line one\nline two"), None);
    assert_eq!(
        mem.observe_entry("k8", "ign", "this is ignored pronoun"),
        None
    );
    assert_eq!(
        mem.observe_entry("k9", "words", "one two three four five is too many"),
        None
    );
    assert_eq!(mem.observe_entry("k10", "empty_rhs", "key = ..."), None);
    assert_eq!(
        mem.observe_entry(
            "k11",
            "long_lhs",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = value"
        ),
        None
    );
    assert_eq!(mem.observe_entry("k12", "utf8", "中a中文"), None);
    assert!(!mem.is_empty());
    assert!(mem.len() >= 6);
    let grounded: GroundedMemoryResult = mem.ask_grounded("port is ?");
    assert_eq!(grounded.get_verdict(), GroundedVerdictKind::Grounded);
    assert_eq!(grounded.get_answer(), "5432");
    assert!(grounded.get_confidence_bps() >= 5_000);
    assert!(!grounded.get_citations().is_empty());
    assert!(grounded.get_abstain_reason().is_empty());
    assert!(grounded.get_conflict_detail().is_empty());
    assert_eq!(mem.check_claim_conflict("port", "is", "5432"), None);
    let conflict_existing: Option<String> = mem.observe_entry("k1", "cfg", "port = 3306");
    assert!(conflict_existing.is_some());
    assert!(conflict_existing.unwrap_or_default().contains("5432"));
    let conflict_third: Option<String> = mem.check_claim_conflict("port", "is", "9999");
    assert!(conflict_third.is_some());
    let conflict_same_rival: Option<String> = mem.check_claim_conflict("port", "is", "5432");
    assert!(conflict_same_rival.is_some());
    let contradicted: GroundedMemoryResult = mem.ask_grounded("port is ?");
    assert_eq!(
        contradicted.get_verdict(),
        GroundedVerdictKind::Contradicted
    );
    assert!(!contradicted.get_conflict_detail().is_empty());
    assert!(!contradicted.get_abstain_reason().is_empty());
    let unknown_empty: GroundedMemoryResult = mem.ask_grounded("");
    assert_eq!(unknown_empty.get_verdict(), GroundedVerdictKind::Unknown);
    assert!(unknown_empty.get_conflict_detail().is_empty());
    let unknown_missing: GroundedMemoryResult = mem.ask_grounded("nonexistent_entity is ?");
    assert_eq!(unknown_missing.get_verdict(), GroundedVerdictKind::Unknown);
    assert_eq!(
        mem.observe_entry("k13", "neg", "feature_alpha enabled"),
        None
    );
    let neg_verdict: GroundedMemoryResult = mem.ask_grounded("feature_alpha is not enabled");
    assert_eq!(neg_verdict.get_verdict(), GroundedVerdictKind::Contradicted);
    assert_eq!(mem.observe_fact("cat", "is_a", "mammal"), None);
    assert_eq!(
        mem.observe_fact("mammal", "has_trait", "warm_blooded"),
        None
    );
    let uncertain: GroundedMemoryResult = mem.ask_grounded("cat has_trait ?");
    assert_eq!(uncertain.get_verdict(), GroundedVerdictKind::Uncertain);
    assert!(!uncertain.get_abstain_reason().is_empty());
    let mut partial_mem: GroundedMemory = GroundedMemory::new();
    let _: Option<String> = partial_mem.observe_entry(
        "p1",
        "docs",
        "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu",
    );
    let low_conf: GroundedMemoryResult = partial_mem.ask_grounded("alpha");
    assert!(matches!(
        low_conf.get_verdict(),
        GroundedVerdictKind::Grounded | GroundedVerdictKind::Uncertain
    ));
}

#[test]
fn grounded_memory_with_config_forget_update_category_and_batch() {
    let mut invalid_cfg: BrainConfig = BrainConfig::default();
    let _: &mut BrainConfig = invalid_cfg.set_sdr(SdrConfig::new(0, 0, 0));
    assert!(GroundedMemory::with_config(invalid_cfg).is_err());
    for mode in [
        ComputeMode::CpuSingle,
        ComputeMode::Cpu,
        ComputeMode::Auto,
        ComputeMode::Gpu,
    ] {
        let mut mode_cfg: BrainConfig = BrainConfig::compact();
        let _: &mut BrainConfig = mode_cfg.set_compute_mode(mode);
        let mut mode_mem: GroundedMemory = GroundedMemory::with_config(mode_cfg).unwrap();
        let _: Option<String> = mode_mem.observe_entry("k", "ops", "deploy blue green cluster");
        let mode_hits: Vec<Vec<MemoryRecallHit>> =
            mode_mem.recall_text_batch(&["deploy blue green"], 2);
        assert!(!mode_hits[0].is_empty());
        let _: usize = mode_mem.consolidate();
    }
    let mut mem: GroundedMemory = GroundedMemory::with_config(BrainConfig::compact()).unwrap();
    assert!(!mem.forget_entry("   "));
    assert!(!mem.forget_entry("missing_key"));
    assert!(!mem.forget_fact(" ", "is", "x"));
    assert!(!mem.forget_fact("missing", "is", "x"));
    assert_eq!(mem.update_entry("db", "infra", "   "), None);
    assert_eq!(mem.update_entry("", "notes", "unkeyed ops note"), None);
    assert_eq!(mem.observe_entry("db", "infra", "port = 5432"), None);
    assert_eq!(
        mem.observe_entry("deploy", "ops", "deploy blue green cluster"),
        None
    );
    assert_eq!(mem.observe_fact("france", "has_capital", "paris"), None);
    assert_eq!(mem.ask_grounded("port is ?").get_answer(), "5432");
    assert_eq!(mem.update_entry("db", "infra", "port = 3306"), None);
    assert_eq!(mem.ask_grounded("port is ?").get_answer(), "3306");
    let batch_asked: Vec<GroundedMemoryResult> =
        mem.ask_grounded_batch(&["port is ?", "france has_capital ?", "unknown is ?"]);
    assert_eq!(batch_asked.len(), 3);
    assert_eq!(batch_asked[0].get_verdict(), GroundedVerdictKind::Grounded);
    assert_eq!(batch_asked[0].get_answer(), "3306");
    assert_eq!(batch_asked[1].get_answer(), "paris");
    assert_eq!(batch_asked[2].get_verdict(), GroundedVerdictKind::Unknown);
    assert!(mem.recall_text_with_category("deploy", "ops", 0).is_empty());
    assert!(mem.recall_text_with_category("   ", "ops", 3).is_empty());
    let unfiltered: Vec<MemoryRecallHit> =
        mem.recall_text_with_category("deploy blue green", "   ", 3);
    assert!(!unfiltered.is_empty());
    let ops_only: Vec<MemoryRecallHit> =
        mem.recall_text_with_category("deploy blue green", "ops", 3);
    assert_eq!(ops_only.len(), 1);
    assert_eq!(ops_only[0].get_tag(), "ops");
    let wrong_cat: Vec<MemoryRecallHit> =
        mem.recall_text_with_category("deploy blue green", "infra", 3);
    assert!(wrong_cat.is_empty());
    assert!(mem.recall_text_batch(&[], 3).is_empty());
    assert_eq!(mem.recall_text_batch(&["deploy"], 0), vec![Vec::new()]);
    let batch_recalled: Vec<Vec<MemoryRecallHit>> =
        mem.recall_text_batch(&["deploy blue green", "   ", "port 3306"], 3);
    assert_eq!(batch_recalled.len(), 3);
    assert!(!batch_recalled[0].is_empty());
    assert_eq!(batch_recalled[0][0].get_tag(), "ops");
    assert!(batch_recalled[1].is_empty());
    assert!(!batch_recalled[2].is_empty());
    assert!(mem.forget_entry("db"));
    assert_eq!(
        mem.ask_grounded("port is ?").get_verdict(),
        GroundedVerdictKind::Unknown
    );
    assert!(mem.forget_entry("deploy blue green cluster"));
    assert!(!mem.forget_entry("deploy"));
    assert!(mem.forget_fact("france", "has_capital", "paris"));
    assert!(!mem.forget_fact("france", "has_capital", "paris"));
    assert_eq!(
        mem.ask_grounded("france has_capital ?").get_verdict(),
        GroundedVerdictKind::Unknown
    );
}

#[test]
fn grounded_memory_recall_consolidate_snapshot_and_exchange_roundtrip() {
    let mut mem: GroundedMemory = GroundedMemory::new();
    assert!(mem.recall_text("anything", 0).is_empty());
    assert!(mem.recall_text("   ", 5).is_empty());
    assert_eq!(
        mem.observe_entry("db", "infra", "postgres port is 5432"),
        None
    );
    assert_eq!(
        mem.observe_entry("note", "ops", "deploy blue green cluster"),
        None
    );
    assert_eq!(mem.observe_fact("france", "has_capital", "paris"), None);
    let hits: Vec<MemoryRecallHit> = mem.recall_text("deploy blue green", 3);
    assert!(!hits.is_empty());
    assert_eq!(hits[0].get_tag(), "ops");
    assert!(hits[0].get_score_bps() > 0);
    let tsv_in: &str = concat!(
        "symbol\tbeacon_sym\n",
        "labelled\talert_cls\tserver cpu overload\n",
        "scalar\tlatency_ms\t42000\n",
        "text\tstandalone imported text\n",
        "triple\tjapan\thas_capital\ttokyo\n"
    );
    assert_eq!(mem.import_exchange_str("   ", DataFormat::Tsv), 0);
    let imported: usize = mem.import_exchange_str(tsv_in, DataFormat::Tsv);
    assert_eq!(imported, 5);
    let sym_hits: Vec<MemoryRecallHit> = mem.recall_text("beacon_sym", 3);
    assert!(!sym_hits.is_empty());
    let exported_records: Vec<MemoryExchangeRecord> = mem.export_records();
    assert!(exported_records.iter().any(|rec: &MemoryExchangeRecord| {
        rec.get_subject() == "france" && rec.get_object() == "paris"
    }));
    assert!(exported_records.iter().any(|rec: &MemoryExchangeRecord| {
        rec.get_text() == "deploy blue green cluster" && rec.get_tag() == "ops"
    }));
    assert!(
        exported_records
            .iter()
            .any(|rec: &MemoryExchangeRecord| { rec.get_text() == "beacon_sym" })
    );
    let mut with_blank: Vec<MemoryExchangeRecord> = exported_records.clone();
    with_blank.push(MemoryExchangeRecord::default());
    let serialized_jsonl: Option<String> =
        GroundedMemory::serialize_export_records(&with_blank, DataFormat::Jsonl);
    assert!(serialized_jsonl.is_some());
    let serialized_tsv: Option<String> =
        GroundedMemory::serialize_export_records(&with_blank, DataFormat::Tsv);
    assert!(serialized_tsv.is_some());
    let direct_jsonl: Option<String> = mem.export_exchange_string(DataFormat::Jsonl);
    assert!(direct_jsonl.is_some());
    let direct_tsv: Option<String> = mem.export_exchange_string(DataFormat::Tsv);
    assert!(direct_tsv.is_some());
    let mut reimported: GroundedMemory = GroundedMemory::new();
    let reimported_count: usize =
        reimported.import_exchange_str(&direct_jsonl.unwrap_or_default(), DataFormat::Jsonl);
    assert!(reimported_count > 0);
    let reimported_verdict: GroundedMemoryResult = reimported.ask_grounded("france has_capital ?");
    assert_eq!(
        reimported_verdict.get_verdict(),
        GroundedVerdictKind::Grounded
    );
    assert_eq!(reimported_verdict.get_answer(), "paris");
    let _consolidated: usize = mem.consolidate();
    let mut rem_mem: GroundedMemory = GroundedMemory::new();
    for i in 0..3_usize {
        let sx: String = format!("sx_{i}");
        let sy: String = format!("sy_{i}");
        let sz: String = format!("sz_{i}");
        let _: Option<String> = rem_mem.observe_fact(&sx, "rel_a", &sy);
        let _: Option<String> = rem_mem.observe_fact(&sy, "rel_b", &sz);
        let _: Option<String> = rem_mem.observe_fact(&sx, "rel_c", &sz);
    }
    let _: Option<String> = rem_mem.observe_fact("hx_0", "rel_a", "hy_0");
    let _: Option<String> = rem_mem.observe_fact("hy_0", "rel_b", "hz_0");
    let _rem_consolidated: usize = rem_mem.consolidate();
    let rem_exported: Vec<MemoryExchangeRecord> = rem_mem.export_records();
    assert!(!rem_exported.iter().any(|rec: &MemoryExchangeRecord| {
        rec.get_subject() == "hx_0" && rec.get_relation() == "rel_c" && rec.get_object() == "hz_0"
    }));
    let hyp_verdict: GroundedMemoryResult = rem_mem.ask_grounded("hx_0 rel_c ?");
    assert_eq!(hyp_verdict.get_verdict(), GroundedVerdictKind::Uncertain);
    let bytes: Vec<u8> = mem.to_bytes().unwrap();
    assert!(bytes.starts_with(&MEMORY_SNAPSHOT_MAGIC));
    assert!(GroundedMemory::from_bytes(&[]).is_err());
    assert!(GroundedMemory::from_bytes(&[1, 2, 3, 4]).is_err());
    let mut restored: GroundedMemory = GroundedMemory::from_bytes(&bytes).unwrap();
    assert_eq!(restored.to_bytes().unwrap(), bytes);
    let restored_verdict: GroundedMemoryResult = restored.ask_grounded("japan has_capital ?");
    assert_eq!(
        restored_verdict.get_verdict(),
        GroundedVerdictKind::Grounded
    );
    assert_eq!(restored_verdict.get_answer(), "tokyo");
    let restored_ops: Vec<MemoryRecallHit> = restored.recall_text("deploy blue green", 3);
    assert_eq!(restored_ops[0].get_tag(), "ops");
    assert!(restored.forget_entry("note"));
    let mut tiny_mem: GroundedMemory = GroundedMemory::new();
    let _: Option<String> = tiny_mem.observe_entry("k1", "custom_cat", "alpha beta");
    let tiny_bytes: Vec<u8> = tiny_mem.to_bytes().unwrap();
    let tiny_payload: &[u8] = &tiny_bytes[16..];
    for cut in 0..tiny_payload.len() {
        let cut_env: Vec<u8> = frame_mem_envelope(&tiny_payload[..cut]);
        assert!(GroundedMemory::from_bytes(&cut_env).is_err());
    }
    let bad_inner_brain: Vec<u8> = frame_mem_envelope(&[4, b'B', b'A', b'D', b'!']);
    assert!(GroundedMemory::from_bytes(&bad_inner_brain).is_err());
    let mut trailing_payload: Vec<u8> = tiny_payload.to_vec();
    trailing_payload.push(0x99);
    let trailing_env: Vec<u8> = frame_mem_envelope(&trailing_payload);
    assert_eq!(
        GroundedMemory::from_bytes(&trailing_env).err(),
        Some(EngramError::TrailingBytes(1))
    );
    assert!(GroundedMemory::from_bytes(&tiny_bytes[..10]).is_err());
    mem.clear();
    assert!(mem.is_empty());
    assert_eq!(mem.len(), 0);
}

#[test]
fn grounded_memory_recall_category_batch_and_forget_category() {
    let mut mem: GroundedMemory = GroundedMemory::with_config(BrainConfig::compact()).unwrap();
    assert!(
        mem.recall_text_with_category_batch(&[], "ops", 3)
            .is_empty()
    );
    assert_eq!(
        mem.recall_text_with_category_batch(&["deploy"], "ops", 0),
        vec![Vec::new()]
    );
    assert_eq!(mem.forget_category("   "), 0);
    assert_eq!(mem.forget_category("missing"), 0);
    assert_eq!(
        mem.observe_entry("k1", "ops", "deploy blue green cluster"),
        None
    );
    assert_eq!(
        mem.observe_entry("k2", "ops", "rollback canary release"),
        None
    );
    assert_eq!(mem.observe_entry("k3", "infra", "port = 5432"), None);
    let unfiltered: Vec<Vec<MemoryRecallHit>> =
        mem.recall_text_with_category_batch(&["deploy blue green", "   "], "  ", 2);
    assert_eq!(unfiltered.len(), 2);
    assert!(!unfiltered[0].is_empty());
    assert!(unfiltered[1].is_empty());
    let ops_batch: Vec<Vec<MemoryRecallHit>> =
        mem.recall_text_with_category_batch(&["deploy blue green", "port 5432", "   "], "ops", 2);
    assert_eq!(ops_batch.len(), 3);
    assert_eq!(ops_batch[0].len(), 1);
    assert_eq!(ops_batch[0][0].get_tag(), "ops");
    assert!(
        ops_batch[1]
            .iter()
            .all(|hit: &MemoryRecallHit| hit.get_tag() == "ops")
    );
    assert!(ops_batch[2].is_empty());
    let forgotten: usize = mem.forget_category("ops");
    assert_eq!(forgotten, 2);
    assert!(
        mem.recall_text_with_category("deploy blue green", "ops", 3)
            .is_empty()
    );
    assert_eq!(mem.ask_grounded("port is ?").get_answer(), "5432");
    assert_eq!(mem.forget_category("ops"), 0);
    assert!(mem.forget_category("infra") >= 1);
}

#[test]
fn memory_round76_normalize_symbol_cow_and_unicode_negation_coverage() {
    let mut mem: GroundedMemory = GroundedMemory::new();
    let _: Option<String> = mem.observe_entry("k1", "ops", "alpha beta port = 5432");
    let _: Option<String> = mem.observe_entry("k2", "ops", "  srv-1  v1.2  host = node-a");
    let _: Option<String> = mem.observe_entry("k3", "ops", "caf\u{00e9} 'not' ok");
    let _: Option<String> = mem.observe_entry("k4", "ops", "caf\u{00e9} x_y active");
    let _: Option<String> = mem.observe_entry("k5", "ops", "caf\u{00e9} 'not'");
    let _: Option<String> = mem.observe_entry("k6", "ops", "caf\u{00e9} '''");
    let _: Option<String> = mem.check_claim_conflict("alpha  beta", "is", "9999");
    let _: Option<String> = mem.check_claim_conflict("alpha\tbeta", "is", "8888");
    let _: Option<String> = mem.check_claim_conflict("Alpha", "is", "7777");
    let _: Option<String> = mem.check_claim_conflict("caf\u{00e9}", "is", "6666");
    let _: String = mem
        .ask_grounded("  srv-1  v1.2  host?")
        .get_answer()
        .to_owned();
    let _: String = mem
        .ask_grounded("caf\u{00e9} 'not' ok")
        .get_answer()
        .to_owned();
    let _: String = mem.ask_grounded("caf\u{00e9} x_y").get_answer().to_owned();
    let _: String = mem
        .ask_grounded("caf\u{00e9} 'not'")
        .get_answer()
        .to_owned();
}

#[test]
fn memory_round83_rebuild_metadata_existing_symbol_and_labelled_coverage() {
    let mut mem: GroundedMemory = GroundedMemory::new();
    let tsv_in: &str = "symbol\tsym_r83\nlabelled\tlbl_r83\tlabelled body r83\n";
    let imported: usize = mem.import_exchange_str(tsv_in, DataFormat::Tsv);
    assert_eq!(imported, 2);
    let bytes: Vec<u8> = mem.to_bytes().unwrap();
    let restored: GroundedMemory = GroundedMemory::from_bytes(&bytes).unwrap();
    assert!(!restored.recall_text("sym_r83", 3).is_empty());
    assert!(!restored.recall_text("labelled body r83", 3).is_empty());
}
