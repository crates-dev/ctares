use super::*;

#[test]
fn test_closed_open_half_open_recovery_and_reopen() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(3))
        .with_failure_rate_bps(None)
        .with_window_ns(1_000_000)
        .with_cooldown_ns(5_000)
        .with_half_open_max_probes(2)
        .with_half_open_success_threshold(2);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    assert_eq!(cb.state(), CircuitState::Closed);
    assert!(cb.allow_at_ns(100));
    cb.record_failure_at_ns(100);
    cb.record_failure_at_ns(200);
    assert_eq!(cb.snapshot_at_ns(200).get_consecutive_failures(), 2);
    cb.record_success_at_ns(250);
    assert_eq!(cb.snapshot_at_ns(250).get_consecutive_failures(), 0);
    cb.record_failure_at_ns(300);
    cb.record_failure_at_ns(310);
    cb.record_failure_at_ns(320);
    assert_eq!(cb.state(), CircuitState::Open);
    let rej: CircuitDecision = cb.try_acquire_at_ns(1_320);
    assert!(!rej.is_allowed());
    assert_eq!(rej.get_state(), CircuitState::Open);
    assert_eq!(rej.get_retry_after_ns(), 4_000);
    assert_eq!(rej.retry_after(), Duration::from_nanos(4_000));
    let p1: CircuitDecision = cb.try_acquire_at_ns(5_320);
    assert!(p1.is_allowed());
    assert!(p1.is_probe());
    assert_eq!(p1.get_state(), CircuitState::HalfOpen);
    let p2: CircuitDecision = cb.try_acquire_at_ns(5_330);
    assert!(p2.is_allowed());
    assert!(p2.is_probe());
    let p3: CircuitDecision = cb.try_acquire_at_ns(5_340);
    assert!(!p3.is_allowed());
    assert_eq!(p3.get_state(), CircuitState::HalfOpen);
    cb.record_failure_for_at_ns(p1, 5_350);
    assert_eq!(cb.state(), CircuitState::Open);
    cb.record_success_for_at_ns(p2, 5_360);
    assert_eq!(cb.state(), CircuitState::Open);
    let q1: CircuitDecision = cb.try_acquire_at_ns(10_350);
    assert!(q1.is_allowed());
    assert!(q1.is_probe());
    let q2: CircuitDecision = cb.try_acquire_at_ns(10_360);
    assert!(q2.is_allowed());
    cb.record_success_for_at_ns(q1, 10_370);
    assert_eq!(cb.state(), CircuitState::HalfOpen);
    assert_eq!(cb.snapshot_at_ns(10_370).get_half_open_succeeded(), 1);
    cb.record_success_for_at_ns(q2, 10_380);
    assert_eq!(cb.state(), CircuitState::Closed);
    let snap: CircuitSnapshot = cb.snapshot_at_ns(10_380);
    assert_eq!(snap.total_calls(), 0);
    assert_eq!(snap.get_consecutive_failures(), 0);
}

#[test]
fn test_guard_drop_cancel_and_call_helper() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(2))
        .with_failure_rate_bps(None)
        .with_cooldown_ns(1_000_000_000)
        .with_half_open_max_probes(1);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    let ok_val: Result<u32, CallError<&str>> = cb.call(|| Ok(42u32));
    assert_eq!(ok_val, Ok(42));
    let err_val: Result<u32, CallError<&str>> = cb.call(|| Err("boom"));
    assert_eq!(err_val, Err(CallError::Inner("boom")));
    assert_eq!(err_val.unwrap_err().into_inner(), Some("boom"));
    {
        let _unmarked_guard: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    }
    assert_eq!(cb.state(), CircuitState::Open);
    let rejected: Result<u32, CallError<&str>> = cb.call(|| Ok(7u32));
    let rej_err: CallError<&str> = rejected.unwrap_err();
    assert!(rej_err.is_rejected());
    assert!(!rej_err.to_string().is_empty());
    assert_eq!(rej_err.into_inner(), None);
    cb.reset();
    assert_eq!(cb.state(), CircuitState::Closed);
    cb.force_open_at_ns(100);
    assert_eq!(cb.state(), CircuitState::Open);
    let probe: CircuitDecision = cb.try_acquire_at_ns(1_000_000_100);
    assert!(probe.is_allowed());
    assert!(probe.is_probe());
    assert!(!cb.allow_at_ns(1_000_000_200));
    cb.reset();
    assert_eq!(cb.state(), CircuitState::Closed);
    let g: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    g.cancel();
    assert_eq!(cb.snapshot().total_calls(), 0);
}

#[test]
fn test_multi_cycle_and_monotonic_clock_methods() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(1))
        .with_failure_rate_bps(None)
        .with_window(Duration::from_secs(1))
        .unwrap()
        .with_cooldown(Duration::from_nanos(100))
        .unwrap()
        .with_half_open_max_probes(1);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    let mut cycle: u64 = 0;
    while cycle < 12 {
        let base_ns: u64 = cycle * 1_000;
        assert!(cb.allow_at_ns(base_ns));
        cb.record_failure_at_ns(base_ns);
        assert_eq!(cb.state(), CircuitState::Open);
        assert!(!cb.allow_at_ns(base_ns + 50));
        let probe: CircuitDecision = cb.try_acquire_at_ns(base_ns + 100);
        assert!(probe.is_allowed());
        assert!(probe.is_probe());
        cb.record_success_for_at_ns(probe, base_ns + 110);
        assert_eq!(cb.state(), CircuitState::Closed);
        cycle += 1;
    }
    let live_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    assert!(live_cb.allow());
    live_cb.record_success();
    assert_eq!(live_cb.snapshot().get_window_successes(), 1);
}
