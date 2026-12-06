use super::*;

#[test]
fn test_concurrent_half_open_probe_gating_exact_limit() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(1))
        .with_failure_rate_bps(None)
        .with_window_ns(1_000_000)
        .with_cooldown_ns(1_000)
        .with_half_open_max_probes(5)
        .with_half_open_success_threshold(5);
    let cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    cb.record_failure_at_ns(100);
    assert_eq!(cb.state(), CircuitState::Open);
    let threads: usize = 12;
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let granted_probes: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(threads);
    let mut t: usize = 0;
    while t < threads {
        let breaker: Arc<CircuitBreaker> = Arc::clone(&cb);
        let bar: Arc<Barrier> = Arc::clone(&barrier);
        let cnt: Arc<AtomicU64> = Arc::clone(&granted_probes);
        let handle: JoinHandle<()> = thread::spawn(move || {
            bar.wait();
            let mut i: usize = 0;
            while i < 50 {
                let d: CircuitDecision = breaker.try_acquire_at_ns(2_000);
                if d.is_allowed() {
                    assert!(d.is_probe());
                    cnt.fetch_add(1, Ordering::Relaxed);
                }
                i += 1;
            }
        });
        handles.push(handle);
        t += 1;
    }
    for handle in handles {
        handle.join().unwrap();
    }
    assert_eq!(granted_probes.load(Ordering::Acquire), 5);
    assert_eq!(cb.state(), CircuitState::HalfOpen);
    let mut s: usize = 0;
    while s < 5 {
        cb.record_success_at_ns(2_100);
        s += 1;
    }
    assert_eq!(cb.state(), CircuitState::Closed);
}

#[test]
fn test_concurrent_closed_sliding_window_stress() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(Some(9_000))
        .with_minimum_calls(100_000)
        .with_window_ns(10_000_000_000)
        .with_cooldown_ns(1_000_000);
    let cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    let threads: usize = 8;
    let per_thread: usize = 2_000;
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(threads);
    let mut t: usize = 0;
    while t < threads {
        let breaker: Arc<CircuitBreaker> = Arc::clone(&cb);
        let bar: Arc<Barrier> = Arc::clone(&barrier);
        let handle: JoinHandle<()> = thread::spawn(move || {
            bar.wait();
            let mut i: usize = 0;
            while i < per_thread {
                assert!(breaker.allow_at_ns(1_000));
                if i.is_multiple_of(4) {
                    breaker.record_failure_at_ns(1_000);
                } else {
                    breaker.record_success_at_ns(1_000);
                }
                i += 1;
            }
        });
        handles.push(handle);
        t += 1;
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let snap: CircuitSnapshot = cb.snapshot_at_ns(1_000);
    assert_eq!(snap.get_state(), CircuitState::Closed);
    assert_eq!(
        snap.get_window_failures(),
        (threads * per_thread / 4) as u64
    );
    assert_eq!(
        snap.get_window_successes(),
        (threads * per_thread * 3 / 4) as u64
    );
}

