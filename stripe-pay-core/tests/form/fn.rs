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

#[test]
fn form_streaming_builders_and_json_field_scanner_cover_all_paths() {
    let mut buf: String = String::from("stale");
    FormParams::encode_create_payment_intent_into(
        Money::from_minor(2_500, Currency::Usd),
        None,
        &mut buf,
    );
    assert_eq!(buf, "amount=2500&currency=USD");
    FormParams::encode_create_payment_intent_into(
        Money::from_minor(2_500, Currency::Eur),
        Some("cus_alpha&beta"),
        &mut buf,
    );
    assert_eq!(buf, "amount=2500&currency=EUR&customer=cus_alpha%26beta");
    let long_cust: String = "cus_".to_owned() + &"c=".repeat(120);
    let long_pi_body: String = FormParams::encode_create_payment_intent(
        Money::from_minor(9_900, Currency::Usd),
        Some(long_cust.clone()),
    );
    FormParams::encode_create_payment_intent_into(
        Money::from_minor(9_900, Currency::Usd),
        Some(&long_cust),
        &mut buf,
    );
    assert_eq!(buf, long_pi_body);
    FormParams::encode_confirm_payment_intent_into("pi_123", "pm_card_visa", None, &mut buf);
    assert_eq!(
        buf,
        "confirm=true&payment_intent=pi_123&payment_method=pm_card_visa"
    );
    FormParams::encode_confirm_payment_intent_into(
        "pi_123",
        "pm_card_visa",
        Some("https://shop.example/return?x=1"),
        &mut buf,
    );
    assert_eq!(
        buf,
        FormParams::encode_confirm_payment_intent(
            "pi_123",
            "pm_card_visa",
            Some("https://shop.example/return?x=1")
        )
    );
    FormParams::encode_create_refund_into("ch_999", None, RefundReason::Duplicate, &mut buf);
    assert_eq!(buf, "charge=ch_999&reason=duplicate");
    FormParams::encode_create_refund_into(
        "ch_999",
        Some(Money::from_minor(450, Currency::Usd)),
        RefundReason::Fraudulent,
        &mut buf,
    );
    assert_eq!(buf, "amount=450&charge=ch_999&reason=fraudulent");
    FormParams::encode_create_customer_into(None, None, &mut buf);
    assert!(buf.is_empty());
    FormParams::encode_create_customer_into(Some("a@b.com"), None, &mut buf);
    assert_eq!(buf, "email=a%40b.com");
    FormParams::encode_create_customer_into(None, Some("vip user"), &mut buf);
    assert_eq!(buf, "description=vip+user");
    FormParams::encode_create_customer_into(Some("a@b.com"), Some("vip user"), &mut buf);
    assert_eq!(buf, "description=vip+user&email=a%40b.com");
    let long_email: String = "u@".to_owned() + &"e=".repeat(120);
    let long_desc: String = "d ".repeat(120);
    assert_eq!(
        FormParams::encode_create_customer(Some(&long_email), Some(&long_desc)),
        {
            FormParams::encode_create_customer_into(Some(&long_email), Some(&long_desc), &mut buf);
            buf.clone()
        }
    );
    assert_eq!(FormParams::encode_create_customer(None, None), "");
    assert_eq!(
        FormParams::encode_create_customer(Some("x@y.io"), None),
        "email=x%40y.io"
    );
    assert_eq!(
        FormParams::encode_create_customer(None, Some("desc only")),
        "description=desc+only"
    );
    let sample_json: &str = r#" {
        "metadata": {"status": "nested_ignored", "tags": ["a", "b\"c", {"k": 1}]},
        "active": true,
        "id": "pi_3Qxyz987654321",
        "amount": 199900,
        "delta": -42,
        "currency": "usd",
        "status": "succeeded",
        "escaped": "line\nbreak",
        "esc\"key": "ignored",
        "latest_charge": null,
        "overflow": 99999999999999999999999999
    } "#;
    assert_eq!(
        PaymentIntent::extract_json_str_field(sample_json, "id"),
        Some("pi_3Qxyz987654321")
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(sample_json, "status"),
        Some("succeeded")
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(sample_json, "currency"),
        Some("usd")
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(sample_json, "escaped"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(sample_json, "latest_charge"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(sample_json, "missing"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(sample_json, "amount"),
        Some(199_900)
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(sample_json, "delta"),
        Some(-42)
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(sample_json, "status"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(sample_json, "overflow"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(r#"{"neg":-999999999999999999999999}"#, "neg"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(r#"{"k": -}"#, "k"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field("not_json", "id"),
        None
    );
    assert_eq!(PaymentIntent::extract_json_str_field("{", "id"), None);
    assert_eq!(PaymentIntent::extract_json_str_field("{123}", "id"), None);
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"id" "x"}"#, "id"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"id":"#, "id"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"id":"unterminated"#, "id"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":{"b":1,"id":"x"}"#, "id"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":{"b":"unterminated"#, "id"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":"#, "id"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(r#"{"a":123"#, "a"),
        Some(123)
    );
    assert_eq!(PaymentIntent::extract_json_i64_field(r#"{"a":"#, "a"), None);
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":123,"b":"ok"}"#, "b"),
        Some("ok")
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":123}"#, "b"),
        None
    );
    let long_esc_json: &str = r#"{"skip":"0123456789abcdef\"0123456789abcdef","target":"0123456789abcdef0123456789abcdef"}"#;
    assert_eq!(
        PaymentIntent::extract_json_str_field(long_esc_json, "target"),
        Some("0123456789abcdef0123456789abcdef")
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(
            r#"{"target":"0123456789abcdef0123456789abcdef"#,
            "target"
        ),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":"x\\y"}"#, "a"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":{"b":1"#, "id"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":123"#, "b"),
        None
    );
    assert_eq!(PaymentIntent::extract_json_str_field("", "id"), None);
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"a":1,"#, "b"),
        None
    );
    assert_eq!(PaymentIntent::extract_json_str_field(r#"{"a""#, "a"), None);
    assert_eq!(
        PaymentIntent::extract_json_str_field(r#"{"unterminated"#, "a"),
        None
    );
    assert_eq!(PaymentIntent::extract_json_i64_field("{}", "missing"), None);
    assert_eq!(
        PaymentIntent::extract_json_i64_field(r#"{"max":9223372036854775808}"#, "max"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(r#"{"min":-9223372036854775809}"#, "min"),
        None
    );
}

#[test]
fn test_stripe_pay_core_serialization_and_json_benchmark() {
    let iters: usize = 50_000;
    let money: Money = Money::from_minor(12_990, Currency::Usd);
    let mut buf: String = String::with_capacity(256);
    let t0: Instant = Instant::now();
    let mut acc: usize = 0;
    let mut i: usize = 0;
    while i < iters {
        let s: String = FormParams::encode_create_payment_intent(
            black_box(money),
            Some(String::from("cus_9Xyz45678901234")),
        );
        acc += s.len();
        i += 1;
    }
    let create_pi_owned_ns: f64 = t0.elapsed().as_nanos() as f64 / iters as f64;
    let t1: Instant = Instant::now();
    let mut j: usize = 0;
    while j < iters {
        FormParams::encode_create_payment_intent_into(
            black_box(money),
            Some(black_box("cus_9Xyz45678901234")),
            &mut buf,
        );
        acc += buf.len();
        j += 1;
    }
    let create_pi_into_ns: f64 = t1.elapsed().as_nanos() as f64 / iters as f64;
    let t2: Instant = Instant::now();
    let mut k: usize = 0;
    while k < iters {
        FormParams::encode_confirm_payment_intent_into(
            black_box("pi_3Qxyz98765432100"),
            black_box("pm_card_visa_12345"),
            Some(black_box("https://checkout.example.com/complete")),
            &mut buf,
        );
        acc += buf.len();
        k += 1;
    }
    let confirm_pi_into_ns: f64 = t2.elapsed().as_nanos() as f64 / iters as f64;
    let pi_json: &str = r#"{"id":"pi_3Qxyz98765432100","object":"payment_intent","amount":12990,"currency":"USD","status":"succeeded","next_action":"none","latest_charge":"ch_3Qxyz98765432100","customer":"cus_9Xyz45678901234"}"#;
    let t3: Instant = Instant::now();
    let mut m: usize = 0;
    while m < iters {
        let parsed: PaymentIntent = serde_json::from_str(black_box(pi_json)).unwrap();
        acc += parsed.get_id().len();
        m += 1;
    }
    let serde_pi_ns: f64 = t3.elapsed().as_nanos() as f64 / iters as f64;
    let t4: Instant = Instant::now();
    let mut n: usize = 0;
    while n < iters {
        let id: &str = PaymentIntent::extract_json_str_field(black_box(pi_json), "id").unwrap();
        let status: &str =
            PaymentIntent::extract_json_str_field(black_box(pi_json), "status").unwrap();
        let amt: i64 = PaymentIntent::extract_json_i64_field(black_box(pi_json), "amount").unwrap();
        acc += id.len() + status.len() + (amt as usize & 1);
        n += 1;
    }
    let scan_pi_ns: f64 = t4.elapsed().as_nanos() as f64 / iters as f64;
    assert!(acc > 0);
    println!(
        "[bench stripe-pay-core] create_pi_owned={create_pi_owned_ns:.2}ns/op create_pi_into={create_pi_into_ns:.2}ns/op confirm_pi_into={confirm_pi_into_ns:.2}ns/op serde_pi={serde_pi_ns:.2}ns/op zero_copy_scan={scan_pi_ns:.2}ns/op"
    );
}
