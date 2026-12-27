use super::*;

const SECRET: &str = "whsec_test_secret";
const PAYLOAD: &str = "{\"id\":\"evt_1\",\"type\":\"payment_intent.succeeded\"}";

#[test]
fn signature_header_yields_the_signed_timestamp_and_digest() {
    let event: WebhookEvent =
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::from("abc123"));
    let header: String = "t=1614556800,v1=abc123".to_string();
    let parsed: WebhookEvent = match WebhookEvent::parse_signature_header(&header, PAYLOAD) {
        Ok(value) => value,
        Err(reason) => panic!("unexpected rejection: {reason}"),
    };
    assert_eq!(parsed.get_timestamp(), event.get_timestamp());
    assert_eq!(parsed.get_signature(), event.get_signature());
    assert_eq!(parsed.get_payload(), event.get_payload());
}

#[test]
fn signature_header_ignores_the_legacy_v0_scheme() {
    let header: String = String::from("t=1614556800,v0=stale,v1=current");
    let parsed: WebhookEvent = match WebhookEvent::parse_signature_header(&header, PAYLOAD) {
        Ok(value) => value,
        Err(reason) => panic!("unexpected rejection: {reason}"),
    };
    assert_eq!(parsed.get_signature(), "current");
}

#[test]
fn signature_header_without_a_v1_digest_is_rejected() {
    let header: String = String::from("t=1614556800,v0=stale");
    let outcome: Result<WebhookEvent, WebhookError> =
        WebhookEvent::parse_signature_header(&header, PAYLOAD);
    assert_eq!(outcome, Err(WebhookError::MissingSignature));
}

#[test]
fn signature_header_without_a_timestamp_is_rejected() {
    let header: String = String::from("v1=abc123");
    let outcome: Result<WebhookEvent, WebhookError> =
        WebhookEvent::parse_signature_header(&header, PAYLOAD);
    assert_eq!(outcome, Err(WebhookError::MissingSignature));
}

#[test]
fn signature_header_rejects_a_non_numeric_timestamp() {
    let header: String = String::from("t=not-a-number,v1=abc123");
    let outcome: Result<WebhookEvent, WebhookError> =
        WebhookEvent::parse_signature_header(&header, PAYLOAD);
    assert_eq!(outcome, Err(WebhookError::MissingSignature));
}

#[test]
fn compute_signature_is_stable_for_the_same_input() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    let first: String = event.compute_signature(SECRET).unwrap_or_default();
    let second: String = event.compute_signature(SECRET).unwrap_or_default();
    assert_eq!(first, second);
    assert_eq!(first.len(), DIGEST_HEX_CHARS);
}

#[test]
fn compute_signature_rejects_an_empty_secret() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    let outcome: Result<String, WebhookError> = event.compute_signature("");
    assert_eq!(outcome, Err(WebhookError::EmptySecret));
}

#[test]
fn compute_signature_changes_when_the_secret_changes() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    let mine: String = event.compute_signature(SECRET).unwrap_or_default();
    let theirs: String = event.compute_signature("whsec_other").unwrap_or_default();
    assert_ne!(mine, theirs);
}

#[test]
fn verify_signature_accepts_the_digest_stripe_sent() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    assert_eq!(event.verify_signature(SECRET), Ok(()));
}

#[test]
fn verify_signature_rejects_a_tampered_payload() {
    let good: String = WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::from(""))
        .compute_signature(SECRET)
        .unwrap_or_default();
    let tampered: WebhookEvent =
        WebhookEvent::new(String::from("{\"id\":\"evt_2\"}"), 1614556800, good);
    assert_eq!(
        tampered.verify_signature(SECRET),
        Err(WebhookError::SignatureMismatch)
    );
}

#[test]
fn verify_signature_rejects_a_digest_of_the_wrong_length() {
    let short: WebhookEvent =
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::from("abc"));
    assert_eq!(
        short.verify_signature(SECRET),
        Err(WebhookError::SignatureMismatch)
    );
}

#[test]
fn a_timestamp_inside_the_tolerance_is_fresh() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    assert!(event.is_timestamp_fresh(1614556800, DEFAULT_TOLERANCE_SECONDS));
    assert!(event.is_timestamp_fresh(1614556800 + 299, DEFAULT_TOLERANCE_SECONDS));
}

#[test]
fn a_timestamp_outside_the_tolerance_is_stale() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    assert!(!event.is_timestamp_fresh(1614556800 + 301, DEFAULT_TOLERANCE_SECONDS));
}

#[test]
fn a_future_timestamp_beyond_the_tolerance_is_stale() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    assert!(!event.is_timestamp_fresh(1614556800 - 301, DEFAULT_TOLERANCE_SECONDS));
}

#[test]
fn verify_rejects_a_stale_timestamp_before_the_digest() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    let outcome: Result<(), WebhookError> = event.verify(
        SECRET,
        1614556800 + DEFAULT_TOLERANCE_SECONDS + 1,
        DEFAULT_TOLERANCE_SECONDS,
    );
    assert_eq!(outcome, Err(WebhookError::TimestampOutOfTolerance));
}

#[test]
fn verify_accepts_a_fresh_genuine_event() {
    let event: WebhookEvent = WebhookEvent::new(
        String::from(PAYLOAD),
        1614556800,
        WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap_or_default(),
    );
    assert_eq!(
        event.verify(SECRET, 1614556800 + 10, DEFAULT_TOLERANCE_SECONDS),
        Ok(())
    );
}

#[test]
fn webhook_error_messages_are_stable() {
    assert_eq!(
        WebhookError::MissingSignature.message(),
        MESSAGE_NO_SIGNATURE
    );
    assert_eq!(
        WebhookError::SignatureMismatch.message(),
        MESSAGE_SIGNATURE_MISMATCH
    );
    assert_eq!(WebhookError::EmptySecret.to_string(), MESSAGE_EMPTY_SECRET);
}

#[test]
fn verify_webhook_accepts_a_genuine_request() {
    let digest: String = WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
        .compute_signature(SECRET)
        .unwrap_or_default();
    let header: String = format!("t=1614556800,v1={digest}");
    let outcome: Result<WebhookEvent, WebhookError> = WebhookEvent::verify_webhook(
        &header,
        PAYLOAD,
        SECRET,
        1614556800,
        DEFAULT_TOLERANCE_SECONDS,
    );
    assert!(outcome.is_ok());
}

