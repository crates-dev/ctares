use super::*;

#[test]
fn encoder_normalizes_and_tokenizes_ascii_and_unicode() {
    assert_eq!(SdrEncoder::normalize_token("Hello_42!"), "hello_42");
    assert_eq!(
        SdrEncoder::tokenize("  Hello, World_2!  "),
        vec!["hello".to_string(), "world_2".to_string()]
    );
    let cjk_tokens: Vec<String> = SdrEncoder::tokenize("猫 喜欢 鱼");
    assert_eq!(
        cjk_tokens,
        vec!["猫".to_string(), "喜欢".to_string(), "鱼".to_string()]
    );
    assert!(SdrEncoder::tokenize("   ...   ").is_empty());
}

#[test]
fn encoder_symbols_categories_bytes_and_entries() {
    let encoder: SdrEncoder = SdrEncoder::new(SdrConfig::default(), EncoderConfig::default());
    let paris_a: Sdr = encoder.encode_symbol("Paris");
    let paris_b: Sdr = encoder.encode_symbol("  paris ");
    let new_york_space: Sdr = encoder.encode_symbol("New York");
    let new_york_under: Sdr = encoder.encode_symbol("new_york");
    assert_eq!(paris_a, paris_b);
    assert_eq!(paris_a.len(), 32);
    assert_ne!(new_york_space, new_york_under);
    assert!(encoder.encode_symbol("   ").is_empty());
    let cat_a: Sdr = encoder.encode_category("animal", "cat");
    let cat_b: Sdr = encoder.encode_category("tool", "cat");
    assert_eq!(cat_a.len(), 32);
    assert_ne!(cat_a, cat_b);
    assert!(encoder.encode_category("", "").is_empty());
    let bytes_short: Sdr = encoder.encode_bytes(b"ab");
    let bytes_long: Sdr = encoder.encode_bytes(b"abcdef");
    let bytes_similar: Sdr = encoder.encode_bytes(b"abcdeg");
    assert_eq!(bytes_short.len(), 32);
    assert_eq!(bytes_long.len(), 32);
    assert!(bytes_long.overlap(&bytes_similar) > 10);
    assert!(encoder.encode_bytes(b"").is_empty());
    let sym_entry: LexiconEntry = LexiconEntry::new(0, "paris".to_string(), EncodingMode::Symbol);
    let ch_entry: LexiconEntry =
        LexiconEntry::new(1, "paris".to_string(), EncodingMode::ScalarChannel);
    let txt_entry: LexiconEntry =
        LexiconEntry::new(2, "paris france".to_string(), EncodingMode::Text);
    let cat_entry: LexiconEntry = LexiconEntry::new(3, "city".to_string(), EncodingMode::Category);
    assert_eq!(encoder.encode_entry(&sym_entry), paris_a);
    assert_eq!(encoder.encode_entry(&ch_entry), paris_a);
    assert_eq!(
        encoder.encode_entry(&txt_entry),
        encoder.encode_text("paris france")
    );
    assert_eq!(
        encoder.encode_entry(&cat_entry),
        encoder.encode_category("", "city")
    );
}

#[test]
fn encoder_text_preserves_word_and_typo_similarity_and_unicode() {
    let encoder: SdrEncoder = SdrEncoder::new(SdrConfig::default(), EncoderConfig::default());
    let base: Sdr = encoder.encode_text("quick brown fox jumps over lazy dog");
    let near: Sdr = encoder.encode_text("quick brown fox leaps over lazy dog");
    let far: Sdr = encoder.encode_text("quantum photon lattice crystal plasma");
    let typo_a: Sdr = encoder.encode_text("neuroplasticity");
    let typo_b: Sdr = encoder.encode_text("neuroplasticty");
    let cjk_a: Sdr = encoder.encode_text("神经元学习记忆");
    let cjk_b: Sdr = encoder.encode_text("神经元学习系统");
    assert_eq!(base.len(), 32);
    assert!(base.overlap(&near) > base.overlap(&far));
    assert!(typo_a.overlap(&typo_b) >= 3);
    assert_eq!(cjk_a.len(), 32);
    assert!(cjk_a.overlap(&cjk_b) >= 2);
    assert!(encoder.encode_text("   ").is_empty());
}

