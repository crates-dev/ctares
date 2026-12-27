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
    fn run_call(
        breaker: &CircuitBreaker,
        outcome: Result<u32, &'static str>,
    ) -> Result<u32, CallError<&'static str>> {
        breaker.call(|| outcome)
    }
    let ok_val: Result<u32, CallError<&str>> = run_call(&cb, Ok(42u32));
    assert_eq!(ok_val, Ok(42));
    let err_val: Result<u32, CallError<&str>> = run_call(&cb, Err("boom"));
    assert_eq!(err_val, Err(CallError::Inner("boom")));
    assert_eq!(err_val.unwrap_err().into_inner(), Some("boom"));
    {
        let _unmarked_guard: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    }
    assert_eq!(cb.state(), CircuitState::Open);
    let rejected: Result<u32, CallError<&str>> = run_call(&cb, Ok(7u32));
    let rej_err: CallError<&str> = rejected.unwrap_err();
    assert!(rej_err.is_rejected());
    assert!(!rej_err.to_string().is_empty());
    assert_eq!(rej_err.into_inner(), None);
    cb.reset();
    assert_eq!(cb.state(), CircuitState::Closed);
    cb.force_open_at_ns(100);
    assert!(!cb.allow_at_ns(500));
    assert!(cb.allow_at_ns(1_000_000_100));
    cb.reset();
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
    let live_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(1))
        .with_failure_rate_bps(None)
        .with_window(Duration::from_secs(60))
        .unwrap()
        .with_cooldown(Duration::from_secs(60))
        .unwrap()
        .with_half_open_max_probes(1);
    let live_cb: CircuitBreaker = CircuitBreaker::new(live_cfg).unwrap();
    assert!(live_cb.allow());
    live_cb.record_success();
    assert_eq!(live_cb.snapshot().get_window_successes(), 1);
    live_cb.record_failure();
    assert_eq!(live_cb.state(), CircuitState::Open);
    assert!(!live_cb.allow());
    let live_open_snap: CircuitSnapshot = live_cb.snapshot_at_ns(0);
    assert_eq!(live_open_snap.get_state(), CircuitState::Open);
    assert!(live_open_snap.get_generation() >= 1);
    assert_eq!(live_open_snap.get_half_open_dispatched(), 0);
    let _: u64 = live_open_snap.get_retry_after_ns();
    assert_eq!(live_open_snap.failure_rate(), 0.0);
    live_cb.reset();
    let closed_dec: CircuitDecision = live_cb.try_acquire_at_ns(0);
    assert!(closed_dec.is_allowed());
    assert_eq!(closed_dec.get_state(), CircuitState::Closed);
    live_cb.force_open();
    assert_eq!(live_cb.state(), CircuitState::Open);
    live_cb.record_success_at_ns(100);
    live_cb.record_failure_at_ns(100);
    let rejected_dec: CircuitDecision = live_cb.try_acquire_at_ns(0);
    assert!(!rejected_dec.is_allowed());
    live_cb.record_success_for_at_ns(rejected_dec, 100);
    live_cb.record_failure_for_at_ns(rejected_dec, 100);
    live_cb.record_failure_for_at_ns(closed_dec, 100);
}

#[test]
fn test_half_open_guard_cancel_and_combined_trip_predicates() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(1))
        .with_failure_rate_bps(None)
        .with_window_ns(256)
        .with_cooldown_ns(1)
        .with_half_open_max_probes(2)
        .with_half_open_success_threshold(2);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    cb.force_open_at_ns(0);
    let g1: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    assert!(g1.get_decision().is_probe());
    assert_eq!(cb.snapshot().get_half_open_dispatched(), 1);
    g1.cancel();
    assert_eq!(cb.snapshot().get_half_open_dispatched(), 0);
    let g2: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    cb.force_open_at_ns(0);
    g2.cancel();
    let g3: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    cb.force_open_at_ns(0);
    let g4: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    g3.cancel();
    g4.cancel();
    let count_trip_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(None)
        .with_failure_threshold(Some(3))
        .with_minimum_calls(3)
        .with_window_ns(256)
        .with_cooldown_ns(100);
    let count_cb: CircuitBreaker = CircuitBreaker::new(count_trip_cfg).unwrap();
    count_cb.record_failure_at_ns(0);
    count_cb.record_failure_at_ns(16);
    count_cb.record_failure_at_ns(32);
    assert_eq!(count_cb.state(), CircuitState::Open);
    let both_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_threshold(Some(2))
        .with_failure_rate_bps(Some(9_000))
        .with_minimum_calls(4)
        .with_window_ns(256)
        .with_cooldown_ns(100);
    let both_cb: CircuitBreaker = CircuitBreaker::new(both_cfg).unwrap();
    both_cb.record_success_at_ns(0);
    both_cb.record_success_at_ns(16);
    both_cb.record_success_at_ns(32);
    both_cb.record_failure_at_ns(48);
    assert_eq!(both_cb.state(), CircuitState::Closed);
    both_cb.record_failure_at_ns(64);
    assert_eq!(both_cb.state(), CircuitState::Open);
}

fn poll_ready<F, O>(future: F) -> O
where
    F: Future<Output = O>,
{
    let waker: Waker = Waker::noop().clone();
    let mut cx: Context<'_> = Context::from_waker(&waker);
    let pinned: Pin<&mut F> = pin!(future);
    match pinned.poll(&mut cx) {
        Poll::Ready(out) => out,
        Poll::Pending => panic!("future unexpectedly pending"),
    }
}