#[test]
fn verify_webhook_rejects_a_forged_request() {
    let header: String = String::from("t=1614556800,v1=deadbeef");
    let outcome: Result<WebhookEvent, WebhookError> = WebhookEvent::verify_webhook(
        &header,
        PAYLOAD,
        SECRET,
        1614556800,
        DEFAULT_TOLERANCE_SECONDS,
    );
    assert_eq!(outcome, Err(WebhookError::SignatureMismatch));
}

#[test]
fn webhook_payload_sizes_long_secrets_cache_and_timestamps() {
    let long_secret_65: String = "s".repeat(65);
    let long_secret_120: String = "k".repeat(120);
    let long_secret_120_other: String = "m".repeat(120);
    let short_secret_a: &str = "whsec_1111111111A";
    let short_secret_b: &str = "whsec_1111111111B";
    let short_secret_c: &str = "whsec_2222222222A";
    let payload_lens: [usize; 10] = [0, 1, 3, 4, 7, 20, 53, 111, 117, 119];
    for len in payload_lens {
        let body: String = "p".repeat(len);
        let sig: String = WebhookEvent::new(body.clone(), 1614556800, String::new())
            .compute_signature(SECRET)
            .unwrap();
        let ev: WebhookEvent = WebhookEvent::new(body.clone(), 1614556800, sig.clone());
        assert_eq!(ev.verify_signature(SECRET), Ok(()));
        let header: String = format!("t=1614556800,v1={sig}");
        assert!(
            WebhookEvent::verify_webhook(
                &header,
                &body,
                SECRET,
                1614556800,
                DEFAULT_TOLERANCE_SECONDS
            )
            .is_ok()
        );
    }
    let ev_zero: WebhookEvent = WebhookEvent::new(String::from("ab"), 0, String::new());
    let sig_zero: String = ev_zero.compute_signature(short_secret_a).unwrap();
    assert_eq!(
        WebhookEvent::new(String::from("ab"), 0, sig_zero).verify_signature(short_secret_a),
        Ok(())
    );
    let sig_b: String = ev_zero.compute_signature(short_secret_b).unwrap();
    assert_eq!(
        WebhookEvent::new(String::from("ab"), 0, sig_b).verify_signature(short_secret_b),
        Ok(())
    );
    let sig_c: String = ev_zero.compute_signature(short_secret_c).unwrap();
    assert_eq!(
        WebhookEvent::new(String::from("ab"), 0, sig_c).verify_signature(short_secret_c),
        Ok(())
    );
    let ev_neg: WebhookEvent = WebhookEvent::new(String::from("hi"), -5, String::new());
    let sig_neg: String = ev_neg.compute_signature(&long_secret_65).unwrap();
    assert_eq!(
        WebhookEvent::new(String::from("hi"), -5, sig_neg).verify_signature(&long_secret_65),
        Ok(())
    );
    let ev_two: WebhookEvent = WebhookEvent::new(String::from("hi"), 42, String::new());
    let sig_120: String = ev_two.compute_signature(&long_secret_120).unwrap();
    assert_eq!(
        WebhookEvent::new(String::from("hi"), 42, sig_120).verify_signature(&long_secret_120),
        Ok(())
    );
    let sig_120_other: String = ev_two.compute_signature(&long_secret_120_other).unwrap();
    assert_eq!(
        WebhookEvent::new(String::from("hi"), 42, sig_120_other)
            .verify_signature(&long_secret_120_other),
        Ok(())
    );
    assert_eq!(ev_two.verify_signature(""), Err(WebhookError::EmptySecret));
    assert!(!ev_two.is_timestamp_fresh(42, -1));
    assert_eq!(
        WebhookError::TimestampOutOfTolerance.message(),
        "webhook timestamp is outside the accepted tolerance"
    );
    let stale_header: String = String::from("t=100,v1=deadbeef");
    assert_eq!(
        WebhookEvent::verify_webhook(&stale_header, PAYLOAD, SECRET, 1000, 10),
        Err(WebhookError::TimestampOutOfTolerance)
    );
}

