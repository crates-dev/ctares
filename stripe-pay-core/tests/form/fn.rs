use super::*;

#[test]
fn form_percent_encode_escapes_bracketed_metadata_key() {
    let encoded: String = FormField::percent_encode("metadata[order_id]");
    assert_eq!(encoded, "metadata%5Border_id%5D");
}

#[test]
fn form_percent_encode_escapes_reserved_characters() {
    let encoded: String = FormField::percent_encode("a=b&c");
    assert_eq!(encoded, "a%3Db%26c");
}

#[test]
fn form_percent_encode_maps_space_to_plus() {
    let encoded: String = FormField::percent_encode("order 42");
    assert_eq!(encoded, "order+42");
}

#[test]
fn form_percent_encode_keeps_unreserved_characters() {
    let encoded: String = FormField::percent_encode("order-id_42.v1~");
    assert_eq!(encoded, "order-id_42.v1~");
}

#[test]
fn form_percent_encode_uses_uppercase_hex_digits() {
    let encoded: String = FormField::percent_encode("/");
    assert_eq!(encoded, "%2F");
}

#[test]
fn form_metadata_key_wraps_the_bare_key_in_brackets() {
    let key: String = FormField::metadata_key("order_id");
    assert_eq!(key, "metadata[order_id]");
}

#[test]
fn form_expand_key_includes_the_list_index() {
    let first: String = FormField::expand_key(0);
    let second: String = FormField::expand_key(1);
    assert_eq!(first, "expand[0]");
    assert_eq!(second, "expand[1]");
}

#[test]
fn form_builder_encodes_sorted_key_value_pairs() {
    let body: String = FormParams::new()
        .with(String::from("currency"), String::from("USD"))
        .with(String::from("amount"), String::from("2000"))
        .encode();
    assert_eq!(body, "amount=2000&currency=USD");
}

#[test]
fn form_builder_replaces_a_duplicate_key() {
    let params: FormParams = FormParams::new()
        .with(String::from("amount"), String::from("2000"))
        .with(String::from("amount"), String::from("3000"));
    assert_eq!(params.len(), 1);
    assert_eq!(params.encode(), "amount=3000");
}

#[test]
fn form_builder_reports_field_count_and_emptiness() {
    let empty: FormParams = FormParams::new();
    assert!(empty.is_empty());
    let filled: FormParams = FormParams::new().with(String::from("a"), String::from("b"));
    assert_eq!(filled.len(), 1);
    assert!(!filled.is_empty());
}

#[test]
fn form_builder_adds_metadata_with_bracket_notation() {
    let params: FormParams = FormParams::new()
        .with_metadata(String::from("order_id"), String::from("42"))
        .unwrap();
    assert_eq!(params.encode(), "metadata%5Border_id%5D=42");
}

#[test]
fn form_builder_rejects_overlong_metadata_key() {
    let long_key: String = "k".repeat(41);
    let result: Result<FormParams, StripeError> =
        FormParams::new().with_metadata(long_key, String::from("v"));
    assert!(matches!(result, Err(StripeError::Malformed(_))));
}

#[test]
fn form_builder_rejects_empty_metadata_key() {
    let result: Result<FormParams, StripeError> =
        FormParams::new().with_metadata(String::new(), String::from("v"));
    assert!(matches!(result, Err(StripeError::Malformed(_))));
}

#[test]
fn form_builder_rejects_overlong_metadata_value() {
    let long_value: String = "v".repeat(501);
    let result: Result<FormParams, StripeError> =
        FormParams::new().with_metadata(String::from("k"), long_value);
    assert!(matches!(result, Err(StripeError::Malformed(_))));
}

#[test]
fn form_builder_accepts_metadata_value_at_the_documented_limit() {
    let long_value: String = "v".repeat(500);
    let params: FormParams = FormParams::new()
        .with_metadata(String::from("k"), long_value)
        .unwrap();
    assert_eq!(params.len(), 1);
}

#[test]
fn form_create_payment_intent_encodes_amount_and_currency() {
    let body: String =
        FormParams::encode_create_payment_intent(Money::from_minor(2_000, Currency::Usd), None);
    assert_eq!(body, "amount=2000&currency=USD");
}

#[test]
fn form_create_payment_intent_includes_the_customer_when_given() {
    let body: String = FormParams::encode_create_payment_intent(
        Money::from_minor(2_000, Currency::Usd),
        Some(String::from("cus_9Xyz456")),
    );
    assert_eq!(body, "amount=2000&currency=USD&customer=cus_9Xyz456");
}