#[test]
fn test_call_async_and_generation_and_multithread_stripes() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(2))
        .with_failure_rate_bps(Some(5_000))
        .with_minimum_calls(10)
        .with_window_ns(1_000_000_000)
        .with_cooldown_ns(1_000_000_000);
    let cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    assert_eq!(cb.generation(), 0);
    assert_eq!(
        poll_ready(cb.call_async(|| async { Ok::<u32, &'static str>(42) })),
        Ok(42)
    );
    assert_eq!(
        poll_ready(cb.call_async(|| async { Err::<u32, &'static str>("boom") })),
        Err(CallError::Inner("boom"))
    );
    assert_eq!(
        poll_ready(cb.call_async(|| async { Err::<u32, &'static str>("boom2") })),
        Err(CallError::Inner("boom2"))
    );
    assert_eq!(cb.state(), CircuitState::Open);
    assert!(cb.generation() >= 1);
    assert!(matches!(
        poll_ready(cb.call_async(|| async { Ok::<u32, &'static str>(7) })),
        Err(CallError::Rejected { .. })
    ));
    cb.reset();
    assert_eq!(cb.state(), CircuitState::Closed);
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(4);
    for _ in 0..4usize {
        let b: Arc<CircuitBreaker> = Arc::clone(&cb);
        handles.push(thread::spawn(move || {
            for i in 0..64u64 {
                b.record_success_at_ns(i * 4);
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let snap: CircuitSnapshot = cb.snapshot_at_ns(256);
    assert_eq!(snap.get_window_successes(), 256);
    cb.record_failure_at_ns(260);
    assert_eq!(cb.state(), CircuitState::Closed);
    cb.reset();
    assert_eq!(cb.snapshot_at_ns(260).get_window_successes(), 0);
    let short_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(1))
        .with_cooldown_ns(1_000_000)
        .with_half_open_max_probes(1);
    let short_cb: CircuitBreaker = CircuitBreaker::new(short_cfg).unwrap();
    short_cb.force_open();
    assert!(!short_cb.allow());
    thread::sleep(Duration::from_millis(3));
    assert!(short_cb.allow());
    assert!(!short_cb.allow());
}

#[test]
fn test_batch_apis_and_coarse_deadline_boundaries() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(Some(10_000))
        .with_minimum_calls(1_000_000)
        .with_window_ns(16_000)
        .with_cooldown_ns(500)
        .with_half_open_max_probes(3)
        .with_half_open_success_threshold(2);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    assert_eq!(cb.allow_batch(0), 0);
    assert_eq!(cb.allow_batch(16), 16);
    assert_eq!(cb.allow_batch_at_ns(0, 0), 0);
    assert_eq!(cb.allow_batch_at_ns(16, 0), 16);
    cb.record_success_batch_at_ns(0, 100);
    cb.record_failure_batch_at_ns(0, 100);
    cb.record_success_batch_at_ns(5, 100);
    cb.record_success_batch_at_ns(7, 100);
    assert_eq!(cb.snapshot_at_ns(100).get_window_successes(), 12);
    cb.record_success_batch_at_ns(3, 32_100);
    assert_eq!(cb.snapshot_at_ns(32_100).get_window_successes(), 3);
    cb.record_failure_batch_at_ns(u64::from(u16::MAX), 32_100);
    cb.record_failure_batch_at_ns(10, 32_100);
    assert_eq!(
        cb.snapshot_at_ns(32_100).get_consecutive_failures(),
        u16::MAX
    );
    cb.record_success_batch_at_ns(1, 32_100);
    assert_eq!(cb.snapshot_at_ns(32_100).get_consecutive_failures(), 0);
    cb.force_open_at_ns(1_000);
    assert_eq!(cb.allow_batch_at_ns(4, 1_100), 0);
    assert_eq!(cb.allow_batch_at_ns(2, 1_500), 2);
    assert_eq!(cb.allow_batch_at_ns(4, 1_500), 1);
    assert_eq!(cb.allow_batch_at_ns(4, 1_500), 0);
    cb.record_success_batch_at_ns(2, 1_500);
    assert_eq!(cb.state(), CircuitState::Closed);
    cb.force_open_at_ns(2_000);
    assert_eq!(cb.allow_batch_at_ns(1, 2_500), 1);
    cb.record_failure_batch_at_ns(1, 2_500);
    assert_eq!(cb.state(), CircuitState::Open);
    cb.record_success_batch_at_ns(1, 2_600);
    cb.record_failure_batch_at_ns(1, 2_600);
    assert_eq!(cb.state(), CircuitState::Open);
    let large_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(2))
        .with_failure_rate_bps(None)
        .with_cooldown_ns(10_000);
    let large_cb: CircuitBreaker = CircuitBreaker::new(large_cfg).unwrap();
    large_cb.force_open_at_ns(0);
    assert_eq!(large_cb.allow_batch_at_ns(4, 1_000), 0);
    assert!(!large_cb.allow_at_ns(1_000));
    assert!(!large_cb.allow_at_ns(9_500));
    assert!(large_cb.allow_at_ns(10_000));
    large_cb.reset();
    large_cb.force_open_at_ns(u64::MAX - 500);
    assert!(!large_cb.allow_at_ns(u64::MAX - 100));
    assert!(!large_cb.allow());
    let trip_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(3))
        .with_failure_rate_bps(None)
        .with_cooldown_ns(10_000);
    let trip_cb: CircuitBreaker = CircuitBreaker::new(trip_cfg).unwrap();
    trip_cb.record_failure_batch_at_ns(3, 100);
    assert_eq!(trip_cb.state(), CircuitState::Open);
    let rate_zero_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_threshold(None)
        .with_failure_rate_bps(Some(5_000))
        .with_minimum_calls(2)
        .with_window_ns(10_000_000);
    let rate_zero_cb: CircuitBreaker = CircuitBreaker::new(rate_zero_cfg).unwrap();
    rate_zero_cb.record_failure_at_ns(0);
    assert_eq!(rate_zero_cb.state(), CircuitState::Closed);
    rate_zero_cb.record_failure_at_ns(0);
    assert_eq!(rate_zero_cb.state(), CircuitState::Open);
    let rate_mix_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_threshold(None)
        .with_failure_rate_bps(Some(5_000))
        .with_minimum_calls(4)
        .with_window_ns(10_000_000);
    let rate_mix_cb: CircuitBreaker = CircuitBreaker::new(rate_mix_cfg).unwrap();
    rate_mix_cb.record_success_at_ns(0);
    rate_mix_cb.record_failure_at_ns(0);
    assert_eq!(rate_mix_cb.state(), CircuitState::Closed);
    let count_min_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_threshold(Some(2))
        .with_failure_rate_bps(None)
        .with_minimum_calls(4)
        .with_window_ns(10_000_000);
    let count_min_cb: CircuitBreaker = CircuitBreaker::new(count_min_cfg).unwrap();
    count_min_cb.record_success_at_ns(0);
    count_min_cb.record_failure_at_ns(0);
    count_min_cb.record_failure_at_ns(0);
    assert_eq!(count_min_cb.state(), CircuitState::Closed);
    count_min_cb.record_success_at_ns(0);
    count_min_cb.record_failure_at_ns(0);
    assert_eq!(count_min_cb.state(), CircuitState::Open);
    let sat_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(Some(10_000))
        .with_minimum_calls(1_000_000)
        .with_window_ns(10_000_000_000);
    let sat_cb: CircuitBreaker = CircuitBreaker::new(sat_cfg).unwrap();
    sat_cb.record_success_at_ns(0);
    for _ in 0..=u16::MAX {
        sat_cb.record_failure_at_ns(0);
    }
    assert_eq!(
        sat_cb.snapshot_at_ns(0).get_consecutive_failures(),
        u16::MAX
    );
    let live_batch_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(5))
        .with_failure_rate_bps(None)
        .with_window_ns(10_000_000_000)
        .with_cooldown_ns(10_000_000);
    let live_batch_cb: CircuitBreaker = CircuitBreaker::new(live_batch_cfg).unwrap();
    live_batch_cb.record_success_batch(0);
    live_batch_cb.record_failure_batch(0);
    live_batch_cb.record_success_batch(16);
    assert_eq!(live_batch_cb.snapshot().get_window_successes(), 16);
    assert_eq!(live_batch_cb.state(), CircuitState::Closed);
    live_batch_cb.record_failure_batch(2);
    assert_eq!(live_batch_cb.snapshot().get_window_failures(), 2);
    assert_eq!(live_batch_cb.state(), CircuitState::Closed);
    live_batch_cb.record_failure_batch(3);
    assert_eq!(live_batch_cb.state(), CircuitState::Open);
    let shared_fail_cb: Arc<CircuitBreaker> = Arc::new(
        CircuitBreaker::new(
            CircuitBreakerConfig::new()
                .with_consecutive_failure_threshold(Some(100))
                .with_failure_rate_bps(None)
                .with_window_ns(10_000_000_000),
        )
        .unwrap(),
    );
    shared_fail_cb.record_success_at_ns(0);
    shared_fail_cb.record_failure_at_ns(0);
    let peer_cb: Arc<CircuitBreaker> = Arc::clone(&shared_fail_cb);
    thread::spawn(move || {
        peer_cb.record_failure_at_ns(0);
    })
    .join()
    .unwrap();
    shared_fail_cb.record_failure_at_ns(0);
    assert_eq!(
        shared_fail_cb.snapshot_at_ns(0).get_consecutive_failures(),
        3
    );
    let acq_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(2))
        .with_failure_rate_bps(None)
        .with_cooldown_ns(1_000_000)
        .with_half_open_max_probes(3)
        .with_half_open_success_threshold(2);
    let acq_cb: CircuitBreaker = CircuitBreaker::new(acq_cfg).unwrap();
    let (n_zero, d_zero): (usize, CircuitDecision) = acq_cb.try_acquire_batch(0);
    assert_eq!(n_zero, 0);
    assert!(!d_zero.is_allowed());
    assert_eq!(d_zero.get_state(), CircuitState::Closed);
    let (n_closed, d_closed): (usize, CircuitDecision) = acq_cb.try_acquire_batch(64);
    assert_eq!(n_closed, 64);
    assert!(d_closed.is_allowed());
    assert!(!d_closed.is_probe());
    assert_eq!(d_closed.get_state(), CircuitState::Closed);
    let (n_at_closed, d_at_closed): (usize, CircuitDecision) = acq_cb.try_acquire_batch_at_ns(8, 0);
    assert_eq!(n_at_closed, 8);
    assert!(d_at_closed.is_allowed());
    acq_cb.force_open_at_ns(1_000);
    let (n_open_wait, d_open_wait): (usize, CircuitDecision) =
        acq_cb.try_acquire_batch_at_ns(4, 500_000);
    assert_eq!(n_open_wait, 0);
    assert!(!d_open_wait.is_allowed());
    assert_eq!(d_open_wait.get_state(), CircuitState::Open);
    assert!(d_open_wait.get_retry_after_ns() > 0);
    let (n_open_zero, d_open_zero): (usize, CircuitDecision) =
        acq_cb.try_acquire_batch_at_ns(0, 2_000_000);
    assert_eq!(n_open_zero, 0);
    assert!(!d_open_zero.is_allowed());
    assert_eq!(d_open_zero.get_state(), CircuitState::Open);
    assert_eq!(d_open_zero.get_retry_after_ns(), 0);
    let (n_ho_1, d_ho_1): (usize, CircuitDecision) = acq_cb.try_acquire_batch_at_ns(2, 2_000_000);
    assert_eq!(n_ho_1, 2);
    assert!(d_ho_1.is_allowed());
    assert!(d_ho_1.is_probe());
    assert_eq!(d_ho_1.get_state(), CircuitState::HalfOpen);
    let (n_ho_2, d_ho_2): (usize, CircuitDecision) = acq_cb.try_acquire_batch_at_ns(4, 2_000_000);
    assert_eq!(n_ho_2, 1);
    assert!(d_ho_2.is_allowed());
    assert!(d_ho_2.is_probe());
    let (n_ho_sat, d_ho_sat): (usize, CircuitDecision) =
        acq_cb.try_acquire_batch_at_ns(4, 2_000_000);
    assert_eq!(n_ho_sat, 0);
    assert!(!d_ho_sat.is_allowed());
    assert!(!d_ho_sat.is_probe());
    assert_eq!(d_ho_sat.get_state(), CircuitState::HalfOpen);
    acq_cb.force_open();
    assert_eq!(acq_cb.allow_batch(4), 0);
    let (n_live_open, d_live_open): (usize, CircuitDecision) = acq_cb.try_acquire_batch(4);
    assert_eq!(n_live_open, 0);
    assert!(!d_live_open.is_allowed());
    assert_eq!(d_live_open.get_state(), CircuitState::Open);
    thread::sleep(Duration::from_millis(3));
    assert_eq!(acq_cb.allow_batch(2), 2);
    assert_eq!(acq_cb.allow_batch(4), 1);
    assert_eq!(acq_cb.allow_batch(4), 0);
    let fused_cb: CircuitBreaker = CircuitBreaker::new(acq_cfg).unwrap();
    assert_eq!(fused_cb.allow_and_record_success_batch(0), 0);
    assert_eq!(fused_cb.allow_and_record_success_batch_at_ns(0, 0), 0);
    assert_eq!(fused_cb.allow_and_record_success_batch(8), 8);
    assert_eq!(fused_cb.allow_and_record_success_batch_at_ns(4, 100), 4);
    assert_eq!(fused_cb.snapshot_at_ns(100).get_window_successes(), 12);
    fused_cb.force_open_at_ns(1_000);
    assert_eq!(fused_cb.allow_and_record_success_batch_at_ns(4, 500_000), 0);
    assert_eq!(
        fused_cb.allow_and_record_success_batch_at_ns(1, 2_000_000),
        1
    );
    assert_eq!(fused_cb.state(), CircuitState::HalfOpen);
    assert_eq!(
        fused_cb.allow_and_record_success_batch_at_ns(2, 2_000_000),
        2
    );
    assert_eq!(fused_cb.state(), CircuitState::Closed);
    fused_cb.force_open_at_ns(3_000_000);
    assert_eq!(fused_cb.allow_batch_at_ns(3, 5_000_000), 3);
    assert_eq!(
        fused_cb.allow_and_record_success_batch_at_ns(2, 5_000_000),
        0
    );
    fused_cb.force_open();
    assert_eq!(fused_cb.allow_and_record_success_batch(4), 0);
    let rate_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_failure_rate_bps(Some(5_000))
        .with_minimum_calls(4)
        .with_window_ns(1_000_000_000);
    let rate_cb: CircuitBreaker = CircuitBreaker::new(rate_cfg).unwrap();
    rate_cb.record_success_at_ns(1_000);
    rate_cb.record_success_at_ns(1_000);
    rate_cb.record_failure_at_ns(1_000);
    rate_cb.record_failure_at_ns(1_000);
    assert_eq!(rate_cb.state(), CircuitState::Open);
    let instant_cb: CircuitBreaker = CircuitBreaker::with_clock(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(32))
            .with_window_ns(1_000_000_000)
            .with_cooldown_ns(1_000_000),
        CircuitClock::from_instant(Instant::now()),
    )
    .unwrap();
    instant_cb.record_success();
    instant_cb.force_open();
    instant_cb.record_success();
    let live_clear_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(32))
            .with_window_ns(1_000_000_000)
            .with_cooldown_ns(1_000_000),
    )
    .unwrap();
    live_clear_cb.record_success();
    live_clear_cb.record_failure_at_ns(0);
    live_clear_cb.record_success();
    assert_eq!(
        live_clear_cb.snapshot_at_ns(0).get_consecutive_failures(),
        0
    );
    let multi_lane_cb: Arc<CircuitBreaker> = Arc::new(
        CircuitBreaker::new(
            CircuitBreakerConfig::new()
                .with_consecutive_failure_threshold(Some(32))
                .with_failure_threshold(Some(32))
                .with_failure_rate_bps(None)
                .with_window_ns(1_600)
                .with_cooldown_ns(1_000),
        )
        .unwrap(),
    );
    multi_lane_cb.record_failure_at_ns(0);
    multi_lane_cb.record_failure_at_ns(4);
    multi_lane_cb.reset();
    multi_lane_cb.record_failure_at_ns(0);
    let shared_peer: Arc<CircuitBreaker> = Arc::clone(&multi_lane_cb);
    thread::spawn(move || {
        shared_peer.record_failure_at_ns(0);
    })
    .join()
    .unwrap();
    for _ in 0..5usize {
        multi_lane_cb.record_failure_at_ns(0);
    }
    assert_eq!(multi_lane_cb.snapshot_at_ns(1_700).get_window_failures(), 0);
    multi_lane_cb.record_failure_at_ns(1_700);
    assert_eq!(multi_lane_cb.snapshot_at_ns(1_700).get_window_failures(), 1);
}

#[test]
fn test_live_epoch0_batch_and_open_tick_guard_fallbacks() {
    for _ in 0..8usize {
        let sub_coarse_cb: CircuitBreaker = CircuitBreaker::new(
            CircuitBreakerConfig::new()
                .with_consecutive_failure_threshold(Some(1))
                .with_failure_rate_bps(None)
                .with_cooldown_ns(35_000),
        )
        .unwrap();
        sub_coarse_cb.force_open_at_ns(0);
        if !sub_coarse_cb.allow() {
            break;
        }
    }
    let fail_only_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(5))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    fail_only_cb.record_failure_batch(1);
    fail_only_cb.record_failure_batch(2);
    assert_eq!(fail_only_cb.state(), CircuitState::Closed);
    fail_only_cb.record_failure_batch(3);
    assert_eq!(fail_only_cb.state(), CircuitState::Open);
    fail_only_cb.record_success_batch(1);
    fail_only_cb.record_failure_batch(1);
    assert_eq!(fail_only_cb.state(), CircuitState::Open);
    let short_bucket_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(10))
            .with_failure_rate_bps(None)
            .with_window_ns(1_600_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    thread::sleep(Duration::from_millis(2));
    assert_eq!(short_bucket_cb.allow_and_record_success_batch(2), 2);
    short_bucket_cb.record_success_batch(2);
    short_bucket_cb.record_failure_batch(1);
    assert_eq!(short_bucket_cb.state(), CircuitState::Closed);
    let slow_for_dec: CircuitDecision = short_bucket_cb.try_acquire();
    short_bucket_cb.record_success_for(slow_for_dec);
    let live_for_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(5))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(1_000_000)
            .with_half_open_success_threshold(1),
    )
    .unwrap();
    let ok_dec: CircuitDecision = live_for_cb.try_acquire();
    live_for_cb.record_success_for(ok_dec);
    live_for_cb.force_open();
    let rejected_dec: CircuitDecision = live_for_cb.try_acquire();
    assert!(!rejected_dec.is_allowed());
    live_for_cb.record_success_for(rejected_dec);
    live_for_cb.record_success_for(ok_dec);
    assert_eq!(live_for_cb.allow_batch(4), 0);
    assert_eq!(live_for_cb.allow_and_record_success_batch(4), 0);
    thread::sleep(Duration::from_millis(2));
    let probe_dec: CircuitDecision = live_for_cb.try_acquire();
    assert!(probe_dec.is_probe());
    live_for_cb.record_success_for(probe_dec);
    assert_eq!(live_for_cb.state(), CircuitState::Closed);
    let expire_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(1))
            .with_failure_rate_bps(None)
            .with_cooldown_ns(1_000_000),
    )
    .unwrap();
    expire_cb.force_open();
    thread::sleep(Duration::from_millis(2));
    assert_eq!(expire_cb.allow_and_record_success_batch(1), 1);
    let fail_for_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(4))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(1_000_000),
    )
    .unwrap();
    let empty_snap: CircuitSnapshot = fail_for_cb.snapshot();
    assert_eq!(empty_snap.get_window_successes(), 0);
    assert_eq!(empty_snap.get_window_failures(), 0);
    assert_eq!(empty_snap.get_consecutive_failures(), 0);
    fail_for_cb.record_failure_batch(1);
    let f_dec: CircuitDecision = fail_for_cb.try_acquire();
    fail_for_cb.record_failure_for(f_dec);
    let fail_only_snap: CircuitSnapshot = fail_for_cb.snapshot();
    assert_eq!(fail_only_snap.get_window_failures(), 2);
    assert_eq!(fail_only_snap.get_consecutive_failures(), 2);
    fail_for_cb.record_failure_for(f_dec);
    fail_for_cb.record_failure_for(f_dec);
    assert_eq!(fail_for_cb.state(), CircuitState::Open);
    let open_snap: CircuitSnapshot = fail_for_cb.snapshot();
    assert_eq!(open_snap.get_state(), CircuitState::Open);
    let rej_f_dec: CircuitDecision = fail_for_cb.try_acquire();
    assert!(!rej_f_dec.is_allowed());
    fail_for_cb.record_failure_for(rej_f_dec);
    fail_for_cb.record_failure_for(f_dec);
    thread::sleep(Duration::from_millis(2));
    let ho_f_dec: CircuitDecision = fail_for_cb.try_acquire();
    assert!(ho_f_dec.is_probe());
    fail_for_cb.record_failure_for(ho_f_dec);
    assert_eq!(fail_for_cb.state(), CircuitState::Open);
    let short_fail_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(10))
            .with_failure_rate_bps(None)
            .with_window_ns(1_600_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    thread::sleep(Duration::from_millis(2));
    let short_f_dec: CircuitDecision = short_fail_cb.try_acquire();
    short_fail_cb.record_failure_for(short_f_dec);
    let short_snap: CircuitSnapshot = short_fail_cb.snapshot();
    assert_eq!(short_snap.get_window_failures(), 1);
    let snap_mix_cb: Arc<CircuitBreaker> = Arc::new(
        CircuitBreaker::new(
            CircuitBreakerConfig::new()
                .with_consecutive_failure_threshold(Some(100))
                .with_failure_rate_bps(None)
                .with_window_ns(10_000_000_000)
                .with_cooldown_ns(10_000_000),
        )
        .unwrap(),
    );
    snap_mix_cb.record_success_at_ns(0);
    snap_mix_cb.record_success_at_ns(4);
    snap_mix_cb.record_failure_at_ns(0);
    snap_mix_cb.record_failure_at_ns(4);
    snap_mix_cb.record_failure();
    let mix_peer: Arc<CircuitBreaker> = Arc::clone(&snap_mix_cb);
    thread::spawn(move || {
        mix_peer.record_success();
        mix_peer.record_failure();
        let peer_snap: CircuitSnapshot = mix_peer.snapshot();
        assert_eq!(peer_snap.get_window_successes(), 3);
        assert_eq!(peer_snap.get_window_failures(), 4);
    })
    .join()
    .unwrap();
    let host_snap: CircuitSnapshot = snap_mix_cb.snapshot();
    assert_eq!(host_snap.get_window_successes(), 3);
    assert_eq!(host_snap.get_window_failures(), 4);
    let single_lane_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(100))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    single_lane_cb.record_success();
    let single_s_snap: CircuitSnapshot = single_lane_cb.snapshot();
    assert_eq!(single_s_snap.get_window_successes(), 1);
    assert_eq!(single_s_snap.get_window_failures(), 0);
    let multi_fail_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(100))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    multi_fail_cb.record_failure();
    multi_fail_cb.record_failure();
    let multi_f_snap: CircuitSnapshot = multi_fail_cb.snapshot();
    assert_eq!(multi_f_snap.get_window_successes(), 0);
    assert_eq!(multi_f_snap.get_window_failures(), 2);
    assert_eq!(multi_f_snap.get_consecutive_failures(), 2);
}

