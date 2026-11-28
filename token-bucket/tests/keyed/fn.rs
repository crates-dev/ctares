use super::*;

#[test]
fn test_keyed_limiter_policies_and_bounded_eviction() {
    let gcra_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(100, 3).unwrap();
    assert_eq!(
        KeyedRateLimiter::<String>::new(RateLimitPolicy::Gcra(gcra_cfg), 0).unwrap_err(),
        RateLimitError::ZeroCapacity
    );
    let keyed: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::from(gcra_cfg), 64).unwrap();
    assert!(keyed.is_empty());
    assert_eq!(keyed.effective_capacity(), 64);
    assert_eq!(keyed.peek_at_ns("client-a", 0).get_remaining(), 3);
    assert!(keyed.is_empty());
    assert!(keyed.check_at_ns("client-a", 0).is_allowed());
    assert!(keyed.check_at_ns("client-a", 0).is_allowed());
    assert!(keyed.check_at_ns("client-a", 0).is_allowed());
    assert!(!keyed.check_at_ns("client-a", 0).is_allowed());
    assert!(keyed.check_at_ns("client-b", 0).is_allowed());
    assert_eq!(keyed.len(), 2);
    assert!(keyed.remove("client-b"));
    assert!(!keyed.remove("client-b"));
    assert_eq!(keyed.len(), 1);
    let evicted: usize = keyed.evict_idle_at_ns(500);
    assert_eq!(evicted, 1);
    assert!(keyed.is_empty());
    let mut key_idx: usize = 0;
    while key_idx < 512 {
        let key: String = format!("tenant-{key_idx}");
        let _: RateLimitDecision = keyed.check_at_ns(key.as_str(), key_idx as u64);
        key_idx += 1;
    }
    assert!(keyed.len() <= keyed.effective_capacity());
    keyed.clear();
    assert!(keyed.is_empty());
    let fw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(2, 1_000).unwrap();
    let fw_keyed: KeyedRateLimiter<u64> =
        KeyedRateLimiter::new(RateLimitPolicy::from(fw_cfg), 128).unwrap();
    assert!(fw_keyed.check_at_ns(&42u64, 10).is_allowed());
    assert!(fw_keyed.check_at_ns(&42u64, 20).is_allowed());
    assert!(!fw_keyed.check_at_ns(&42u64, 30).is_allowed());
    assert!(fw_keyed.check_at_ns(&42u64, 1_000).is_allowed());
    let tb_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(2, 1, 500).unwrap();
    let tb_keyed: KeyedRateLimiter<u64> =
        KeyedRateLimiter::new(RateLimitPolicy::from(tb_cfg), 128).unwrap();
    assert!(tb_keyed.check_n_at_ns(&7u64, 0, 2).is_allowed());
    assert!(!tb_keyed.check_at_ns(&7u64, 250).is_allowed());
    assert!(tb_keyed.check_at_ns(&7u64, 500).is_allowed());
}

#[test]
fn test_keyed_limiter_concurrent_sharded_race() {
    let cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000_000_000, 50).unwrap();
    let keyed: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(cfg), 1024).unwrap());
    let threads: usize = 8;
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let hot_admitted: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(threads);
    let mut t: usize = 0;
    while t < threads {
        let lim: Arc<KeyedRateLimiter<String>> = Arc::clone(&keyed);
        let bar: Arc<Barrier> = Arc::clone(&barrier);
        let cnt: Arc<AtomicU64> = Arc::clone(&hot_admitted);
        let handle: JoinHandle<()> = thread::spawn(move || {
            bar.wait();
            let mut i: usize = 0;
            while i < 40 {
                if lim.check_at_ns("hot-shared-key", 0).is_allowed() {
                    cnt.fetch_add(1, Ordering::Relaxed);
                }
                let unique_key: String = format!("worker-{t}-key-{i}");
                let _: RateLimitDecision = lim.check_at_ns(unique_key.as_str(), i as u64);
                i += 1;
            }
        });
        handles.push(handle);
        t += 1;
    }
    for handle in handles {
        handle.join().unwrap();
    }
    assert_eq!(hot_admitted.load(Ordering::Acquire), 50);
    assert!(keyed.len() <= keyed.effective_capacity());
}

#[test]
fn test_live_monotonic_clock_methods() {
    let gcra: GcraLimiter = GcraLimiter::per_second(1_000, 3).unwrap();
    assert!(gcra.check().is_allowed());
    assert!(gcra.check_n(2).is_allowed());
    assert!(!gcra.check().is_allowed());
    assert!(!gcra.peek().is_allowed());
    let fw: FixedWindowLimiter =
        FixedWindowLimiter::new(FixedWindowConfig::new(2, Duration::from_secs(10)).unwrap());
    assert!(fw.check().is_allowed());
    assert!(fw.check().is_allowed());
    assert!(!fw.check().is_allowed());
    let tb: TokenBucketLimiter = TokenBucketLimiter::per_second(4, 100).unwrap();
    assert!(tb.check_n(3).is_allowed());
    assert_eq!(tb.refund(2), 3);
    assert!(tb.peek().is_allowed());
    let keyed: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(*gcra.get_config()), 64).unwrap();
    assert!(keyed.check("live-ip").is_allowed());
    assert!(keyed.check_n("live-ip", 2).is_allowed());
    assert!(!keyed.check("live-ip").is_allowed());
    assert!(!keyed.peek("live-ip").is_allowed());
}
