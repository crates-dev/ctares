use super::*;

#[test]
fn a_default_config_uses_the_payment_element() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    assert_eq!(config.get_kind(), ElementKind::Payment);
}

#[test]
fn a_config_returns_the_client_secret_it_was_given() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    assert_eq!(config.get_client_secret(), "pi_1_secret_abc");
}

#[test]
fn with_kind_switches_the_element_variant() {
    let config: ElementConfig =
        ElementConfig::new(String::from("pi_1_secret_abc")).with_kind(ElementKind::Card);
    assert_eq!(config.get_kind(), ElementKind::Card);
}

#[test]
fn with_kind_setup_keeps_its_own_variant() {
    let config: ElementConfig =
        ElementConfig::new(String::from("seti_1_secret_abc")).with_kind(ElementKind::Setup);
    assert_eq!(config.get_kind(), ElementKind::Setup);
}

#[test]
fn an_unset_locale_falls_back_to_the_crate_default() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    assert_eq!(config.get_locale(), "");
    assert_eq!(config.effective_locale(), DEFAULT_LOCALE);
}

#[test]
fn an_explicit_locale_survives_the_fallback() {
    let config: ElementConfig =
        ElementConfig::new(String::from("pi_1_secret_abc")).with_locale(String::from("zh-CN"));
    assert_eq!(config.get_locale(), "zh-CN");
    assert_eq!(config.effective_locale(), "zh-CN");
}

#[test]
fn a_config_with_a_client_secret_is_mountable() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    assert!(config.is_mountable());
}

#[test]
fn a_config_without_a_client_secret_is_not_mountable() {
    let config: ElementConfig = ElementConfig::new(String::new());
    assert!(!config.is_mountable());
}

#[test]
fn a_whitespace_only_client_secret_is_not_mountable() {
    let config: ElementConfig = ElementConfig::new(String::from("   "));
    assert!(!config.is_mountable());
}

#[test]
fn non_ascii_and_leading_space_client_secrets_are_classified_properly() {
    let unicode_space: ElementConfig = ElementConfig::new(String::from("\u{2003}"));
    assert!(!unicode_space.is_mountable());
    let unicode_text: ElementConfig = ElementConfig::new(String::from("é_secret"));
    assert!(unicode_text.is_mountable());
    let leading_space_valid: ElementConfig = ElementConfig::new(String::from("  pi_1"));
    assert!(leading_space_valid.is_mountable());
}

#[test]
fn build_options_escapes_json_special_characters() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_\"a\"\\b\nc\rd\te\x07"))
        .with_locale(String::from("en-\"US\"\\x"));
    let opts: String = config.build_options().unwrap();
    assert_eq!(
        opts,
        "{clientSecret:\"pi_\\\"a\\\"\\\\b\\nc\\rd\\te\\u0007\",locale:\"\"en-\\\"US\\\"\\\\x\"\"}"
    );
    let strict_json: String = config.build_options_json().unwrap();
    assert_eq!(
        strict_json,
        r#"{"clientSecret":"pi_\"a\"\\b\nc\rd\te\u0007","locale":"en-\"US\"\\x"}"#
    );
    let blank: ElementConfig = ElementConfig::new(String::from("   "));
    assert_eq!(
        blank.build_options_json(),
        Err(ElementError::MissingClientSecret)
    );
    let clean_secret_escaped_locale: ElementConfig =
        ElementConfig::new(String::from("pi_clean_1")).with_locale(String::from("en\"US"));
    assert_eq!(
        clean_secret_escaped_locale.build_options().unwrap(),
        "{clientSecret:\"pi_clean_1\",locale:\"\"en\\\"US\"\"}"
    );
    let ctrl_secret: ElementConfig = ElementConfig::new(String::from("pi_clean\n"));
    assert_eq!(
        ctrl_secret.build_options().unwrap(),
        "{clientSecret:\"pi_clean\\n\",locale:\"\"en\"\"}"
    );
    let long_clean: ElementConfig =
        ElementConfig::new(String::from("pi_3Qxyz987654321_secret_abcdefgh12345678"))
            .with_locale(String::from("en-US-standard-16"));
    let mut out: String = String::from("stale");
    long_clean.build_options_into(&mut out).unwrap();
    assert_eq!(out, long_clean.build_options().unwrap());
    long_clean.build_options_json_into(&mut out).unwrap();
    assert_eq!(
        out,
        r#"{"clientSecret":"pi_3Qxyz987654321_secret_abcdefgh12345678","locale":"en-US-standard-16"}"#
    );
    let long_dirty_quote: ElementConfig =
        ElementConfig::new(String::from("pi_3Qxyz987654321_secret_abc\"defgh"));
    long_dirty_quote.build_options_json_into(&mut out).unwrap();
    assert!(out.contains("\\\""));
    let long_dirty_bslash: ElementConfig =
        ElementConfig::new(String::from("pi_3Qxyz987654321_secret_abc\\defgh"));
    long_dirty_bslash.build_options_json_into(&mut out).unwrap();
    assert!(out.contains("\\\\"));
    let long_dirty_ctrl: ElementConfig =
        ElementConfig::new(String::from("pi_3Qxyz987654321_secret_abc\ndefgh"));
    long_dirty_ctrl.build_options_json_into(&mut out).unwrap();
    assert!(out.contains("\\n"));
    let long_utf8_clean: ElementConfig = ElementConfig::new(String::from(
        "pi_3Qxyz987654321_\u{4F60}\u{597D}\u{4E16}\u{754C}_secret_ok",
    ));
    long_utf8_clean.build_options_json_into(&mut out).unwrap();
    assert_eq!(
        out,
        "{\"clientSecret\":\"pi_3Qxyz987654321_\u{4F60}\u{597D}\u{4E16}\u{754C}_secret_ok\",\"locale\":\"en\"}"
    );
    let short_bslash: ElementConfig = ElementConfig::new(String::from("pi_abc\\def"));
    assert_eq!(
        short_bslash.build_options_json().unwrap(),
        r#"{"clientSecret":"pi_abc\\def","locale":"en"}"#
    );
}

