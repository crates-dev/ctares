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