#[test]
fn signature_header_parser_covers_all_delimiter_and_integer_paths() {
    let trailing_t: WebhookEvent =
        WebhookEvent::parse_signature_header("v1=abc,t=123", PAYLOAD).unwrap();
    assert_eq!(trailing_t.get_timestamp(), 123);
    assert_eq!(trailing_t.get_signature(), "abc");
    let unknown_and_trailing_keys: WebhookEvent =
        WebhookEvent::parse_signature_header("foo=bar,tx=1,v1x=bad,t=10,v1=ok,v", PAYLOAD).unwrap();
    assert_eq!(unknown_and_trailing_keys.get_timestamp(), 10);
    assert_eq!(unknown_and_trailing_keys.get_signature(), "ok");
    let end_with_t: WebhookEvent =
        WebhookEvent::parse_signature_header("t=10,v1=ok,t", PAYLOAD).unwrap();
    assert_eq!(end_with_t.get_timestamp(), 10);
    let end_with_v1: WebhookEvent =
        WebhookEvent::parse_signature_header("t=10,v1=ok,v1", PAYLOAD).unwrap();
    assert_eq!(end_with_v1.get_signature(), "ok");
    let long_prefix: WebhookEvent = WebhookEvent::parse_signature_header(
        "v0=0123456789abcdef0123456789abcdef,t=7,v1=sig",
        PAYLOAD,
    )
    .unwrap();
    assert_eq!(long_prefix.get_timestamp(), 7);
    assert_eq!(long_prefix.get_signature(), "sig");
    let neg_ts: WebhookEvent =
        WebhookEvent::parse_signature_header("t=-100,v1=abc", PAYLOAD).unwrap();
    assert_eq!(neg_ts.get_timestamp(), -100);
    let plus_ts: WebhookEvent =
        WebhookEvent::parse_signature_header("t=+100,v1=abc", PAYLOAD).unwrap();
    assert_eq!(plus_ts.get_timestamp(), 100);
    let min_ts: WebhookEvent =
        WebhookEvent::parse_signature_header("t=-9223372036854775808,v1=abc", PAYLOAD).unwrap();
    assert_eq!(min_ts.get_timestamp(), i64::MIN);
    let max_ts: WebhookEvent =
        WebhookEvent::parse_signature_header("t=9223372036854775807,v1=abc", PAYLOAD).unwrap();
    assert_eq!(max_ts.get_timestamp(), i64::MAX);
    assert_eq!(
        WebhookEvent::parse_signature_header("t=,v1=abc", PAYLOAD),
        Err(WebhookError::MissingSignature)
    );
    assert_eq!(
        WebhookEvent::parse_signature_header("t=-,v1=abc", PAYLOAD),
        Err(WebhookError::MissingSignature)
    );
    assert_eq!(
        WebhookEvent::parse_signature_header("t=+,v1=abc", PAYLOAD),
        Err(WebhookError::MissingSignature)
    );
    assert_eq!(
        WebhookEvent::parse_signature_header("t=-9223372036854775809,v1=abc", PAYLOAD),
        Err(WebhookError::MissingSignature)
    );
    assert_eq!(
        WebhookEvent::parse_signature_header("t=9223372036854775808,v1=abc", PAYLOAD),
        Err(WebhookError::MissingSignature)
    );
    assert_eq!(
        WebhookEvent::parse_signature_header("t=99999999999999999999999,v1=abc", PAYLOAD),
        Err(WebhookError::MissingSignature)
    );
    let long_v0_comma: WebhookEvent = WebhookEvent::parse_signature_header(
        "v0=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123,t=9,v1=sig",
        PAYLOAD,
    )
    .unwrap();
    assert_eq!(long_v0_comma.get_timestamp(), 9);
    assert_eq!(long_v0_comma.get_signature(), "sig");
    let comma_in_64: WebhookEvent = WebhookEvent::parse_signature_header(
        "t=10,v1=0123456789abcdef0123456789abcdef,v0=0123456789abcdef0123456789abcdef0123456789",
        PAYLOAD,
    )
    .unwrap();
    assert_eq!(comma_in_64.get_timestamp(), 10);
    assert_eq!(
        comma_in_64.get_signature(),
        "0123456789abcdef0123456789abcdef"
    );
    let short_ev: WebhookEvent = WebhookEvent::new(String::from("ab"), 1, String::new());
    let s1: String = short_ev.compute_signature("short_a").unwrap();
    assert_eq!(
        WebhookEvent::new(String::from("ab"), 1, s1).verify_signature("short_a"),
        Ok(())
    );
    let s2: String = short_ev.compute_signature("short_b").unwrap();
    assert_eq!(
        WebhookEvent::new(String::from("ab"), 1, s2).verify_signature("short_b"),
        Ok(())
    );
}

#[test]
fn verify_webhook_raw_accepts_genuine_and_rejects_invalid_without_alloc() {
    let digest: String = WebhookEvent::new(String::from(PAYLOAD), 1614556800, String::new())
        .compute_signature(SECRET)
        .unwrap();
    let header: String = format!("t=1614556800,v1={digest}");
    assert_eq!(header.len(), 80);
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &header,
            PAYLOAD,
            SECRET,
            1614556810,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Ok(1614556800)
    );
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &header,
            PAYLOAD,
            "",
            1614556810,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::EmptySecret)
    );
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &header,
            PAYLOAD,
            SECRET,
            1614556800 + DEFAULT_TOLERANCE_SECONDS + 5,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::TimestampOutOfTolerance)
    );
    let bad_ts_80_a: String = format!("t=1614556x00,v1={digest}");
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &bad_ts_80_a,
            PAYLOAD,
            SECRET,
            1614556800,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::MissingSignature)
    );
    let bad_ts_80_b: String = format!("t=161455680x,v1={digest}");
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &bad_ts_80_b,
            PAYLOAD,
            SECRET,
            1614556800,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::MissingSignature)
    );
    let bad_ts_80_c: String = format!("t=16145568x0,v1={digest}");
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &bad_ts_80_c,
            PAYLOAD,
            SECRET,
            1614556800,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::MissingSignature)
    );
    let comma_in_80: String = format!("t=1614556800,v1=abc,v0={}", "0".repeat(57));
    assert_eq!(comma_in_80.len(), 80);
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &comma_in_80,
            PAYLOAD,
            SECRET,
            1614556800,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::SignatureMismatch)
    );
    let non_canonical_header: String = format!("t=1614556800,v1={digest},v0=ignored");
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &non_canonical_header,
            PAYLOAD,
            SECRET,
            1614556800,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Ok(1614556800)
    );
    let alt_80_header: String = format!("v1={digest},t=1614556800");
    assert_eq!(alt_80_header.len(), 80);
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &alt_80_header,
            PAYLOAD,
            SECRET,
            1614556800,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Ok(1614556800)
    );
    let mut forged_digest: String = digest.clone();
    forged_digest.replace_range(0..1, if digest.starts_with('a') { "b" } else { "a" });
    let forged_80: String = format!("t=1614556800,v1={forged_digest}");
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &forged_80,
            PAYLOAD,
            SECRET,
            1614556800,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::SignatureMismatch)
    );
    let leading_zero_80: String = format!("t=0000000100,v1={digest}");
    assert_eq!(leading_zero_80.len(), 80);
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &leading_zero_80,
            PAYLOAD,
            SECRET,
            100,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::SignatureMismatch)
    );
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &non_canonical_header,
            PAYLOAD,
            SECRET,
            1614556800 + DEFAULT_TOLERANCE_SECONDS + 5,
            DEFAULT_TOLERANCE_SECONDS,
        ),
        Err(WebhookError::TimestampOutOfTolerance)
    );
}

#[test]
fn secret_from_env_handles_missing_empty_and_present_values() {
    unsafe {
        remove_var("STRIPE_WEBHOOK_SECRET");
    }
    assert_eq!(
        WebhookEvent::secret_from_env(),
        Err(WebhookError::EmptySecret)
    );
    unsafe {
        set_var("STRIPE_WEBHOOK_SECRET", "");
    }
    assert_eq!(
        WebhookEvent::secret_from_env(),
        Err(WebhookError::EmptySecret)
    );
    unsafe {
        set_var("STRIPE_WEBHOOK_SECRET", "whsec_env_test");
    }
    assert_eq!(
        WebhookEvent::secret_from_env(),
        Ok(String::from("whsec_env_test"))
    );
    unsafe {
        remove_var("STRIPE_WEBHOOK_SECRET");
    }
}

