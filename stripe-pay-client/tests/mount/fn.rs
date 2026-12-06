use super::*;

#[test]
fn element_options_carry_the_client_secret() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    let options: String = match config.build_options() {
        Ok(value) => value,
        Err(reason) => panic!("unexpected rejection: {reason:?}"),
    };
    assert!(options.contains("clientSecret"));
    assert!(options.contains("pi_1_secret_abc"));
}

#[test]
fn element_options_carry_the_effective_locale() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    let options: String = match config.build_options() {
        Ok(value) => value,
        Err(reason) => panic!("unexpected rejection: {reason:?}"),
    };
    assert!(options.contains("locale"));
    assert!(options.contains(DEFAULT_LOCALE));
}

#[test]
fn element_options_honour_an_explicit_locale() {
    let config: ElementConfig =
        ElementConfig::new(String::from("pi_1_secret_abc")).with_locale(String::from("zh-CN"));
    let options: String = match config.build_options() {
        Ok(value) => value,
        Err(reason) => panic!("unexpected rejection: {reason:?}"),
    };
    assert!(options.contains("zh-CN"));
}

#[test]
fn element_options_are_braced_json() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    let options: String = match config.build_options() {
        Ok(value) => value,
        Err(reason) => panic!("unexpected rejection: {reason:?}"),
    };
    assert!(options.starts_with('{'));
    assert!(options.ends_with('}'));
}

#[test]
fn element_options_are_rejected_without_a_client_secret() {
    let config: ElementConfig = ElementConfig::new(String::new());
    let outcome: Result<String, ElementError> = config.build_options();
    assert_eq!(outcome, Err(ElementError::MissingClientSecret));
}

#[test]
fn require_stripe_js_accepts_a_loaded_page() {
    assert_eq!(ElementConfig::require_stripe_js(true), Ok(()));
}

#[test]
fn require_stripe_js_rejects_a_page_without_the_script() {
    assert_eq!(
        ElementConfig::require_stripe_js(false),
        Err(ElementError::StripeJsUnavailable)
    );
}

#[test]
fn preflight_accepts_a_fully_prepared_page() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    assert_eq!(config.preflight(true, true), Ok(()));
}

#[test]
fn preflight_reports_the_missing_secret_first() {
    let config: ElementConfig = ElementConfig::new(String::new());
    assert_eq!(
        config.preflight(false, false),
        Err(ElementError::MissingClientSecret)
    );
}

#[test]
fn preflight_reports_a_missing_mount_target_next() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    assert_eq!(
        config.preflight(false, true),
        Err(ElementError::MissingMountTarget)
    );
}

#[test]
fn preflight_reports_a_missing_script_last() {
    let config: ElementConfig = ElementConfig::new(String::from("pi_1_secret_abc"));
    assert_eq!(
        config.preflight(true, false),
        Err(ElementError::StripeJsUnavailable)
    );
}

#[test]
fn element_options_cover_all_secret_lengths_and_whitespace_edge_cases() {
    let blank_ascii: ElementConfig = ElementConfig::new(String::from("   "));
    assert_eq!(
        blank_ascii.build_options(),
        Err(ElementError::MissingClientSecret)
    );
    let blank_unicode: ElementConfig = ElementConfig::new(String::from("\u{2003}"));
    assert_eq!(
        blank_unicode.build_options(),
        Err(ElementError::MissingClientSecret)
    );
    let leading_space: ElementConfig =
        ElementConfig::new(String::from(" pi_1")).with_locale(String::from("en"));
    assert_eq!(
        leading_space.build_options().unwrap(),
        "{clientSecret:\" pi_1\",locale:\"\"en\"\"}"
    );
    let unicode_secret: ElementConfig =
        ElementConfig::new(String::from("é_secret")).with_locale(String::from("fr"));
    assert_eq!(
        unicode_secret.build_options().unwrap(),
        "{clientSecret:\"é_secret\",locale:\"\"fr\"\"}"
    );
    let len_1: ElementConfig =
        ElementConfig::new(String::from("a")).with_locale(String::from("de"));
    assert_eq!(
        len_1.build_options().unwrap(),
        "{clientSecret:\"a\",locale:\"\"de\"\"}"
    );
    let len_3: ElementConfig =
        ElementConfig::new(String::from("abc")).with_locale(String::from("jp"));
    assert_eq!(
        len_3.build_options().unwrap(),
        "{clientSecret:\"abc\",locale:\"\"jp\"\"}"
    );
    let secret_20: String = "s".repeat(20);
    let len_20: ElementConfig = ElementConfig::new(secret_20.clone());
    assert_eq!(
        len_20.build_options().unwrap(),
        format!("{{clientSecret:\"{secret_20}\",locale:\"\"{DEFAULT_LOCALE}\"\"}}")
    );
    let secret_40: String = "m".repeat(40);
    let len_40: ElementConfig = ElementConfig::new(secret_40.clone());
    assert_eq!(
        len_40.build_options().unwrap(),
        format!("{{clientSecret:\"{secret_40}\",locale:\"\"{DEFAULT_LOCALE}\"\"}}")
    );
    let secret_80: String = "l".repeat(80);
    let len_80: ElementConfig = ElementConfig::new(secret_80.clone());
    assert_eq!(
        len_80.build_options().unwrap(),
        format!("{{clientSecret:\"{secret_80}\",locale:\"\"{DEFAULT_LOCALE}\"\"}}")
    );
}
