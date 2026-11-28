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