#[test]
fn encoder_scalar_decays_smoothly_and_handles_extremes() {
    let encoder: SdrEncoder = SdrEncoder::new(SdrConfig::default(), EncoderConfig::default());
    let s0: Sdr = encoder.encode_scalar(0, 1_000);
    let s200: Sdr = encoder.encode_scalar(200, 1_000);
    let s1000: Sdr = encoder.encode_scalar(1_000, 1_000);
    let s5000: Sdr = encoder.encode_scalar(5_000, 1_000);
    let s_neg: Sdr = encoder.encode_scalar(-200, 1_000);
    let s_default_res: Sdr = encoder.encode_scalar(0, 0);
    let s_min: Sdr = encoder.encode_scalar(i64::MIN, 1_000);
    let s_max: Sdr = encoder.encode_scalar(i64::MAX, 1_000);
    assert_eq!(s0.len(), 32);
    assert_eq!(s0, s_default_res);
    assert!(s0.overlap(&s200) > s0.overlap(&s1000));
    assert!(s0.overlap(&s1000) > s0.overlap(&s5000));
    assert!(s0.overlap(&s_neg) > s0.overlap(&s5000));
    assert_eq!(s_min.len(), 32);
    assert_eq!(s_max.len(), 32);
    let mut single_cfg: EncoderConfig = EncoderConfig::default();
    single_cfg.set_multiscale_scalar(false);
    let single: SdrEncoder = SdrEncoder::new(SdrConfig::new(256, 16, 16), single_cfg);
    let a: Sdr = single.encode_scalar(-160, 160);
    let b: Sdr = single.encode_scalar(-120, 160);
    let c: Sdr = single.encode_scalar(-80, 160);
    assert_eq!(a.overlap(&b), 12);
    assert_eq!(a.overlap(&c), 8);
}

#[test]
fn encoder_channel_scalar_triple_sequence_and_invalid_geometry() {
    let encoder: SdrEncoder = SdrEncoder::new(SdrConfig::default(), EncoderConfig::default());
    let temp_a: Sdr = encoder.encode_channel_scalar("temp", 20_000, 1_000);
    let temp_b: Sdr = encoder.encode_channel_scalar("temp", 20_100, 1_000);
    let press_a: Sdr = encoder.encode_channel_scalar("pressure", 20_000, 1_000);
    assert!(temp_a.overlap(&temp_b) > temp_a.overlap(&press_a));
    let s: Sdr = encoder.encode_symbol("paris");
    let r: Sdr = encoder.encode_symbol("capital_of");
    let o: Sdr = encoder.encode_symbol("france");
    let triple_a: Sdr = encoder.encode_triple(&s, &r, &o);
    let triple_b: Sdr = encoder.encode_triple(&o, &r, &s);
    assert_eq!(triple_a.len(), 32);
    assert_ne!(triple_a, triple_b);
    let seq_a: Sdr = encoder.encode_sequence(&[s.clone(), r.clone(), o.clone()]);
    let seq_b: Sdr = encoder.encode_sequence(&[o, r, s]);
    assert_eq!(seq_a.len(), 32);
    assert_ne!(seq_a, seq_b);
    assert!(encoder.encode_sequence(&[]).is_empty());
    let bad: SdrEncoder = SdrEncoder::new(SdrConfig::new(0, 0, 0), EncoderConfig::default());
    assert!(bad.encode_symbol("x").is_empty());
    assert!(bad.encode_text("hello world").is_empty());
    assert!(bad.encode_bytes(b"hello").is_empty());
    assert!(bad.encode_scalar(10, 1).is_empty());
    assert!(bad.encode_sequence(&[seq_a]).is_empty());
}