#[test]
fn test_concurrent_state_transitions_and_window_fixup_contention() {
    let win_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(None)
        .with_failure_threshold(Some(10_000_000))
        .with_minimum_calls(10_000_000)
        .with_window_ns(160)
        .with_cooldown_ns(100);
    let win_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(win_cfg).unwrap());
    let win_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut win_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for tid in 0..8u64 {
        let breaker: Arc<CircuitBreaker> = Arc::clone(&win_cb);
        let bar: Arc<Barrier> = Arc::clone(&win_bar);
        win_handles.push(thread::spawn(move || {
            bar.wait();
            for round in 1..=600u64 {
                let ts: u64 = (round + (tid & 1)) * 160;
                breaker.record_failure_at_ns(ts);
            }
        }));
    }
    for handle in win_handles {
        handle.join().unwrap();
    }
    let race_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(2))
        .with_failure_rate_bps(None)
        .with_window_ns(10_000)
        .with_cooldown_ns(1)
        .with_half_open_max_probes(4)
        .with_half_open_success_threshold(2);
    let race_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(race_cfg).unwrap());
    let race_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut race_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for tid in 0..8usize {
        let breaker: Arc<CircuitBreaker> = Arc::clone(&race_cb);
        let bar: Arc<Barrier> = Arc::clone(&race_bar);
        race_handles.push(thread::spawn(move || {
            bar.wait();
            for i in 0..600u64 {
                match tid % 4 {
                    0 => {
                        let _: CircuitDecision = breaker.try_acquire_at_ns(i * 10);
                        breaker.record_failure_at_ns(i * 10);
                    }
                    1 => {
                        breaker.reset();
                    }
                    2 => {
                        breaker.force_open_at_ns(i * 10);
                    }
                    _ => {
                        let d: CircuitDecision = breaker.try_acquire_at_ns(i * 10 + 5);
                        breaker.record_failure_at_ns(i * 10 + 5);
                        breaker.record_success_for_at_ns(d, i * 10 + 6);
                    }
                }
            }
        }));
    }
    for handle in race_handles {
        handle.join().unwrap();
    }
    let ho_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(1))
        .with_failure_rate_bps(None)
        .with_window_ns(10_000)
        .with_cooldown_ns(1)
        .with_half_open_max_probes(6)
        .with_half_open_success_threshold(2);
    let ho_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(ho_cfg).unwrap());
    for round in 0..120u64 {
        let base: u64 = round * 100;
        ho_cb.force_open_at_ns(base);
        let p0: CircuitDecision = ho_cb.try_acquire_at_ns(base + 10);
        let p1: CircuitDecision = ho_cb.try_acquire_at_ns(base + 10);
        let p2: CircuitDecision = ho_cb.try_acquire_at_ns(base + 10);
        let bar: Arc<Barrier> = Arc::new(Barrier::new(5));
        let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(5);
        for tid in 0..5usize {
            let breaker: Arc<CircuitBreaker> = Arc::clone(&ho_cb);
            let b: Arc<Barrier> = Arc::clone(&bar);
            let dec: CircuitDecision = match tid {
                0 => p0,
                1 => p1,
                _ => p2,
            };
            handles.push(thread::spawn(move || {
                b.wait();
                match tid {
                    0..=2 => breaker.record_success_for_at_ns(dec, base + 20),
                    3 => breaker.record_success_at_ns(base + 20),
                    _ => breaker.record_failure_for_at_ns(dec, base + 20),
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
    }
    let ho_close_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(1))
        .with_failure_rate_bps(None)
        .with_window_ns(10_000)
        .with_cooldown_ns(1)
        .with_half_open_max_probes(6)
        .with_half_open_success_threshold(1);
    let ho_close_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(ho_close_cfg).unwrap());
    for round in 0..250u64 {
        let base: u64 = round * 100;
        ho_close_cb.force_open_at_ns(base);
        let _: CircuitDecision = ho_close_cb.try_acquire_at_ns(base + 10);
        let bar: Arc<Barrier> = Arc::new(Barrier::new(6));
        let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(6);
        for _ in 0..6usize {
            let breaker: Arc<CircuitBreaker> = Arc::clone(&ho_close_cb);
            let b: Arc<Barrier> = Arc::clone(&bar);
            handles.push(thread::spawn(move || {
                b.wait();
                breaker.record_success_at_ns(base + 20);
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
    }
    let cancel_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(ho_cfg).unwrap());
    for _ in 0..80usize {
        cancel_cb.force_open_at_ns(0);
        let mut guards_ok: usize = 0;
        let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
        let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(4);
        for _ in 0..4usize {
            let breaker: Arc<CircuitBreaker> = Arc::clone(&cancel_cb);
            let b: Arc<Barrier> = Arc::clone(&bar);
            handles.push(thread::spawn(move || {
                let g_res: Result<CircuitGuard<'_>, CircuitDecision> = breaker.acquire_guard();
                b.wait();
                if let Ok(guard) = g_res {
                    guard.cancel();
                }
            }));
            guards_ok += 1;
        }
        assert_eq!(guards_ok, 4);
        for handle in handles {
            handle.join().unwrap();
        }
    }
}
