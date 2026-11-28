use super::*;

#[test]
fn test_gcra_config_validation() {
    assert_eq!(
        GcraConfig::from_emission_interval_ns(0, 5),
        Err(RateLimitError::ZeroPeriod)
    );
    assert_eq!(
        GcraConfig::from_emission_interval_ns(100, 0),
        Err(RateLimitError::ZeroBurst)
    );
    assert_eq!(GcraConfig::per_second(0, 5), Err(RateLimitError::ZeroRate));
    assert_eq!(
        GcraConfig::per_second(2_000_000_000, 5),
        Err(RateLimitError::Overflow)
    );
    assert_eq!(
        GcraConfig::from_interval(Duration::ZERO, 5),
        Err(RateLimitError::ZeroPeriod)
    );
    assert_eq!(
        GcraConfig::per_period(0, Duration::from_secs(1), 1),
        Err(RateLimitError::ZeroRate)
    );
    assert_eq!(
        GcraConfig::per_period(10, Duration::ZERO, 1),
        Err(RateLimitError::ZeroPeriod)
    );
    assert!(!RateLimitError::ZeroRate.to_string().is_empty());
    assert!(!RateLimitError::ZeroBurst.to_string().is_empty());
    assert!(!RateLimitError::ZeroPeriod.to_string().is_empty());
    assert!(!RateLimitError::InvalidLimit.to_string().is_empty());
    assert!(!RateLimitError::InvalidCapacity.to_string().is_empty());
    assert!(!RateLimitError::ZeroCapacity.to_string().is_empty());
    assert!(!RateLimitError::Overflow.to_string().is_empty());
    let cfg: GcraConfig = GcraConfig::per_period(10, Duration::from_millis(100), 5).unwrap();
    assert_eq!(cfg.get_emission_interval_ns(), 10_000_000);
    assert_eq!(cfg.get_burst(), 5);
}

#[test]
fn test_gcra_exact_burst_and_nanosecond_recovery() {
    let cfg: GcraConfig = GcraConfig::from_emission_interval_ns(100, 5).unwrap();
    let limiter: GcraLimiter = GcraLimiter::new(cfg);
    let mut step: u64 = 0;
    while step < 5 {
        let decision: RateLimitDecision = limiter.check_at_ns(0);
        let (allowed, remaining, reset_ns, retry_ns): (bool, u64, u64, u64) = decision.as_tuple();
        assert!(allowed);
        assert_eq!(remaining, 4 - step);
        assert_eq!(reset_ns, (step + 1) * 100);
        assert_eq!(retry_ns, 0);
        assert_eq!(decision.get_limit(), 5);
        step += 1;
    }
    let denied: RateLimitDecision = limiter.check_at_ns(0);
    assert!(!denied.is_allowed());
    assert_eq!(denied.get_remaining(), 0);
    assert_eq!(denied.get_reset_after_ns(), 500);
    assert_eq!(denied.get_retry_after_ns(), 100);
    assert_eq!(denied.retry_after(), Duration::from_nanos(100));
    assert_eq!(denied.reset_after(), Duration::from_nanos(500));
    let almost: RateLimitDecision = limiter.check_at_ns(99);
    assert!(!almost.is_allowed());
    assert_eq!(almost.get_retry_after_ns(), 1);
    let recovered: RateLimitDecision = limiter.check_at_ns(100);
    assert!(recovered.is_allowed());
    assert_eq!(recovered.get_remaining(), 0);
    assert_eq!(recovered.get_reset_after_ns(), 500);
    let cost_too_high: RateLimitDecision = limiter.check_n_at_ns(1000, 6);
    assert!(!cost_too_high.is_allowed());
    assert_eq!(cost_too_high.get_retry_after_ns(), u64::MAX);
    let zero_cost: RateLimitDecision = limiter.check_n_at_ns(1000, 0);
    assert!(zero_cost.is_allowed());
    assert_eq!(zero_cost.get_remaining(), 5);
    let batch: RateLimitDecision = limiter.check_n_at_ns(1000, 3);
    assert!(batch.is_allowed());
    assert_eq!(batch.get_remaining(), 2);
    let partial_deny: RateLimitDecision = limiter.check_n_at_ns(1050, 3);
    assert!(!partial_deny.is_allowed());
    assert_eq!(partial_deny.get_remaining(), 2);
    assert_eq!(partial_deny.get_retry_after_ns(), 50);
    let peeked: RateLimitDecision = limiter.peek_at_ns(1050);
    assert!(peeked.is_allowed());
    assert_eq!(peeked.get_remaining(), 2);
    limiter.reset();
    assert_eq!(limiter.peek_at_ns(1050).get_remaining(), 5);
}

#[test]
fn test_gcra_concurrent_exact_burst_admission() {
    let cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000_000_000, 100).unwrap();
    let limiter: Arc<GcraLimiter> = Arc::new(GcraLimiter::new(cfg));
    let threads: usize = 8;
    let attempts_per_thread: usize = 50;
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let admitted: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(threads);
    let mut t: usize = 0;
    while t < threads {
        let lim: Arc<GcraLimiter> = Arc::clone(&limiter);
        let bar: Arc<Barrier> = Arc::clone(&barrier);
        let cnt: Arc<AtomicU64> = Arc::clone(&admitted);
        let handle: JoinHandle<()> = thread::spawn(move || {
            let _: thread::ThreadId = thread::current().id();
            bar.wait();
            let mut i: usize = 0;
            while i < attempts_per_thread {
                if lim.check_at_ns(0).is_allowed() {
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
    assert_eq!(admitted.load(Ordering::Acquire), 100);
}