#[test]
fn encoder_classifies_cjk_and_kana_chars() {
    let positives: [char; 16] = [
        '\u{3040}',
        'あ',
        '\u{309F}',
        '\u{30A0}',
        'カ',
        '\u{30FF}',
        '\u{3400}',
        '\u{4DBF}',
        '\u{4E00}',
        '数',
        '\u{9FFF}',
        '\u{F900}',
        '\u{FAFF}',
        '\u{20000}',
        '\u{2A6DF}',
        '猫',
    ];
    for ch in positives {
        let pair: String = format!("x{ch}");
        assert_eq!(
            SdrEncoder::tokenize(&pair),
            vec!["x".to_string(), ch.to_string()]
        );
    }
    let negatives: [char; 14] = [
        'a',
        'Z',
        '0',
        '_',
        'é',
        'ж',
        '。',
        '，',
        '\u{303F}',
        '\u{3100}',
        '\u{33FF}',
        '\u{4DC0}',
        '\u{A000}',
        '\u{2A6E0}',
    ];
    for ch in negatives {
        let pair: String = format!("x{ch}");
        assert_ne!(
            SdrEncoder::tokenize(&pair),
            vec!["x".to_string(), ch.to_string()]
        );
    }
}

#[test]
fn encoder_tokenizes_and_encodes_cjk_bigrams_and_mixed_text() {
    assert_eq!(
        SdrEncoder::tokenize("数据库端口"),
        vec![
            "数据".to_string(),
            "据库".to_string(),
            "库端".to_string(),
            "端口".to_string()
        ]
    );
    assert_eq!(
        SdrEncoder::tokenize("数据库"),
        vec!["数据".to_string(), "据库".to_string()]
    );
    assert_eq!(SdrEncoder::tokenize("端口"), vec!["端口".to_string()]);
    assert_eq!(SdrEncoder::tokenize("猫"), vec!["猫".to_string()]);
    assert_eq!(
        SdrEncoder::tokenize("Rust数据库连接port8080"),
        vec![
            "rust".to_string(),
            "数据".to_string(),
            "据库".to_string(),
            "库连".to_string(),
            "连接".to_string(),
            "port8080".to_string()
        ]
    );
    assert_eq!(
        SdrEncoder::tokenize("ひらがな、カタカナ。"),
        vec![
            "ひら".to_string(),
            "らが".to_string(),
            "がな".to_string(),
            "カタ".to_string(),
            "タカ".to_string(),
            "カナ".to_string()
        ]
    );
    assert_eq!(
        SdrEncoder::tokenize("  Hello, World_2! foo_bar-baz 123 "),
        vec![
            "hello".to_string(),
            "world_2".to_string(),
            "foo_bar".to_string(),
            "baz".to_string(),
            "123".to_string()
        ]
    );
    assert_eq!(SdrEncoder::normalize_token("数据库!"), "数据库");
    let encoder: SdrEncoder = SdrEncoder::new(SdrConfig::default(), EncoderConfig::default());
    let doc: Sdr = encoder.encode_text("服务器数据库端口配置");
    let query_db: Sdr = encoder.encode_text("数据库");
    let query_port: Sdr = encoder.encode_text("端口");
    let unrelated: Sdr = encoder.encode_text("香蕉");
    let mixed: Sdr = encoder.encode_text("服务器数据库端口port");
    assert!(doc.overlap(&query_db) > doc.overlap(&unrelated));
    assert!(doc.overlap(&query_port) > doc.overlap(&unrelated));
    assert!(query_db.overlap(&unrelated) <= 2);
    assert!(mixed.overlap(&query_db) > mixed.overlap(&unrelated));
}