#[test]
fn test_verify_webhook_raw_benchmark_and_varying_timestamps() {
    let mut headers: Vec<String> = Vec::with_capacity(64);
    let base_ts: i64 = 1_700_000_000;
    let mut i: i64 = 0;
    while i < 64 {
        let ts: i64 = base_ts + i;
        let sig: String = WebhookEvent::new(String::from(PAYLOAD), ts, String::new())
            .compute_signature(SECRET)
            .unwrap();
        headers.push(format!("t={ts},v1={sig}"));
        i += 1;
    }
    let iters: usize = 50_000;
    let t0: Instant = Instant::now();
    let mut ok_fixed: usize = 0;
    let mut k: usize = 0;
    while k < iters {
        if WebhookEvent::verify_webhook_raw(
            black_box(&headers[0]),
            black_box(PAYLOAD),
            black_box(SECRET),
            base_ts + 10,
            DEFAULT_TOLERANCE_SECONDS,
        )
        .is_ok()
        {
            ok_fixed += 1;
        }
        k += 1;
    }
    let fixed_ns: f64 = t0.elapsed().as_nanos() as f64 / iters as f64;
    let t1: Instant = Instant::now();
    let mut ok_var: usize = 0;
    let mut m: usize = 0;
    while m < iters {
        if WebhookEvent::verify_webhook_raw(
            black_box(&headers[m & 63]),
            black_box(PAYLOAD),
            black_box(SECRET),
            base_ts + 32,
            DEFAULT_TOLERANCE_SECONDS,
        )
        .is_ok()
        {
            ok_var += 1;
        }
        m += 1;
    }
    let varying_ns: f64 = t1.elapsed().as_nanos() as f64 / iters as f64;
    assert_eq!(ok_fixed, iters);
    assert_eq!(ok_var, iters);
    println!(
        "[bench stripe-pay-server] verify_raw_fixed_ts={fixed_ns:.2}ns/op verify_raw_varying_ts={varying_ns:.2}ns/op"
    );
}