#[test]
fn test_json_escape_simd_all_lengths_and_growth_r84() {
    let mut out: String = String::new();
    let tiny_cases: [(&str, &str); 4] =
        [("a\"", "x"), ("\\b", "y\""), ("\nc", "\\z"), ("ok", "en")];
    for (sec, loc) in tiny_cases {
        let cfg: ElementConfig = ElementConfig::new(sec.to_owned()).with_locale(loc.to_owned());
        cfg.build_options_json_into(&mut out).unwrap();
        assert_eq!(out, cfg.build_options_json().unwrap());
    }
    let exact16_edges: ElementConfig = ElementConfig::new(String::from("\"bcdefghijklmno\""))
        .with_locale(String::from("ab\"cd\\ef"));
    exact16_edges.build_options_json_into(&mut out).unwrap();
    assert_eq!(
        out,
        r#"{"clientSecret":"\"bcdefghijklmno\"","locale":"ab\"cd\\ef"}"#
    );
    let consec_16: ElementConfig = ElementConfig::new(String::from("\"\"\\\\\n\r\t\x01abcdefgh"))
        .with_locale(String::from("0123456789abcdefg\"hi"));
    consec_16.build_options_json_into(&mut out).unwrap();
    assert_eq!(
        out,
        r#"{"clientSecret":"\"\"\\\\\n\r\t\u0001abcdefgh","locale":"0123456789abcdefg\"hi"}"#
    );
    let ctrl_heavy: ElementConfig = ElementConfig::new("\x01".repeat(48))
        .with_locale(String::from("0123456789abcdef0123456789abcdef"));
    ctrl_heavy.build_options_json_into(&mut out).unwrap();
    assert!(out.contains(&"\\u0001".repeat(48)));
    let tail_clean: ElementConfig = ElementConfig::new(String::from("\"123456789abcdefTAIL_CLEAN"));
    tail_clean.build_options_json_into(&mut out).unwrap();
    assert_eq!(
        out,
        r#"{"clientSecret":"\"123456789abcdefTAIL_CLEAN","locale":"en"}"#
    );
}

#[test]
fn test_stripe_pay_client_options_benchmark() {
    let config: ElementConfig =
        ElementConfig::new(String::from("pi_3Qxyz987654321_secret_abcdefgh12345678"))
            .with_locale(String::from("en-US"));
    let mut out: String = String::with_capacity(128);
    let iters: usize = 100_000;
    let t0: Instant = Instant::now();
    let mut acc: usize = 0;
    let mut i: usize = 0;
    while i < iters {
        let s: String = black_box(&config).build_options_json().unwrap();
        acc += s.len();
        i += 1;
    }
    let json_owned_ns: f64 = t0.elapsed().as_nanos() as f64 / iters as f64;
    let t1: Instant = Instant::now();
    let mut j: usize = 0;
    while j < iters {
        black_box(&config)
            .build_options_json_into(&mut out)
            .unwrap();
        acc += out.len();
        j += 1;
    }
    let json_into_ns: f64 = t1.elapsed().as_nanos() as f64 / iters as f64;
    let t2: Instant = Instant::now();
    let mut k: usize = 0;
    while k < iters {
        black_box(&config).build_options_into(&mut out).unwrap();
        acc += out.len();
        k += 1;
    }
    let opts_into_ns: f64 = t2.elapsed().as_nanos() as f64 / iters as f64;
    assert!(acc > 0);
    println!(
        "[bench stripe-pay-client] json_owned={json_owned_ns:.2}ns/op json_into={json_into_ns:.2}ns/op opts_into={opts_into_ns:.2}ns/op"
    );
}