#[test]
fn encoder_covers_geometry_and_feature_toggle_branches() {
    let zero_block: SdrEncoder =
        SdrEncoder::new(SdrConfig::new(16, 1, 0), EncoderConfig::default());
    let non_div: SdrEncoder = SdrEncoder::new(SdrConfig::new(10, 2, 4), EncoderConfig::default());
    assert!(zero_block.encode_category("ns", "val").is_empty());
    assert!(non_div.encode_symbol("x").is_empty());
    let mut no_bigrams_cfg: EncoderConfig = EncoderConfig::default();
    no_bigrams_cfg.set_use_bigrams(false);
    let small: SdrEncoder = SdrEncoder::new(SdrConfig::new(16, 2, 8), no_bigrams_cfg);
    let text_sdr: Sdr = small.encode_text("alpha beta gamma");
    assert_eq!(text_sdr.len(), 2);
    let scalar_sdr: Sdr = small.encode_scalar(420, 100);
    assert_eq!(scalar_sdr.len(), 2);
    let mut no_char_cfg: EncoderConfig = EncoderConfig::default();
    no_char_cfg.set_use_char_ngrams(false);
    no_char_cfg.set_use_bigrams(false);
    let no_char: SdrEncoder = SdrEncoder::new(SdrConfig::default(), no_char_cfg);
    assert_eq!(no_char.encode_text("alpha beta").len(), 32);
    let mut no_char_router_cfg: TextSparseRouterConfig = TextSparseRouterConfig::default();
    let _: &mut TextSparseRouterConfig = no_char_router_cfg.set_encoder(no_char_cfg);
    let mut no_char_router: TextSparseRouter =
        TextSparseRouter::with_config(no_char_router_cfg).unwrap();
    no_char_router.upsert_batch(&[("d1", "alpha beta")]);
    assert_eq!(no_char_router.len(), 1);
    assert_eq!(no_char_router.query_batch(&["alpha"], 1, 1).0.len(), 1);
    assert_eq!(no_char.encode_text("café alpha").len(), 32);
    let tiny_with_ngrams: SdrEncoder =
        SdrEncoder::new(SdrConfig::new(16, 2, 8), EncoderConfig::default());
    assert_eq!(tiny_with_ngrams.encode_text("alpha beta").len(), 2);
}

