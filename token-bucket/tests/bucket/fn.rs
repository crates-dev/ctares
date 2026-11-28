use super::*;

#[test]
fn test_token_bucket_refill_refund_and_gcd() {
    assert_eq!(
        TokenBucketConfig::from_nanos(0, 1, 100),
        Err(RateLimitError::InvalidCapacity)
    );
    assert_eq!(
        TokenBucketConfig::from_nanos(MAX_TOKEN_BUCKET_CAPACITY + 1, 1, 100),
        Err(RateLimitError::InvalidCapacity)
    );
    assert_eq!(
        TokenBucketConfig::from_nanos(10, 0, 100),
        Err(RateLimitError::ZeroRate)
    );
    assert_eq!(
        TokenBucketConfig::from_nanos(10, 1, 0),
        Err(RateLimitError::ZeroPeriod)
    );
    let cfg: TokenBucketConfig = TokenBucketConfig::per_second(5, 1_000).unwrap();
    assert_eq!(cfg.get_step_tokens(), 1);
    assert_eq!(cfg.get_step_ns(), 1_000_000);
    let limiter: TokenBucketLimiter = TokenBucketLimiter::new(cfg);
    let d1: RateLimitDecision = limiter.check_n_at_ns(0, 5);
    assert_eq!(d1.as_tuple(), (true, 0, 5_000_000, 0));
    let d2: RateLimitDecision = limiter.check_at_ns(400_000);
    assert_eq!(d2.as_tuple(), (false, 0, 4_600_000, 600_000));
    let d3: RateLimitDecision = limiter.check_at_ns(1_000_000);
    assert_eq!(d3.as_tuple(), (true, 0, 5_000_000, 0));
    let refunded: u64 = limiter.refund_at_ns(1_200_000, 3);
    assert_eq!(refunded, 3);
    let peeked: RateLimitDecision = limiter.peek_at_ns(1_200_000);
    assert!(peeked.is_allowed());
    assert_eq!(peeked.get_remaining(), 3);
    let d4: RateLimitDecision = limiter.check_n_at_ns(1_200_000, 4);
    assert!(!d4.is_allowed());
    assert_eq!(d4.get_remaining(), 3);
    assert_eq!(d4.get_retry_after_ns(), 800_000);
    let d5: RateLimitDecision = limiter.check_n_at_ns(2_000_000, 4);
    assert!(d5.is_allowed());
    assert_eq!(d5.get_remaining(), 0);
    let warm: TokenBucketLimiter = TokenBucketLimiter::with_initial_tokens(cfg, 2);
    assert_eq!(warm.peek_at_ns(0).get_remaining(), 2);
    warm.reset_at_ns(500_000);
    assert_eq!(warm.peek_at_ns(500_000).get_remaining(), 5);
}

#[test]
fn test_token_bucket_concurrent_exact_capacity() {
    let cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(150, 1, 1_000_000_000).unwrap();
    let limiter: Arc<TokenBucketLimiter> = Arc::new(TokenBucketLimiter::new(cfg));
    let threads: usize = 8;
    let per_thread: usize = 60;
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let admitted: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(threads);
    let mut t: usize = 0;
    while t < threads {
        let lim: Arc<TokenBucketLimiter> = Arc::clone(&limiter);
        let bar: Arc<Barrier> = Arc::clone(&barrier);
        let cnt: Arc<AtomicU64> = Arc::clone(&admitted);
        let handle: JoinHandle<()> = thread::spawn(move || {
            bar.wait();
            let mut i: usize = 0;
            while i < per_thread {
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
    assert_eq!(admitted.load(Ordering::Acquire), 150);
}
