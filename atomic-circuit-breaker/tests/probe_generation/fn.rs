use super::*;

#[test]
fn stale_success_cannot_complete_a_replacement_probe() {
    let config: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_cooldown_ns(100)
        .with_half_open_max_probes(1)
        .with_half_open_success_threshold(1);
    let breaker: CircuitBreaker = CircuitBreaker::new(config).unwrap();
    breaker.force_open_at_ns(10);
    let first: CircuitDecision = breaker.try_acquire_at_ns(110);
    assert!(first.is_probe());
    let observed: u64 = breaker.get_state_word().load(Ordering::Acquire);
    breaker.force_open_at_ns(120);
    let current: CircuitDecision = breaker.try_acquire_at_ns(220);
    assert!(current.is_probe());
    assert_ne!(first.get_generation(), current.get_generation());
    let before: CircuitSnapshot = breaker.snapshot_at_ns(220);
    breaker.record_success_slow(Some(first.get_generation()), observed, 221);
    assert_eq!(breaker.snapshot_at_ns(221), before);
    assert_eq!(breaker.state(), CircuitState::HalfOpen);
    breaker.record_success_for_at_ns(current, 222);
    assert_eq!(breaker.state(), CircuitState::Closed);
    let closed: CircuitSnapshot = breaker.snapshot_at_ns(222);
    breaker.record_success_slow(None, observed, 223);
    assert_eq!(breaker.snapshot_at_ns(223), closed);
}