#[test]
fn form_create_refund_omits_amount_for_a_full_refund() {
    let body: String =
        FormParams::encode_create_refund("ch_1Def789", None, RefundReason::RequestedByCustomer);
    assert_eq!(body, "charge=ch_1Def789&reason=requested_by_customer");
}

#[test]
fn form_create_refund_includes_a_partial_amount() {
    let body: String = FormParams::encode_create_refund(
        "ch_1Def789",
        Some(Money::from_minor(500, Currency::Usd)),
        RefundReason::Fraudulent,
    );
    assert_eq!(body, "amount=500&charge=ch_1Def789&reason=fraudulent");
}

#[test]
fn form_encoding_covers_long_inputs_heap_spill_traits_and_sorting() {
    let long_plain: String = "a".repeat(100);
    assert_eq!(FormField::percent_encode(&long_plain), long_plain);
    let long_spaces: String = "a ".repeat(50);
    assert_eq!(FormField::percent_encode(&long_spaces), "a+".repeat(50));
    let long_reserved: String = "a=".repeat(50);
    assert_eq!(FormField::percent_encode(&long_reserved), "a%3D".repeat(50));
    assert!(FormField::is_unreserved(b'A'));
    assert!(!FormField::is_unreserved(b' '));
    assert_eq!(FormField::expand_key(12), "expand[12]");
    assert_eq!(FormField::expand_key(1234), "expand[1234]");
    assert_eq!(
        FormParams::encode_create_payment_intent(Money::from_minor(-5, Currency::Usd), None),
        "amount=-5&currency=USD"
    );
    assert_eq!(
        FormParams::encode_create_payment_intent(Money::from_minor(42, Currency::Usd), None),
        "amount=42&currency=USD"
    );
    let empty_default: FormParams = FormParams::default();
    assert_eq!(empty_default, FormParams::new());
    assert_eq!(empty_default.encode(), "");
    assert!(format!("{:?}", empty_default).contains("FormParams"));
    let sorted_pair: FormParams = FormParams::new()
        .with(String::from("a"), String::from("1"))
        .with(String::from("b"), String::from("2"));
    assert_eq!(sorted_pair.encode(), "a=1&b=2");
    assert_eq!(sorted_pair.clone(), sorted_pair);
    let unsorted_triple: FormParams = FormParams::new()
        .with(String::from("c"), String::from("3"))
        .with(String::from("a"), String::from("1"))
        .with(String::from("b"), String::from("2"));
    assert_eq!(unsorted_triple.encode(), "a=1&b=2&c=3");
    let mut spilled: FormParams = FormParams::new();
    let mut i: usize = 0;
    while i < 18 {
        spilled.set(format!("k{i:02}"), format!("v{i}="));
        i += 1;
    }
    spilled.set(String::from("k00"), String::from("updated"));
    assert_eq!(spilled.len(), 18);
    let spilled_clone: FormParams = spilled.clone();
    assert_eq!(spilled_clone, spilled);
    let slow_by_count: String = spilled.encode();
    assert!(slow_by_count.starts_with("k00=updated&k01=v1%3D"));
    let slow_by_len: String = FormParams::new()
        .with(String::from("b"), "x=".repeat(120))
        .with(String::from("a"), "y=".repeat(120))
        .encode();
    assert!(slow_by_len.starts_with("a=y%3D"));
    let mb_key: String = "é".repeat(25);
    let mb_val: String = "é".repeat(300);
    let meta_params: FormParams = FormParams::new().with_metadata(mb_key, mb_val).unwrap();
    assert_eq!(meta_params.len(), 1);
}