#[test]
fn test_wave25_closed_call_guard_and_live_record_failure_coverage() {
    let panic_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(10))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(1_000_000),
    )
    .unwrap();
    let unwound: bool = catch_unwind(AssertUnwindSafe(|| {
        let _: Result<(), CallError<&str>> = panic_cb.call(|| -> Result<(), &str> {
            panic!("intentional unwind");
        });
    }))
    .is_err();
    assert!(unwound);
    assert_eq!(panic_cb.snapshot().get_consecutive_failures(), 1);
    let non_closed_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(2))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(1_000_000)
            .with_half_open_max_probes(2)
            .with_half_open_success_threshold(1),
    )
    .unwrap();
    non_closed_cb.force_open();
    let rej_res: Result<u32, CallError<&str>> = non_closed_cb.call(|| Ok(1u32));
    assert!(matches!(rej_res, Err(CallError::Rejected { .. })));
    non_closed_cb.record_failure();
    thread::sleep(Duration::from_millis(2));
    let ho_err: Result<u32, CallError<&str>> = non_closed_cb.call(|| Err("probe-err"));
    assert_eq!(ho_err, Err(CallError::Inner("probe-err")));
    assert_eq!(non_closed_cb.state(), CircuitState::Open);
    thread::sleep(Duration::from_millis(2));
    let ho_ok: Result<u32, CallError<&str>> = non_closed_cb.call(|| Ok(42u32));
    assert_eq!(ho_ok, Ok(42u32));
    assert_eq!(non_closed_cb.state(), CircuitState::Closed);
    let mut_state_ok_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(5))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    let ok_mut: Result<u32, CallError<&str>> = mut_state_ok_cb.call(|| {
        mut_state_ok_cb.force_open();
        Ok(7u32)
    });
    assert_eq!(ok_mut, Ok(7u32));
    let mut_state_err_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(5))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    let err_mut: Result<u32, CallError<&str>> = mut_state_err_cb.call(|| {
        mut_state_err_cb.force_open();
        Err("mutated")
    });
    assert_eq!(err_mut, Err(CallError::Inner("mutated")));
    let trip_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(1))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    let trip_res: Result<u32, CallError<&str>> = trip_cb.call(|| Err("trip"));
    assert_eq!(trip_res, Err(CallError::Inner("trip")));
    assert_eq!(trip_cb.state(), CircuitState::Open);
    let no_trip_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(10))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    let no_trip_res: Result<u32, CallError<&str>> = no_trip_cb.call(|| Err("no-trip"));
    assert_eq!(no_trip_res, Err(CallError::Inner("no-trip")));
    let no_trip_res2: Result<u32, CallError<&str>> = no_trip_cb.call(|| Err("no-trip-2"));
    assert_eq!(no_trip_res2, Err(CallError::Inner("no-trip-2")));
    assert_eq!(no_trip_cb.state(), CircuitState::Closed);
    let short_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(10))
            .with_failure_rate_bps(None)
            .with_window_ns(1_600_000)
            .with_cooldown_ns(10_000_000),
    )
    .unwrap();
    thread::sleep(Duration::from_millis(2));
    let short_ok: Result<u32, CallError<&str>> = short_cb.call(|| Ok(1u32));
    assert_eq!(short_ok, Ok(1u32));
    let short_err: Result<u32, CallError<&str>> = short_cb.call(|| Err("slow-fail"));
    assert_eq!(short_err, Err(CallError::Inner("slow-fail")));
    short_cb.record_failure();
    assert_eq!(short_cb.state(), CircuitState::Closed);
}

