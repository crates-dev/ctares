use super::*;

#[test]
fn test_sliding_window_rate_threshold_and_expiration() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_threshold(None)
        .with_failure_rate(0.5)
        .unwrap()
        .with_minimum_calls(4)
        .with_window_ns(1_600)
        .with_cooldown_ns(500);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    cb.record_failure_at_ns(0);
    cb.record_failure_at_ns(100);
    cb.record_success_at_ns(200);
    assert_eq!(cb.state(), CircuitState::Closed);
    let snap1: CircuitSnapshot = cb.snapshot_at_ns(200);
    assert_eq!(snap1.get_window_successes(), 1);
    assert_eq!(snap1.get_window_failures(), 2);
    assert_eq!(snap1.total_calls(), 3);
    assert!((snap1.failure_rate() - (2.0 / 3.0)).abs() < 1e-9);
    cb.record_success_at_ns(300);
    assert_eq!(cb.state(), CircuitState::Closed);
    cb.record_failure_at_ns(350);
    assert_eq!(cb.state(), CircuitState::Open);
    cb.reset();
    cb.record_failure_at_ns(0);
    cb.record_failure_at_ns(50);
    cb.record_success_at_ns(1_600);
    cb.record_success_at_ns(1_650);
    let snap2: CircuitSnapshot = cb.snapshot_at_ns(1_650);
    assert_eq!(snap2.get_window_failures(), 0);
    assert_eq!(snap2.get_window_successes(), 2);
    assert_eq!(cb.state(), CircuitState::Closed);
    let count_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(None)
        .with_failure_threshold(Some(3))
        .with_minimum_calls(5)
        .with_window_ns(1_600)
        .with_cooldown_ns(500);
    let count_cb: CircuitBreaker = CircuitBreaker::new(count_cfg).unwrap();
    count_cb.record_failure_at_ns(10);
    count_cb.record_failure_at_ns(20);
    count_cb.record_failure_at_ns(30);
    assert_eq!(count_cb.state(), CircuitState::Closed);
    count_cb.record_success_at_ns(40);
    assert_eq!(count_cb.state(), CircuitState::Closed);
    count_cb.record_failure_at_ns(50);
    assert_eq!(count_cb.state(), CircuitState::Open);
}
