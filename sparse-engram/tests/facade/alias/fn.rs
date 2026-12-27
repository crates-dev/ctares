use super::*;

fn alias_crc32_pair(first: &[u8], second: &[u8]) -> u32 {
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

fn frame_alias_envelope(payload: &[u8]) -> Vec<u8> {
    let mut header: [u8; 16] = [0; 16];
    header[..4].copy_from_slice(&ALIAS_SNAPSHOT_MAGIC);
    header[4..6].copy_from_slice(&FACADE_SNAPSHOT_VERSION.to_le_bytes());
    let len_u32: u32 = payload.len() as u32;
    header[8..12].copy_from_slice(&len_u32.to_le_bytes());
    let crc: u32 = alias_crc32_pair(&header[..12], payload);
    header[12..16].copy_from_slice(&crc.to_le_bytes());
    let mut out: Vec<u8> = Vec::with_capacity(16 + payload.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(payload);
    out
}

fn push_alias_varint(out: &mut Vec<u8>, mut value: u64) {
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

fn push_alias_str(out: &mut Vec<u8>, text: &str) {
    push_alias_varint(out, text.len() as u64);
    out.extend_from_slice(text.as_bytes());
}

#[test]
fn alias_router_expansion_matching_and_lifecycle() {
    let mut bad_cfg: TextSparseRouterConfig = TextSparseRouterConfig::new();
    let _: &mut TextSparseRouterConfig = bad_cfg.set_sdr(SdrConfig::new(0, 0, 0));
    assert!(AliasRouter::with_config(bad_cfg).is_err());
    let mut cfg_router: AliasRouter =
        AliasRouter::with_config(TextSparseRouterConfig::with_mode(ComputeMode::Cpu)).unwrap();
    cfg_router.add_alias("night", "dark theme");
    cfg_router.register("cmd.dark", "Dark Theme", "appearance");
    assert_eq!(cfg_router.match_query("night", 1)[0].get_id(), "cmd.dark");
    let (cfg_batch, cfg_backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        cfg_router.match_batch(&["night"], 1);
    assert_eq!(cfg_backend, ComputeBackend::CpuSingle);
    assert_eq!(cfg_batch[0][0].get_id(), "cmd.dark");
    let mut router: AliasRouter = AliasRouter::default();
    assert!(router.is_empty());
    assert_eq!(router.len(), 0);
    assert_eq!(router.alias_count(), 0);
    assert_eq!(router.expand_query("   "), "");
    assert_eq!(router.expand_query("plain text"), "plain text");
    router.add_alias("   ", "ignored");
    router.add_alias("ignored", "   ");
    router.add_alias("深色", "dark theme");
    assert_eq!(router.expand_query("切换 深色"), "切换 深色 dark theme");
    assert_eq!(router.expand_query("unrelated"), "unrelated");
    router.add_alias("dark", "深色");
    router.add_alias("dark_mode", "night palette");
    router.add_alias("dark mode", "night appearance");
    router.add_alias("dup", "dark theme");
    assert_eq!(router.alias_count(), 5);
    let expanded_zh: String = router.expand_query("切换 深色");
    assert!(expanded_zh.contains("dark theme"));
    let expanded_en: String = router.expand_query("dark");
    assert!(expanded_en.contains("深色"));
    let expanded_underscore: String = router.expand_query("use dark_mode");
    assert!(expanded_underscore.contains("night palette"));
    let expanded_subword: String = router.expand_query("aardvark");
    assert!(!expanded_subword.contains("深色"));
    let expanded_phrase: String = router.expand_query("enable dark mode");
    assert!(expanded_phrase.contains("night appearance"));
    let expanded_dedup: String = router.expand_query("深色 dup");
    assert_eq!(expanded_dedup.matches("dark theme").count(), 1);
    router.register("cmd.dark", "Dark Theme", "appearance toggle");
    router.register("cmd.light", "Light Theme", "bright daytime");
    assert!(!router.is_empty());
    assert_eq!(router.len(), 2);
    let hits: Vec<SparseSearchHit> = router.match_query("深色", 2);
    assert!(!hits.is_empty());
    assert_eq!(hits[0].get_id(), "cmd.dark");
    let (batch_hits, backend): (Vec<Vec<SparseSearchHit>>, ComputeBackend) =
        router.match_batch(&["深色", "bright daytime"], 2);
    assert_eq!(backend, ComputeBackend::CpuSingle);
    assert_eq!(batch_hits.len(), 2);
    assert_eq!(batch_hits[0][0].get_id(), "cmd.dark");
    assert_eq!(batch_hits[1][0].get_id(), "cmd.light");
    assert!(!router.remove_alias("   "));
    assert!(!router.remove_alias("nonexistent"));
    assert!(router.remove_alias("DUP"));
    assert_eq!(router.alias_count(), 4);
    assert!(!router.expand_query("dup").contains("dark theme"));
    assert!(router.expand_query("dark").contains("深色"));
    assert!(!router.remove("cmd.missing"));
    assert!(router.remove("cmd.light"));
    assert_eq!(router.len(), 1);
    let preset: AliasRouter =
        AliasRouter::with_aliases(&[("搜索", "search workspace"), ("记忆", "memory recall")]);
    assert!(preset.expand_query("搜索").contains("search workspace"));
    assert!(preset.expand_query("记忆").contains("memory recall"));
    let mut preset_mut: AliasRouter = preset.clone();
    preset_mut.register("cmd.search", "Search Workspace", "find files");
    let preset_hits: Vec<SparseSearchHit> = preset_mut.match_query("搜索", 1);
    assert_eq!(preset_hits[0].get_id(), "cmd.search");
    router.clear();
    assert!(router.is_empty());
    assert_eq!(router.len(), 0);
}

#[test]
fn alias_router_persistence_roundtrip_and_corruption_rejection() {
    let mut router: AliasRouter = AliasRouter::with_aliases(&[
        ("dark", "深色"),
        ("深色", "dark theme"),
        ("dark mode", "night appearance"),
    ]);
    router.register("cmd.dark", "Dark Theme", "appearance toggle");
    let bytes: Vec<u8> = router.to_bytes();
    assert!(bytes.starts_with(&ALIAS_SNAPSHOT_MAGIC));
    let restored: AliasRouter = AliasRouter::from_bytes(&bytes).unwrap();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored.alias_count(), 3);
    assert_eq!(restored.to_bytes(), bytes);
    assert_eq!(restored.match_query("深色", 1)[0].get_id(), "cmd.dark");
    assert!(restored.expand_query("dark").contains("深色"));
    assert!(
        restored
            .expand_query("dark mode")
            .contains("night appearance")
    );
    assert!(AliasRouter::from_bytes(&[]).is_err());
    assert!(AliasRouter::from_bytes(&bytes[..8]).is_err());
    let payload: &[u8] = &bytes[16..];
    for cut in 0..payload.len() {
        let cut_env: Vec<u8> = frame_alias_envelope(&payload[..cut]);
        assert!(AliasRouter::from_bytes(&cut_env).is_err());
    }
    let bad_inner: Vec<u8> = frame_alias_envelope(&[3, b'B', b'A', b'D']);
    assert!(AliasRouter::from_bytes(&bad_inner).is_err());
    let mut trailing_payload: Vec<u8> = payload.to_vec();
    trailing_payload.push(0xAA);
    let trailing_env: Vec<u8> = frame_alias_envelope(&trailing_payload);
    assert_eq!(
        AliasRouter::from_bytes(&trailing_env).err(),
        Some(EngramError::TrailingBytes(1))
    );
    let empty_router_bytes: Vec<u8> = TextSparseRouter::new().to_bytes();
    let mut empty_rule_payload: Vec<u8> = Vec::new();
    push_alias_varint(&mut empty_rule_payload, empty_router_bytes.len() as u64);
    empty_rule_payload.extend_from_slice(&empty_router_bytes);
    push_alias_varint(&mut empty_rule_payload, 1);
    push_alias_str(&mut empty_rule_payload, "   ");
    push_alias_str(&mut empty_rule_payload, "target");
    let empty_rule_env: Vec<u8> = frame_alias_envelope(&empty_rule_payload);
    assert!(matches!(
        AliasRouter::from_bytes(&empty_rule_env),
        Err(EngramError::CorruptData(_))
    ));
    let mut multi: AliasRouter = AliasRouter::new();
    multi.add_alias("k8s", "kubernetes");
    multi.add_alias("db", "database");
    multi.add_alias("api", "gateway");
    multi.add_alias("k8s db", "cluster-store");
    let dup_tok: String = multi.expand_query("k8s k8s");
    assert_eq!(dup_tok, "k8s k8s kubernetes");
    let two_tok: String = multi.expand_query("k8s db");
    assert!(two_tok.contains("kubernetes"));
    assert!(two_tok.contains("database"));
    assert!(two_tok.contains("cluster-store"));
    let three_tok: String = multi.expand_query("k8s db api");
    assert!(three_tok.contains("gateway"));
    let mut phrase_only: AliasRouter = AliasRouter::new();
    phrase_only.add_alias("alpha", "one");
    phrase_only.add_alias("alpha beta", "two");
    let phrase_hit: String = phrase_only.expand_query("alpha beta");
    assert!(phrase_hit.contains("one"));
    assert!(phrase_hit.contains("two"));
    let mut two_phrase: AliasRouter = AliasRouter::new();
    two_phrase.add_alias("foo bar", "p1");
    two_phrase.add_alias("baz qux", "p2");
    let both_phrase: String = two_phrase.expand_query("foo bar baz qux");
    assert!(both_phrase.contains("p1"));
    assert!(both_phrase.contains("p2"));
}

#[test]
fn alias_round76_long_ascii_query_fallback_coverage() {
    let mut router: AliasRouter = AliasRouter::new();
    router.add_alias("k8s", "kubernetes");
    router.register("doc.k8s", "kubernetes cluster rollout", "ops");
    let long_upper: String = format!("K8S {}", "A".repeat(270));
    let unicode_upper: String = "CAF\u{00c9} K8S".to_string();
    let queries: [&str; 2] = [long_upper.as_str(), unicode_upper.as_str()];
    let (hits, _): (Vec<Vec<SparseSearchHit>>, ComputeBackend) = router.match_batch(&queries, 2);
    assert_eq!(hits.len(), 2);
    assert!(!hits[0].is_empty());
}