#[test]
fn test_wave26_call_async_guard_and_snapshot_epoch0_coverage() {
    let cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(Some(3))
            .with_failure_rate_bps(None)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(1_000_000)
            .with_half_open_max_probes(2)
            .with_half_open_success_threshold(2),
    )
    .unwrap();
    let waker: Waker = Waker::noop().clone();
    let mut cx: Context<'_> = Context::from_waker(&waker);
    {
        let mut fut: Pin<&mut _> = pin!(cb.call_async(pending::<Result<u32, &'static str>>));
        assert!(matches!(fut.as_mut().poll(&mut cx), Poll::Pending));
    }
    assert_eq!(cb.snapshot().get_consecutive_failures(), 1);
    cb.force_open();
    assert!(matches!(
        poll_ready(cb.call_async(|| async { Ok::<u32, &'static str>(1) })),
        Err(CallError::Rejected { .. })
    ));
    thread::sleep(Duration::from_millis(3));
    {
        let mut fut: Pin<&mut _> = pin!(cb.call_async(pending::<Result<u32, &'static str>>));
        assert!(matches!(fut.as_mut().poll(&mut cx), Poll::Pending));
    }
    assert_eq!(cb.state(), CircuitState::Open);
    thread::sleep(Duration::from_millis(3));
    let g1: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    assert_eq!(cb.state(), CircuitState::HalfOpen);
    let g2: CircuitGuard<'_> = cb.acquire_guard().unwrap();
    assert!(matches!(
        poll_ready(cb.call_async(|| async { Ok::<u32, &'static str>(9) })),
        Err(CallError::Rejected { .. })
    ));
    g1.cancel();
    g2.cancel();
    assert_eq!(
        poll_ready(cb.call_async(|| async { Err::<u32, &'static str>("ho-err") })),
        Err(CallError::Inner("ho-err"))
    );
    assert_eq!(cb.state(), CircuitState::Open);
    thread::sleep(Duration::from_millis(3));
    assert_eq!(
        poll_ready(cb.call_async(|| async { Ok::<u32, &'static str>(11) })),
        Ok(11)
    );
    assert_eq!(
        poll_ready(cb.call_async(|| async { Ok::<u32, &'static str>(12) })),
        Ok(12)
    );
    assert_eq!(cb.state(), CircuitState::Closed);
}

#[test]
fn test_wave27_multi_epoch_snapshot_consec_and_shared_only_coverage() {
    let sat_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(Some(10_000))
        .with_minimum_calls(100_000)
        .with_window_ns(16_000_000)
        .with_cooldown_ns(1_000_000);
    let sat_cb: CircuitBreaker = CircuitBreaker::new(sat_cfg).unwrap();
    for _ in 0..65_540usize {
        sat_cb.record_failure_at_ns(2_000_000);
    }
    let sat_snap: CircuitSnapshot = sat_cb.snapshot_at_ns(2_000_000);
    assert_eq!(sat_snap.get_consecutive_failures(), u16::MAX);

    let owner_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(sat_cfg).unwrap());
    owner_cb.record_failure_at_ns(0);
    let snap_in_win: CircuitSnapshot = owner_cb.snapshot_at_ns(1_000_000);
    assert_eq!(snap_in_win.get_window_failures(), 1);
    assert_eq!(snap_in_win.get_consecutive_failures(), 1);
    let snap_past_win: CircuitSnapshot = owner_cb.snapshot_at_ns(20_000_000);
    assert_eq!(snap_past_win.get_window_failures(), 0);
    assert_eq!(snap_past_win.get_consecutive_failures(), 1);
    let reader_ref: Arc<CircuitBreaker> = Arc::clone(&owner_cb);
    let reader_handle: JoinHandle<(u64, u16)> = thread::spawn(move || {
        let s: CircuitSnapshot = reader_ref.snapshot_at_ns(1_000_000);
        (s.get_window_failures(), s.get_consecutive_failures())
    });
    assert_eq!(reader_handle.join().unwrap(), (1, 1));

    let shared_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(1))
        .with_failure_rate_bps(Some(5_000))
        .with_minimum_calls(5)
        .with_window_ns(16_000_000)
        .with_cooldown_ns(1_000_000)
        .with_half_open_max_probes(1)
        .with_half_open_success_threshold(1);
    let shared_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(shared_cfg).unwrap());
    shared_cb.record_failure_at_ns(0);
    assert_eq!(shared_cb.state(), CircuitState::Open);
    let probe_dec: CircuitDecision = shared_cb.try_acquire_at_ns(2_000_000);
    assert!(probe_dec.is_allowed());
    shared_cb.record_success_at_ns(2_000_000);
    assert_eq!(shared_cb.state(), CircuitState::Closed);
    let rate_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(Some(5_000))
        .with_minimum_calls(2)
        .with_window_ns(16_000_000)
        .with_cooldown_ns(1_000_000)
        .with_half_open_max_probes(1)
        .with_half_open_success_threshold(1);
    let shared_rate_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(rate_cfg).unwrap());
    shared_rate_cb.record_failure_at_ns(0);
    shared_rate_cb.reset();
    let shared_ref: Arc<CircuitBreaker> = Arc::clone(&shared_rate_cb);
    let writer_handle: JoinHandle<CircuitState> = thread::spawn(move || {
        shared_ref.record_failure_at_ns(4_000_000);
        shared_ref.record_failure_at_ns(4_000_000);
        shared_ref.state()
    });
    assert_eq!(writer_handle.join().unwrap(), CircuitState::Open);
}

#[test]
fn test_wave29_owner_buckets_and_epoch0_shared_failure_coverage() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(Some(10_000))
        .with_minimum_calls(100_000)
        .with_window_ns(16_000_000)
        .with_cooldown_ns(1_000_000);
    let single_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    single_cb.record_failure_batch_at_ns(1, 0);
    let snap_ep2: CircuitSnapshot = single_cb.snapshot_at_ns(2_000_000);
    assert_eq!(snap_ep2.get_window_failures(), 1);
    let snap_ep3: CircuitSnapshot = single_cb.snapshot_at_ns(3_000_000);
    assert_eq!(snap_ep3.get_window_failures(), 1);
    let snap_even_prev: CircuitSnapshot = single_cb.snapshot_at_ns(16_000_000);
    assert_eq!(snap_even_prev.get_window_failures(), 0);
    let snap_odd_prev: CircuitSnapshot = single_cb.snapshot_at_ns(17_000_000);
    assert_eq!(snap_odd_prev.get_window_failures(), 0);
    let multi_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    multi_cb.record_failure_at_ns(0);
    multi_cb.record_failure_at_ns(4);
    multi_cb.record_failure_at_ns(8);
    let snap_ep0_ml: CircuitSnapshot = multi_cb.snapshot_at_ns(12);
    assert_eq!(snap_ep0_ml.get_window_failures(), 3);
    multi_cb.record_failure_at_ns(1_000_004);
    multi_cb.record_failure_at_ns(16_000_004);
    let snap_ml_wrap: CircuitSnapshot = multi_cb.snapshot_at_ns(16_000_008);
    assert_eq!(snap_ml_wrap.get_window_failures(), 2);
    let shared_only_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    shared_only_cb.record_success_at_ns(0);
    shared_only_cb.reset();
    let worker_ref: Arc<CircuitBreaker> = Arc::clone(&shared_only_cb);
    let worker: JoinHandle<()> = thread::spawn(move || {
        worker_ref.record_failure_at_ns(0);
        worker_ref.record_failure_at_ns(2_000_000);
    });
    worker.join().unwrap();
    let snap_ep0_sh: CircuitSnapshot = shared_only_cb.snapshot_at_ns(0);
    assert_eq!(snap_ep0_sh.get_window_failures(), 1);
    let snap_ep2_sh: CircuitSnapshot = shared_only_cb.snapshot_at_ns(2_000_000);
    assert_eq!(snap_ep2_sh.get_window_failures(), 2);
}

#[test]
fn test_wave30_reset_multi_lane_and_shared_stripes_coverage() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(100))
        .with_failure_rate_bps(None)
        .with_window_ns(16_000_000)
        .with_cooldown_ns(1_000_000);
    let cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    cb.record_success_at_ns(0);
    cb.record_success_at_ns(4);
    cb.record_failure_at_ns(0);
    cb.record_failure_at_ns(4);
    let peer: Arc<CircuitBreaker> = Arc::clone(&cb);
    let handle: JoinHandle<()> = thread::spawn(move || {
        peer.record_success_at_ns(0);
        peer.record_failure_at_ns(0);
    });
    handle.join().unwrap();
    let before: CircuitSnapshot = cb.snapshot_at_ns(8);
    assert_eq!(before.get_window_successes(), 3);
    assert_eq!(before.get_window_failures(), 3);
    cb.reset();
    let after: CircuitSnapshot = cb.snapshot_at_ns(8);
    assert_eq!(after.get_window_successes(), 0);
    assert_eq!(after.get_window_failures(), 0);
    cb.record_success_batch_at_ns(1, 0);
    cb.record_failure_batch_at_ns(1, 0);
    cb.reset();
    let after_single: CircuitSnapshot = cb.snapshot_at_ns(8);
    assert_eq!(after_single.get_window_successes(), 0);
    assert_eq!(after_single.get_window_failures(), 0);
}
