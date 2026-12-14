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