#[test]
fn encoder_dedups_tokens_separates_order_negation_and_compounds() {
    let encoder: SdrEncoder = SdrEncoder::new(SdrConfig::default(), EncoderConfig::default());
    let dedup_a: Sdr = encoder.encode_text("server server server redis");
    let dedup_b: Sdr = encoder.encode_text("server redis");
    let redis_only: Sdr = encoder.encode_text("redis");
    assert_eq!(dedup_a, dedup_b);
    assert!(dedup_a.overlap(&redis_only) >= 4);
    let stop_only: Sdr = encoder.encode_text("the is and");
    assert_eq!(stop_only.len(), 32);
    let neg_only: Sdr = encoder.encode_text("not");
    assert_eq!(neg_only.len(), 32);
    let zh_neg_only: Sdr = encoder.encode_text("不是");
    assert_eq!(zh_neg_only.len(), 32);
    let zh_neg_one: Sdr = encoder.encode_text("不猫");
    assert_eq!(zh_neg_one.len(), 32);
    assert!(encoder.encode_text("猫").overlap(&zh_neg_one) < 10);
    let fwd: Sdr = encoder.encode_text("Alice manages Bob");
    let rev: Sdr = encoder.encode_text("Bob manages Alice");
    assert!(fwd.overlap(&rev) <= 26);
    let pos_en: Sdr = encoder.encode_text("Alice is admin");
    let neg_en: Sdr = encoder.encode_text("Alice isn't admin");
    assert!(pos_en.overlap(&neg_en) <= 22);
    let pos_zh: Sdr = encoder.encode_text("王五是管理员");
    let neg_zh: Sdr = encoder.encode_text("王五不是管理员");
    assert!(pos_zh.overlap(&neg_zh) <= 24);
    let cat_one: Sdr = encoder.encode_text("猫");
    let black_cat: Sdr = encoder.encode_text("黑猫");
    let unrelated: Sdr = encoder.encode_text("数据库");
    assert!(black_cat.overlap(&cat_one) > black_cat.overlap(&unrelated));
    let id_a: Sdr = encoder.encode_text("srv-42 10.20.0.30");
    let id_b: Sdr = encoder.encode_text("srv-43 10.20.0.31");
    assert!(id_a.overlap(&id_b) < 20);
    let port_80: Sdr = encoder.encode_text("80");
    assert_eq!(port_80.len(), 32);
    let punct_word: Sdr = encoder.encode_text("--- ... ''");
    assert!(punct_word.is_empty());
    let wide_block: SdrEncoder =
        SdrEncoder::new(SdrConfig::new(512, 1, 512), EncoderConfig::default());
    assert_eq!(wide_block.encode_text("alpha beta").len(), 1);
    let non_pow2: SdrEncoder = SdrEncoder::new(SdrConfig::new(48, 8, 6), EncoderConfig::default());
    assert_eq!(non_pow2.encode_symbol("Café").len(), 8);
    assert_eq!(
        non_pow2.encode_symbol("café"),
        non_pow2.encode_symbol("Café")
    );
    assert_eq!(non_pow2.encode_category("NS", "É").len(), 8);
    assert_eq!(non_pow2.encode_text("Café -- 什么是猫").len(), 8);
    let bad_s: Sdr = Sdr::from_bits(16, vec![0, 1, 4, 8]).unwrap();
    let ok_r: Sdr = Sdr::from_bits(16, vec![0, 5, 10, 15]).unwrap();
    let small_enc: SdrEncoder = SdrEncoder::new(SdrConfig::new(16, 4, 4), EncoderConfig::default());
    let expected: Sdr = bad_s
        .bind(&ok_r.permute_blocks(1, 4), 4)
        .bind(&ok_r.permute_blocks(2, 4), 4);
    assert_eq!(small_enc.encode_triple(&bad_s, &ok_r, &ok_r), expected);
    assert!(
        small_enc
            .encode_triple(&bad_s, &Sdr::empty(8), &ok_r)
            .is_empty()
    );
}

