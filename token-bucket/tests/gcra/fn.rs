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

#[test]
fn test_gcra_edge_paths_u128_fallback_and_idle_contention() {
    assert_eq!(
        GcraConfig::from_interval(Duration::MAX, 1),
        Err(RateLimitError::Overflow)
    );
    let interval_cfg: GcraConfig = GcraConfig::from_interval(Duration::from_millis(10), 5).unwrap();
    let clocked: GcraLimiter = GcraLimiter::with_clock(interval_cfg, MonotonicClock::new());
    assert!(clocked.check().is_allowed());
    assert_eq!(
        GcraConfig::per_period(1_000_000, Duration::from_nanos(1), 1),
        Err(RateLimitError::Overflow)
    );
    assert_eq!(
        GcraConfig::per_period(1, Duration::MAX, 1),
        Err(RateLimitError::Overflow)
    );
    let cell: GcraCell = GcraCell::default();
    assert!(cell.is_idle_at_ns(0));
    let huge_interval: u64 = (1u64 << 63) + 1;
    let u128_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(huge_interval, 2).unwrap();
    let u128_cell: GcraCell = GcraCell::new();
    let p_idle: RateLimitDecision = u128_cell.peek_at_ns(&u128_cfg, 0);
    assert!(p_idle.is_allowed());
    assert_eq!(p_idle.get_remaining(), 2);
    assert!(u128_cell.check_n_at_ns(&u128_cfg, 0, 0).is_allowed());
    assert!(!u128_cell.check_n_at_ns(&u128_cfg, 0, 3).is_allowed());
    let first: RateLimitDecision = u128_cell.check_n_at_ns(&u128_cfg, 0, 1);
    assert!(first.is_allowed());
    assert!(u128_cell.check_n_at_ns(&u128_cfg, 0, 0).is_allowed());
    assert!(!u128_cell.check_n_at_ns(&u128_cfg, 0, 3).is_allowed());
    let second: RateLimitDecision = u128_cell.check_n_at_ns(&u128_cfg, 0, 1);
    assert!(second.is_allowed());
    let third: RateLimitDecision = u128_cell.check_n_at_ns(&u128_cfg, 0, 1);
    assert!(!third.is_allowed());
    let p_full: RateLimitDecision = u128_cell.peek_at_ns(&u128_cfg, 0);
    assert!(!p_full.is_allowed());
    assert!(p_full.get_retry_after_ns() > 0);
    let u128_conc_cfg: GcraConfig =
        GcraConfig::from_emission_interval_ns(u64::MAX / 4_096, 100_000).unwrap();
    let u128_lim: Arc<GcraLimiter> = Arc::new(GcraLimiter::new(u128_conc_cfg));
    let bar_u128: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut u128_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<GcraLimiter> = Arc::clone(&u128_lim);
        let b: Arc<Barrier> = Arc::clone(&bar_u128);
        u128_handles.push(thread::spawn(move || {
            b.wait();
            for _ in 0..500usize {
                let _: RateLimitDecision = lim.check_at_ns(0);
            }
        }));
    }
    for handle in u128_handles {
        handle.join().unwrap();
    }
    let idle_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(10, 100).unwrap();
    let idle_lim: Arc<GcraLimiter> = Arc::new(GcraLimiter::new(idle_cfg));
    let idle_ts: Arc<AtomicU64> = Arc::new(AtomicU64::new(100_000));
    let bar_idle: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut idle_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<GcraLimiter> = Arc::clone(&idle_lim);
        let ts_ref: Arc<AtomicU64> = Arc::clone(&idle_ts);
        let b: Arc<Barrier> = Arc::clone(&bar_idle);
        idle_handles.push(thread::spawn(move || {
            b.wait();
            for _ in 0..4_000usize {
                let ts_val: u64 = ts_ref.fetch_add(100_000, Ordering::Relaxed);
                let _: RateLimitDecision = lim.check_at_ns(ts_val);
            }
        }));
    }
    for handle in idle_handles {
        handle.join().unwrap();
    }
    let mut mut_lim: GcraLimiter =
        GcraLimiter::new(GcraConfig::from_emission_interval_ns(10, 3).unwrap());
    let mut mut_cell: GcraCell = GcraCell::new();
    let cfg_m: GcraConfig = *mut_lim.get_config();
    assert_eq!(mut_cell.check_at_ns_mut(&cfg_m, 0).get_remaining(), 2);
    assert!(mut_lim.check_at_ns_mut(0).is_allowed());
    assert!(mut_lim.check_n_at_ns_mut(5, 2).is_allowed());
    let mut_den: RateLimitDecision = mut_lim.check_at_ns_mut(5);
    assert!(!mut_den.is_allowed());
    assert!(mut_lim.check_n_at_ns_mut(5, 0).is_allowed());
    assert!(!mut_lim.check_n_at_ns_mut(5, 4).is_allowed());
    let mut wide_lim: GcraLimiter =
        GcraLimiter::new(GcraConfig::from_emission_interval_ns(u64::MAX / 2, 4).unwrap());
    assert!(wide_lim.check_at_ns_mut(0).is_allowed());
}
