use super::*;

#[test]
fn test_fixed_window_config_and_rollover() {
    assert_eq!(
        FixedWindowConfig::from_nanos(0, 100),
        Err(RateLimitError::InvalidLimit)
    );
    assert_eq!(
        FixedWindowConfig::from_nanos(MAX_FIXED_WINDOW_LIMIT + 1, 100),
        Err(RateLimitError::InvalidLimit)
    );
    assert_eq!(
        FixedWindowConfig::from_nanos(10, 0),
        Err(RateLimitError::ZeroPeriod)
    );
    assert_eq!(
        FixedWindowConfig::new(10, Duration::ZERO),
        Err(RateLimitError::ZeroPeriod)
    );
    let cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(4, 1_000).unwrap();
    let limiter: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let d1: RateLimitDecision = limiter.check_at_ns(100);
    assert_eq!(d1.as_tuple(), (true, 3, 900, 0));
    let d2: RateLimitDecision = limiter.check_n_at_ns(250, 3);
    assert_eq!(d2.as_tuple(), (true, 0, 750, 0));
    let d3: RateLimitDecision = limiter.check_at_ns(999);
    assert_eq!(d3.as_tuple(), (false, 0, 1, 1));
    let d4: RateLimitDecision = limiter.check_at_ns(1_000);
    assert_eq!(d4.as_tuple(), (true, 3, 1_000, 0));
    let stale: RateLimitDecision = limiter.check_at_ns(500);
    assert!(stale.is_allowed());
    assert_eq!(stale.get_remaining(), 2);
    let too_big: RateLimitDecision = limiter.check_n_at_ns(1_100, 5);
    assert!(!too_big.is_allowed());
    assert_eq!(too_big.get_retry_after_ns(), u64::MAX);
    let zero: RateLimitDecision = limiter.check_n_at_ns(1_100, 0);
    assert!(zero.is_allowed());
    assert_eq!(zero.get_remaining(), 2);
    assert_eq!(limiter.peek_at_ns(1_200).get_remaining(), 2);
    assert_eq!(limiter.peek_at_ns(2_000).get_remaining(), 4);
    limiter.reset();
    assert_eq!(limiter.peek_at_ns(1_200).get_remaining(), 4);
}

#[test]
fn test_fixed_window_concurrent_exact_limit() {
    let cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(200, 1_000_000).unwrap();
    let limiter: Arc<FixedWindowLimiter> = Arc::new(FixedWindowLimiter::new(cfg));
    let threads: usize = 8;
    let per_thread: usize = 100;
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let admitted: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(threads);
    let mut t: usize = 0;
    while t < threads {
        let lim: Arc<FixedWindowLimiter> = Arc::clone(&limiter);
        let bar: Arc<Barrier> = Arc::clone(&barrier);
        let cnt: Arc<AtomicU64> = Arc::clone(&admitted);
        let handle: JoinHandle<()> = thread::spawn(move || {
            bar.wait();
            let mut i: usize = 0;
            while i < per_thread {
                if lim.check_at_ns(500).is_allowed() {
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
    assert_eq!(admitted.load(Ordering::Acquire), 200);
}