#[test]
fn form_percent_encode_simd_all_bytes_and_chunk_boundaries() {
    let mut all_ascii: String = String::with_capacity(128);
    for b in 0u8..128 {
        all_ascii.push(b as char);
    }
    let enc_all: String = FormField::percent_encode(&all_ascii);
    let mut expected_all: String = String::new();
    for b in 0u8..128 {
        if FormField::is_unreserved(b) {
            expected_all.push(b as char);
        } else if b == b' ' {
            expected_all.push('+');
        } else {
            expected_all.push_str(&format!("%{b:02X}"));
        }
    }
    assert_eq!(enc_all, expected_all);
    for len in 0..=120usize {
        let plain: String = "azAZ09-._~ ".chars().cycle().take(len).collect();
        let expected: String = plain.replace(' ', "+");
        assert_eq!(FormField::percent_encode(&plain), expected);
    }
    for bad_pos in 0..16usize {
        let mut s: Vec<u8> = vec![b'a'; 32];
        s[bad_pos] = b'&';
        let raw: String = String::from_utf8(s).unwrap();
        let enc: String = FormField::percent_encode(&raw);
        assert_eq!(enc.len(), 34);
        assert!(enc.contains("%26"));
    }
    let long_mixed: String = format!(
        "{}&{}",
        "abcDEF0123456789".repeat(6),
        "xyz 0123456789-_".repeat(3)
    );
    let enc_mixed: String = FormField::percent_encode(&long_mixed);
    assert!(enc_mixed.contains("%26"));
    assert!(enc_mixed.contains("xyz+0123456789-_"));
    let over_stack_plain: String = "a".repeat(200);
    assert_eq!(
        FormField::percent_encode(&over_stack_plain),
        over_stack_plain
    );
    let over_stack_spaces: String = "a ".repeat(100);
    assert_eq!(
        FormField::percent_encode(&over_stack_spaces),
        "a+".repeat(100)
    );
    let over_stack_reserved: String = "a=".repeat(100);
    assert_eq!(
        FormField::percent_encode(&over_stack_reserved),
        "a%3D".repeat(100)
    );
    let tier_cases: [&str; 6] = [
        "&a&ab&abc&abcd&&",
        "&abcd&abcde&abc&",
        "&abcdefgh&abcdef",
        "a&bcdefghijklmno",
        "ab&cdefgh&ijklmn",
        "abcdefghijklmno&",
    ];
    for case in tier_cases {
        let got: String = FormField::percent_encode(case);
        assert_eq!(got, case.replace('&', "%26"));
    }
    let long_charge: String = "ch_".to_owned() + &"x=".repeat(100);
    let long_refund_full: String =
        FormParams::encode_create_refund(&long_charge, None, RefundReason::Duplicate);
    assert!(long_refund_full.starts_with("charge=ch_x%3D"));
    assert!(long_refund_full.ends_with("&reason=duplicate"));
    let long_refund_partial: String = FormParams::encode_create_refund(
        &long_charge,
        Some(Money::from_minor(750, Currency::Usd)),
        RefundReason::Fraudulent,
    );
    assert!(long_refund_partial.starts_with("amount=750&charge=ch_x%3D"));
    let long_pi: String = "pi_".to_owned() + &"p=".repeat(100);
    let long_pm: String = "pm_".to_owned() + &"m=".repeat(100);
    let long_url: String = "https://example.com/cb?a=".to_owned() + &"u=".repeat(100);
    let long_confirm_no_url: String =
        FormParams::encode_confirm_payment_intent(&long_pi, &long_pm, None);
    assert!(long_confirm_no_url.starts_with("confirm=true&payment_intent=pi_p%3D"));
    let long_confirm_url: String =
        FormParams::encode_confirm_payment_intent(&long_pi, &long_pm, Some(&long_url));
    assert!(long_confirm_url.contains("&return_url=https%3A%2F%2Fexample.com%2Fcb%3Fa%3D"));
}

#[test]
fn form_params_encode_into_reuses_buffer_for_empty_sorted_unsorted_and_large() {
    let mut buf: String = String::from("stale_data");
    FormParams::new().encode_into(&mut buf);
    assert!(buf.is_empty());
    let sorted: FormParams = FormParams::new()
        .with(String::from("a"), String::from("1 2"))
        .with(String::from("b"), String::from("x=y"));
    sorted.encode_into(&mut buf);
    assert_eq!(buf, "a=1+2&b=x%3Dy");
    let unsorted: FormParams = FormParams::new()
        .with(String::from("z"), String::from("9"))
        .with(String::from("a"), String::from("1"))
        .with(String::from("m"), String::from("5&6"));
    unsorted.encode_into(&mut buf);
    assert_eq!(buf, "a=1&m=5%266&z=9");
    let mut many: FormParams = FormParams::new();
    let mut i: usize = 0;
    while i < 18 {
        many.set(format!("k{i:02}"), format!("v{i}="));
        i += 1;
    }
    many.encode_into(&mut buf);
    assert_eq!(buf, many.encode());
}