#[test]
fn encoder_triple_fallback_and_cjk_stopword_and_negation_edges() {
    let enc_zero_w: SdrEncoder = SdrEncoder::new(SdrConfig::new(0, 0, 0), EncoderConfig::default());
    let empty0: Sdr = Sdr::empty(0);
    assert!(
        enc_zero_w
            .encode_triple(&empty0, &empty0, &empty0)
            .is_empty()
    );
    let enc_zero_b: SdrEncoder =
        SdrEncoder::new(SdrConfig::new(16, 2, 0), EncoderConfig::default());
    let e16: Sdr = Sdr::from_bits(16, vec![0, 8]).unwrap();
    assert!(enc_zero_b.encode_triple(&e16, &e16, &e16).is_empty());
    let enc_odd: SdrEncoder = SdrEncoder::new(SdrConfig::new(16, 2, 6), EncoderConfig::default());
    assert!(enc_odd.encode_triple(&e16, &e16, &e16).is_empty());
    let enc: SdrEncoder = SdrEncoder::new(SdrConfig::new(16, 2, 8), EncoderConfig::default());
    let bad_w: Sdr = Sdr::from_bits(8, vec![0]).unwrap();
    let short: Sdr = Sdr::from_bits(16, vec![0]).unwrap();
    let packed_lo: Sdr = Sdr::from_bits(16, vec![0, 1]).unwrap();
    let packed_hi: Sdr = Sdr::from_bits(16, vec![8, 9]).unwrap();
    assert!(enc.encode_triple(&e16, &e16, &bad_w).is_empty());
    let _: Sdr = enc.encode_triple(&short, &e16, &e16);
    let _: Sdr = enc.encode_triple(&e16, &short, &e16);
    let _: Sdr = enc.encode_triple(&e16, &e16, &short);
    let _: Sdr = enc.encode_triple(&packed_lo, &e16, &e16);
    let _: Sdr = enc.encode_triple(&packed_hi, &e16, &e16);
    let _: Sdr = enc.encode_triple(&e16, &packed_lo, &e16);
    let _: Sdr = enc.encode_triple(&e16, &packed_hi, &e16);
    let _: Sdr = enc.encode_triple(&e16, &e16, &packed_lo);
    let _: Sdr = enc.encode_triple(&e16, &e16, &packed_hi);
    let mut cfg: EncoderConfig = EncoderConfig::default();
    cfg.set_use_char_ngrams(false);
    let enc_no_char: SdrEncoder = SdrEncoder::new(SdrConfig::default(), cfg);
    assert!(!enc_no_char.encode_text("猫").is_empty());
    assert!(!enc_no_char.encode_text("如何多少东西").is_empty());
    let enc_default: SdrEncoder = SdrEncoder::new(SdrConfig::default(), EncoderConfig::default());
    assert!(!enc_default.encode_text("不猫 不是管理员").is_empty());
    assert!(!enc_default.encode_text("' hello").is_empty());
    assert!(
        !enc_default
            .encode_text("srv-1 srv-1 v1.2.3 _-_ _._")
            .is_empty()
    );
    let long_ascii: String = "a".repeat(70);
    assert!(!enc_default.encode_text(&long_ascii).is_empty());
    let mut cfg_ng4: EncoderConfig = EncoderConfig::default();
    cfg_ng4.set_char_ngram_len(4);
    let enc_ng4: SdrEncoder = SdrEncoder::new(SdrConfig::new(80, 4, 20), cfg_ng4);
    assert!(!enc_ng4.encode_text("routing protocol gateway").is_empty());
}

#[test]
fn encoder_round64_ascii_and_unicode_fast_path_coverage() {
    let enc: SdrEncoder = SdrEncoder::new(SdrConfig::default(), EncoderConfig::default());
    let long_upper: String = "A".repeat(72);
    assert_eq!(enc.encode_text(&long_upper).len(), 32);
    assert_eq!(
        enc.encode_text("-hello- '45.6' 12345 foo.bar foo--bar about between")
            .len(),
        32
    );
    assert_eq!(enc.encode_text("CAFÉ café-bar café.baz café-123").len(), 32);
    let mut many_words: String = String::with_capacity(8_300 * 7);
    for idx in 0..8_250usize {
        many_words.push_str(&format!("w{idx} "));
    }
    assert_eq!(enc.encode_text(&many_words).len(), 32);
}

#[test]
fn encoder_round76_compact32_voter_and_fallback_coverage() {
    let enc: SdrEncoder = SdrEncoder::new(SdrConfig::compact(), EncoderConfig::default());
    assert_eq!(enc.encode_text("the and for").len(), 32);
    assert_eq!(enc.encode_text("a").len(), 32);
    assert_eq!(enc.encode_text("a b c").len(), 32);
    assert_eq!(enc.encode_bytes(b"compact32-byte-payload").len(), 32);
    assert_eq!(enc.encode_text("   ").len(), 0);
    let mut many_words: String = String::with_capacity(5_100 * 7);
    for idx in 0..5_050_usize {
        many_words.push_str(&format!("w{idx} "));
    }
    assert_eq!(enc.encode_text(&many_words).len(), 32);
    let mut no_ng_cfg: EncoderConfig = EncoderConfig::default();
    no_ng_cfg.set_use_char_ngrams(false);
    let enc_no_ng: SdrEncoder = SdrEncoder::new(SdrConfig::compact(), no_ng_cfg);
    assert_eq!(enc_no_ng.encode_text("alpha beta gamma").len(), 32);
}
