use super::*;

#[test]
fn test_charge_status_display_and_intent_transitions() {
    assert_eq!(format!("{}", ChargeStatus::Pending), "pending");
    assert_eq!(format!("{}", ChargeStatus::Succeeded), "succeeded");
    assert_eq!(format!("{}", ChargeStatus::Authorized), "authorized");
    assert_eq!(format!("{}", ChargeStatus::Failed), "failed");

    assert!(
        PaymentIntentStatus::RequiresPaymentMethod
            .can_transition_to(&PaymentIntentStatus::RequiresConfirmation)
    );
    assert!(
        !PaymentIntentStatus::Succeeded
            .can_transition_to(&PaymentIntentStatus::RequiresPaymentMethod)
    );
}

#[test]
fn test_card_has_four_digit_tail_branches() {
    let valid: CardDetails = CardDetails::new(CardBrand::Visa, String::from("4242"), 12, 2030);
    assert!(valid.has_four_digit_tail());

    let short: CardDetails = CardDetails::new(CardBrand::Visa, String::from("424"), 12, 2030);
    assert!(!short.has_four_digit_tail());

    let non_ascii: CardDetails = CardDetails::new(CardBrand::Visa, String::from("12é"), 12, 2030);
    assert!(!non_ascii.has_four_digit_tail());
}

#[test]
fn test_stripe_id_parse_and_prefix_branches() {
    assert!(StripeIdKind::PaymentIntent.matches_prefix("pi_123"));
    assert!(!StripeIdKind::PaymentIntent.matches_prefix("pi"));
    assert!(!StripeIdKind::PaymentIntent.matches_prefix("ch_123"));

    let constructed: StripeId = StripeId::new(StripeIdKind::Charge, String::from("ch_abc"));
    assert!(constructed.has_valid_prefix());

    assert!(StripeId::parse("pi_1").is_ok());
    assert!(StripeId::parse("pm_1").is_ok());
    assert!(StripeId::parse("ch_1").is_ok());
    assert!(StripeId::parse("cs_1").is_ok());
    assert!(StripeId::parse("re_1").is_ok());
    assert!(StripeId::parse("cus_1").is_ok());
    assert!(StripeId::parse("evt_1").is_ok());
    assert!(StripeId::parse("cusX").is_err());
    assert!(StripeId::parse("evtX").is_err());
    assert!(StripeId::parse("xx_1").is_err());
    assert!(StripeId::parse("ab").is_err());
}

#[test]
fn test_nested_json_block_skip_and_empty_mask_r75() {
    let long_plain: String = "x".repeat(160);
    let long_ws: String = " ".repeat(96);
    let nested_json: String = format!(
        "{{\"nested\":{{\"deep\":{{\"msg\":\"{long_plain}\",\"esc\":\"hello \\\"world\\\" {{ignored}}\",\"arr\":[1,2,{{\"k\":3}}]}},\"tail\":true}},{long_ws}\"amount\":429900,\"currency\":\"usd\",\"status\":\"succeeded\"}}"
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_json, "status"),
        Some("succeeded")
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(&nested_json, "amount"),
        Some(429_900)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&nested_json, "currency", "status"),
        (Some("usd"), Some("succeeded"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&nested_json, "amount", "currency", "status"),
        (Some("429900"), Some("usd"), Some("succeeded"))
    );
    let no_match_top_str: String = format!("{{\"aaa\":\"{long_plain}\",{long_ws}\"zzz\":\"ok\"}}");
    assert_eq!(
        PaymentIntent::extract_json_str_field(&no_match_top_str, "zzz"),
        Some("ok")
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&no_match_top_str, "zzz", "yyy"),
        (Some("ok"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&no_match_top_str, "zzz", "yyy", "qqq"),
        (Some("ok"), None, None)
    );
    let compound_skip_no_quote: String =
        format!("{{\"status\":{{\"k\":\"{long_plain}\"}},\"other\":\"val\"}}");
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&compound_skip_no_quote, "status", "other"),
        (None, Some("val"))
    );
    let pad54: String = "a".repeat(54);
    let tail_nested_str: String =
        format!("{{\"pad\":\"{pad54}\",\"sub\":{{\"k\":1}},\"esc\\\"k\":\"v\",\"targeX\":\"v\"}}");
    assert_eq!(
        PaymentIntent::extract_json_str_field(&tail_nested_str, "target"),
        None
    );
    let tail_no_colon: String = format!("{{\"pad\":\"{pad54}\",\"target\" \"v\"}}");
    assert_eq!(
        PaymentIntent::extract_json_str_field(&tail_no_colon, "target"),
        None
    );
    let tail_eof_key: String = format!("{{\"pad\":\"{pad54}\",\"target\"");
    assert_eq!(
        PaymentIntent::extract_json_str_field(&tail_eof_key, "target"),
        None
    );
    let pad60: String = "a".repeat(60);
    let tail_unterm_str: String = format!("{{\"pad\":\"{pad60}\",\"bad\":\"unterminated");
    assert_eq!(
        PaymentIntent::extract_json_str_field(&tail_unterm_str, "missing"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&tail_unterm_str, "k1", "k2"),
        (None, None)
    );
    let tail_bad_val: String =
        format!("{{\"pad\":\"{pad60}\",\"sub\":{{\"a\":1}},\"k2\" \"x\",\"k1\":\"unterm");
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&tail_bad_val, "k1", "k2"),
        (None, None)
    );
}

#[test]
fn test_form_params_prefix_sort_and_slow_stack_sort_r80() {
    let small: FormParams = FormParams::new()
        .with("metadata[beta]".to_owned(), "2".to_owned())
        .with("metadata[alpha]".to_owned(), "1".to_owned())
        .with("b".to_owned(), "vb".to_owned())
        .with("a".to_owned(), "va".to_owned());
    let mut out: String = String::new();
    small.encode_into(&mut out);
    assert_eq!(out, "a=va&b=vb&metadata%5Balpha%5D=1&metadata%5Bbeta%5D=2");
    assert_eq!(small.encode(), out);
    let long_val: String = "v".repeat(120);
    let wide_unsorted: FormParams = FormParams::new()
        .with("metadata[zeta]".to_owned(), long_val.clone())
        .with("metadata[alpha]".to_owned(), long_val.clone())
        .with("currency".to_owned(), "usd".to_owned())
        .with("amount".to_owned(), "1000".to_owned());
    wide_unsorted.encode_into(&mut out);
    assert_eq!(wide_unsorted.encode(), out);
    let mut many: FormParams = FormParams::new();
    let mut i: usize = 20;
    while i > 0 {
        i -= 1;
        many.set(format!("field_{i:02}"), format!("val_{i:02}"));
    }
    many.encode_into(&mut out);
    assert_eq!(many.encode(), out);
    assert!(out.starts_with("field_00=val_00&field_01=val_01"));
}