#[test]
fn test_build_options_presized_and_empty_r87() {
    let empty_cfg: ElementConfig = ElementConfig::new(String::new());
    assert_eq!(
        empty_cfg.build_options(),
        Err(ElementError::MissingClientSecret)
    );
    assert_eq!(
        empty_cfg.build_options_json(),
        Err(ElementError::MissingClientSecret)
    );
    let blank_cfg: ElementConfig = ElementConfig::new(String::from("   "));
    assert_eq!(
        blank_cfg.build_options(),
        Err(ElementError::MissingClientSecret)
    );
    assert_eq!(
        blank_cfg.build_options_json(),
        Err(ElementError::MissingClientSecret)
    );
    let ok_cfg: ElementConfig =
        ElementConfig::new(String::from("pi_123_secret_456")).with_locale(String::from("en-US"));
    let mut fresh: String = String::new();
    ok_cfg.build_options_into(&mut fresh).unwrap();
    assert_eq!(fresh, ok_cfg.build_options().unwrap());
    let mut reused: String = String::with_capacity(256);
    ok_cfg.build_options_into(&mut reused).unwrap();
    assert_eq!(reused, fresh);
    let mut fresh_json: String = String::new();
    ok_cfg.build_options_json_into(&mut fresh_json).unwrap();
    assert_eq!(fresh_json, ok_cfg.build_options_json().unwrap());
}

#[test]
fn test_single_pass_copy_if_json_clean_all_tiers_r93() {
    let cases: [(&str, &str); 10] = [
        ("a", "en"),
        ("ab\"", "en"),
        ("abcd", "auto"),
        ("abc\\e", "en-US"),
        ("0123456789", "zh-Hans-CN"),
        ("01234567\"9", "zh-Hans-CN"),
        ("0123456789abcdef", "0123456789abcdef"),
        ("0123456789abcdef0123456789", "en-US"),
        ("0123456789abcdef\"0123456789", "en-US"),
        ("0123456789abcdef012345678\n", "en\tUS"),
    ];
    let mut out: String = String::new();
    for (secret, locale) in cases {
        let cfg: ElementConfig =
            ElementConfig::new(String::from(secret)).with_locale(String::from(locale));
        let owned_json: String = cfg.build_options_json().unwrap();
        cfg.build_options_json_into(&mut out).unwrap();
        assert_eq!(out, owned_json);
        let owned_opt: String = cfg.build_options().unwrap();
        cfg.build_options_into(&mut out).unwrap();
        assert_eq!(out, owned_opt);
    }
}

#[test]
fn test_default_locale_fused_tail_and_into_branches_r96() {
    let mut out: String = String::new();
    let empty_cfg: ElementConfig = ElementConfig::new(String::new());
    assert_eq!(
        empty_cfg.build_options_into(&mut out),
        Err(ElementError::MissingClientSecret)
    );
    assert_eq!(
        empty_cfg.build_options(),
        Err(ElementError::MissingClientSecret)
    );
    let ws_cfg: ElementConfig = ElementConfig::new(String::from("   \t\n"));
    assert_eq!(
        ws_cfg.build_options_into(&mut out),
        Err(ElementError::MissingClientSecret)
    );
    assert_eq!(
        ws_cfg.build_options(),
        Err(ElementError::MissingClientSecret)
    );
    let padded_cfg: ElementConfig = ElementConfig::new(String::from("  pi_padded_secret"));
    let padded_opt: String = padded_cfg.build_options().unwrap();
    let mut fresh: String = String::new();
    padded_cfg.build_options_into(&mut fresh).unwrap();
    assert_eq!(fresh, padded_opt);
    let dirty_default: ElementConfig = ElementConfig::new(String::from("pi_\"bad\"_secret"));
    let dirty_opt: String = dirty_default.build_options().unwrap();
    let dirty_json: String = dirty_default.build_options_json().unwrap();
    dirty_default.build_options_into(&mut fresh).unwrap();
    assert_eq!(fresh, dirty_opt);
    dirty_default.build_options_json_into(&mut fresh).unwrap();
    assert_eq!(fresh, dirty_json);
    let mut fresh_clean: String = String::new();
    let clean_default: ElementConfig =
        ElementConfig::new(String::from("pi_3Q9x7K2mP4vN8wL_secret_clean"));
    clean_default.build_options_into(&mut fresh_clean).unwrap();
    assert_eq!(fresh_clean, clean_default.build_options().unwrap());
    clean_default
        .build_options_json_into(&mut fresh_clean)
        .unwrap();
    assert_eq!(fresh_clean, clean_default.build_options_json().unwrap());
}

#[test]
fn test_escaped_options_copy_short_le16_r99() {
    let cfg: ElementConfig = ElementConfig::new(String::from(
        "\"abcd\"0123456789\"x\\y\"0123456789abcdef\n\"pqrs\"tail",
    ))
    .with_locale(String::from("en\"abcd\\012345678\"z"));
    let mut out: String = String::new();
    cfg.build_options_json_into(&mut out).unwrap();
    assert_eq!(out, cfg.build_options_json().unwrap());
    assert!(out.contains("\\\"abcd\\\""));
    assert!(out.contains("0123456789"));
    assert!(out.contains("\\n\\\"pqrs\\\"tail"));
}
