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
        assert!(SdrEncoder::is_cjk_char(ch));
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
        assert!(!SdrEncoder::is_cjk_char(ch));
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
}