#[test]
fn test_verify_batch_into_covers_multi_buffer_lengths_and_fallbacks() {
    let base_ts: i64 = 1_700_000_000;
    let mut out: Vec<Result<i64, WebhookError>> = vec![Err(WebhookError::EmptySecret)];
    WebhookEvent::verify_batch_into(&[], SECRET, base_ts, DEFAULT_TOLERANCE_SECONDS, &mut out);
    assert!(out.is_empty());
    WebhookEvent::verify_batch_into(
        &[("t=1,v1=abc", PAYLOAD)],
        "",
        base_ts,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(out, vec![Err(WebhookError::EmptySecret)]);
    let short_payloads: [String; 8] = [
        String::from("short_0"),
        String::from("short_1_payload"),
        String::from("short_2_xx"),
        String::from("short_3_yyyy"),
        String::from("short_4_z"),
        String::from("short_5_abc"),
        String::from("short_6_defg"),
        String::from("short_7_hijkl"),
    ];
    let medium_payloads: [String; 8] = [
        "m".repeat(80),
        "n".repeat(84),
        "o".repeat(90),
        "p".repeat(96),
        "q".repeat(72),
        "r".repeat(76),
        "s".repeat(88),
        "t".repeat(92),
    ];
    let mixed_payloads: [String; 8] = [
        "a".repeat(20),
        "b".repeat(52),
        "c".repeat(53),
        "d".repeat(120),
        "e".repeat(180),
        "f".repeat(10),
        "g".repeat(115),
        "h".repeat(140),
    ];
    for group in [&short_payloads, &medium_payloads, &mixed_payloads] {
        let mut headers: Vec<String> = Vec::with_capacity(8);
        let mut idx: usize = 0;
        while idx < 8 {
            let ts: i64 = base_ts + (idx as i64);
            let mut sig: String = WebhookEvent::new(group[idx].clone(), ts, String::new())
                .compute_signature(SECRET)
                .unwrap();
            if idx == 3 || idx == 6 {
                sig.replace_range(0..1, if sig.starts_with('a') { "b" } else { "a" });
            }
            headers.push(format!("t={ts},v1={sig}"));
            idx += 1;
        }
        let items: Vec<(&str, &str)> = headers
            .iter()
            .zip(group.iter())
            .map(|(h, p): (&String, &String)| (h.as_str(), p.as_str()))
            .collect();
        WebhookEvent::verify_batch_into(
            &items,
            SECRET,
            base_ts + 10,
            DEFAULT_TOLERANCE_SECONDS,
            &mut out,
        );
        assert_eq!(out.len(), 8);
        let mut j: usize = 0;
        while j < 8 {
            let expected: Result<i64, WebhookError> = WebhookEvent::verify_webhook_raw(
                items[j].0,
                items[j].1,
                SECRET,
                base_ts + 10,
                DEFAULT_TOLERANCE_SECONDS,
            );
            assert_eq!(out[j], expected);
            j += 1;
        }
    }
    let long_eq_payloads: [String; 8] = [
        "L".repeat(130),
        "M".repeat(135),
        "N".repeat(140),
        "O".repeat(145),
        "P".repeat(131),
        "Q".repeat(136),
        "R".repeat(141),
        "S".repeat(146),
    ];
    let long_headers: Vec<String> = long_eq_payloads
        .iter()
        .enumerate()
        .map(|(idx, p): (usize, &String)| {
            let ts: i64 = base_ts + idx as i64;
            let sig: String = WebhookEvent::new(p.clone(), ts, String::new())
                .compute_signature(SECRET)
                .unwrap();
            format!("t={ts},v1={sig}")
        })
        .collect();
    let long_items: Vec<(&str, &str)> = long_headers
        .iter()
        .zip(long_eq_payloads.iter())
        .map(|(h, p): (&String, &String)| (h.as_str(), p.as_str()))
        .collect();
    WebhookEvent::verify_batch_into(
        &long_items,
        SECRET,
        base_ts + 10,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    for (idx, res) in out.iter().enumerate() {
        assert_eq!(*res, Ok(base_ts + idx as i64));
    }
    let valid_sig: String = WebhookEvent::new(String::from(PAYLOAD), base_ts, String::new())
        .compute_signature(SECRET)
        .unwrap();
    let canonical_ok: String = format!("t={base_ts},v1={valid_sig}");
    let non_canonical_ok: String = format!("v0=legacy,t={base_ts},v1={valid_sig}");
    let stale_hdr: String = format!("t={},v1={valid_sig}", base_ts - 1000);
    let mut bad_sig: String = valid_sig.clone();
    bad_sig.replace_range(0..1, if bad_sig.starts_with('0') { "1" } else { "0" });
    let non_canonical_bad: String = format!("v0=legacy,t={base_ts},v1={bad_sig}");
    let mixed_fallback: [(&str, &str); 10] = [
        (&canonical_ok, PAYLOAD),
        (&non_canonical_ok, PAYLOAD),
        (&stale_hdr, PAYLOAD),
        ("t=1700000000,v1=short", PAYLOAD),
        ("no_sig_header", PAYLOAD),
        (&non_canonical_bad, PAYLOAD),
        (&canonical_ok, "wrong_payload"),
        ("v0=x,t=100,v1=deadbeef", PAYLOAD),
        (&canonical_ok, PAYLOAD),
        (&non_canonical_ok, PAYLOAD),
    ];
    WebhookEvent::verify_batch_into(
        &mixed_fallback,
        SECRET,
        base_ts + 10,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(out.len(), mixed_fallback.len());
    for (idx, &(h, p)) in mixed_fallback.iter().enumerate() {
        assert_eq!(
            out[idx],
            WebhookEvent::verify_webhook_raw(h, p, SECRET, base_ts + 10, DEFAULT_TOLERANCE_SECONDS)
        );
    }
    let pad_mix_payloads: [String; 12] = [
        "A".repeat(10),
        "B".repeat(48),
        "C".repeat(150),
        "D".repeat(115),
        "E".repeat(48),
        "F".repeat(48),
        "G".repeat(48),
        "H".repeat(48),
        "I".repeat(60),
        "J".repeat(120),
        "K".repeat(190),
        "L".repeat(200),
    ];
    let pad_mix_headers: Vec<String> = pad_mix_payloads
        .iter()
        .enumerate()
        .map(|(idx, p): (usize, &String)| {
            let ts: i64 = base_ts + idx as i64;
            let sig: String = WebhookEvent::new(p.clone(), ts, String::new())
                .compute_signature(SECRET)
                .unwrap();
            format!("t={ts},v1={sig}")
        })
        .collect();
    let pad_mix_items: Vec<(&str, &str)> = pad_mix_headers
        .iter()
        .zip(pad_mix_payloads.iter())
        .map(|(h, p): (&String, &String)| (h.as_str(), p.as_str()))
        .collect();
    WebhookEvent::verify_batch_into(
        &pad_mix_items,
        SECRET,
        base_ts + 10,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    for (idx, res) in out.iter().enumerate() {
        assert_eq!(*res, Ok(base_ts + idx as i64));
    }
    let bad_80_alt: String = format!("v1={valid_sig},t={base_ts}");
    let bad_80_comma: String = format!("t={base_ts},v1=abc,v0={}", "0".repeat(57));
    let bad_80_ts_swar: String = format!("t=1700000x00,v1={valid_sig}");
    let bad_80_ts_d8: String = format!("t=17000000x0,v1={valid_sig}");
    let bad_80_ts_d9: String = format!("t=170000000x,v1={valid_sig}");
    let canonical_bad_quad: [(&str, &str); 4] = [
        (&canonical_ok, "forged_0"),
        (&canonical_ok, "forged_1"),
        (&canonical_ok, "forged_2"),
        (&canonical_ok, "forged_3"),
    ];
    WebhookEvent::verify_batch_into(
        &canonical_bad_quad,
        SECRET,
        base_ts + 10,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert!(
        out.iter()
            .all(|r: &Result<i64, WebhookError>| *r == Err(WebhookError::SignatureMismatch))
    );
    let canon_parse_edges: [(&str, &str); 5] = [
        (&bad_80_alt, PAYLOAD),
        (&bad_80_comma, PAYLOAD),
        (&bad_80_ts_swar, PAYLOAD),
        (&bad_80_ts_d8, PAYLOAD),
        (&bad_80_ts_d9, PAYLOAD),
    ];
    WebhookEvent::verify_batch_into(
        &canon_parse_edges,
        SECRET,
        base_ts + 10,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(out.len(), 5);
    let canon_stale_quad: [(&str, &str); 4] = [
        (&canonical_ok, PAYLOAD),
        (&canonical_ok, PAYLOAD),
        (&canonical_ok, PAYLOAD),
        (&stale_hdr, PAYLOAD),
    ];
    WebhookEvent::verify_batch_into(
        &canon_stale_quad,
        SECRET,
        base_ts + 10,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(out[3], Err(WebhookError::TimestampOutOfTolerance));
}

#[test]
fn webhook_verifier_single_and_batch_all_paths() {
    assert_eq!(WebhookVerifier::new(""), Err(WebhookError::EmptySecret));
    let verifier: WebhookVerifier = WebhookVerifier::new(SECRET).unwrap();
    let base_ts: i64 = 1_700_000_000;
    let sig_ref: String = WebhookEvent::new(String::from(PAYLOAD), base_ts, String::new())
        .compute_signature(SECRET)
        .unwrap();
    assert_eq!(verifier.compute_signature(base_ts, PAYLOAD), sig_ref);
    let header_ok: String = format!("t={base_ts},v1={sig_ref}");
    assert_eq!(
        verifier.verify_webhook_raw(&header_ok, PAYLOAD, base_ts + 5, DEFAULT_TOLERANCE_SECONDS),
        Ok(base_ts)
    );
    let ev: WebhookEvent = verifier
        .verify_webhook(&header_ok, PAYLOAD, base_ts + 5, DEFAULT_TOLERANCE_SECONDS)
        .unwrap();
    assert_eq!(ev.get_timestamp(), base_ts);
    assert_eq!(ev.get_payload(), PAYLOAD);
    assert_eq!(ev.get_signature(), &sig_ref);
    assert_eq!(
        verifier.verify_webhook(
            &header_ok,
            "tampered",
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::SignatureMismatch)
    );
    let comma_override: String = format!("t={base_ts},v1=aaa{},t=1000000000", "0".repeat(48));
    assert_eq!(comma_override.len(), 80);
    assert_eq!(
        verifier.verify_webhook_raw(
            &comma_override,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::TimestampOutOfTolerance)
    );
    let mut out: Vec<Result<i64, WebhookError>> = Vec::new();
    verifier.verify_batch_into(&[], base_ts + 5, DEFAULT_TOLERANCE_SECONDS, &mut out);
    assert!(out.is_empty());
    let payloads_18: Vec<String> = (0..18)
        .map(|i: usize| format!("{{\"id\":\"evt_{i:04}\",\"body\":\"{}\"}}", "x".repeat(90)))
        .collect();
    let headers_18: Vec<String> = payloads_18
        .iter()
        .enumerate()
        .map(|(i, p): (usize, &String)| {
            let ts: i64 = base_ts + i as i64;
            let s: String = verifier.compute_signature(ts, p);
            format!("t={ts},v1={s}")
        })
        .collect();
    let items_18: Vec<(&str, &str)> = headers_18
        .iter()
        .zip(payloads_18.iter())
        .map(|(h, p): (&String, &String)| (h.as_str(), p.as_str()))
        .collect();
    verifier.verify_batch_into(&items_18, base_ts + 20, DEFAULT_TOLERANCE_SECONDS, &mut out);
    assert_eq!(out.len(), 18);
    for (idx, res) in out.iter().enumerate() {
        assert_eq!(*res, Ok(base_ts + idx as i64));
    }
    let multi_blk_payloads: Vec<String> = (0..4)
        .map(|i: usize| format!("b{i}_{}", "z".repeat(180)))
        .collect();
    let multi_blk_headers: Vec<String> = multi_blk_payloads
        .iter()
        .enumerate()
        .map(|(i, p): (usize, &String)| {
            let ts: i64 = base_ts + i as i64;
            let s: String = verifier.compute_signature(ts, p);
            format!("t={ts},v1={s}")
        })
        .collect();
    let multi_blk_items: Vec<(&str, &str)> = multi_blk_headers
        .iter()
        .zip(multi_blk_payloads.iter())
        .map(|(h, p): (&String, &String)| (h.as_str(), p.as_str()))
        .collect();
    verifier.verify_batch_into(
        &multi_blk_items,
        base_ts + 20,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    for (idx, res) in out.iter().enumerate() {
        assert_eq!(*res, Ok(base_ts + idx as i64));
    }
    let mixed_err_quad: [(&str, &str); 4] = [
        (&header_ok, PAYLOAD),
        (&comma_override, PAYLOAD),
        (&header_ok, "forged"),
        (&header_ok, PAYLOAD),
    ];
    verifier.verify_batch_into(
        &mixed_err_quad,
        base_ts + 5,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(
        out,
        vec![
            Ok(base_ts),
            Err(WebhookError::TimestampOutOfTolerance),
            Err(WebhookError::SignatureMismatch),
            Ok(base_ts),
        ]
    );
    let bad_d9_hdr: String = format!("t=170000000x,v1={sig_ref}");
    assert_eq!(bad_d9_hdr.len(), 80);
    let short_batch: [(&str, &str); 2] = [(&header_ok, PAYLOAD), (&bad_d9_hdr, PAYLOAD)];
    verifier.verify_batch_into(
        &short_batch,
        base_ts + 5,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(out[0], Ok(base_ts));
    assert!(out[1].is_err());
    let bad_d9_quad: [(&str, &str); 4] = [
        (&header_ok, PAYLOAD),
        (&bad_d9_hdr, PAYLOAD),
        (&header_ok, PAYLOAD),
        (&header_ok, PAYLOAD),
    ];
    verifier.verify_batch_into(
        &bad_d9_quad,
        base_ts + 5,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(out[0], Ok(base_ts));
    assert!(out[1].is_err());
    for payload_len in [53usize, 105, 117] {
        let ps: Vec<String> = (0..4usize)
            .map(|k: usize| format!("p{k}_{}", "a".repeat(payload_len - 3)))
            .collect();
        let hs: Vec<String> = ps
            .iter()
            .enumerate()
            .map(|(k, p): (usize, &String)| {
                let ts: i64 = base_ts + k as i64;
                let s: String = verifier.compute_signature(ts, p);
                format!("t={ts},v1={s}")
            })
            .collect();
        let batch4: Vec<(&str, &str)> = hs
            .iter()
            .zip(ps.iter())
            .map(|(h, p): (&String, &String)| (h.as_str(), p.as_str()))
            .collect();
        verifier.verify_batch_into(&batch4, base_ts + 10, DEFAULT_TOLERANCE_SECONDS, &mut out);
        assert_eq!(out.len(), 4);
        for (k, r) in out.iter().enumerate() {
            assert_eq!(*r, Ok(base_ts + k as i64));
        }
    }
    for pay_len in [20usize, 46, 53, 80, 110, 117] {
        let p: String = "z".repeat(pay_len);
        let s: String = verifier.compute_signature(base_ts, &p);
        let h: String = format!("t={base_ts},v1={s}");
        assert_eq!(
            verifier.verify_webhook_raw(&h, &p, base_ts + 5, DEFAULT_TOLERANCE_SECONDS),
            Ok(base_ts)
        );
        let ev_v: WebhookEvent = verifier
            .verify_webhook(&h, &p, base_ts + 5, DEFAULT_TOLERANCE_SECONDS)
            .unwrap();
        assert_eq!(ev_v.get_timestamp(), base_ts);
        let ev_e: WebhookEvent =
            WebhookEvent::verify_webhook(&h, &p, SECRET, base_ts + 5, DEFAULT_TOLERANCE_SECONDS)
                .unwrap();
        assert_eq!(ev_e.get_timestamp(), base_ts);
    }
    let stale_comma: String = format!("t={},v1=aaa{},t={base_ts}", base_ts - 1000, "0".repeat(48));
    assert_eq!(stale_comma.len(), 80);
    assert!(
        verifier
            .verify_webhook_raw(
                &stale_comma,
                PAYLOAD,
                base_ts + 5,
                DEFAULT_TOLERANCE_SECONDS
            )
            .is_err()
    );
    let stale_canon: String = format!("t={},v1={sig_ref}", base_ts - 1000);
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &stale_canon,
            PAYLOAD,
            "",
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::TimestampOutOfTolerance)
    );
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &header_ok,
            PAYLOAD,
            "",
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::EmptySecret)
    );
    let non_canon_stale: String = format!("v0=legacy,t={},v1={sig_ref}", base_ts - 1000);
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &non_canon_stale,
            PAYLOAD,
            "",
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::TimestampOutOfTolerance)
    );
    let non_canon_ok: String = format!("v0=legacy,t={base_ts},v1={sig_ref}");
    assert_eq!(
        WebhookEvent::verify_webhook_raw(
            &non_canon_ok,
            PAYLOAD,
            "",
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::EmptySecret)
    );
    assert_eq!(
        WebhookEvent::verify_webhook(
            &stale_canon,
            PAYLOAD,
            "",
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::TimestampOutOfTolerance)
    );
    assert_eq!(
        WebhookEvent::verify_webhook(
            &header_ok,
            PAYLOAD,
            "",
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::EmptySecret)
    );
    assert_eq!(
        WebhookEvent::verify_webhook(
            "t=1700000000,v1=short",
            PAYLOAD,
            "",
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::EmptySecret)
    );
}

#[test]
fn test_webhook_dual_scheme_v1_v0_suffix_paths_r63() {
    let verifier: WebhookVerifier = WebhookVerifier::new(SECRET).unwrap();
    let base_ts: i64 = 1_700_000_000;
    let sig_v1: String = verifier.compute_signature(base_ts, PAYLOAD);
    let dummy_v0: String = "a".repeat(64);
    let hdr_148: String = format!("t={base_ts},v1={sig_v1},v0={dummy_v0}");
    assert_eq!(hdr_148.len(), 148);
    let parsed: WebhookEvent = WebhookEvent::parse_signature_header(&hdr_148, PAYLOAD).unwrap();
    assert_eq!(parsed.get_timestamp(), base_ts);
    assert_eq!(parsed.get_signature(), &sig_v1);
    let verified: WebhookEvent = verifier
        .verify_webhook(&hdr_148, PAYLOAD, base_ts + 5, DEFAULT_TOLERANCE_SECONDS)
        .unwrap();
    assert_eq!(verified.get_signature(), &sig_v1);
    assert_eq!(
        verifier.verify_webhook_raw(&hdr_148, PAYLOAD, base_ts + 5, DEFAULT_TOLERANCE_SECONDS),
        Ok(base_ts)
    );
    let hdr_148_comma_in_v0: String =
        format!("t={base_ts},v1={sig_v1},v0={},v2=ok", "b".repeat(58));
    assert_eq!(hdr_148_comma_in_v0.len(), 148);
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_148_comma_in_v0,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(base_ts)
    );
    let hdr_short_v0: String = format!("t={base_ts},v1={sig_v1},v0=short");
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_short_v0,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(base_ts)
    );
    let hdr_no_comma_80: String = format!("t={base_ts},v1={sig_v1}x");
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_no_comma_80,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Err(WebhookError::SignatureMismatch)
    );
    let sig_next: String = verifier.compute_signature(base_ts + 1, PAYLOAD);
    let hdr_override_t: String = format!("t={base_ts},v1={sig_next},t={}", base_ts + 1);
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_override_t,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(base_ts + 1)
    );
    let hdr_override_v1: String = format!("t={base_ts},v1={},v1={sig_v1}", "0".repeat(64));
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_override_v1,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(base_ts)
    );
    let hdr_trailing_t: String = format!("t={base_ts},v1={sig_v1},t");
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_trailing_t,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(base_ts)
    );
    let hdr_trailing_tx: String = format!("t={base_ts},v1={sig_v1},tx=1");
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_trailing_tx,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(base_ts)
    );
    let hdr_trailing_v1x: String = format!("t={base_ts},v1={sig_v1},v1x=1");
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_trailing_v1x,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(base_ts)
    );
    let hdr_trailing_v: String = format!("t={base_ts},v1={sig_v1},v");
    assert_eq!(
        verifier.verify_webhook_raw(
            &hdr_trailing_v,
            PAYLOAD,
            base_ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(base_ts)
    );
    let mut out: Vec<Result<i64, WebhookError>> = Vec::new();
    let batch_v1_v0: [(&str, &str); 4] = [
        (&hdr_148, PAYLOAD),
        (&hdr_148, PAYLOAD),
        (&hdr_148, PAYLOAD),
        (&hdr_148, PAYLOAD),
    ];
    verifier.verify_batch_into(
        &batch_v1_v0,
        base_ts + 5,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(out, vec![Ok(base_ts); 4]);
}

#[test]
fn test_webhook_scheduler_and_uniform_rem56_r69() {
    let verifier: WebhookVerifier = WebhookVerifier::new(SECRET).unwrap();
    let base_ts: i64 = 1_700_000_000;
    let mut out: Vec<Result<i64, WebhookError>> = Vec::new();
    let p_rem56: String = "r".repeat(114);
    let s_rem56: String = verifier.compute_signature(base_ts, &p_rem56);
    let h_rem56: String = format!("t={base_ts},v1={s_rem56}");
    let uni_rem56: [(&str, &str); 4] = [
        (&h_rem56, &p_rem56),
        (&h_rem56, &p_rem56),
        (&h_rem56, &p_rem56),
        (&h_rem56, &p_rem56),
    ];
    verifier.verify_batch_into(&uni_rem56, base_ts + 5, DEFAULT_TOLERANCE_SECONDS, &mut out);
    assert_eq!(out, vec![Ok(base_ts); 4]);
    let p10: String = "a".repeat(10);
    let p50: String = "b".repeat(50);
    let h10: String = format!(
        "t={base_ts},v1={}",
        verifier.compute_signature(base_ts, &p10)
    );
    let h50: String = format!(
        "t={base_ts},v1={}",
        verifier.compute_signature(base_ts, &p50)
    );
    let same_blk_mixed_rem: [(&str, &str); 4] =
        [(&h10, &p10), (&h10, &p10), (&h10, &p10), (&h50, &p50)];
    verifier.verify_batch_into(
        &same_blk_mixed_rem,
        base_ts + 5,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    assert_eq!(out, vec![Ok(base_ts); 4]);
    let p20: String = "c".repeat(20);
    let p53: String = "d".repeat(53);
    let p500: String = "e".repeat(500);
    let s20: String = verifier.compute_signature(base_ts, &p20);
    let s53: String = verifier.compute_signature(base_ts + 1, &p53);
    let s500: String = verifier.compute_signature(base_ts + 2, &p500);
    let h20: String = format!("t={base_ts},v1={s20}");
    let h53: String = format!("t={},v1={s53}", base_ts + 1);
    let h500: String = format!("t={},v1={s500}", base_ts + 2);
    let h_non_canon: String = format!("v0=legacy,t={base_ts},v1={s20}");
    let h_stale: String = format!(
        "t={},v1={}",
        base_ts - 1000,
        verifier.compute_signature(base_ts - 1000, &p20)
    );
    let h_comma: String = format!("t={base_ts},v1={},t={}", "0".repeat(51), base_ts - 1000);
    assert_eq!(h_comma.len(), 80);
    let hetero_items: [(&str, &str); 8] = [
        (&h20, &p20),
        (&h53, &p53),
        (&h_rem56, &p_rem56),
        (&h500, &p500),
        (&h_non_canon, &p20),
        (&h_stale, &p20),
        (&h20, "forged-payload"),
        (&h_comma, &p20),
    ];
    verifier.verify_batch_into(
        &hetero_items,
        base_ts + 5,
        DEFAULT_TOLERANCE_SECONDS,
        &mut out,
    );
    for (idx, &(hdr, pay)) in hetero_items.iter().enumerate() {
        assert_eq!(
            out[idx],
            verifier.verify_webhook_raw(hdr, pay, base_ts + 5, DEFAULT_TOLERANCE_SECONDS)
        );
    }
}

#[test]
fn test_reversed_and_dual_v0_v1_headers_r99() {
    let verifier: WebhookVerifier = WebhookVerifier::new(SECRET).unwrap();
    let ts: i64 = 1_700_000_000;
    let sig: String = verifier.compute_signature(ts, PAYLOAD);
    let v0_hex: String = "a".repeat(64);
    let rev_ok: String = format!("v1={sig},t={ts}");
    let dual_ok: String = format!("t={ts},v0={v0_hex},v1={sig}");
    assert_eq!(rev_ok.len(), 80);
    assert_eq!(dual_ok.len(), 148);
    let ev_rev: WebhookEvent = WebhookEvent::parse_signature_header(&rev_ok, PAYLOAD).unwrap();
    assert_eq!(ev_rev.get_timestamp(), ts);
    assert_eq!(ev_rev.get_signature(), &sig);
    let ev_dual: WebhookEvent = WebhookEvent::parse_signature_header(&dual_ok, PAYLOAD).unwrap();
    assert_eq!(ev_dual.get_timestamp(), ts);
    assert_eq!(ev_dual.get_signature(), &sig);
    assert_eq!(
        verifier.verify_webhook_raw(&rev_ok, PAYLOAD, ts + 10, DEFAULT_TOLERANCE_SECONDS),
        Ok(ts)
    );
    assert_eq!(
        verifier.verify_webhook_raw(&dual_ok, PAYLOAD, ts + 10, DEFAULT_TOLERANCE_SECONDS),
        Ok(ts)
    );
    let rev_bad_d8: String = format!("v1={sig},t=17000000x0");
    let rev_bad_d9: String = format!("v1={sig},t=170000000x");
    let rev_bad_8: String = format!("v1={sig},t=1700x00000");
    assert_eq!(
        WebhookEvent::parse_signature_header(&rev_bad_d8, PAYLOAD).unwrap_err(),
        WebhookError::MissingSignature
    );
    assert_eq!(
        WebhookEvent::parse_signature_header(&rev_bad_d9, PAYLOAD).unwrap_err(),
        WebhookError::MissingSignature
    );
    assert_eq!(
        WebhookEvent::parse_signature_header(&rev_bad_8, PAYLOAD).unwrap_err(),
        WebhookError::MissingSignature
    );
    assert_eq!(
        verifier.verify_webhook_raw(&rev_bad_d8, PAYLOAD, ts, DEFAULT_TOLERANCE_SECONDS),
        Err(WebhookError::MissingSignature)
    );
    let dual_bad_ts: String = format!("t=17000000x0,v0={v0_hex},v1={sig}");
    let dual_bad_v0_comma: String = format!("t={ts},v0=a,{},v1={sig}", "a".repeat(62));
    let dual_bad_v1_comma: String = format!("t={ts},v0={v0_hex},v1={},t=1", "a".repeat(60));
    assert_eq!(
        WebhookEvent::parse_signature_header(&dual_bad_ts, PAYLOAD).unwrap_err(),
        WebhookError::MissingSignature
    );
    assert!(WebhookEvent::parse_signature_header(&dual_bad_v0_comma, PAYLOAD).is_ok());
    assert!(WebhookEvent::parse_signature_header(&dual_bad_v1_comma, PAYLOAD).is_ok());
    assert_eq!(
        verifier.verify_webhook_raw(&dual_bad_ts, PAYLOAD, ts, DEFAULT_TOLERANCE_SECONDS),
        Err(WebhookError::MissingSignature)
    );
    assert_eq!(
        verifier.verify_webhook_raw(&dual_bad_v0_comma, PAYLOAD, ts, DEFAULT_TOLERANCE_SECONDS),
        Ok(ts)
    );
    let rev_comma_sig: String = format!("v1=a,{},t={ts}", "a".repeat(62));
    assert_eq!(rev_comma_sig.len(), 80);
    assert!(WebhookEvent::parse_signature_header(&rev_comma_sig, PAYLOAD).is_ok());
    let rev_with_v0_tail: String = format!("v1={sig},t={ts},v0=abc");
    assert_eq!(
        verifier.verify_webhook_raw(
            &rev_with_v0_tail,
            PAYLOAD,
            ts + 5,
            DEFAULT_TOLERANCE_SECONDS
        ),
        Ok(ts)
    );
    let batch_items: [(&str, &str); 4] = [
        (&rev_ok, PAYLOAD),
        (&dual_ok, PAYLOAD),
        (&rev_ok, PAYLOAD),
        (&dual_ok, PAYLOAD),
    ];
    let mut out: Vec<Result<i64, WebhookError>> = Vec::new();
    verifier.verify_batch_into(&batch_items, ts + 5, DEFAULT_TOLERANCE_SECONDS, &mut out);
    assert_eq!(out, vec![Ok(ts), Ok(ts), Ok(ts), Ok(ts)]);
}
