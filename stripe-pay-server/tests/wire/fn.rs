use super::*;

#[test]
fn a_signed_payment_intent_body_encodes_the_minor_unit_amount() {
    let amount: Money = Money::from_major(1999, Currency::Usd);
    let body: String = FormParams::encode_create_payment_intent(amount, None);
    assert!(body.contains("amount=199900"));
    assert!(body.contains("currency=USD"));
}

#[test]
fn a_signed_payment_intent_body_carries_the_customer_when_supplied() {
    let amount: Money = Money::from_major(5, Currency::Eur);
    let body: String =
        FormParams::encode_create_payment_intent(amount, Some(String::from("cus_123")));
    assert!(body.contains("customer=cus_123"));
}

#[test]
fn a_zero_decimal_currency_encodes_without_a_decimal_point() {
    let amount: Money = Money::from_major(500, Currency::Jpy);
    let body: String = FormParams::encode_create_payment_intent(amount, None);
    assert!(body.contains("amount=500"));
    assert!(body.contains("currency=JPY"));
}

#[test]
fn a_refund_body_encodes_the_charge_and_the_reason() {
    let body: String =
        FormParams::encode_create_refund("ch_123", None, RefundReason::RequestedByCustomer);
    assert!(body.contains("charge=ch_123"));
    assert!(body.contains("reason=requested_by_customer"));
}

#[test]
fn a_partial_refund_body_encodes_the_reduced_amount() {
    let amount: Money = Money::from_major(3, Currency::Usd);
    let body: String =
        FormParams::encode_create_refund("ch_123", Some(amount), RefundReason::Fraudulent);
    assert!(body.contains("amount=300"));
    assert!(body.contains("reason=fraudulent"));
}

#[test]
fn a_confirm_body_encodes_the_payment_method_and_returns_ok() {
    let body: String = FormParams::encode_confirm_payment_intent("pi_1", "pm_1", None);
    assert!(body.contains("confirm=true"));
    assert!(body.contains("payment_method=pm_1"));
}

#[test]
fn a_confirm_body_omits_the_return_url_when_absent() {
    let body: String = FormParams::encode_confirm_payment_intent("pi_1", "pm_1", None);
    assert!(!body.contains("return_url"));
}

#[test]
fn a_customer_body_percent_encodes_the_email() {
    let body: String = FormParams::encode_create_customer(Some("buyer+tag@example.com"), None);
    assert!(body.contains("email=buyer%2Btag%40example.com"));
}

#[test]
fn a_customer_body_with_no_fields_is_empty() {
    let body: String = FormParams::encode_create_customer(None, None);
    assert_eq!(body, String::new());
}

#[test]
fn webhook_error_is_not_a_core_stripe_error() {
    let reason: WebhookError = WebhookError::MissingSignature;
    let code: String = reason.message().to_string();
    assert!(!code.is_empty());
}

#[test]
fn test_webhook_direct_hex_string_and_header_prefix_r87() {
    let secret: &str = "whsec_wave26_direct_hex_secret";
    let payload: &str = r#"{"id":"evt_w26","type":"payment_intent.succeeded"}"#;
    let ts: i64 = 1_700_000_500;
    let verifier: WebhookVerifier = WebhookVerifier::new(secret).unwrap();
    let expected: String = verifier.compute_signature(ts, payload);
    let event: WebhookEvent = WebhookEvent::new(String::from(payload), ts, expected.clone());
    assert_eq!(event.compute_signature(secret).unwrap(), expected);
    assert_eq!(event.compute_signature(""), Err(WebhookError::EmptySecret));
    let header: String = format!("t={ts},v1={expected}");
    let parsed: WebhookEvent = WebhookEvent::parse_signature_header(&header, payload).unwrap();
    assert_eq!(parsed.get_timestamp(), ts);
    assert_eq!(parsed.get_signature(), &expected);
    let bad_prefix: String = format!("x={ts},v1={expected}");
    assert_eq!(
        WebhookEvent::parse_signature_header(&bad_prefix, payload),
        Err(WebhookError::MissingSignature)
    );
    let bad_scheme: String = format!("t={ts},v2={expected}");
    assert_eq!(
        WebhookEvent::parse_signature_header(&bad_scheme, payload),
        Err(WebhookError::MissingSignature)
    );
}
