use super::*;

#[test]
fn stripe_error_api_accessors_and_retryability_cover_all_variants() {
    let rate_limit: StripeError = StripeError::api(
        String::from("rate_limit"),
        String::from("too many requests"),
        String::from("req_1"),
    );
    assert_eq!(rate_limit.code(), Some("rate_limit"));
    assert_eq!(rate_limit.request_id(), Some("req_1"));
    assert!(rate_limit.is_retryable());
    let conn_err: StripeError = StripeError::api(
        String::from("api_connection_error"),
        String::from("network"),
        String::from("req_2"),
    );
    assert!(conn_err.is_retryable());
    let lock_err: StripeError = StripeError::api(
        String::from("lock_timeout"),
        String::from("busy"),
        String::from("req_3"),
    );
    assert!(lock_err.is_retryable());
    let declined: StripeError = StripeError::api(
        String::from(STRIPE_ERROR_CARD_DECLINED),
        String::from("declined"),
        String::from("req_4"),
    );
    assert!(!declined.is_retryable());
    let transport: StripeError = StripeError::Transport(String::from("timeout"));
    assert_eq!(transport.code(), None);
    assert_eq!(transport.request_id(), None);
    assert!(transport.is_retryable());
    let malformed: StripeError = StripeError::Malformed(String::from("bad"));
    assert_eq!(malformed.code(), None);
    assert_eq!(malformed.request_id(), None);
    assert!(!malformed.is_retryable());
}
