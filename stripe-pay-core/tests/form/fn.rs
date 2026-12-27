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
    let t5: Instant = Instant::now();
    let mut p: usize = 0;
    while p < iters {
        let (id_opt, status_opt, amt_opt): (Option<&str>, Option<&str>, Option<&str>) =
            PaymentIntent::extract_json_fields_3(black_box(pi_json), "id", "status", "amount");
        let id: &str = id_opt.unwrap();
        let status: &str = status_opt.unwrap();
        let amt: &str = amt_opt.unwrap();
        acc += id.len() + status.len() + amt.len();
        p += 1;
    }
    let single_pass_3_ns: f64 = t5.elapsed().as_nanos() as f64 / iters as f64;
    assert!(acc > 0);
    println!(
        "[bench stripe-pay-core] create_pi_owned={create_pi_owned_ns:.2}ns/op create_pi_into={create_pi_into_ns:.2}ns/op confirm_pi_into={confirm_pi_into_ns:.2}ns/op serde_pi={serde_pi_ns:.2}ns/op zero_copy_scan={scan_pi_ns:.2}ns/op single_pass_3={single_pass_3_ns:.2}ns/op"
    );
}

#[test]
fn test_extract_json_fields_2_and_3_comprehensive() {
    let pi_json: &str = r#"{"id":"pi_3Qxyz98765432100","object":"payment_intent","amount":12990,"currency":"USD","status":"succeeded","meta":{"nested":"val"},"arr":[1,2,3],"flag":true,"empty":null,"esc":"a\"b"}"#;
    assert_eq!(
        PaymentIntent::extract_json_fields_2(pi_json, "id", "status"),
        (Some("pi_3Qxyz98765432100"), Some("succeeded"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(pi_json, "status", "id"),
        (Some("succeeded"), Some("pi_3Qxyz98765432100"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(pi_json, "amount", "missing"),
        (Some("12990"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(pi_json, "missing", "currency"),
        (None, Some("USD"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(pi_json, "esc", "meta"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(pi_json, "arr", "flag"),
        (None, Some("true"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(pi_json, "empty", "id"),
        (Some("null"), Some("pi_3Qxyz98765432100"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(pi_json, "id", "status", "amount"),
        (
            Some("pi_3Qxyz98765432100"),
            Some("succeeded"),
            Some("12990")
        )
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(pi_json, "currency", "id", "flag"),
        (Some("USD"), Some("pi_3Qxyz98765432100"), Some("true"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(pi_json, "missing", "esc", "status"),
        (None, None, Some("succeeded"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(pi_json, "meta", "arr", "amount"),
        (None, None, Some("12990"))
    );
    let spaced: &str = "  { \n \"a\" : \"0123456789abcdef0123456789abcdef0123456789abcdef\" , \"b\" : -42 , \"c\" : \"ok\" } ";
    assert_eq!(
        PaymentIntent::extract_json_fields_3(spaced, "a", "b", "c"),
        (
            Some("0123456789abcdef0123456789abcdef0123456789abcdef"),
            Some("-42"),
            Some("ok")
        )
    );
    let dup: &str = r#"{"k":"first","k":"second","m":"v"}"#;
    assert_eq!(
        PaymentIntent::extract_json_fields_2(dup, "k", "m"),
        (Some("first"), Some("v"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(dup, "k", "k", "m"),
        (Some("first"), Some("second"), Some("v"))
    );
    let long_esc: &str = r#"{"skip":"0123456789abcdef0123456789abcdef\"0123456789abcdef0123456789abcdef","k1":"v1","k2":"v2"}"#;
    assert_eq!(
        PaymentIntent::extract_json_fields_2(long_esc, "k1", "k2"),
        (Some("v1"), Some("v2"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2("", "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2("[]", "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2("{}", "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2("{123}", "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a" "x"}"#, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a":"#, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a":"unterm"#, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"x":{"a":1"#, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a":1,"#, "a", "b"),
        (Some("1"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a":1,"b":"#, "a", "b"),
        (Some("1"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a":1,"b":"u"#, "a", "b"),
        (Some("1"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a":"x\"y","b":"ok"}"#, "a", "b"),
        (None, Some("ok"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a\"b":"1","c":"2"}"#, "a\"b", "c"),
        (None, Some("2"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3("", "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":"1","b":"2"#, "a", "b", "c"),
        (Some("1"), None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":1,"b":2,"c":"#, "a", "b", "c"),
        (Some("1"), Some("2"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":1,"b":"2","c":"ok"}"#, "a", "b", "c"),
        (Some("1"), Some("2"), Some("ok"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":1,"b":"2","c":"x\"y"}"#, "a", "b", "c"),
        (Some("1"), Some("2"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":1,"b":"2","c":{}}"#, "a", "b", "c"),
        (Some("1"), Some("2"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":1,"b":{},"c":"ok"}"#, "a", "b", "c"),
        (Some("1"), None, Some("ok"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":"u"#, "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"x":"u"#, "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":{},"b":"2","c":"3"}"#, "a", "b", "c"),
        (None, Some("2"), Some("3"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":"x","b":"y","c":"z"}"#, "z", "y", "a"),
        (None, None, Some("x"))
    );
    let key_lens: &str = r#"{"":"e","a":"1","bc":"2","def":"3","ghij":"4","klmno":"5","pqrstuvw":"8","0123456789abcdef":"16","0123456789abcdef01234567":"24"}"#;
    assert_eq!(
        PaymentIntent::extract_json_fields_3(key_lens, "", "a", "bc"),
        (Some("e"), Some("1"), Some("2"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(key_lens, "def", "ghij", "klmno"),
        (Some("3"), Some("4"), Some("5"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(
            key_lens,
            "pqrstuvw",
            "0123456789abcdef",
            "0123456789abcdef01234567"
        ),
        (Some("8"), Some("16"), Some("24"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(
            key_lens,
            "0123456789abcdef0123456X",
            "0123456789abcdeX01234567",
            "X123456789abcdef01234567"
        ),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(key_lens, "bX", "ghXX", "deX"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a":"1","b":"2"}"#, "x", "b"),
        (None, Some("2"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a":123"#, "a", "b"),
        (Some("123"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"unterm"#, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"a""#, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"x":"#, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":123"#, "a", "b", "c"),
        (Some("123"), None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":1,"#, "a", "b", "c"),
        (Some("1"), None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3("{123}", "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"unterm"#, "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a""#, "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a" 1}"#, "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":"#, "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"b":"2","c":"3","a":"1"}"#, "a", "b", "c"),
        (Some("1"), Some("2"), Some("3"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":"1","c":"3","b":"2"}"#, "a", "b", "c"),
        (Some("1"), Some("2"), Some("3"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a":1,"b":"#, "a", "b", "c"),
        (Some("1"), None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"x":"#, "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"x":"unterm"#, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3("[]", "a", "b", "c"),
        (None, None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"a\"b":"1","c":"2"}"#, "a\"b", "x", "c"),
        (None, None, Some("2"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"x":{"y":1"#, "a", "b", "c"),
        (None, None, None)
    );
}

#[test]
fn test_percent_encode_neon_64_16_8_and_long_fused_scan_r56() {
    let clean_8: &str = "abcd1234";
    assert_eq!(FormField::percent_encode(clean_8), clean_8);
    let space_8: &str = "ab cd ef";
    assert_eq!(FormField::percent_encode(space_8), "ab+cd+ef");
    let dirty_8: &str = "ab&cd=ef";
    assert_eq!(FormField::percent_encode(dirty_8), "ab%26cd%3Def");
    let clean_72: String = "a".repeat(72);
    assert_eq!(FormField::percent_encode(&clean_72), clean_72);
    let dirty_lane0: String = format!("&{}", "a".repeat(63));
    assert_eq!(
        FormField::percent_encode(&dirty_lane0),
        format!("%26{}", "a".repeat(63))
    );
    let dirty_lane1: String = format!("{}&{}", "a".repeat(16), "b".repeat(47));
    assert_eq!(
        FormField::percent_encode(&dirty_lane1),
        format!("{}%26{}", "a".repeat(16), "b".repeat(47))
    );
    let dirty_lane2: String = format!("{}&{}", "a".repeat(32), "b".repeat(31));
    assert_eq!(
        FormField::percent_encode(&dirty_lane2),
        format!("{}%26{}", "a".repeat(32), "b".repeat(31))
    );
    let dirty_lane3: String = format!("{}&{}", "a".repeat(48), "b".repeat(15));
    assert_eq!(
        FormField::percent_encode(&dirty_lane3),
        format!("{}%26{}", "a".repeat(48), "b".repeat(15))
    );
    let long_clean_400: String = "x".repeat(400);
    assert_eq!(FormField::percent_encode(&long_clean_400), long_clean_400);
    let long_space_in_64: String = format!("{} {}", "x".repeat(20), "y".repeat(380));
    assert_eq!(
        FormField::percent_encode(&long_space_in_64),
        format!("{}+{}", "x".repeat(20), "y".repeat(380))
    );
    let long_space_in_tail: String = format!("{} ", "x".repeat(390));
    assert_eq!(
        FormField::percent_encode(&long_space_in_tail),
        format!("{}+", "x".repeat(390))
    );
    let long_escape_tail: String = format!("{}&", "x".repeat(390));
    assert_eq!(
        FormField::percent_encode(&long_escape_tail),
        format!("{}%26", "x".repeat(390))
    );
    let long_escape_mid: String = format!("{}={} {}", "a".repeat(200), "b".repeat(180), "c");
    assert_eq!(
        FormField::percent_encode(&long_escape_mid),
        format!("{}%3D{}+c", "a".repeat(200), "b".repeat(180))
    );
    let mut wide_params: FormParams = FormParams::new();
    let mut idx: usize = 0;
    while idx < 18 {
        wide_params.set(format!("k{idx:02}"), "v".repeat(30));
        idx += 1;
    }
    let encoded_wide: String = wide_params.encode();
    assert!(encoded_wide.contains("k00="));
}

#[test]
fn test_payment_intent_prefix_xor_compound_skip_i64_overflow_and_card_brands_r59() {
    let nested_clean: String = format!(
        "{{\"nested\":{{\"a\":\"{}\",\"b\":[1,2,{{\"c\":\"{}\"}}]}},\"amount\":9223372036854775807,\"neg\":-9223372036854775808,\"ovf\":99999999999999999999,\"novf\":-99999999999999999999,\"status\":\"succeeded\"}}",
        "x".repeat(70),
        "y".repeat(80)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_clean, "status"),
        Some("succeeded")
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(&nested_clean, "amount"),
        Some(i64::MAX)
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(&nested_clean, "neg"),
        Some(i64::MIN)
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(&nested_clean, "ovf"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_i64_field(&nested_clean, "novf"),
        None
    );
    let (s_val, a_val, n_val): (Option<&str>, Option<&str>, Option<&str>) =
        PaymentIntent::extract_json_fields_3(&nested_clean, "status", "amount", "nested");
    assert_eq!(s_val, Some("succeeded"));
    assert_eq!(a_val, Some("9223372036854775807"));
    assert_eq!(n_val, None);
    let nested_bslash_outside: String = format!(
        "{{\"nested\":{{\"k\":\"a\\\"b\",\"arr\":[{{\"z\":\"{}\"}}]}},\"tail\":\"ok\"}}",
        "m".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_bslash_outside, "tail"),
        Some("ok")
    );
    let nested_bslash_in_str: String = format!(
        "{{\"nested\":{{\"long\":\"{}\\\"end\"}},\"tail\":\"ok2\"}}",
        "p".repeat(66)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_bslash_in_str, "tail"),
        Some("ok2")
    );
    let nested_tail_in_str: String = format!(
        "{{\"nested\":{{\"long\":\"{}\"}},\"tail\":\"ok3\"}}",
        "q".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_tail_in_str, "tail"),
        Some("ok3")
    );
    let nested_bslash_unclosed: String = format!("{{\"nested\":{{\"k\":\"{}\\\"", "r".repeat(66));
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_bslash_unclosed, "tail"),
        None
    );
    let nested_bslash_close_inside: String = format!(
        "{{\"nested\":{{\"a\":\"x\\\"y\"}},\"pad\":\"{}\",\"tail\":\"ok4\"}}",
        "w".repeat(80)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_bslash_close_inside, "tail"),
        Some("ok4")
    );
    let nested_unclosed_tail: String = format!("{{\"nested\":{{\"a\":\"{}\"", "z".repeat(70));
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_unclosed_tail, "tail"),
        None
    );
    let nested_short_tail: &str = r#"{"nested":{"a":"b","c":[1,2]},"tail":"ok5"}"#;
    assert_eq!(
        PaymentIntent::extract_json_str_field(nested_short_tail, "tail"),
        Some("ok5")
    );
    let nested_bslash_unclosed_direct: String =
        format!("{{\"nested\":{{\"a\":\"x\\\"{}", "u".repeat(80));
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_bslash_unclosed_direct, "tail"),
        None
    );
    let nested_i64_eof: &str = r#"{"n":1234567890123456789"#;
    assert_eq!(
        PaymentIntent::extract_json_i64_field(nested_i64_eof, "n"),
        Some(1_234_567_890_123_456_789)
    );
    let nested_i64_neg_eof: &str = r#"{"n":-1234567890123456789"#;
    assert_eq!(
        PaymentIntent::extract_json_i64_field(nested_i64_neg_eof, "n"),
        Some(-1_234_567_890_123_456_789)
    );
    let nested_empty_val: &str = r#"{"a":"#;
    assert_eq!(
        PaymentIntent::extract_json_str_field(nested_empty_val, "a"),
        None
    );
    assert_eq!("abcd".parse::<CardBrand>().unwrap(), CardBrand::Other);
    assert_eq!("abcdefgh".parse::<CardBrand>().unwrap(), CardBrand::Other);
    assert_eq!("xyz".parse::<CardBrand>().unwrap(), CardBrand::Other);
    assert_eq!("abcdef".parse::<CardBrand>().unwrap(), CardBrand::Other);
    assert_eq!("abcdefghij".parse::<CardBrand>().unwrap(), CardBrand::Other);
    let nested_cross_block_esc: String = format!(
        "{{\"nested\":{{\"s\":\"{}\\\"tail{}\"}},\"status\":\"succeeded\"}}",
        "x".repeat(70),
        "y".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_cross_block_esc, "status"),
        Some("succeeded")
    );
    let nested_cross_block_unclosed: String = format!(
        "{{\"nested\":{{\"s\":\"{}\\\"unclosed{}",
        "x".repeat(70),
        "y".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_cross_block_unclosed, "status"),
        None
    );
}

#[test]
fn test_json_scan_string_cached_unterminated_and_wanted_lens_r61() {
    let unterm_64: String = format!("{{\"a\":\"{}", "x".repeat(70));
    assert_eq!(PaymentIntent::extract_json_str_field(&unterm_64, "a"), None);
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&unterm_64, "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&unterm_64, "a", "b", "c"),
        (None, None, None)
    );
    let long_key: String = "k".repeat(70);
    let doc_long_key: String = format!(
        "{{\"{long_key}\":\"v_long\",\"pad\":\"{}\",\"tail\":\"ok_tail\",\"esc\":\"a\\\"b\"}}",
        "p".repeat(60)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&doc_long_key, &long_key, "tail"),
        (Some("v_long"), Some("ok_tail"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&doc_long_key, &long_key, "tail", "esc"),
        (Some("v_long"), Some("ok_tail"), None)
    );
}

#[test]
fn test_stripe_pay_core_simd_json_key_search_and_hoisted_form_r63() {
    let mut params: FormParams = FormParams::new();
    params.set("z_clean_16_key__".to_owned(), "abcdefghijklmnop".to_owned());
    params.set(
        "metadata[order_id]".to_owned(),
        "value with spaces & 100%".to_owned(),
    );
    params.set("currency".to_owned(), "a[b]cdefg".to_owned());
    params.set("ab%d".to_owned(), "xy%z".to_owned());
    params.set("k1".to_owned(), "usd".to_owned());
    let mut out: String = String::new();
    params.encode_into(&mut out);
    assert!(out.contains("z_clean_16_key__=abcdefghijklmnop"));
    assert!(out.contains("metadata%5Border_id%5D=value+with+spaces+%26+100%25"));
    assert!(out.contains("currency=a%5Bb%5Dcdefg"));
    assert!(out.contains("ab%25d=xy%25z"));
    assert!(out.contains("k1=usd"));
    let mut sorted_params: FormParams = FormParams::new();
    sorted_params.set("a_clean_16_key__".to_owned(), "0123456789abcdef".to_owned());
    sorted_params.set("b_dirty_8".to_owned(), "a[b]cdefg".to_owned());
    sorted_params.encode_into(&mut out);
    assert_eq!(
        out,
        "a_clean_16_key__=0123456789abcdef&b_dirty_8=a%5Bb%5Dcdefg"
    );
    let nested_and_val: String = format!(
        "{{\"note\":\"status\",\"status_code\":\"200\",\"secret\":\"x\",\"nested\":{{\"status\":\"inner\",\"arr\":[1,2]}},\"pad\":\"{}\",\"status\":\"outer\"}}    {}",
        "p".repeat(60),
        " ".repeat(64)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_and_val, "status"),
        Some("outer")
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_and_val, "missing_key"),
        None
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_and_val, ""),
        None
    );
    let esc_value_not_key: String = format!(
        "{{\"a\":\"a\\\\b\",\"note\":\"target\",\"nested\":{{\"target\":\"inner\"}},\"pad\":\"{}\"}}",
        "q".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&esc_value_not_key, "target"),
        None
    );
    let esc_unterm: String = format!("{{\"a\":\"a\\\\b\",\"unterm\":\"{}", "z".repeat(70));
    assert_eq!(
        PaymentIntent::extract_json_str_field(&esc_unterm, "missing"),
        None
    );
    let cross_tail_str: String = format!("{{\"big\":\"{}\",\"status\":\"ok\"}}", "m".repeat(75));
    assert_eq!(
        PaymentIntent::extract_json_str_field(&cross_tail_str, "status"),
        Some("ok")
    );
    let nested_cross_esc_fields2: String = format!(
        "{{\"nested\":{{\"s\":\"{}\\\"tail{}\"}},\"id\":\"pi_1\",\"status\":\"ok\"}}",
        "x".repeat(70),
        "y".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&nested_cross_esc_fields2, "id", "status"),
        (Some("pi_1"), Some("ok"))
    );
    let nested_cross_unclosed_f2: String = format!(
        "{{\"nested\":{{\"s\":\"{}\\\"unclosed{}",
        "x".repeat(70),
        "y".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&nested_cross_unclosed_f2, "id", "status"),
        (None, None)
    );
    let scalar_err_f2: &str = r#"{"a":{"nested_unclosed":1"#;
    assert_eq!(
        PaymentIntent::extract_json_fields_2(scalar_err_f2, "a", "b"),
        (None, None)
    );
    let short_esc_key: &str = r#"{"k\u0061":1,"b":"ok"}"#;
    assert_eq!(
        PaymentIntent::extract_json_str_field(short_esc_key, "b"),
        Some("ok")
    );
    let long_key_eof: String = format!("{{\"pad\":\"{}\",\"status\"", "p".repeat(48));
    assert_eq!(long_key_eof.len(), 66);
    assert_eq!(
        PaymentIntent::extract_json_str_field(&long_key_eof, "status"),
        None
    );
    let huge_target_key: String = format!("s{}", "x".repeat(250));
    assert_eq!(
        PaymentIntent::extract_json_str_field(&nested_and_val, &huge_target_key),
        None
    );
    let esc_key_at_eof: String = format!(
        "{{\"a\":\"a\\\\b\",\"pad\":\"{}\",\"target\"",
        "r".repeat(60)
    );
    assert_eq!(
        PaymentIntent::extract_json_str_field(&esc_key_at_eof, "target"),
        None
    );
    let nested_esc_block0: String = format!(
        "{{\"nested\":{{\"a\":\"x\\\"y\",\"sub\":[{{\"z\":1}}],\"pad\":\"{}\"}},\"id\":\"pi_2\",\"status\":\"ok\"}}",
        "w".repeat(60)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&nested_esc_block0, "id", "status"),
        (Some("pi_2"), Some("ok"))
    );
    let nested_tail_in_str: String = format!(
        "{{\"nested\":{{\"s\":\"{}\"}},\"id\":\"pi_3\",\"status\":\"ok\"}}",
        "t".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&nested_tail_in_str, "id", "status"),
        (Some("pi_3"), Some("ok"))
    );
}

#[test]
fn test_stripe_pay_core_form_hoisted_64b_and_simd_multi_fields_r66() {
    let mut big_form: FormParams = FormParams::new();
    big_form.set("a_clean_72".to_owned(), "a".repeat(72));
    big_form.set("b_dirty0".to_owned(), format!("&{}", "a".repeat(63)));
    big_form.set(
        "c_dirty1".to_owned(),
        format!("{}&{}", "a".repeat(16), "b".repeat(47)),
    );
    big_form.set(
        "d_dirty2".to_owned(),
        format!("{}&{}", "a".repeat(32), "b".repeat(31)),
    );
    big_form.set(
        "e_dirty3".to_owned(),
        format!("{}&{}", "a".repeat(48), "b".repeat(15)),
    );
    let mut out: String = String::new();
    big_form.encode_into(&mut out);
    assert_eq!(out, big_form.encode());
    let mut many_unsorted: FormParams = FormParams::new();
    let mut k_idx: usize = 20;
    while k_idx > 0 {
        k_idx -= 1;
        many_unsorted.set(format!("field_{k_idx:02}"), format!("val {k_idx}&ok"));
    }
    let enc_many: String = many_unsorted.encode();
    many_unsorted.encode_into(&mut out);
    assert_eq!(out, enc_many);
    let mut small_unsorted: FormParams = FormParams::new();
    small_unsorted.set("z_key".to_owned(), "v1".to_owned());
    small_unsorted.set("a_key".to_owned(), "v2".to_owned());
    assert_eq!(small_unsorted.encode(), "a_key=v2&z_key=v1");
    let mut small_sorted: FormParams = FormParams::new();
    small_sorted.set("a_key".to_owned(), "v1".to_owned());
    small_sorted.set("b_key".to_owned(), "v2".to_owned());
    assert_eq!(small_sorted.encode(), "a_key=v1&b_key=v2");
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&"x".repeat(80), "a", "b"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&"x".repeat(80), "a", "b", "c"),
        (None, None, None)
    );
    let multi_doc: String = format!(
        "{{\"note\":\"status\",\"nested\":{{\"status\":\"inner\",\"amount\":1}},\"pad\":\"{}\",\"amount\":4200,\"currency\":\"usd\",\"status\":\"succeeded\",\"amount\":9999}}   {}",
        "p".repeat(64),
        " ".repeat(64)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&multi_doc, "currency", "status"),
        (Some("usd"), Some("succeeded"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&multi_doc, "amount", "currency", "status"),
        (Some("4200"), Some("usd"), Some("succeeded"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&multi_doc, "missing1", "missing2", "missing3"),
        (None, None, None)
    );
    let esc_doc: String = format!(
        "{{\"e\":\"a\\\\b\",\"nested\":{{\"k1\":\"inner\",\"arr\":[1,2]}},\"k1\":\"v1\",\"k2\":true,\"k3\":{{\"x\":1}},\"pad\":\"{}\"}}",
        "q".repeat(64)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&esc_doc, "k1", "k2", "k3"),
        (Some("v1"), Some("true"), None)
    );
    let esc_doc_2: String = format!(
        "{{\"e\":\"a\\\\b\",\"val_not_key\":\"k1\",\"k1\":\"v1\",\"k2\":\"v2\"}}   {}",
        " ".repeat(64)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&esc_doc_2, "k1", "k2"),
        (Some("v1"), Some("v2"))
    );
    let esc_unterm_key: String = format!("{{\"e\":\"a\\\\b\",\"unterm\":\"{}", "z".repeat(70));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&esc_unterm_key, "k1", "k2"),
        (None, None)
    );
    let esc_unterm_val: String = format!("{{\"e\":\"a\\\\b\",\"k1\":\"{}", "z".repeat(70));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&esc_unterm_val, "k1", "k2"),
        (None, None)
    );
    let clean_unterm_val: String = format!(
        "{{\"pad\":\"{}\",\"k1\":\"{}",
        "p".repeat(40),
        "z".repeat(40)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&clean_unterm_val, "k1", "k2"),
        (None, None)
    );
    let clean_empty_val: String = format!("{{\"pad\":\"{}\",\"k1\":", "p".repeat(56));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&clean_empty_val, "k1", "k2"),
        (None, None)
    );
    let clean_esc_val: String = format!(
        "{{\"pad\":\"{}\",\"k1\":\"x\\\"y\",\"k2\":123}}",
        "p".repeat(50)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&clean_esc_val, "k1", "k2"),
        (None, Some("123"))
    );
    let tail_unterm_str: String = format!("{{\"big\":\"{}", "m".repeat(70));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&tail_unterm_str, "k1", "k2"),
        (None, None)
    );
    let tail_found_k3: String = format!(
        "{{\"pad\":\"{}\",\"k1\":\"v1\",\"k2\":\"v2\",\"k3\":\"v3\"}}",
        "m".repeat(66)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&tail_found_k3, "k1", "k2", "k3"),
        (Some("v1"), Some("v2"), Some("v3"))
    );
    let esc_close_early: String = format!("{{\"e\":\"a\\\\b\"}}   {}", " ".repeat(70));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&esc_close_early, "k1", "k2"),
        (None, None)
    );
    let eof_prim: String = format!("{{\"pad\":\"{}\",\"k1\":42", "p".repeat(56));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&eof_prim, "k1", "k2"),
        (Some("42"), None)
    );
    let key_at_eof_64: String = format!("{{\"pad\":\"{}\",\"k1\"", "p".repeat(48));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&key_at_eof_64, "k1", "k2"),
        (None, None)
    );
    let dup_in_clean: String = format!(
        "{{\"k1\":\"a\",\"k1\":\"b\",\"k2\":\"c\",\"k2\":\"d\",\"pad\":\"{}\"}}",
        "p".repeat(56)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&dup_in_clean, "k1", "k2"),
        (Some("a"), Some("c"))
    );
    let dup_in_esc: String = format!(
        "{{\"e\":\"a\\\\b\",\"k1\":\"a\",\"k1\":\"b\",\"k2\":\"c\",\"k2\":\"d\",\"pad\":\"{}\"}}",
        "p".repeat(56)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&dup_in_esc, "k1", "k2", "k3"),
        (Some("a"), Some("c"), None)
    );
    let compound_unterm: String = format!("{{\"pad\":\"{}\",\"k1\":{{\"x\":1", "p".repeat(48));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&compound_unterm, "k1", "k2"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&" ".repeat(70), "k1", "k2"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&multi_doc, "", "status"),
        (None, Some("succeeded"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&multi_doc, "currency", ""),
        (Some("usd"), None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&multi_doc, "", "currency", "status"),
        (None, Some("usd"), Some("succeeded"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&multi_doc, "amount", "", "status"),
        (Some("4200"), None, Some("succeeded"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&multi_doc, "amount", "currency", ""),
        (Some("4200"), Some("usd"), None)
    );
    let esc_key_eof: String = format!("{{\"e\":\"a\\\\b\",\"pad\":\"{}\",\"k1\"", "p".repeat(52));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&esc_key_eof, "k1", "k2"),
        (None, None)
    );
    let quote_at_63: String = format!("{{\"p\":\"{}\",\"k", "a".repeat(55));
    assert_eq!(quote_at_63.len(), 65);
    assert_eq!(
        PaymentIntent::extract_json_fields_3(&quote_at_63, "k1", "k2", "k3"),
        (None, None, None)
    );
    let clean_key_eof_ws: String = format!("{{\"p\":\"{}\",\"k1\"   ", "a".repeat(51));
    assert_eq!(clean_key_eof_ws.len(), 66);
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&clean_key_eof_ws, "k1", "k2"),
        (None, None)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"b":1,"a":2}"#, "a", "b"),
        (Some("2"), Some("1"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"b":1,"b":2,"a":3}"#, "a", "b"),
        (Some("3"), Some("1"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(r#"{"x":123,"a":1,"b":2}"#, "a", "b"),
        (Some("1"), Some("2"))
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_3(r#"{"x":123,"a":1,"b":2,"c":3}"#, "a", "b", "c"),
        (Some("1"), Some("2"), Some("3"))
    );
}

#[test]
fn test_json_simd_escape_carry_and_compound_open_str_r67() {
    let carry_clean_next: String = format!(
        "{{\"a\":\"{}\\\"\",\"pad\":\"{}\",\"status\":\"succeeded\"}}",
        "x".repeat(58),
        "y".repeat(64)
    );
    assert_eq!(carry_clean_next.as_bytes()[64], b'\\');
    assert_eq!(
        PaymentIntent::extract_json_str_field(&carry_clean_next, "status"),
        Some("succeeded")
    );
    let compound_open_tail: String = format!(
        "{{\"nested\":{{\"a\":\"{}\"}},\"id\":\"pi_ok\"}}",
        "z".repeat(70)
    );
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&compound_open_tail, "nested", "id"),
        (None, Some("pi_ok"))
    );
    let compound_unterminated: String = format!("{{\"nested\":{{\"a\":\"{}", "z".repeat(70));
    assert_eq!(
        PaymentIntent::extract_json_fields_2(&compound_unterminated, "nested", "id"),
        (None, None)
    );
}

#[test]
fn test_encode_create_pi_direct_and_into_capacity_r87() {
    let money: Money = Money::from_minor(4999, Currency::Usd);
    let no_cust: String = FormParams::encode_create_payment_intent(money, None);
    assert_eq!(no_cust, "amount=4999&currency=USD");
    let mut fresh: String = String::new();
    FormParams::encode_create_payment_intent_into(money, None, &mut fresh);
    assert_eq!(fresh, no_cust);
    let mut reused: String = String::with_capacity(128);
    FormParams::encode_create_payment_intent_into(money, Some("cus_123"), &mut reused);
    assert_eq!(reused, "amount=4999&currency=USD&customer=cus_123");
    let mut refund_fresh: String = String::new();
    FormParams::encode_create_refund_into(
        "ch_123",
        Some(money),
        RefundReason::RequestedByCustomer,
        &mut refund_fresh,
    );
    let mut refund_reused: String = String::with_capacity(128);
    FormParams::encode_create_refund_into(
        "ch_123",
        Some(money),
        RefundReason::RequestedByCustomer,
        &mut refund_reused,
    );
    assert_eq!(refund_fresh, refund_reused);
    let mut confirm_fresh: String = String::new();
    FormParams::encode_confirm_payment_intent_into("pi_1", "pm_1", None, &mut confirm_fresh);
    let mut confirm_reused: String = String::with_capacity(128);
    FormParams::encode_confirm_payment_intent_into("pi_1", "pm_1", None, &mut confirm_reused);
    assert_eq!(confirm_fresh, confirm_reused);
}

#[test]
fn test_direct_form_encoders_and_card_brand_packed_r93() {
    let neg_money: Money = Money::from_minor(-42, Currency::Usd);
    let tiny_money: Money = Money::from_minor(5, Currency::Jpy);
    assert_eq!(
        FormParams::encode_create_payment_intent(
            neg_money,
            Some(String::from("cus_0123456789abcdef"))
        ),
        "amount=-42&currency=USD&customer=cus_0123456789abcdef"
    );
    assert_eq!(
        FormParams::encode_create_payment_intent(
            tiny_money,
            Some(String::from("cus/dirty?0123456789abcdef"))
        ),
        "amount=5&currency=JPY&customer=cus%2Fdirty%3F0123456789abcdef"
    );
    assert_eq!(
        FormParams::encode_create_payment_intent(
            tiny_money,
            Some(String::from("cus 0123456789abcdef0123"))
        ),
        "amount=5&currency=JPY&customer=cus+0123456789abcdef0123"
    );
    assert_eq!(
        FormParams::encode_create_payment_intent(
            tiny_money,
            Some(String::from("cus_0123456789ab")),
        ),
        "amount=5&currency=JPY&customer=cus_0123456789ab"
    );
    assert_eq!(
        FormParams::encode_create_payment_intent(tiny_money, Some(String::from("a/b"))),
        "amount=5&currency=JPY&customer=a%2Fb"
    );
    assert_eq!(
        FormParams::encode_create_refund(
            "ch_0123456789abcdef01234567",
            Some(Money::from_minor(12345, Currency::Usd)),
            RefundReason::Duplicate,
        ),
        "amount=12345&charge=ch_0123456789abcdef01234567&reason=duplicate"
    );
    assert_eq!(
        FormParams::encode_create_refund("ch/bad?1", None, RefundReason::Fraudulent),
        "charge=ch%2Fbad%3F1&reason=fraudulent"
    );
    assert_eq!(
        FormParams::encode_confirm_payment_intent(
            "pi_0123456789abcdef0123",
            "pm_0123456789abcdef0123",
            None,
        ),
        "confirm=true&payment_intent=pi_0123456789abcdef0123&payment_method=pm_0123456789abcdef0123"
    );
    assert_eq!(
        FormParams::encode_confirm_payment_intent("pi/bad", "pm_ok", None),
        "confirm=true&payment_intent=pi%2Fbad&payment_method=pm_ok"
    );
    assert_eq!(
        FormParams::encode_confirm_payment_intent("pi_ok", "pm/bad", None),
        "confirm=true&payment_intent=pi_ok&payment_method=pm%2Fbad"
    );
    let long_url: String = format!("https://example.com/{}", "a".repeat(220));
    let slow_confirm: String =
        FormParams::encode_confirm_payment_intent("pi_ok", "pm_ok", Some(&long_url));
    assert!(slow_confirm.contains("return_url=https%3A%2F%2Fexample.com%2F"));
    let brand_cases: [(&str, CardBrand); 15] = [
        ("jcb", CardBrand::Jcb),
        ("jcx", CardBrand::Other),
        ("visa", CardBrand::Visa),
        ("amex", CardBrand::Amex),
        ("xxxx", CardBrand::Other),
        ("diners", CardBrand::Diners),
        ("dinexx", CardBrand::Other),
        ("xxxxxx", CardBrand::Other),
        ("discover", CardBrand::Discover),
        ("unionpay", CardBrand::Unionpay),
        ("xxxxxxxx", CardBrand::Other),
        ("mastercard", CardBrand::Mastercard),
        ("mastercxxd", CardBrand::Other),
        ("mastercaxx", CardBrand::Other),
        ("unknown", CardBrand::Other),
    ];
    for (raw, expected) in brand_cases {
        assert_eq!(raw.parse::<CardBrand>().unwrap(), expected);
    }
}

#[test]
fn test_direct_one_to_one_form_encode_and_customer_desc_r96() {
    assert_eq!(FormField::percent_encode(""), "");
    assert_eq!(
        FormField::percent_encode("clean value 0123456789abcdef_tail"),
        "clean+value+0123456789abcdef_tail"
    );
    assert_eq!(
        FormField::percent_encode("dirty&val=100%"),
        "dirty%26val%3D100%25"
    );
    assert_eq!(
        FormParams::encode_create_customer(None, Some("VIP customer order 42")),
        "description=VIP+customer+order+42"
    );
    assert_eq!(
        FormParams::encode_create_customer(None, Some("VIP & order=42%")),
        "description=VIP+%26+order%3D42%25"
    );
    assert_eq!(FormParams::encode_create_customer(None, None), "");
    let sorted_clean: String = FormParams::new()
        .with(
            String::from("alpha_key_0123456789"),
            String::from("clean value 0123456789"),
        )
        .with(String::from("beta_key"), String::from("ok_val"))
        .encode();
    assert_eq!(
        sorted_clean,
        "alpha_key_0123456789=clean+value+0123456789&beta_key=ok_val"
    );
    let unsorted_dirty: String = FormParams::new()
        .with(
            String::from("zebra_key_0123456789"),
            String::from("val=1&x=2"),
        )
        .with(String::from("alpha_key"), String::from("plain"))
        .encode();
    assert_eq!(
        unsorted_dirty,
        "alpha_key=plain&zebra_key_0123456789=val%3D1%26x%3D2"
    );
}

#[test]
fn test_expand_key_all_digits_and_form_clone_r99() {
    let cases: [usize; 12] = [0, 7, 9, 10, 42, 99, 100, 512, 999, 1000, 9999, 10_000];
    for idx in cases {
        assert_eq!(FormField::expand_key(idx), format!("expand[{idx}]"));
    }
    assert_eq!(FormField::expand_key(123_456), "expand[123456]");
    assert_eq!(FormField::expand_key(1_000_000), "expand[1000000]");
    assert_eq!(FormField::expand_key(98_765_432), "expand[98765432]");
    let empty_clone: FormParams = FormParams::new().clone();
    assert!(empty_clone.is_empty());
    let mut inline_fp: FormParams = FormParams::new();
    for i in 0..5usize {
        inline_fp.set(format!("k{i}"), format!("v{i}"));
    }
    assert_eq!(inline_fp.clone(), inline_fp);
    let mut heap_fp: FormParams = FormParams::new();
    for i in 0..14usize {
        heap_fp.set(format!("k{i:02}"), format!("v{i:02}"));
    }
    assert_eq!(heap_fp.clone(), heap_fp);
}
