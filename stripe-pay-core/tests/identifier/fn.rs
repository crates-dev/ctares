use super::*;

#[test]
fn identifier_parse_detects_payment_intent() {
    let parsed: Result<StripeId, StripeParseError> = StripeId::parse("pi_3Abc123");
    assert_eq!(parsed.unwrap().get_kind(), StripeIdKind::PaymentIntent);
}

#[test]
fn identifier_parse_detects_customer() {
    let parsed: Result<StripeId, StripeParseError> = StripeId::parse("cus_9Xyz456");
    assert_eq!(parsed.unwrap().get_kind(), StripeIdKind::Customer);
}

#[test]
fn identifier_parse_detects_charge() {
    let parsed: Result<StripeId, StripeParseError> = StripeId::parse("ch_1Def789");
    assert_eq!(parsed.unwrap().get_kind(), StripeIdKind::Charge);
}

#[test]
fn identifier_parse_detects_refund() {
    let parsed: Result<StripeId, StripeParseError> = StripeId::parse("re_2Ghi012");
    assert_eq!(parsed.unwrap().get_kind(), StripeIdKind::Refund);
}

#[test]
fn identifier_parse_rejects_unknown_prefix() {
    let parsed: Result<StripeId, StripeParseError> = StripeId::parse("zz_1Nope");
    assert!(matches!(parsed, Err(StripeParseError::UnrecognisedId(_))));
}

#[test]
fn identifier_parse_rejects_bare_prefix_without_underscore() {
    let parsed: Result<StripeId, StripeParseError> = StripeId::parse("pi");
    assert!(matches!(parsed, Err(StripeParseError::UnrecognisedId(_))));
}

#[test]
fn identifier_preserves_the_original_wire_value() {
    let parsed: StripeId = StripeId::parse("pi_3Abc123").unwrap();
    assert_eq!(parsed.get_raw(), "pi_3Abc123");
}

#[test]
fn identifier_display_renders_the_wire_value() {
    let parsed: StripeId = StripeId::parse("cus_9Xyz456").unwrap();
    assert_eq!(format!("{}", parsed), "cus_9Xyz456");
}

#[test]
fn identifier_kind_object_name_matches_stripe_resource() {
    assert_eq!(StripeIdKind::PaymentIntent.object_name(), "payment_intent");
    assert_eq!(
        StripeIdKind::CheckoutSession.object_name(),
        "checkout.session"
    );
    assert_eq!(StripeIdKind::Event.object_name(), "event");
}

#[test]
fn identifier_kind_matches_prefix_requires_underscore() {
    assert!(StripeIdKind::PaymentIntent.matches_prefix("pi_3Abc"));
    assert!(!StripeIdKind::PaymentIntent.matches_prefix("pi3Abc"));
}

#[test]
fn identifier_new_trusts_the_caller_and_stores_the_kind() {
    let mismatched: StripeId = StripeId::new(StripeIdKind::Charge, String::from("pi_wrong"));
    assert_eq!(mismatched.get_kind(), StripeIdKind::Charge);
    assert!(!mismatched.has_valid_prefix());
    let matching: StripeId = StripeId::new(StripeIdKind::Charge, String::from("ch_1Def"));
    assert!(matching.has_valid_prefix());
}

#[test]
fn identifier_parsed_value_always_has_a_matching_prefix() {
    let parsed: StripeId = StripeId::parse("re_2Ghi012").unwrap();
    assert!(parsed.has_valid_prefix());
}

#[test]
fn identifier_covers_all_kinds_prefixes_object_names_and_guards() {
    let kinds: [(StripeIdKind, &str, &str, &str); 7] = [
        (
            StripeIdKind::CheckoutSession,
            "cs",
            "checkout.session",
            "cs_1",
        ),
        (StripeIdKind::Charge, "ch", "charge", "ch_1"),
        (StripeIdKind::Customer, "cus", "customer", "cus_1"),
        (StripeIdKind::PaymentIntent, "pi", "payment_intent", "pi_1"),
        (StripeIdKind::PaymentMethod, "pm", "payment_method", "pm_1"),
        (StripeIdKind::Refund, "re", "refund", "re_1"),
        (StripeIdKind::Event, "evt", "event", "evt_1"),
    ];
    for (kind, prefix, obj_name, sample) in kinds {
        assert_eq!(kind.prefix(), prefix);
        assert_eq!(kind.object_name(), obj_name);
        let parsed: StripeId = StripeId::parse(sample).unwrap();
        assert_eq!(parsed.get_kind(), kind);
        assert!(parsed.has_valid_prefix());
    }
    assert!(!StripeIdKind::PaymentIntent.matches_prefix("pi"));
    assert!(!StripeIdKind::PaymentIntent.matches_prefix("xx_123"));
    assert!(matches!(
        StripeId::parse("cus"),
        Err(StripeParseError::UnrecognisedId(_))
    ));
    assert!(matches!(
        StripeId::parse("cusX1"),
        Err(StripeParseError::UnrecognisedId(_))
    ));
    assert!(matches!(
        StripeId::parse("evt"),
        Err(StripeParseError::UnrecognisedId(_))
    ));
    assert!(matches!(
        StripeId::parse("evtX1"),
        Err(StripeParseError::UnrecognisedId(_))
    ));
}

#[test]
fn identifier_matches_prefix_short_and_mismatch_all_kinds_r90() {
    let cases: [(StripeIdKind, &str); 7] = [
        (StripeIdKind::PaymentIntent, "pi_123"),
        (StripeIdKind::PaymentMethod, "pm_123"),
        (StripeIdKind::Charge, "ch_123"),
        (StripeIdKind::CheckoutSession, "cs_123"),
        (StripeIdKind::Refund, "re_123"),
        (StripeIdKind::Customer, "cus_123"),
        (StripeIdKind::Event, "evt_123"),
    ];
    for (kind, valid) in cases {
        assert!(kind.matches_prefix(valid));
        assert!(!kind.matches_prefix(""));
        assert!(!kind.matches_prefix("a"));
        assert!(!kind.matches_prefix("ab"));
        assert!(!kind.matches_prefix("abc"));
        assert!(!kind.matches_prefix("zzzz_123"));
    }
}
