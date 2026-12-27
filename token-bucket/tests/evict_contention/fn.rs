use super::*;

#[test]
fn test_wave26_evict_idle_contention_overflow_and_all_policies() {
    let policies: [RateLimitPolicy; 3] = [
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1_000, 10).unwrap()),
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(10, 1_000).unwrap()),
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 1, 1_000).unwrap()),
    ];
    for policy in policies {
        let small: KeyedRateLimiter<String> = KeyedRateLimiter::new(policy, 1_024).unwrap();
        assert_eq!(small.evict_idle_at_ns(100), 0);
        assert!(small.check_at_ns("single-key", 100).is_allowed());
        assert_eq!(small.evict_idle_at_ns(100), 0);
        assert_eq!(small.evict_idle_at_ns(100_000), 1);
        assert_eq!(small.len(), 0);
        let big: KeyedRateLimiter<String> = KeyedRateLimiter::new(policy, 4_096).unwrap();
        for idx in 0..512usize {
            let key: String = format!("table-key-{idx:04}");
            assert!(big.check_at_ns(&key, 100).is_allowed());
        }
        assert_eq!(big.evict_idle_at_ns(100), 0);
        for idx in 0..400usize {
            let key: String = format!("table-key-{idx:04}");
            assert!(big.check_at_ns(&key, 100_000).is_allowed());
        }
        assert_eq!(big.evict_idle_at_ns(100_000), 112);
        assert_eq!(big.evict_idle_at_ns(200_000), 400);
        assert_eq!(big.len(), 0);
    }
    let lim: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 1, 1_000).unwrap()),
            4_096,
        )
        .unwrap(),
    );
    assert!(lim.check_at_ns("busy-a", 100).is_allowed());
    assert!(lim.check_at_ns("busy-b", 100).is_allowed());
    let busy_shard_idx: usize = lim
        .get_shards()
        .iter()
        .position(|s: &KeyedShard<String>| s.get_count().load(Ordering::Relaxed) > 0)
        .unwrap();
    let bar1: Arc<Barrier> = Arc::new(Barrier::new(2));
    let lim1: Arc<KeyedRateLimiter<String>> = Arc::clone(&lim);
    let b1: Arc<Barrier> = Arc::clone(&bar1);
    let holder1: JoinHandle<()> = thread::spawn(move || {
        let shard: &KeyedShard<String> = &lim1.get_shards()[busy_shard_idx];
        let _guard: ShardWriteGuard<'_, ShardMap<String>> =
            shard.write_map(lim1.get_reader_slots(), lim1.get_overflow_readers());
        b1.wait();
        thread::sleep(Duration::from_millis(40));
    });
    bar1.wait();
    assert_eq!(lim.evict_idle_at_ns(100), 0);
    holder1.join().unwrap();
    let bar2: Arc<Barrier> = Arc::new(Barrier::new(2));
    let lim2: Arc<KeyedRateLimiter<String>> = Arc::clone(&lim);
    let b2: Arc<Barrier> = Arc::clone(&bar2);
    let holder2: JoinHandle<()> = thread::spawn(move || {
        let shard: &KeyedShard<String> = &lim2.get_shards()[busy_shard_idx];
        let _guard: ShardWriteGuard<'_, ShardMap<String>> =
            shard.write_map(lim2.get_reader_slots(), lim2.get_overflow_readers());
        b2.wait();
        thread::sleep(Duration::from_millis(40));
    });
    bar2.wait();
    assert_eq!(lim.evict_idle_at_ns(100_000), 2);
    holder2.join().unwrap();
    let ov: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 1, 1_000).unwrap()),
        4_096,
    )
    .unwrap();
    assert!(ov.check_at_ns("ov-active", 100).is_allowed());
    assert!(ov.check_at_ns("ov-idle", 100).is_allowed());
    let (tid, slot): (u64, &ReaderSlot<String>) = ov.current_thread_reader();
    let other_tid: u64 = if tid == u64::MAX { 1 } else { u64::MAX };
    let prev_owner: u64 = slot.get_owner_tid().swap(other_tid, Ordering::Relaxed);
    assert_eq!(ov.evict_idle_at_ns(100), 0);
    assert_eq!(ov.evict_idle_at_ns(100_000), 2);
    assert_eq!(ov.len(), 0);
    slot.get_owner_tid().store(prev_owner, Ordering::Relaxed);

    let older_lim: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 1, 1_000).unwrap()),
            4_096,
        )
        .unwrap(),
    );
    assert!(older_lim.check_at_ns("older-a", 100).is_allowed());
    assert!(older_lim.check_at_ns("older-b", 100).is_allowed());
    let older_shard_idx: usize = older_lim
        .get_shards()
        .iter()
        .position(|s: &KeyedShard<String>| s.get_count().load(Ordering::Relaxed) > 0)
        .unwrap();
    let older_bar1: Arc<Barrier> = Arc::new(Barrier::new(2));
    let older_lim1: Arc<KeyedRateLimiter<String>> = Arc::clone(&older_lim);
    let older_b1: Arc<Barrier> = Arc::clone(&older_bar1);
    let older_h1: JoinHandle<()> = thread::spawn(move || {
        let shard: &KeyedShard<String> = &older_lim1.get_shards()[older_shard_idx];
        let _guard: ShardWriteGuard<'_, ShardMap<String>> = shard.write_map(
            older_lim1.get_reader_slots(),
            older_lim1.get_overflow_readers(),
        );
        older_b1.wait();
        thread::sleep(Duration::from_millis(40));
    });
    older_bar1.wait();
    assert_eq!(older_lim.evict_older_than_ns(50), 0);
    older_h1.join().unwrap();
    let older_bar2: Arc<Barrier> = Arc::new(Barrier::new(2));
    let older_lim2: Arc<KeyedRateLimiter<String>> = Arc::clone(&older_lim);
    let older_b2: Arc<Barrier> = Arc::clone(&older_bar2);
    let older_h2: JoinHandle<()> = thread::spawn(move || {
        let shard: &KeyedShard<String> = &older_lim2.get_shards()[older_shard_idx];
        let _guard: ShardWriteGuard<'_, ShardMap<String>> = shard.write_map(
            older_lim2.get_reader_slots(),
            older_lim2.get_overflow_readers(),
        );
        older_b2.wait();
        thread::sleep(Duration::from_millis(40));
    });
    older_bar2.wait();
    assert_eq!(older_lim.evict_older_than_ns(500), 2);
    older_h2.join().unwrap();
    let older_ov: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 1, 1_000).unwrap()),
        4_096,
    )
    .unwrap();
    assert!(older_ov.check_at_ns("ov-older-a", 100).is_allowed());
    assert!(older_ov.check_at_ns("ov-older-b", 100).is_allowed());
    let (o_tid, o_slot): (u64, &ReaderSlot<String>) = older_ov.current_thread_reader();
    let o_other_tid: u64 = if o_tid == u64::MAX { 1 } else { u64::MAX };
    let o_prev_owner: u64 = o_slot.get_owner_tid().swap(o_other_tid, Ordering::Relaxed);
    assert_eq!(older_ov.evict_older_than_ns(50), 0);
    assert_eq!(older_ov.evict_older_than_ns(500), 2);
    assert_eq!(older_ov.len(), 0);
    o_slot
        .get_owner_tid()
        .store(o_prev_owner, Ordering::Relaxed);
}

#[test]
fn test_wave31_drain_all_readers_overflow_spin() {
    let lim: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 1, 1_000).unwrap()),
            64,
        )
        .unwrap(),
    );
    lim.get_overflow_readers()
        .get_readers()
        .store(1, Ordering::Release);
    let lim_bg: Arc<KeyedRateLimiter<String>> = Arc::clone(&lim);
    let releaser: JoinHandle<()> = thread::spawn(move || {
        thread::sleep(Duration::from_millis(10));
        lim_bg
            .get_overflow_readers()
            .get_readers()
            .store(0, Ordering::Release);
    });
    ShardRwLock::<ShardMap<String>>::drain_all_readers(
        lim.get_reader_slots(),
        lim.get_overflow_readers(),
    );
    releaser.join().unwrap();
}
