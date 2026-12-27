use super::*;

#[test]
fn test_keyed_limiter_policies_and_bounded_eviction() {
    let gcra_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(100, 3).unwrap();
    assert_eq!(
        KeyedRateLimiter::<String>::new(RateLimitPolicy::Gcra(gcra_cfg), 0).unwrap_err(),
        RateLimitError::ZeroCapacity
    );
    let keyed: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::from(gcra_cfg), 128).unwrap();
    assert!(keyed.is_empty());
    assert_eq!(keyed.effective_capacity(), 128);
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
    let gcra: GcraLimiter = GcraLimiter::per_second(1, 3).unwrap();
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

#[test]
fn test_keyed_all_policies_hasher_lengths_collisions_and_eviction() {
    let gcra_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(100, 3).unwrap();
    let fw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(2, 1_000).unwrap();
    let tb_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(4, 1, 500).unwrap();
    assert_eq!(RateLimitPolicy::Gcra(gcra_cfg).limit(), 3);
    assert_eq!(RateLimitPolicy::FixedWindow(fw_cfg).limit(), 2);
    assert_eq!(RateLimitPolicy::TokenBucket(tb_cfg).limit(), 4);
    let str_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 128).unwrap();
    assert_eq!(str_lim.get_policy(), RateLimitPolicy::Gcra(gcra_cfg));
    assert_eq!(str_lim.get_max_entries(), 128);
    assert_eq!(str_lim.evict_idle_at_ns(0), 0);
    assert_eq!(str_lim.evict_idle(), 0);
    str_lim.clear();
    assert!(!str_lim.remove("missing-on-empty"));
    let sample_keys: [&str; 8] = [
        "",
        "a",
        "ab",
        "abc",
        "abcd",
        "abcdefgh",
        "0123456789abcdef0123456789abcdef",
        "0123456789abcdef012345678",
    ];
    for key in sample_keys {
        assert!(str_lim.check_at_ns(key, 0).is_allowed());
    }
    assert!(str_lim.check_at_ns("a", 2_000_000).is_allowed());
    let dbg_str: String = format!("{str_lim:?}");
    assert!(dbg_str.contains("ShardRwLock"));
    assert_eq!(str_lim.evict_idle_at_ns(0), 0);
    str_lim.clear();
    assert!(str_lim.is_empty());
    let lim_u16: KeyedRateLimiter<u16> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 64).unwrap();
    assert!(lim_u16.check_at_ns(&1u16, 0).is_allowed());
    let lim_u32: KeyedRateLimiter<u32> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 64).unwrap();
    assert!(lim_u32.check_at_ns(&1u32, 0).is_allowed());
    let lim_u128: KeyedRateLimiter<u128> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 64).unwrap();
    assert!(lim_u128.check_at_ns(&1u128, 0).is_allowed());
    let lim_usize: KeyedRateLimiter<usize> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 64).unwrap();
    assert!(lim_usize.check_at_ns(&1usize, 0).is_allowed());
    let fw_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(fw_cfg), 128).unwrap();
    assert_eq!(fw_lim.peek_at_ns("fw-absent", 100).get_remaining(), 2);
    assert!(fw_lim.check_at_ns("fw-key", 100).is_allowed());
    assert_eq!(fw_lim.peek_at_ns("fw-key", 100).get_remaining(), 1);
    assert_eq!(fw_lim.evict_idle_at_ns(2_000), 1);
    let tb_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(tb_cfg), 128).unwrap();
    assert_eq!(tb_lim.peek_at_ns("tb-absent", 0).get_remaining(), 4);
    assert!(tb_lim.check_at_ns("tb-key", 0).is_allowed());
    assert_eq!(tb_lim.peek_at_ns("tb-key", 0).get_remaining(), 3);
    assert_eq!(tb_lim.evict_idle_at_ns(5_000), 1);
    let col_lim: KeyedRateLimiter<CollidingKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 128).unwrap();
    assert!(!col_lim.remove(&CollidingKey(0)));
    assert!(col_lim.check_at_ns(&CollidingKey(1), 0).is_allowed());
    assert!(col_lim.check_at_ns(&CollidingKey(2), 500).is_allowed());
    assert_eq!(col_lim.peek_at_ns(&CollidingKey(2), 500).get_remaining(), 2);
    assert!(col_lim.remove(&CollidingKey(2)));
    assert!(!col_lim.remove(&CollidingKey(99)));
    assert!(col_lim.check_at_ns(&CollidingKey(2), 500).is_allowed());
    assert_eq!(col_lim.evict_idle_at_ns(500), 1);
    assert_eq!(col_lim.len(), 1);
    assert!(col_lim.check_at_ns(&CollidingKey(1), 500).is_allowed());
    assert!(
        col_lim
            .check_at_ns(&CollidingKey(2), 5_000_000)
            .is_allowed()
    );
    assert!(
        col_lim
            .check_at_ns(&CollidingKey(1), 2_000_000)
            .is_allowed()
    );
    assert!(
        col_lim
            .check_at_ns(&CollidingKey(3), 5_000_000)
            .is_allowed()
    );
    assert_eq!(col_lim.len(), 2);
    assert!(
        col_lim
            .check_at_ns(&CollidingKey(4), 50_000_000)
            .is_allowed()
    );
    assert_eq!(col_lim.len(), 1);
    col_lim.clear();
    assert!(col_lim.is_empty());
    let long_gcra: GcraConfig = GcraConfig::from_emission_interval_ns(100_000_000, 3).unwrap();
    let ord_lim: KeyedRateLimiter<CollidingKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(long_gcra), 192).unwrap();
    assert!(
        ord_lim
            .check_at_ns(&CollidingKey(1), 5_000_000)
            .is_allowed()
    );
    assert!(
        ord_lim
            .check_at_ns(&CollidingKey(2), 2_000_000)
            .is_allowed()
    );
    assert!(
        ord_lim
            .check_at_ns(&CollidingKey(3), 8_000_000)
            .is_allowed()
    );
    assert!(
        ord_lim
            .check_at_ns(&CollidingKey(4), 10_000_000)
            .is_allowed()
    );
    assert!(
        ord_lim
            .check_at_ns(&CollidingKey(5), 11_000_000)
            .is_allowed()
    );
    let h2_lim: KeyedRateLimiter<u64> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 65_536).unwrap();
    for k in 0..7_000u64 {
        let _: RateLimitDecision = h2_lim.check_at_ns(&k, 0);
    }
    for k in 7_000..12_000u64 {
        assert!(!h2_lim.remove(&k));
    }
    for k in (0..7_000u64).rev() {
        assert!(h2_lim.remove(&k));
    }
    let col_h2_lim: KeyedRateLimiter<CollidingKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 65_536).unwrap();
    for k in 10_000..14_000u32 {
        let _: RateLimitDecision = col_h2_lim.check_at_ns(&CollidingKey(k), 0);
    }
    for k in 14_000..20_000u32 {
        assert!(!col_h2_lim.remove(&CollidingKey(k)));
    }
}

#[test]
fn test_keyed_concurrent_insert_race_overflow_readers_and_evict_race() {
    let cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000, 100).unwrap();
    let lim: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(cfg), 1024).unwrap());
    for round in 0..40u32 {
        let key: CollidingKey = CollidingKey(round);
        let bar: Arc<Barrier> = Arc::new(Barrier::new(6));
        let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(6);
        for _ in 0..6usize {
            let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&lim);
            let b_ref: Arc<Barrier> = Arc::clone(&bar);
            handles.push(thread::spawn(move || {
                b_ref.wait();
                let _: RateLimitDecision = l_ref.check_at_ns(&key, 0);
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
    }
    let ov_lim: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(cfg), 256).unwrap());
    assert!(ov_lim.check_at_ns(&CollidingKey(0), 0).is_allowed());
    let writers_left: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(6));
    let bar_ov: Arc<Barrier> = Arc::new(Barrier::new(72));
    let mut ov_handles: Vec<JoinHandle<()>> = Vec::with_capacity(72);
    for tid in 0..72u32 {
        let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&ov_lim);
        let left_ref: Arc<AtomicUsize> = Arc::clone(&writers_left);
        let b_ref: Arc<Barrier> = Arc::clone(&bar_ov);
        ov_handles.push(thread::spawn(move || {
            b_ref.wait();
            if tid < 6 {
                for step in 0..2_500u32 {
                    let k: CollidingKey = CollidingKey(100 + tid * 10 + (step % 4));
                    let _: RateLimitDecision = l_ref.check_at_ns(&k, step as u64);
                    let _: bool = l_ref.remove(&k);
                }
                let _: usize = left_ref.fetch_sub(1, Ordering::Release);
            } else {
                while left_ref.load(Ordering::Acquire) > 0 {
                    let _: RateLimitDecision = l_ref.peek_at_ns(&CollidingKey(0), 0);
                }
            }
        }));
    }
    for handle in ov_handles {
        handle.join().unwrap();
    }
    let ev_lim: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(cfg), 256).unwrap());
    for round in 0..80u64 {
        let _: RateLimitDecision = ev_lim.check_at_ns(&CollidingKey(1), round * 10_000);
        let bar_ev: Arc<Barrier> = Arc::new(Barrier::new(4));
        let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(4);
        for tid in 0..4usize {
            let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&ev_lim);
            let b_ref: Arc<Barrier> = Arc::clone(&bar_ev);
            handles.push(thread::spawn(move || {
                b_ref.wait();
                if tid.is_multiple_of(2) {
                    let _: usize = l_ref.evict_idle_at_ns(round * 10_000 + 5_000);
                } else {
                    l_ref.clear();
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
    }
}

#[test]
fn test_keyed_contains_batch_evict_older_and_large_shard_eviction() {
    let cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000_000, 5).unwrap();
    let lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(cfg), 4_096).unwrap();
    assert!(!lim.contains_key("alpha"));
    let batch: Vec<RateLimitDecision> = lim.check_batch_at_ns(&["alpha", "beta", "alpha"], 100);
    assert_eq!(batch.len(), 3);
    assert!(batch[0].is_allowed());
    assert!(batch[1].is_allowed());
    assert!(batch[2].is_allowed());
    assert!(lim.contains_key("alpha"));
    assert!(lim.contains_key("beta"));
    let live_batch: Vec<RateLimitDecision> = lim.check_batch(&["live_gamma"]);
    assert_eq!(live_batch.len(), 1);
    assert!(live_batch[0].is_allowed());
    let mut reused_out: Vec<RateLimitDecision> = Vec::new();
    lim.check_batch_at_ns_into(
        &["alpha", "beta", "gamma", "delta", "alpha"],
        200,
        &mut reused_out,
    );
    assert_eq!(reused_out.len(), 5);
    for decision in &reused_out {
        assert!(decision.is_allowed());
    }
    lim.check_batch_into(&["live_delta", "live_eps"], &mut reused_out);
    assert_eq!(reused_out.len(), 2);
    let empty_keys: [&str; 0] = [];
    lim.check_batch_at_ns_into(&empty_keys, 200, &mut reused_out);
    assert!(reused_out.is_empty());
    assert_eq!(lim.evict_older_than_ns(50), 0);
    let _: RateLimitDecision = lim.check_at_ns("beta", 2_000_000);
    let evicted: usize = lim.evict_older_than_ns(1_000_000);
    assert!(evicted >= 1);
    assert!(!lim.contains_key("alpha"));
    assert!(lim.contains_key("beta"));
    let empty_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(cfg), 64).unwrap();
    assert_eq!(empty_lim.evict_older_than_ns(10_000_000), 0);
    let partial_col: KeyedRateLimiter<CollidingKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(cfg), 4_096).unwrap();
    let _: RateLimitDecision = partial_col.check_at_ns(&CollidingKey(1), 1_000_000);
    let _: RateLimitDecision = partial_col.check_at_ns(&CollidingKey(2), 5_000_000);
    assert_eq!(partial_col.evict_older_than_ns(3_000_000), 1);
    assert_eq!(partial_col.len(), 1);
    let big_col: KeyedRateLimiter<CollidingKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(cfg), 4_096).unwrap();
    let cap: usize = big_col.effective_capacity() / 64;
    for k in 0..(cap + 40) {
        let _: RateLimitDecision = big_col.check_at_ns(&CollidingKey(k as u32), (k as u64) + 1);
    }
    assert_eq!(big_col.len(), cap);
}

#[test]
fn test_keyed_swar_probing_tombstone_reuse_batch_and_clock() {
    let clk_new: MonotonicClock = MonotonicClock::new();
    let t0: u64 = clk_new.now_ns();
    let t1: u64 = clk_new.now_ns();
    assert!(t1 >= t0);
    let clk_from: MonotonicClock = MonotonicClock::from_instant(Instant::now());
    let f0: u64 = clk_from.now_ns();
    let f1: u64 = clk_from.now_ns();
    assert!(f1 >= f0);
    let cfg: TokenBucketConfig = TokenBucketConfig::per_second(100, 100).unwrap();
    let lim: KeyedRateLimiter<CollidingKey> =
        KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(cfg), 4_096).unwrap();
    assert!(lim.check_batch_at_ns(&[], 0).is_empty());
    for k in 0..24u32 {
        assert!(lim.check_at_ns(&CollidingKey(k), 1_000).is_allowed());
    }
    for k in 0..12u32 {
        assert!(lim.remove(&CollidingKey(k)));
        assert!(!lim.remove(&CollidingKey(k)));
    }
    for k in 24..36u32 {
        assert!(lim.check_at_ns(&CollidingKey(k), 2_000).is_allowed());
    }
    for k in 12..36u32 {
        assert!(lim.contains_key(&CollidingKey(k)));
    }
    let key_objs: Vec<CollidingKey> = (12..36u32).map(CollidingKey).collect();
    let mut batch_refs: Vec<&CollidingKey> = key_objs.iter().collect();
    let miss_key: CollidingKey = CollidingKey(999);
    batch_refs.push(&miss_key);
    batch_refs.push(&key_objs[0]);
    let decisions: Vec<RateLimitDecision> = lim.check_batch_at_ns(&batch_refs, 3_000);
    assert_eq!(decisions.len(), batch_refs.len());
    for d in &decisions {
        assert!(d.is_allowed());
    }
    assert!(lim.contains_key(&miss_key));
    let tail_miss: CollidingKey = CollidingKey(1000);
    let tail_decisions: Vec<RateLimitDecision> = lim.check_batch_at_ns(&[&tail_miss], 3_100);
    assert_eq!(tail_decisions.len(), 1);
    assert!(tail_decisions[0].is_allowed());
    let tomb_lim: KeyedRateLimiter<CollidingKey> =
        KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(cfg), 4_096).unwrap();
    for k in 0..27u32 {
        assert!(tomb_lim.check_at_ns(&CollidingKey(k), 1_000).is_allowed());
    }
    for k in 0..20u32 {
        assert!(tomb_lim.remove(&CollidingKey(k)));
    }
    assert!(tomb_lim.check_at_ns(&CollidingKey(100), 1_000).is_allowed());
    let shared: Arc<KeyedRateLimiter<CollidingKey>> = Arc::new(lim);
    let threads: usize = 72;
    let bar: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(threads);
    for tid in 0..threads {
        let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&shared);
        let b_ref: Arc<Barrier> = Arc::clone(&bar);
        handles.push(thread::spawn(move || {
            let k1: CollidingKey = CollidingKey(12);
            let k2: CollidingKey = CollidingKey(13);
            let k3: CollidingKey = CollidingKey(200 + (tid as u32));
            b_ref.wait();
            if tid < 4 {
                for step in 0..200u32 {
                    let dyn_k: CollidingKey = CollidingKey(500 + (step & 15));
                    let _: RateLimitDecision = l_ref.check_at_ns(&dyn_k, 4_000);
                    let _: bool = l_ref.remove(&dyn_k);
                }
            } else {
                for _ in 0..50usize {
                    let res: Vec<RateLimitDecision> =
                        l_ref.check_batch_at_ns(&[&k1, &k2, &k3], 4_000);
                    assert_eq!(res.len(), 3);
                }
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
}

#[test]
fn test_keyed_high_capacity_hot_key_contention_exact_bounds_and_invalidation() {
    let tb_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(2_048, 1, 1_000_000_000).unwrap();
    let tb_lim: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(tb_cfg), 256).unwrap());
    assert!(tb_lim.check_at_ns("hot-tb", 0).is_allowed());
    let tb_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let tb_ok: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let mut tb_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<KeyedRateLimiter<String>> = Arc::clone(&tb_lim);
        let bar: Arc<Barrier> = Arc::clone(&tb_bar);
        let ok: Arc<AtomicU64> = Arc::clone(&tb_ok);
        tb_handles.push(thread::spawn(move || {
            bar.wait();
            for step in 0..500u64 {
                if lim.check_at_ns("hot-tb", step).is_allowed() {
                    ok.fetch_add(1, Ordering::Relaxed);
                }
            }
        }));
    }
    for h in tb_handles {
        h.join().unwrap();
    }
    assert!(tb_ok.load(Ordering::Acquire) < 2_048);
    assert!(tb_ok.load(Ordering::Acquire) >= 1_500);
    assert!(!tb_lim.check_at_ns("hot-tb", 500).is_allowed());
    assert!(tb_lim.remove("hot-tb"));
    assert!(tb_lim.check_at_ns("hot-tb", 500).is_allowed());
    let fw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(4_096, 1_000_000).unwrap();
    let fw_lim: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(fw_cfg), 256).unwrap());
    assert!(fw_lim.check_at_ns("hot-fw", 10).is_allowed());
    let fw_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let fw_ok: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let mut fw_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    assert!(fw_lim.check_at_ns("other-fw", 0).is_allowed());
    for _ in 0..8usize {
        let lim: Arc<KeyedRateLimiter<String>> = Arc::clone(&fw_lim);
        let bar: Arc<Barrier> = Arc::clone(&fw_bar);
        let ok: Arc<AtomicU64> = Arc::clone(&fw_ok);
        fw_handles.push(thread::spawn(move || {
            bar.wait();
            for step in 0..1_000u64 {
                if lim.check_at_ns("hot-fw", 10 + step).is_allowed() {
                    ok.fetch_add(1, Ordering::Relaxed);
                }
            }
            let _: RateLimitDecision = lim.check_at_ns("other-fw", 1_500);
        }));
    }
    for h in fw_handles {
        h.join().unwrap();
    }
    assert!(fw_ok.load(Ordering::Acquire) < 4_096);
    assert!(!fw_lim.check_at_ns("hot-fw", 1_100).is_allowed());
    assert!(fw_lim.check_at_ns("hot-fw", 2_000_000).is_allowed());
    let gcra_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000_000, 2_048).unwrap();
    let gcra_lim: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 256).unwrap());
    assert!(gcra_lim.check_at_ns("hot-gcra", 0).is_allowed());
    assert!(gcra_lim.check_at_ns("other-gcra", 0).is_allowed());
    let gcra_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let gcra_ok: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let mut gcra_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<KeyedRateLimiter<String>> = Arc::clone(&gcra_lim);
        let bar: Arc<Barrier> = Arc::clone(&gcra_bar);
        let ok: Arc<AtomicU64> = Arc::clone(&gcra_ok);
        gcra_handles.push(thread::spawn(move || {
            bar.wait();
            for step in 0..500u64 {
                if lim.check_at_ns("hot-gcra", step).is_allowed() {
                    ok.fetch_add(1, Ordering::Relaxed);
                }
            }
            let _: RateLimitDecision = lim.check_at_ns("other-gcra", 600);
        }));
    }
    for h in gcra_handles {
        h.join().unwrap();
    }
    assert!(gcra_ok.load(Ordering::Acquire) < 2_048);
    assert!(!gcra_lim.check_at_ns("hot-gcra", 500).is_allowed());
    gcra_lim.clear();
    assert!(gcra_lim.check_at_ns("hot-gcra", 500).is_allowed());
    let wide_gcra: GcraConfig = GcraConfig::from_emission_interval_ns(u64::MAX / 2, 1_024).unwrap();
    let wide_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(wide_gcra), 64).unwrap();
    assert!(wide_lim.check_at_ns("wide-key", 0).is_allowed());
    assert!(wide_lim.check_at_ns("wide-key", 0).is_allowed());
    let multi_step_tb: TokenBucketConfig = TokenBucketConfig::from_nanos(2_048, 3, 1_000).unwrap();
    let multi_step_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(multi_step_tb), 64).unwrap();
    assert!(multi_step_lim.check_at_ns("ms-key", 0).is_allowed());
    assert!(multi_step_lim.check_at_ns("ms-key", 1_000).is_allowed());
    let unit_ns_tb: TokenBucketConfig = TokenBucketConfig::from_nanos(1_024, 1, 1).unwrap();
    let unit_ns_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(unit_ns_tb), 64).unwrap();
    assert!(unit_ns_lim.check_at_ns("u-key", 10_000).is_allowed());
    assert!(unit_ns_lim.check_at_ns("u-key", 10_000).is_allowed());
    assert!(unit_ns_lim.check_at_ns("u-key", 20_000).is_allowed());
    assert!(unit_ns_lim.check_at_ns("u-key", 5_000).is_allowed());
}

#[test]
fn test_keyed_low_capacity_uncontended_fallback_contention() {
    let cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(20, 1, 1).unwrap();
    let lim: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(cfg), 64).unwrap());
    assert!(lim.check_at_ns("hot-low-cap", 0).is_allowed());
    let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(4);
    for _ in 0..4usize {
        let l_ref: Arc<KeyedRateLimiter<String>> = Arc::clone(&lim);
        let b_ref: Arc<Barrier> = Arc::clone(&bar);
        handles.push(thread::spawn(move || {
            b_ref.wait();
            for step in 1..=4_000u64 {
                let _: RateLimitDecision = l_ref.check_at_ns("hot-low-cap", step);
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
}

#[test]
fn test_keyed_batch_prefetch_all_policies_and_chunk_boundaries() {
    let policies: [RateLimitPolicy; 3] = [
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(10, 100).unwrap()),
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(100, 1_000_000).unwrap()),
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(100, 10, 1_000).unwrap()),
    ];
    let owned_keys: Vec<String> = (0..136usize)
        .map(|i: usize| format!("batch-pf-key-{i:04}"))
        .collect();
    let key_refs: Vec<&str> = owned_keys.iter().map(String::as_str).collect();
    for policy in policies {
        let lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(policy, 512).unwrap();
        let mut out: Vec<RateLimitDecision> = Vec::new();
        lim.check_batch_at_ns_into(&key_refs[..0], 1_000, &mut out);
        assert!(out.is_empty());
        lim.check_batch_at_ns_into(&key_refs, 1_000, &mut out);
        assert_eq!(out.len(), key_refs.len());
        assert!(out.iter().all(|d: &RateLimitDecision| d.is_allowed()));
        lim.check_batch_at_ns_into(&key_refs, 2_000, &mut out);
        assert_eq!(out.len(), key_refs.len());
        assert!(out.iter().all(|d: &RateLimitDecision| d.is_allowed()));
        lim.check_batch_at_ns_into(&key_refs, 2_000_000, &mut out);
        assert_eq!(out.len(), key_refs.len());
        assert!(out.iter().all(|d: &RateLimitDecision| d.is_allowed()));
        let mixed_keys: Vec<String> = (0..72usize)
            .map(|i: usize| format!("batch-pf-cold-{i:04}"))
            .collect();
        let mixed_refs: Vec<&str> = mixed_keys.iter().map(String::as_str).collect();
        lim.check_batch_at_ns_into(&mixed_refs, 3_000, &mut out);
        assert_eq!(out.len(), mixed_refs.len());
    }
    let big_lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 10_000).unwrap()),
        4_096,
    )
    .unwrap();
    let big_keys: Vec<String> = (0..2_100usize)
        .map(|i: usize| format!("big-pf-{i:05}"))
        .collect();
    let big_refs: Vec<&str> = big_keys.iter().map(String::as_str).collect();
    let mut big_out: Vec<RateLimitDecision> = Vec::new();
    big_lim.check_batch_at_ns_into(&big_refs, 10_000, &mut big_out);
    assert_eq!(big_out.len(), big_refs.len());
    big_lim.check_batch_at_ns_into(&big_refs, 20_000, &mut big_out);
    assert_eq!(big_out.len(), big_refs.len());
    for hot_policy in [
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 100_000).unwrap()),
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(100_000, 10_000).unwrap()),
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(20, 1, 1).unwrap()),
    ] {
        let hot_lim: Arc<KeyedRateLimiter<String>> =
            Arc::new(KeyedRateLimiter::new(hot_policy, 64).unwrap());
        assert!(hot_lim.check_at_ns("batch-hot", 0).is_allowed());
        let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
        let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(4);
        for _ in 0..4usize {
            let l_ref: Arc<KeyedRateLimiter<String>> = Arc::clone(&hot_lim);
            let b_ref: Arc<Barrier> = Arc::clone(&bar);
            handles.push(thread::spawn(move || {
                let hot_keys: [&str; 4] = ["batch-hot"; 4];
                let mut local_out: Vec<RateLimitDecision> = Vec::with_capacity(4);
                b_ref.wait();
                for step in 1..=2_500u64 {
                    l_ref.check_batch_at_ns_into(&hot_keys, step, &mut local_out);
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
    }
    let ov_lim: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::FixedWindow(
                FixedWindowConfig::from_nanos(500_000, 10_000_000_000).unwrap(),
            ),
            64,
        )
        .unwrap(),
    );
    assert!(ov_lim.check_at_ns("ov-hot", 1_000).is_allowed());
    let ov_bar: Arc<Barrier> = Arc::new(Barrier::new(72));
    let mut ov_handles: Vec<JoinHandle<()>> = Vec::with_capacity(72);
    for _ in 0..72usize {
        let l_ref: Arc<KeyedRateLimiter<String>> = Arc::clone(&ov_lim);
        let b_ref: Arc<Barrier> = Arc::clone(&ov_bar);
        ov_handles.push(thread::spawn(move || {
            b_ref.wait();
            for _ in 0..2_000u64 {
                let _: RateLimitDecision = l_ref.check_at_ns("ov-hot", 1_000);
            }
        }));
    }
    for h in ov_handles {
        h.join().unwrap();
    }
}

#[test]
fn test_keyed_multi_way_lease_cache_and_quota_conservation() {
    let fw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(2_000, 10_000_000_000).unwrap();
    let lim: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(fw_cfg), 256).unwrap());
    let hot_keys: [String; 8] = [
        String::from("hot-tenant-alpha"),
        String::from("hot-tenant-beta"),
        String::from("hot-tenant-gamma"),
        String::from("hot-tenant-delta"),
        String::from("hot-tenant-epsilon"),
        String::from("hot-tenant-zeta"),
        String::from("hot-tenant-eta"),
        String::from("hot-tenant-theta"),
    ];
    for key in &hot_keys {
        assert!(lim.check_at_ns(key.as_str(), 100).is_allowed());
    }
    let bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let keys_arc: Arc<[String; 8]> = Arc::new(hot_keys);
    let mut handles: Vec<JoinHandle<usize>> = Vec::with_capacity(8);
    for t in 0..8usize {
        let l_ref: Arc<KeyedRateLimiter<String>> = Arc::clone(&lim);
        let k_ref: Arc<[String; 8]> = Arc::clone(&keys_arc);
        let b_ref: Arc<Barrier> = Arc::clone(&bar);
        handles.push(thread::spawn(move || {
            b_ref.wait();
            let mut allowed: usize = 0;
            let mut step: usize = 0;
            while step < 2_400 {
                let key: &str = k_ref[(step + t) & 7].as_str();
                if l_ref.check_at_ns(key, 200 + (step as u64)).is_allowed() {
                    allowed += 1;
                }
                step += 1;
            }
            allowed
        }));
    }
    let mut total_allowed: usize = 0;
    for h in handles {
        total_allowed += h.join().unwrap();
    }
    assert!(total_allowed <= 8 * 1_999);
    assert!(total_allowed >= 8 * 1_500);
    for key in keys_arc.iter() {
        assert!(!lim.check_at_ns(key.as_str(), 10_000).is_allowed());
    }
    assert!(lim.remove("hot-tenant-alpha"));
    assert!(lim.check_at_ns("hot-tenant-alpha", 10_000).is_allowed());
}

#[test]
fn test_keyed_extended_lease_table_and_padded_shard_promotion() {
    let fw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(2_000, 10_000_000_000).unwrap();
    let ext_lim: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(fw_cfg), 256).unwrap());
    let ext_keys: Vec<String> = (0..16usize)
        .map(|i: usize| format!("ext-hot-{i:02}"))
        .collect();
    for key in &ext_keys {
        assert!(ext_lim.check_at_ns(key.as_str(), 100).is_allowed());
    }
    let ext_arc: Arc<Vec<String>> = Arc::new(ext_keys);
    let ext_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut ext_handles: Vec<JoinHandle<usize>> = Vec::with_capacity(8);
    for t in 0..8usize {
        let l_ref: Arc<KeyedRateLimiter<String>> = Arc::clone(&ext_lim);
        let k_ref: Arc<Vec<String>> = Arc::clone(&ext_arc);
        let b_ref: Arc<Barrier> = Arc::clone(&ext_bar);
        ext_handles.push(thread::spawn(move || {
            b_ref.wait();
            let mut allowed: usize = 0;
            let mut step: usize = 0;
            while step < 4_800 {
                let key: &str = k_ref[(step + t) & 15].as_str();
                if l_ref.check_at_ns(key, 200 + (step as u64)).is_allowed() {
                    allowed += 1;
                }
                step += 1;
            }
            allowed
        }));
    }
    let mut ext_allowed: usize = 0;
    for h in ext_handles {
        ext_allowed += h.join().unwrap();
    }
    assert!(ext_allowed <= 16 * 1_999);
    assert!(ext_allowed >= 16 * 1_200);
    for key in ext_arc.iter() {
        assert!(!ext_lim.check_at_ns(key.as_str(), 20_000).is_allowed());
    }
    let col_fw: FixedWindowConfig = FixedWindowConfig::from_nanos(4_000, 10_000_000_000).unwrap();
    let col_lim: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(col_fw), 1_024).unwrap());
    for k in 0..8u32 {
        assert!(col_lim.check_at_ns(&CollidingKey(k), 100).is_allowed());
    }
    let col_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut col_handles: Vec<JoinHandle<usize>> = Vec::with_capacity(8);
    for t in 0..8usize {
        let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&col_lim);
        let b_ref: Arc<Barrier> = Arc::clone(&col_bar);
        col_handles.push(thread::spawn(move || {
            b_ref.wait();
            let mut allowed: usize = 0;
            let mut step: usize = 0;
            while step < 2_000 {
                let key: CollidingKey = CollidingKey(((step + t) & 7) as u32);
                if l_ref.check_at_ns(&key, 200 + (step as u64)).is_allowed() {
                    allowed += 1;
                }
                step += 1;
            }
            allowed
        }));
    }
    let mut col_allowed: usize = 0;
    for h in col_handles {
        col_allowed += h.join().unwrap();
    }
    let col_batch_keys: Vec<CollidingKey> = (0..36u32).map(|k: u32| CollidingKey(k & 7)).collect();
    let col_batch_refs: Vec<&CollidingKey> = col_batch_keys.iter().collect();
    let mut col_batch_out: Vec<RateLimitDecision> = Vec::new();
    col_lim.check_batch_at_ns_into(&col_batch_refs, 30_000, &mut col_batch_out);
    assert_eq!(col_batch_out.len(), 36);
    assert!(col_allowed <= 8 * 3_999);
    assert!(col_allowed > 0);
    let pad_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000, 100).unwrap();
    let pad_lim: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(pad_cfg), 2_048).unwrap());
    for k in 0..6u32 {
        assert!(pad_lim.check_at_ns(&CollidingKey(k), 1_000).is_allowed());
    }
    let pad_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut pad_handles: Vec<JoinHandle<usize>> = Vec::with_capacity(8);
    for t in 0..8usize {
        let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&pad_lim);
        let b_ref: Arc<Barrier> = Arc::clone(&pad_bar);
        pad_handles.push(thread::spawn(move || {
            b_ref.wait();
            let mut allowed: usize = 0;
            let mut step: usize = 0;
            while step < 1_000 {
                let key: CollidingKey = CollidingKey(((step + t) % 6) as u32);
                if l_ref
                    .check_at_ns(&key, 2_000 + (step as u64) * 500)
                    .is_allowed()
                {
                    allowed += 1;
                }
                step += 1;
            }
            allowed
        }));
    }
    let mut pad_allowed: usize = 0;
    for h in pad_handles {
        pad_allowed += h.join().unwrap();
    }
    assert!(pad_allowed > 0);
    assert!(pad_lim.peek_at_ns(&CollidingKey(0), 5_000_000).is_allowed());
    for k in 6..40u32 {
        let _: RateLimitDecision = pad_lim.check_at_ns(&CollidingKey(k), 6_000_000 + (k as u64));
    }
    let batch_keys: Vec<CollidingKey> = (20..40u32).map(CollidingKey).collect();
    let batch_refs: Vec<&CollidingKey> = batch_keys.iter().collect();
    let batch_decs: Vec<RateLimitDecision> = pad_lim.check_batch_at_ns(&batch_refs, 8_000_000);
    assert_eq!(batch_decs.len(), 20);
    assert!(pad_lim.evict_older_than_ns(6_500_000) > 0);
    assert!(pad_lim.evict_idle_at_ns(100_000_000) > 0);
    for k in 100..150u32 {
        let _: RateLimitDecision = pad_lim.check_at_ns(&CollidingKey(k), 200_000_000 + (k as u64));
    }
    assert!(pad_lim.remove(&CollidingKey(149)));
    pad_lim.clear();
    assert!(pad_lim.is_empty());
    let big_shard_lim: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(pad_cfg), 8_192).unwrap());
    for k in 0..70u32 {
        assert!(
            big_shard_lim
                .check_at_ns(&CollidingKey(k), 1_000)
                .is_allowed()
        );
    }
    let big_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut big_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for t in 0..8usize {
        let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&big_shard_lim);
        let b_ref: Arc<Barrier> = Arc::clone(&big_bar);
        big_handles.push(thread::spawn(move || {
            b_ref.wait();
            for step in 0..400u64 {
                let key: CollidingKey = CollidingKey(((step as usize + t) % 4) as u32);
                let _: RateLimitDecision = l_ref.check_at_ns(&key, 2_000 + step * 500);
            }
        }));
    }
    for h in big_handles {
        h.join().unwrap();
    }
    assert_eq!(big_shard_lim.len(), 70);
    let force_pad_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(1_000, 1_000).unwrap();
    let force_pad: Arc<KeyedRateLimiter<CollidingKey>> = Arc::new(
        KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(force_pad_cfg), 8_192).unwrap(),
    );
    let _: RateLimitDecision = force_pad.check_at_ns(&CollidingKey(0), 1_000);
    let fp_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut fp_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&force_pad);
        let b_ref: Arc<Barrier> = Arc::clone(&fp_bar);
        fp_handles.push(thread::spawn(move || {
            b_ref.wait();
            let mut epoch: u64 = 1;
            while epoch <= 200 {
                let ts: u64 = epoch * 2_000;
                let mut step: u64 = 0;
                while step < 250 {
                    let _: RateLimitDecision = l_ref.check_at_ns(&CollidingKey(0), ts);
                    step += 1;
                }
                epoch += 1;
            }
        }));
    }
    for h in fp_handles {
        h.join().unwrap();
    }
    for k in 1..128u32 {
        let _: RateLimitDecision =
            force_pad.check_at_ns(&CollidingKey(k), 500_000 + (k as u64) * 10);
    }
    assert_eq!(force_pad.len(), 128);
    let ext_full_fw: FixedWindowConfig =
        FixedWindowConfig::from_nanos(500_000, 10_000_000_000).unwrap();
    let ext_full: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(ext_full_fw), 1_024).unwrap());
    for k in 0..6u32 {
        assert!(ext_full.check_at_ns(&CollidingKey(k), 1_000).is_allowed());
    }
    let ef_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut ef_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&ext_full);
        let b_ref: Arc<Barrier> = Arc::clone(&ef_bar);
        ef_handles.push(thread::spawn(move || {
            for phase in 0..6u32 {
                b_ref.wait();
                let key: CollidingKey = CollidingKey(phase);
                let mut step: usize = 0;
                while step < 2_500 {
                    let _: RateLimitDecision = l_ref.check_at_ns(&key, 1_000);
                    step += 1;
                }
            }
        }));
    }
    for h in ef_handles {
        h.join().unwrap();
    }
    assert_eq!(ext_full.len(), 6);
    let det_ext_fw: FixedWindowConfig =
        FixedWindowConfig::from_nanos(500_000, 10_000_000_000).unwrap();
    let det_ext: KeyedRateLimiter<CollidingKey> =
        KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(det_ext_fw), 1_024).unwrap();
    for k in 0..16u32 {
        assert!(det_ext.check_at_ns(&CollidingKey(k), 1_000).is_allowed());
    }
    for k in 0..16u32 {
        for _ in 0..12usize {
            assert!(det_ext.check_at_ns(&CollidingKey(k), 1_000).is_allowed());
        }
    }
    let mut batch_coll_out: Vec<RateLimitDecision> = Vec::new();
    let c0: CollidingKey = CollidingKey(0);
    let c1: CollidingKey = CollidingKey(1);
    let c2: CollidingKey = CollidingKey(2);
    let c3: CollidingKey = CollidingKey(3);
    let coll_keys: [&CollidingKey; 4] = [&c0, &c1, &c2, &c3];
    det_ext.check_batch_at_ns_into(&coll_keys, 1_000, &mut batch_coll_out);
    assert_eq!(batch_coll_out.len(), 4);
    assert!(
        batch_coll_out
            .iter()
            .all(|d: &RateLimitDecision| d.is_allowed())
    );
    let tb_cfg: TokenBucketConfig = TokenBucketConfig::per_second(1_000_000, 1).unwrap();
    let tb_lim: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(tb_cfg), 256).unwrap());
    assert!(tb_lim.check_at_ns(&CollidingKey(0), 0).is_allowed());
    let tb_bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut tb_handles: Vec<JoinHandle<()>> = Vec::with_capacity(4);
    for _ in 0..4usize {
        let l_ref: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&tb_lim);
        let b_ref: Arc<Barrier> = Arc::clone(&tb_bar);
        tb_handles.push(thread::spawn(move || {
            b_ref.wait();
            for _ in 0..25_000usize {
                let _: RateLimitDecision = l_ref.check_at_ns(&CollidingKey(0), 0);
            }
        }));
    }
    for h in tb_handles {
        h.join().unwrap();
    }
    let hold: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let entered: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let ov_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000, 100).unwrap();
    let ov_det: Arc<KeyedRateLimiter<BlockingEqKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(ov_cfg), 256).unwrap());
    let base_key: BlockingEqKey = BlockingEqKey {
        id: 1,
        hold: Arc::clone(&hold),
        entered: Arc::clone(&entered),
    };
    assert!(ov_det.check_at_ns(&base_key, 0).is_allowed());
    for _ in 0..32usize {
        let mut claimers: Vec<JoinHandle<()>> = Vec::with_capacity(16);
        for _ in 0..16usize {
            let l_ref: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::clone(&ov_det);
            let probe: BlockingEqKey = BlockingEqKey {
                id: 1,
                hold: Arc::clone(&hold),
                entered: Arc::clone(&entered),
            };
            claimers.push(thread::spawn(move || {
                assert!(l_ref.contains_key(&probe));
            }));
        }
        for h in claimers {
            h.join().unwrap();
        }
    }
    hold.store(true, Ordering::Release);
    let mut ov_readers: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let l_ref: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::clone(&ov_det);
        let probe: BlockingEqKey = BlockingEqKey {
            id: 1,
            hold: Arc::clone(&hold),
            entered: Arc::clone(&entered),
        };
        ov_readers.push(thread::spawn(move || {
            assert!(l_ref.contains_key(&probe));
        }));
    }
    while entered.load(Ordering::Acquire) < 8 {
        thread::yield_now();
    }
    let w_lim: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::clone(&ov_det);
    let w_key: BlockingEqKey = BlockingEqKey {
        id: 2,
        hold: Arc::new(AtomicBool::new(false)),
        entered: Arc::new(AtomicUsize::new(0)),
    };
    let writer: JoinHandle<()> = thread::spawn(move || {
        assert!(!w_lim.remove(&w_key));
    });
    thread::sleep(Duration::from_millis(5));
    let b_lim: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::clone(&ov_det);
    let b_hold: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let b_entered: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let batcher: JoinHandle<()> = thread::spawn(move || {
        let keys: Vec<BlockingEqKey> = (0..12u64)
            .map(|_: u64| BlockingEqKey {
                id: 1,
                hold: Arc::clone(&b_hold),
                entered: Arc::clone(&b_entered),
            })
            .collect();
        let refs: Vec<&BlockingEqKey> = keys.iter().collect();
        let mut out: Vec<RateLimitDecision> = Vec::with_capacity(refs.len());
        b_lim.check_batch_at_ns_into(&refs, 100, &mut out);
        assert_eq!(out.len(), refs.len());
    });
    thread::sleep(Duration::from_millis(15));
    hold.store(false, Ordering::Release);
    for h in ov_readers {
        h.join().unwrap();
    }
    writer.join().unwrap();
    batcher.join().unwrap();
}

#[test]
fn test_keyed_batch_hoisted_policies_and_heap_ctrl_shard() {
    let gcra_u128_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(u64::MAX / 2, 4).unwrap();
    let gcra_u128: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_u128_cfg), 128).unwrap();
    assert!(gcra_u128.check_at_ns("u128-a", 10).is_allowed());
    let u128_decs: Vec<RateLimitDecision> = gcra_u128.check_batch_at_ns(&["u128-a"], 20);
    assert_eq!(u128_decs.len(), 1);
    assert!(u128_decs[0].is_allowed());
    let gcra_unit: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 3).unwrap()),
        128,
    )
    .unwrap();
    assert!(gcra_unit.check_at_ns("g-u", 0).is_allowed());
    let unit_decs: Vec<RateLimitDecision> =
        gcra_unit.check_batch_at_ns(&["g-u", "g-u", "g-u", "g-u"], 10);
    assert!(unit_decs[0].is_allowed());
    assert_eq!(unit_decs[0].get_remaining(), 2);
    assert!(unit_decs[1].is_allowed());
    assert_eq!(unit_decs[1].get_remaining(), 1);
    assert!(unit_decs[2].is_allowed());
    assert_eq!(unit_decs[2].get_remaining(), 0);
    assert!(!unit_decs[3].is_allowed());
    let gcra_step: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(10, 3).unwrap()),
        128,
    )
    .unwrap();
    assert!(gcra_step.check_at_ns("g-s", 0).is_allowed());
    let step_decs: Vec<RateLimitDecision> =
        gcra_step.check_batch_at_ns(&["g-s", "g-s", "g-s", "g-s"], 100);
    assert!(step_decs[0].is_allowed());
    assert!(step_decs[1].is_allowed());
    assert!(step_decs[2].is_allowed());
    assert!(!step_decs[3].is_allowed());
    let tb_unit: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(2, 1, 1).unwrap()),
        128,
    )
    .unwrap();
    assert!(tb_unit.check_at_ns("tb-1", 10).is_allowed());
    let tb1_decs: Vec<RateLimitDecision> = tb_unit.check_batch_at_ns(&["tb-1", "tb-1", "tb-1"], 10);
    assert!(tb1_decs[0].is_allowed());
    assert!(!tb1_decs[1].is_allowed());
    assert!(!tb1_decs[2].is_allowed());
    let tb1_rewind: Vec<RateLimitDecision> = tb_unit.check_batch_at_ns(&["tb-1"], 5);
    assert!(!tb1_rewind[0].is_allowed());
    let tb1_full: Vec<RateLimitDecision> = tb_unit.check_batch_at_ns(&["tb-1"], 100);
    assert!(tb1_full[0].is_allowed());
    assert_eq!(tb1_full[0].get_remaining(), 1);
    let tb_step: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(3, 1, 10).unwrap()),
        128,
    )
    .unwrap();
    assert!(tb_step.check_at_ns("tb-s", 0).is_allowed());
    let tbs_decs: Vec<RateLimitDecision> = tb_step.check_batch_at_ns(&["tb-s", "tb-s"], 10);
    assert!(tbs_decs[0].is_allowed());
    assert!(tbs_decs[1].is_allowed());
    let tb_multi: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 3, 10).unwrap()),
        128,
    )
    .unwrap();
    assert!(tb_multi.check_at_ns("tb-m", 0).is_allowed());
    let tbm_decs: Vec<RateLimitDecision> = tb_multi.check_batch_at_ns(&["tb-m"], 10);
    assert!(tbm_decs[0].is_allowed());
    let heap_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(10, 5).unwrap()),
        8_192,
    )
    .unwrap();
    for k in 0..48u32 {
        assert!(
            heap_lim
                .check_at_ns(&CollidingKey(k), 1_000 + (k as u64))
                .is_allowed()
        );
    }
    assert!(heap_lim.contains_key(&CollidingKey(47)));
    assert!(heap_lim.remove(&CollidingKey(47)));
    assert!(heap_lim.evict_older_than_ns(1_010) > 0);
    assert!(heap_lim.evict_idle_at_ns(100_000) > 0);
    for k in 100..148u32 {
        assert!(heap_lim.check_at_ns(&CollidingKey(k), 200_000).is_allowed());
    }
    heap_lim.clear();
    assert!(heap_lim.is_empty());
    for k in 0..13u32 {
        assert!(
            heap_lim
                .check_at_ns(&CollidingKey(k), 1_000 + (k as u64))
                .is_allowed()
        );
    }
    assert_eq!(heap_lim.evict_older_than_ns(1_010), 10);
    assert!(heap_lim.check_at_ns(&CollidingKey(99), 2_000).is_allowed());
    assert_eq!(heap_lim.len(), 4);
    let fw_batch_lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(2, 1_000).unwrap()),
        64,
    )
    .unwrap();
    assert!(fw_batch_lim.check_at_ns("k1", 100).is_allowed());
    let mut fw_out: Vec<RateLimitDecision> = Vec::new();
    fw_batch_lim.check_batch_at_ns_into(&["k1", "k1"], 100, &mut fw_out);
    assert_eq!(fw_out.len(), 2);
    assert!(fw_out[0].is_allowed());
    assert!(!fw_out[1].is_allowed());
    fw_batch_lim.check_batch_at_ns_into(&["k1"], 1_200, &mut fw_out);
    assert!(fw_out[0].is_allowed());
}

#[test]
fn test_inline_key_sso_and_two_stage_prefetch_paths() {
    let short_a: InlineKey = InlineKey::from("10.0.1.42");
    let short_b: InlineKey = InlineKey::from(String::from("10.0.1.42"));
    let long_str: &str = "very-long-rate-limit-key-exceeding-twenty-two-bytes";
    let long_a: InlineKey = InlineKey::from(long_str);
    let long_b: InlineKey = InlineKey::from(String::from(long_str));
    assert_eq!(short_a, short_b);
    assert_eq!(long_a, long_b);
    assert_ne!(short_a, long_a);
    assert_eq!(short_a.as_ref(), "10.0.1.42");
    assert_eq!(&*short_a, "10.0.1.42");
    assert_eq!(long_a.as_str(), long_str);
    assert_eq!(format!("{short_a}"), "10.0.1.42");
    assert_eq!(format!("{long_a:?}"), format!("{long_str:?}"));
    let lim: KeyedRateLimiter<InlineKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 1_000_000).unwrap()),
        4096,
    )
    .unwrap();
    assert!(lim.check_str("live-inline-key").is_allowed());
    assert!(lim.check_at_ns(&short_a, 10).is_allowed());
    assert!(lim.check_at_ns(&long_a, 15).is_allowed());
    assert!(lim.check_str_at_ns("10.0.1.42", 10).is_allowed());
    assert!(lim.check_str_n_at_ns(long_str, 20, 2).is_allowed());
    assert!(lim.contains_key("10.0.1.42"));
    assert!(lim.contains_key(long_str));
    let mut batch_keys: Vec<String> = Vec::with_capacity(64);
    for idx in 0..48usize {
        batch_keys.push(format!("prefetch-key-{idx}"));
    }
    let batch_refs: Vec<&str> = batch_keys.iter().map(String::as_str).collect();
    let mut out: Vec<RateLimitDecision> = Vec::new();
    lim.check_str_batch_at_ns_into(&batch_refs, 100, &mut out);
    assert_eq!(out.len(), 48);
    lim.check_str_batch_at_ns_into(&batch_refs, 200, &mut out);
    assert_eq!(out.len(), 48);
    let big_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 10_000).unwrap()),
        8_192,
    )
    .unwrap();
    let mut col_keys: Vec<CollidingKey> = Vec::with_capacity(48);
    for k in 0..40u32 {
        let ck: CollidingKey = CollidingKey(k);
        assert!(big_lim.check_at_ns(&ck, 10).is_allowed());
        col_keys.push(ck);
    }
    let col_refs: Vec<&CollidingKey> = col_keys.iter().collect();
    let mut col_out: Vec<RateLimitDecision> = Vec::new();
    big_lim.check_batch_at_ns_into(&col_refs, 20, &mut col_out);
    assert_eq!(col_out.len(), 40);
    let miss_keys: Vec<CollidingKey> = (100..136u32).map(CollidingKey).collect();
    let miss_refs: Vec<&CollidingKey> = miss_keys.iter().collect();
    big_lim.check_batch_at_ns_into(&miss_refs, 30, &mut col_out);
    assert_eq!(col_out.len(), 36);
    let pad_lim: Arc<KeyedRateLimiter<InlineKey>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 10_000_000).unwrap()),
            512,
        )
        .unwrap(),
    );
    let pad_keys: Vec<String> = (0..40usize).map(|i: usize| format!("pad-{i}")).collect();
    for k in &pad_keys {
        let _: RateLimitDecision = pad_lim.check_str_at_ns(k.as_str(), 0);
    }
    let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut hs: Vec<JoinHandle<()>> = Vec::with_capacity(4);
    for _ in 0..4usize {
        let l: Arc<KeyedRateLimiter<InlineKey>> = Arc::clone(&pad_lim);
        let b: Arc<Barrier> = Arc::clone(&bar);
        hs.push(thread::spawn(move || {
            b.wait();
            for step in 0..2_000u64 {
                let _: RateLimitDecision = l.check_str_at_ns("pad-0", step);
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    let pad_refs: Vec<&str> = pad_keys.iter().map(String::as_str).collect();
    pad_lim.check_str_batch_at_ns_into(&pad_refs, 5_000, &mut out);
    assert_eq!(out.len(), 40);
    let race_lim: Arc<KeyedRateLimiter<CollidingKey>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 100_000).unwrap()),
            4_096,
        )
        .unwrap(),
    );
    let race_keys: Arc<Vec<CollidingKey>> = Arc::new((0..40u32).map(CollidingKey).collect());
    for k in race_keys.iter() {
        let _: RateLimitDecision = race_lim.check_at_ns(k, 10);
    }
    let race_bar: Arc<Barrier> = Arc::new(Barrier::new(3));
    let mut race_handles: Vec<JoinHandle<()>> = Vec::with_capacity(3);
    for tid in 0..3usize {
        let rl: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&race_lim);
        let rk: Arc<Vec<CollidingKey>> = Arc::clone(&race_keys);
        let rb: Arc<Barrier> = Arc::clone(&race_bar);
        race_handles.push(thread::spawn(move || {
            rb.wait();
            if tid == 0 {
                for step in 0..800u32 {
                    let dk: CollidingKey = CollidingKey(step & 31);
                    let _: bool = rl.remove(&dk);
                    let _: RateLimitDecision = rl.check_at_ns(&dk, 50 + (step as u64));
                }
            } else {
                let refs: Vec<&CollidingKey> = rk.iter().collect();
                let mut local_out: Vec<RateLimitDecision> = Vec::with_capacity(40);
                for step in 0..400u64 {
                    rl.check_batch_at_ns_into(&refs, 100 + step, &mut local_out);
                    assert_eq!(local_out.len(), 40);
                }
            }
        }));
    }
    for h in race_handles {
        h.join().unwrap();
    }
    let compact_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 100).unwrap()),
        2_048,
    )
    .unwrap();
    for k in 0..27u32 {
        assert!(compact_lim.check_at_ns(&CollidingKey(k), 10).is_allowed());
    }
    for k in 0..16u32 {
        assert!(compact_lim.remove(&CollidingKey(k)));
    }
    assert!(compact_lim.check_at_ns(&CollidingKey(27), 20).is_allowed());
    assert_eq!(compact_lim.len(), 12);
    let eq_lim: KeyedRateLimiter<InlineKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 100).unwrap()),
        256,
    )
    .unwrap();
    let samples: [&str; 6] = [
        "",
        "ab",
        "abcd",
        "1234567890",
        "0123456789abcdef12",
        "this-key-exceeds-twenty-two-bytes-heap",
    ];
    for s in samples {
        assert!(eq_lim.check_str_at_ns(s, 10).is_allowed());
        assert!(eq_lim.check_str_at_ns(s, 11).is_allowed());
        assert_eq!(InlineKey::from_str_slice(s), InlineKey::from_str_slice(s));
    }
    assert_ne!(
        InlineKey::from_str_slice("ab"),
        InlineKey::from_str_slice("abc")
    );
    assert_ne!(
        InlineKey::from_str_slice("abcd"),
        InlineKey::from_str_slice("abce")
    );
    assert_ne!(
        InlineKey::from_str_slice("1234567890"),
        InlineKey::from_str_slice("1234567891")
    );
    assert_ne!(
        InlineKey::from_str_slice("0123456789abcdef12"),
        InlineKey::from_str_slice("0123456789abcdef13")
    );
    assert_ne!(
        InlineKey::from_str_slice("this-key-exceeds-twenty-two-bytes-heap"),
        InlineKey::from_str_slice("this-key-exceeds-twenty-two-bytes-diff")
    );
    let fw_batch_lim: FixedWindowLimiter =
        FixedWindowLimiter::new(FixedWindowConfig::from_nanos(3, 1_000).unwrap());
    let mut fw_out: Vec<RateLimitDecision> = Vec::new();
    fw_batch_lim.check_batch_at_ns_into(&[], &mut fw_out);
    assert!(fw_out.is_empty());
    fw_batch_lim.check_batch_at_ns_into(&[100], &mut fw_out);
    assert_eq!(fw_out.len(), 1);
    assert!(fw_out[0].is_allowed());
    fw_batch_lim.check_batch_at_ns_into(&[200, 300, 400], &mut fw_out);
    assert_eq!(fw_out.len(), 3);
    assert!(fw_out[0].is_allowed());
    assert!(fw_out[1].is_allowed());
    assert!(!fw_out[2].is_allowed());
    fw_batch_lim.check_batch_at_ns_into(&[500, 600], &mut fw_out);
    assert!(!fw_out[0].is_allowed());
    assert!(!fw_out[1].is_allowed());
    fw_batch_lim.check_batch_at_ns_into(&[1_500, 1_400, 1_600], &mut fw_out);
    assert_eq!(fw_out.len(), 3);
    assert!(fw_out[0].is_allowed());
    fw_batch_lim.check_batch_at_ns_into(&[2_500, 3_500], &mut fw_out);
    assert_eq!(fw_out.len(), 2);
    assert!(fw_out[0].is_allowed());
    assert!(fw_out[1].is_allowed());
    fw_batch_lim.check_batch_at_ns_into(&[100, 200], &mut fw_out);
    assert_eq!(fw_out.len(), 2);
    fw_batch_lim.check_batch_at_ns_into(&[300, 100], &mut fw_out);
    assert_eq!(fw_out.len(), 2);
    fw_batch_lim.check_batch_at_ns_into(&[4_100, 4_500, 4_200], &mut fw_out);
    assert_eq!(fw_out.len(), 3);
    let fw_race: Arc<FixedWindowLimiter> = Arc::new(FixedWindowLimiter::new(
        FixedWindowConfig::from_nanos(100_000, 1_000_000).unwrap(),
    ));
    let fw_bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut fw_hs: Vec<JoinHandle<()>> = Vec::with_capacity(4);
    for _ in 0..4usize {
        let l: Arc<FixedWindowLimiter> = Arc::clone(&fw_race);
        let b: Arc<Barrier> = Arc::clone(&fw_bar);
        fw_hs.push(thread::spawn(move || {
            let ts: [u64; 16] = [
                10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
            ];
            let mut local_out: Vec<RateLimitDecision> = Vec::with_capacity(16);
            b.wait();
            for _ in 0..1_000usize {
                l.check_batch_at_ns_into(&ts, &mut local_out);
                assert_eq!(local_out.len(), 16);
            }
        }));
    }
    for h in fw_hs {
        h.join().unwrap();
    }
}

#[test]
fn test_keyed_padded_batch_prefetch_and_low_limit_contention_coverage() {
    let padded_lim: Arc<KeyedRateLimiter<InlineKey>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 10_000_000).unwrap()),
            4_096,
        )
        .unwrap(),
    );
    let keys: Vec<String> = (0..48usize)
        .map(|i: usize| format!("pad-key-{i:02}"))
        .collect();
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    for &k in &key_refs {
        let _: RateLimitDecision = padded_lim.check_str_at_ns(k, 0);
    }
    let bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let l: Arc<KeyedRateLimiter<InlineKey>> = Arc::clone(&padded_lim);
        let b: Arc<Barrier> = Arc::clone(&bar);
        handles.push(thread::spawn(move || {
            b.wait();
            for step in 0..20_000u64 {
                let _: RateLimitDecision = l.check_str_at_ns("pad-key-00", step);
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let mut out: Vec<RateLimitDecision> = Vec::with_capacity(48);
    padded_lim.check_str_batch_at_ns_into(&key_refs, 50_000, &mut out);
    assert_eq!(out.len(), 48);
    assert!(out[0].is_allowed());
    let small_lim: Arc<KeyedRateLimiter<InlineKey>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 64).unwrap()),
            256,
        )
        .unwrap(),
    );
    let _: RateLimitDecision = small_lim.check_str_at_ns("tiny-hot", 0);
    let bar2: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut h2: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let l: Arc<KeyedRateLimiter<InlineKey>> = Arc::clone(&small_lim);
        let b: Arc<Barrier> = Arc::clone(&bar2);
        h2.push(thread::spawn(move || {
            b.wait();
            for step in 0..20_000u64 {
                let _: RateLimitDecision = l.check_str_at_ns("tiny-hot", step);
            }
        }));
    }
    for h in h2 {
        h.join().unwrap();
    }
    let small_keys: Vec<String> = (0..48usize)
        .map(|i: usize| format!("tiny-pad-{i:02}"))
        .collect();
    let small_refs: Vec<&str> = small_keys.iter().map(String::as_str).collect();
    for &k in &small_refs {
        let _: RateLimitDecision = small_lim.check_str_at_ns(k, 0);
    }
    small_lim.check_str_batch_at_ns_into(&small_refs, 50_000, &mut out);
    assert_eq!(out.len(), 48);
    let large_shard_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 1_000_000).unwrap()),
        4_096,
    )
    .unwrap();
    let big_keys: Vec<CollidingKey> = (0..40u32).map(CollidingKey).collect();
    let big_refs: Vec<&CollidingKey> = big_keys.iter().collect();
    for k in &big_keys {
        let _: RateLimitDecision = large_shard_lim.check_at_ns(k, 0);
    }
    let big_res: Vec<RateLimitDecision> = large_shard_lim.check_batch_at_ns(&big_refs, 100);
    assert_eq!(big_res.len(), 40);
    assert!(big_res.iter().all(|d: &RateLimitDecision| d.is_allowed()));
    let short_inline_lim: KeyedRateLimiter<InlineKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 100).unwrap()),
        256,
    )
    .unwrap();
    for k in [
        "",
        "a",
        "ab",
        "abc",
        "abcd",
        "abcdefgh",
        "0123456789abcdef0123456789",
    ] {
        assert!(short_inline_lim.check_str_at_ns(k, 0).is_allowed());
        assert!(short_inline_lim.check_str_at_ns(k, 1).is_allowed());
    }
    let tiny_evict_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1_000, 10).unwrap()),
        128,
    )
    .unwrap();
    assert!(
        tiny_evict_lim
            .check_at_ns(&CollidingKey(1), 100)
            .is_allowed()
    );
    assert!(
        tiny_evict_lim
            .check_at_ns(&CollidingKey(2), 200)
            .is_allowed()
    );
    assert!(
        tiny_evict_lim
            .check_at_ns(&CollidingKey(3), 300)
            .is_allowed()
    );
    assert_eq!(tiny_evict_lim.len(), 2);
    let compact_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1_000, 10).unwrap()),
        4_096,
    )
    .unwrap();
    for k in 0..15u32 {
        let ts: u64 = if k < 5 { 10_000_000 } else { 100 };
        assert!(compact_lim.check_at_ns(&CollidingKey(k), ts).is_allowed());
    }
    assert_eq!(compact_lim.evict_older_than_ns(500), 10);
    for k in 100..104u32 {
        assert!(
            compact_lim
                .check_at_ns(&CollidingKey(k), 20_000_000)
                .is_allowed()
        );
    }
    let retain_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1_000, 10).unwrap()),
        1_024,
    )
    .unwrap();
    assert!(
        retain_lim
            .check_at_ns(&CollidingKey(1), 10_000_000)
            .is_allowed()
    );
    assert!(
        retain_lim
            .check_at_ns(&CollidingKey(2), 10_000_000)
            .is_allowed()
    );
    assert!(retain_lim.check_at_ns(&CollidingKey(3), 100).is_allowed());
    assert_eq!(retain_lim.evict_older_than_ns(500), 1);
    assert_eq!(retain_lim.len(), 2);
    let pad_evict_cfg: FixedWindowConfig =
        FixedWindowConfig::from_nanos(1_000, 10_000_000_000).unwrap();
    let pad_evict: Arc<KeyedRateLimiter<CollidingKey>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(pad_evict_cfg), 256).unwrap());
    assert!(pad_evict.check_at_ns(&CollidingKey(0), 1_000).is_allowed());
    let pe_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut pe_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let l: Arc<KeyedRateLimiter<CollidingKey>> = Arc::clone(&pad_evict);
        let b: Arc<Barrier> = Arc::clone(&pe_bar);
        pe_handles.push(thread::spawn(move || {
            b.wait();
            for step in 0..5_000u64 {
                let _: RateLimitDecision = l.check_at_ns(&CollidingKey(0), 1_000 + step);
            }
        }));
    }
    for h in pe_handles {
        h.join().unwrap();
    }
    for k in 1..8u32 {
        let _: RateLimitDecision =
            pad_evict.check_at_ns(&CollidingKey(k), 20_000_000 + u64::from(k) * 10);
    }
    assert_eq!(pad_evict.len(), 4);
    assert!(
        pad_evict
            .peek_at_ns(&CollidingKey(7), 20_000_100)
            .is_allowed()
    );
    assert!(pad_evict.evict_older_than_ns(20_000_050) > 0);
    let _: usize = pad_evict.evict_idle_at_ns(50_000_000_000);
}

#[test]
fn test_keyed_prehashed_key_token_direct_slot_and_cross_limiter_safety() {
    let policy: RateLimitPolicy =
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(10, 100).unwrap());
    let lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(policy, 512).unwrap();
    let cold_tok: KeyToken<String> = lim.key_token("tenant-cold");
    assert_eq!(cold_tok.key(), "tenant-cold");
    assert_ne!(cold_tok.hash(), 0);
    assert!(lim.check_prehashed_at_ns(&cold_tok, 1_000).is_allowed());
    assert!(
        lim.check_prehashed_n_at_ns(&cold_tok, 1_010, 2)
            .is_allowed()
    );
    let live_tok: KeyToken<String> = lim.key_token("tenant-live");
    assert!(lim.check_prehashed(&live_tok).is_allowed());
    let warm_tok: PrehashedKey<String> = lim.prehash("tenant-cold");
    assert!(lim.check_prehashed_at_ns(&warm_tok, 1_030).is_allowed());
    let other_lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(policy, 512).unwrap();
    assert!(
        other_lim
            .check_prehashed_at_ns(&warm_tok, 2_000)
            .is_allowed()
    );
    let mut keys: Vec<String> = Vec::with_capacity(40);
    for idx in 0..40usize {
        let name: String = format!("pre-k-{idx:02}");
        assert!(lim.check_at_ns(name.as_str(), 100).is_allowed());
        keys.push(name);
    }
    let tokens: Vec<PrehashedKey<String>> = keys
        .iter()
        .map(|k: &String| lim.prehash(k.as_str()))
        .collect();
    let tok_refs: Vec<&PrehashedKey<String>> = tokens.iter().collect();
    let mut out: Vec<RateLimitDecision> = Vec::new();
    lim.check_prehashed_batch_at_ns_into(&tok_refs, 5_000, &mut out);
    assert_eq!(out.len(), 40);
    assert!(out.iter().all(|d: &RateLimitDecision| d.is_allowed()));
    lim.check_prehashed_batch_at_ns_into(&tok_refs[..4], 5_100, &mut out);
    assert_eq!(out.len(), 4);
    lim.check_prehashed_batch_at_ns_into(&[], 5_200, &mut out);
    assert!(out.is_empty());
    assert!(lim.remove("pre-k-00"));
    assert!(lim.check_prehashed_at_ns(&tokens[0], 6_000).is_allowed());
    let inline_lim: KeyedRateLimiter<InlineKey> = KeyedRateLimiter::new(policy, 512).unwrap();
    let inline_cold: PrehashedKey<InlineKey> = inline_lim.prehash_str("10.0.0.1");
    assert!(
        inline_lim
            .check_prehashed_str_at_ns(&inline_cold, 100)
            .is_allowed()
    );
    let inline_long: PrehashedKey<InlineKey> =
        inline_lim.prehash_str("very-long-inline-key-exceeding-twenty-two-bytes");
    assert!(
        inline_lim
            .check_prehashed_str_at_ns(&inline_long, 100)
            .is_allowed()
    );
    assert!(
        inline_lim
            .check_prehashed_str_at_ns(&inline_long, 200)
            .is_allowed()
    );
    let inline_warm: PrehashedKey<InlineKey> = inline_lim.prehash_str("10.0.0.1");
    assert!(
        inline_lim
            .check_prehashed_str_at_ns(&inline_warm, 200)
            .is_allowed()
    );
    let mut inline_toks: Vec<PrehashedKey<InlineKey>> = Vec::with_capacity(40);
    for idx in 0..40usize {
        let ip: String = format!("10.1.0.{idx}");
        assert!(inline_lim.check_str_at_ns(ip.as_str(), 100).is_allowed());
        inline_toks.push(inline_lim.prehash_str(ip.as_str()));
    }
    let inline_refs: Vec<&PrehashedKey<InlineKey>> = inline_toks.iter().collect();
    let mut inline_out: Vec<RateLimitDecision> = Vec::new();
    inline_lim.check_prehashed_str_batch_at_ns_into(&inline_refs, 5_000, &mut inline_out);
    assert_eq!(inline_out.len(), 40);
    assert!(
        inline_out
            .iter()
            .all(|d: &RateLimitDecision| d.is_allowed())
    );
    let other_inline: KeyedRateLimiter<InlineKey> = KeyedRateLimiter::new(policy, 512).unwrap();
    assert!(
        other_inline
            .check_prehashed_str_at_ns(&inline_warm, 300)
            .is_allowed()
    );
    other_inline.check_prehashed_str_batch_at_ns_into(&inline_refs, 400, &mut inline_out);
    assert_eq!(inline_out.len(), 40);
    let col_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(policy, 512).unwrap();
    let mut col_toks: Vec<PrehashedKey<CollidingKey>> = Vec::new();
    for k in 0..20u32 {
        assert!(col_lim.check_at_ns(&CollidingKey(k), 100).is_allowed());
        col_toks.push(col_lim.prehash(&CollidingKey(k)));
    }
    for k in 20..40u32 {
        assert!(col_lim.check_at_ns(&CollidingKey(k), 100).is_allowed());
    }
    for tok in &col_toks {
        assert!(col_lim.check_prehashed_at_ns(tok, 500).is_allowed());
    }
    let small_burst: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1_000, 8).unwrap()),
            64,
        )
        .unwrap(),
    );
    assert!(small_burst.check_at_ns("tight", 1_000).is_allowed());
    let sb_peer: Arc<KeyedRateLimiter<String>> = Arc::clone(&small_burst);
    thread::spawn(move || {
        assert!(sb_peer.check_at_ns("tight", 1_000).is_allowed());
    })
    .join()
    .unwrap();
    assert!(small_burst.check_at_ns("tight", 1_000).is_allowed());
    let refill_exhaust: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1_000, 20).unwrap()),
            64,
        )
        .unwrap(),
    );
    assert!(refill_exhaust.check_at_ns("bound", 1_000).is_allowed());
    let re_peer: Arc<KeyedRateLimiter<String>> = Arc::clone(&refill_exhaust);
    thread::spawn(move || {
        assert!(re_peer.check_at_ns("bound", 1_000).is_allowed());
    })
    .join()
    .unwrap();
    let mut allowed_bound: usize = 0;
    for _ in 0..22usize {
        if refill_exhaust.check_at_ns("bound", 1_000).is_allowed() {
            allowed_bound += 1;
        }
    }
    assert_eq!(allowed_bound, 18);
    assert_ne!(
        InlineKey::from("short"),
        InlineKey::from("very-long-inline-key-exceeding-twenty-two-bytes")
    );
    assert_eq!(InlineKey::from("short").as_bytes(), b"short");
    let inline_hash_miss: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(10, 100).unwrap()),
        4_096,
    )
    .unwrap();
    assert!(
        inline_hash_miss
            .check_at_ns(&CollidingKey(0), 100)
            .is_allowed()
    );
    let ihm_tok: PrehashedKey<CollidingKey> = inline_hash_miss.prehash(&CollidingKey(0));
    assert!(inline_hash_miss.remove(&CollidingKey(0)));
    for k in 10_000..10_256u32 {
        assert!(
            inline_hash_miss
                .check_at_ns(&CollidingKey(k), 150)
                .is_allowed()
        );
    }
    assert!(
        inline_hash_miss
            .check_prehashed_at_ns(&ihm_tok, 200)
            .is_allowed()
    );
    let hint_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(10, 100).unwrap()),
        4_096,
    )
    .unwrap();
    for k in 0..40u32 {
        assert!(hint_lim.check_at_ns(&CollidingKey(k), 100).is_allowed());
    }
    let hint_found: PrehashedKey<CollidingKey> = hint_lim.prehash(&CollidingKey(35));
    let hint_miss: PrehashedKey<CollidingKey> = hint_lim.prehash(&CollidingKey(999));
    assert!(
        hint_lim
            .check_prehashed_at_ns(&hint_found, 200)
            .is_allowed()
    );
    assert!(hint_lim.check_prehashed_at_ns(&hint_miss, 200).is_allowed());
    assert!(
        hint_lim
            .check_prehashed_n_at_ns(&hint_found, 300, 2)
            .is_allowed()
    );
    assert!(hint_lim.remove(&CollidingKey(35)));
    assert!(
        hint_lim
            .check_prehashed_at_ns(&hint_found, 400)
            .is_allowed()
    );
    let hint_other: PrehashedKey<CollidingKey> = hint_lim.prehash(&CollidingKey(36));
    assert!(hint_lim.remove(&CollidingKey(36)));
    assert!(hint_lim.check_at_ns(&CollidingKey(1_036), 450).is_allowed());
    assert!(
        hint_lim
            .check_prehashed_at_ns(&hint_other, 500)
            .is_allowed()
    );
    let mut hint_batch_out: Vec<RateLimitDecision> = Vec::new();
    let hint_missing_tok: PrehashedKey<CollidingKey> = hint_lim.prehash(&CollidingKey(8_888));
    hint_lim.check_prehashed_batch_at_ns_into(
        &[&hint_found, &hint_missing_tok],
        600,
        &mut hint_batch_out,
    );
    assert_eq!(hint_batch_out.len(), 2);
    hint_lim.clear();
    assert!(
        hint_lim
            .check_prehashed_at_ns(&hint_found, 700)
            .is_allowed()
    );
    let inline_clear: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(10, 100).unwrap()),
        256,
    )
    .unwrap();
    for k in 0..3usize {
        assert!(
            inline_clear
                .check_at_ns(format!("ic-{k}").as_str(), 100)
                .is_allowed()
        );
    }
    let ic_tok: PrehashedKey<String> = inline_clear.prehash("ic-2");
    inline_clear.clear();
    assert!(
        inline_clear
            .check_prehashed_at_ns(&ic_tok, 200)
            .is_allowed()
    );
    let gcra_u128_pre: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(u64::MAX / 2, 4).unwrap()),
        128,
    )
    .unwrap();
    assert!(gcra_u128_pre.check_at_ns("u128-p", 10).is_allowed());
    let u128_tok: PrehashedKey<String> = gcra_u128_pre.prehash("u128-p");
    let mut pre_pol_out: Vec<RateLimitDecision> = Vec::new();
    gcra_u128_pre.check_prehashed_batch_at_ns_into(&[&u128_tok], 20, &mut pre_pol_out);
    assert_eq!(pre_pol_out.len(), 1);
    assert!(pre_pol_out[0].is_allowed());
    let fw_pre: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(10, 1_000).unwrap()),
        128,
    )
    .unwrap();
    assert!(fw_pre.check_at_ns("fw-p", 10).is_allowed());
    let fw_tok: PrehashedKey<String> = fw_pre.prehash("fw-p");
    fw_pre.check_prehashed_batch_at_ns_into(&[&fw_tok], 20, &mut pre_pol_out);
    assert_eq!(pre_pol_out.len(), 1);
    assert!(pre_pol_out[0].is_allowed());
    let tb1_pre: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 1, 1).unwrap()),
        128,
    )
    .unwrap();
    assert!(tb1_pre.check_at_ns("tb1-p", 10).is_allowed());
    let tb1_tok: PrehashedKey<String> = tb1_pre.prehash("tb1-p");
    tb1_pre.check_prehashed_batch_at_ns_into(&[&tb1_tok], 20, &mut pre_pol_out);
    assert_eq!(pre_pol_out.len(), 1);
    assert!(pre_pol_out[0].is_allowed());
    let tb10_pre: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 1, 10).unwrap()),
        128,
    )
    .unwrap();
    assert!(tb10_pre.check_at_ns("tb10-p", 10).is_allowed());
    let tb10_tok: PrehashedKey<String> = tb10_pre.prehash("tb10-p");
    tb10_pre.check_prehashed_batch_at_ns_into(&[&tb10_tok], 20, &mut pre_pol_out);
    assert_eq!(pre_pol_out.len(), 1);
    assert!(pre_pol_out[0].is_allowed());
    let tbm_pre: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(10, 3, 10).unwrap()),
        128,
    )
    .unwrap();
    assert!(tbm_pre.check_at_ns("tbm-p", 10).is_allowed());
    let tbm_tok: PrehashedKey<String> = tbm_pre.prehash("tbm-p");
    tbm_pre.check_prehashed_batch_at_ns_into(&[&tbm_tok], 20, &mut pre_pol_out);
    assert_eq!(pre_pol_out.len(), 1);
    assert!(pre_pol_out[0].is_allowed());
    let pre_ov: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 100_000).unwrap()),
            256,
        )
        .unwrap(),
    );
    let pre_hold: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let pre_entered: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let pre_seed_key: BlockingEqKey = BlockingEqKey {
        id: 1,
        hold: Arc::clone(&pre_hold),
        entered: Arc::clone(&pre_entered),
    };
    assert!(pre_ov.check_at_ns(&pre_seed_key, 10).is_allowed());
    let pre_tok_arc: Arc<PrehashedKey<BlockingEqKey>> = Arc::new(pre_ov.prehash(&pre_seed_key));
    let ps_ready: Arc<Barrier> = Arc::new(Barrier::new(3));
    let ps_go: Arc<Barrier> = Arc::new(Barrier::new(3));
    let ps_ready_w: Arc<Barrier> = Arc::clone(&ps_ready);
    let ps_go_w: Arc<Barrier> = Arc::clone(&ps_go);
    let pb_single_lim: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::clone(&pre_ov);
    let pb_single_tok: Arc<PrehashedKey<BlockingEqKey>> = Arc::clone(&pre_tok_arc);
    let ps_handle: JoinHandle<()> = thread::spawn(move || {
        let warm_key: BlockingEqKey = BlockingEqKey {
            id: 99,
            hold: Arc::new(AtomicBool::new(false)),
            entered: Arc::new(AtomicUsize::new(0)),
        };
        assert!(pb_single_lim.check_at_ns(&warm_key, 100).is_allowed());
        ps_ready_w.wait();
        ps_go_w.wait();
        let _: RateLimitDecision = pb_single_lim.check_prehashed_at_ns(pb_single_tok.as_ref(), 100);
    });
    let pb_ready_w: Arc<Barrier> = Arc::clone(&ps_ready);
    let pb_go_w: Arc<Barrier> = Arc::clone(&ps_go);
    let pb_lim: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::clone(&pre_ov);
    let pb_tok: Arc<PrehashedKey<BlockingEqKey>> = Arc::clone(&pre_tok_arc);
    let pb_handle: JoinHandle<()> = thread::spawn(move || {
        let warm_key: BlockingEqKey = BlockingEqKey {
            id: 98,
            hold: Arc::new(AtomicBool::new(false)),
            entered: Arc::new(AtomicUsize::new(0)),
        };
        assert!(pb_lim.check_at_ns(&warm_key, 100).is_allowed());
        pb_ready_w.wait();
        pb_go_w.wait();
        let mut out: Vec<RateLimitDecision> = Vec::new();
        pb_lim.check_prehashed_batch_at_ns_into(&[pb_tok.as_ref()], 100, &mut out);
        assert_eq!(out.len(), 1);
    });
    ps_ready.wait();
    pre_hold.store(true, Ordering::Release);
    let mut pre_ov_readers: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let l: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::clone(&pre_ov);
        let h: Arc<AtomicBool> = Arc::clone(&pre_hold);
        let e: Arc<AtomicUsize> = Arc::clone(&pre_entered);
        pre_ov_readers.push(thread::spawn(move || {
            let q: BlockingEqKey = BlockingEqKey {
                id: 1,
                hold: h,
                entered: e,
            };
            assert!(l.contains_key(&q));
        }));
    }
    while pre_entered.load(Ordering::Acquire) < 8 {
        thread::yield_now();
    }
    let pw_lim: Arc<KeyedRateLimiter<BlockingEqKey>> = Arc::clone(&pre_ov);
    let pw_key: BlockingEqKey = BlockingEqKey {
        id: 2,
        hold: Arc::new(AtomicBool::new(false)),
        entered: Arc::new(AtomicUsize::new(0)),
    };
    let pw_handle: JoinHandle<()> = thread::spawn(move || {
        assert!(!pw_lim.remove(&pw_key));
    });
    thread::sleep(Duration::from_millis(5));
    ps_go.wait();
    thread::sleep(Duration::from_millis(15));
    pre_hold.store(false, Ordering::Release);
    for h in pre_ov_readers {
        h.join().unwrap();
    }
    pw_handle.join().unwrap();
    pb_handle.join().unwrap();
    ps_handle.join().unwrap();
    let slot_ov_lim: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 1_000_000).unwrap()),
            64,
        )
        .unwrap(),
    );
    assert!(slot_ov_lim.check_at_ns("ov-slot", 10).is_allowed());
    let slot_ov_tok: Arc<PrehashedKey<String>> = Arc::new(slot_ov_lim.prehash("ov-slot"));
    let mut slot_ov_handles: Vec<JoinHandle<()>> = Vec::with_capacity(80);
    for _ in 0..80usize {
        let l: Arc<KeyedRateLimiter<String>> = Arc::clone(&slot_ov_lim);
        let t: Arc<PrehashedKey<String>> = Arc::clone(&slot_ov_tok);
        slot_ov_handles.push(thread::spawn(move || {
            let mut out: Vec<RateLimitDecision> = Vec::new();
            l.check_prehashed_batch_at_ns_into(&[t.as_ref()], 20, &mut out);
            assert_eq!(out.len(), 1);
        }));
    }
    for h in slot_ov_handles {
        h.join().unwrap();
    }
}

#[test]
fn test_key_handle_pinned_lease_epoch_invalidation_and_contention() {
    let small_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000, 4).unwrap();
    let small_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(small_cfg), 128).unwrap();
    let cold_handle: KeyHandle<String> = small_lim.key_handle("cold-tenant");
    assert_eq!(cold_handle.key().as_str(), "cold-tenant");
    assert!(format!("{cold_handle:?}").contains("KeyHandle"));
    assert_eq!(cold_handle.peek_at_ns(0).get_remaining(), 4);
    assert!(cold_handle.check_at_ns(0).is_allowed());
    assert!(cold_handle.check_n_at_ns(0, 2).is_allowed());
    assert!(!cold_handle.check_n_at_ns(0, 2).is_allowed());
    let live_handle: KeyHandle<String> = small_lim.key_handle("live-tenant");
    assert!(live_handle.check().is_allowed());
    assert!(live_handle.check_n(2).is_allowed());
    assert!(live_handle.peek().is_allowed());
    let warm_handle: KeyHandle<String> = small_lim.key_handle("cold-tenant");
    let cloned_handle: KeyHandle<String> = warm_handle.clone();
    assert_eq!(warm_handle.key(), cloned_handle.key());
    assert!(warm_handle.peek_at_ns(10_000).is_allowed());
    assert!(warm_handle.check_at_ns(10_000).is_allowed());
    assert!(warm_handle.check_n_at_ns(10_000, 1).is_allowed());
    assert!(warm_handle.check_n_at_ns(10_000, 2).is_allowed());
    assert!(small_lim.remove("cold-tenant"));
    assert_eq!(warm_handle.peek_at_ns(20_000).get_remaining(), 4);
    assert!(warm_handle.check_at_ns(20_000).is_allowed());
    let exhaust_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1_000_000, 1_024).unwrap();
    let exhaust_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(exhaust_cfg), 64).unwrap();
    assert!(exhaust_lim.check_n_at_ns("ex-key", 0, 1_000).is_allowed());
    let exhaust_h: KeyHandle<String> = exhaust_lim.key_handle("ex-key");
    assert!(exhaust_h.check_at_ns(0).is_allowed());
    let high_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1, 10_000).unwrap();
    let high_lim: KeyedRateLimiter<InlineKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(high_cfg), 256).unwrap();
    let cold_inline_h: KeyHandle<InlineKey> = high_lim.key_handle_str("inline-cold");
    assert!(cold_inline_h.check_at_ns(0).is_allowed());
    let mut handles: Vec<KeyHandle<InlineKey>> = Vec::with_capacity(16);
    for idx in 0..16usize {
        let name: String = format!("tenant-{idx:02}");
        assert!(high_lim.check_str_at_ns(name.as_str(), 0).is_allowed());
        handles.push(high_lim.key_handle_str(name.as_str()));
    }
    for step in 0..150u64 {
        for h in &handles {
            assert!(h.check_at_ns(step).is_allowed());
        }
    }
    let hot_only: KeyedRateLimiter<InlineKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(high_cfg), 64).unwrap();
    assert!(hot_only.check_str_at_ns("single-hot", 0).is_allowed());
    let single_h: KeyHandle<InlineKey> = hot_only.key_handle_str("single-hot");
    for step in 0..140u64 {
        assert!(single_h.check_at_ns(step).is_allowed());
    }
    let fw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(100_000, 10_000_000_000).unwrap();
    let fw_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(fw_cfg), 128).unwrap();
    assert!(fw_lim.check_at_ns("fw-hot", 100).is_allowed());
    assert!(fw_lim.check_at_ns("fw-other", 100).is_allowed());
    let fw_bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut fw_threads: Vec<JoinHandle<()>> = Vec::with_capacity(4);
    for _ in 0..4usize {
        let l: KeyedRateLimiter<String> = fw_lim.clone();
        let b: Arc<Barrier> = Arc::clone(&fw_bar);
        fw_threads.push(thread::spawn(move || {
            let tok_hot: PrehashedKey<String> = l.prehash("fw-hot");
            let tok_other: PrehashedKey<String> = l.prehash("fw-other");
            b.wait();
            for step in 0..1_000u64 {
                assert!(l.check_at_ns("fw-hot", 100 + (step & 7)).is_allowed());
                assert!(
                    l.check_prehashed_at_ns(&tok_hot, 100 + (step & 7))
                        .is_allowed()
                );
                if (step & 63) == 63 {
                    assert!(
                        l.check_prehashed_at_ns(&tok_other, 100 + (step & 7))
                            .is_allowed()
                    );
                }
            }
        }));
    }
    for h in fw_threads {
        h.join().unwrap();
    }
    let fw_h: KeyHandle<String> = fw_lim.key_handle("fw-hot");
    let fw_tok: PrehashedKey<String> = fw_lim.prehash("fw-hot");
    for step in 0..70u64 {
        assert!(fw_h.check_at_ns(100 + step).is_allowed());
        assert!(
            fw_lim
                .check_prehashed_at_ns(&fw_tok, 100 + step)
                .is_allowed()
        );
    }
    assert!(
        fw_lim
            .check_prehashed_at_ns(&fw_tok, 20_000_000_000)
            .is_allowed()
    );
    assert!(fw_h.check_at_ns(20_000_000_000).is_allowed());
    let shared_h: KeyHandle<InlineKey> = single_h.clone();
    let peer: JoinHandle<()> = thread::spawn(move || {
        for step in 200..280u64 {
            assert!(shared_h.check_at_ns(step).is_allowed());
        }
    });
    peer.join().unwrap();
    let cont_lim: KeyedRateLimiter<BlockingEqKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(small_cfg), 64).unwrap();
    let c_hold: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let c_entered: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let k1: BlockingEqKey = BlockingEqKey {
        id: 1,
        hold: Arc::clone(&c_hold),
        entered: Arc::clone(&c_entered),
    };
    assert!(cont_lim.check_at_ns(&k1, 0).is_allowed());
    let cont_h: KeyHandle<BlockingEqKey> = cont_lim.key_handle(&k1);
    c_hold.store(true, Ordering::Release);
    let c_lim_w: KeyedRateLimiter<BlockingEqKey> = cont_lim.clone();
    let c_hold_r: Arc<AtomicBool> = Arc::clone(&c_hold);
    let c_entered_r: Arc<AtomicUsize> = Arc::clone(&c_entered);
    let c_lim_r: KeyedRateLimiter<BlockingEqKey> = cont_lim.clone();
    let blocker: JoinHandle<()> = thread::spawn(move || {
        let q: BlockingEqKey = BlockingEqKey {
            id: 1,
            hold: c_hold_r,
            entered: c_entered_r,
        };
        assert!(c_lim_r.contains_key(&q));
    });
    while c_entered.load(Ordering::Acquire) == 0 {
        thread::yield_now();
    }
    let writer: JoinHandle<()> = thread::spawn(move || {
        c_lim_w.clear();
    });
    thread::sleep(Duration::from_millis(10));
    let ch_thread: KeyHandle<BlockingEqKey> = cont_h.clone();
    let reader_during_write: JoinHandle<()> = thread::spawn(move || {
        assert!(ch_thread.check_at_ns(10).is_allowed());
    });
    thread::sleep(Duration::from_millis(15));
    c_hold.store(false, Ordering::Release);
    blocker.join().unwrap();
    writer.join().unwrap();
    reader_during_write.join().unwrap();
    assert!(cont_h.check_at_ns(10_000).is_allowed());
}

#[test]
fn test_check_handles_batch_pipelined_gcra_fixed_window_and_fallbacks() {
    let gcra_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1, 100_000).unwrap();
    let lim: KeyedRateLimiter<InlineKey> =
        KeyedRateLimiter::new(RateLimitPolicy::Gcra(gcra_cfg), 256).unwrap();
    let mut out: Vec<RateLimitDecision> = Vec::new();
    lim.check_handles_batch_at_ns_into(&[], 0, &mut out);
    assert!(out.is_empty());
    assert!(lim.check_handles_batch(&[]).is_empty());
    let mut handles: Vec<KeyHandle<InlineKey>> = Vec::with_capacity(13);
    for idx in 0..13usize {
        let k: String = format!("hb-key-{idx:02}");
        assert!(lim.check_str_at_ns(k.as_str(), 0).is_allowed());
        handles.push(lim.key_handle_str(k.as_str()));
    }
    lim.check_handles_batch_at_ns_into(&handles, 10, &mut out);
    assert_eq!(out.len(), 13);
    assert!(out.iter().all(RateLimitDecision::is_allowed));
    for step in 11..25u64 {
        lim.check_handles_batch_at_ns_into(&handles, step, &mut out);
        assert_eq!(out.len(), 13);
        assert!(out.iter().all(RateLimitDecision::is_allowed));
    }
    lim.check_handles_batch_at_ns_into(&handles[..3], 26, &mut out);
    assert_eq!(out.len(), 3);
    assert!(out.iter().all(RateLimitDecision::is_allowed));
    lim.check_handles_batch_at_ns_into(&handles, 5, &mut out);
    assert_eq!(out.len(), 13);
    assert!(out.iter().all(RateLimitDecision::is_allowed));
    assert!(lim.remove("hb-key-02"));
    lim.check_handles_batch_at_ns_into(&handles, 30, &mut out);
    assert_eq!(out.len(), 13);
    assert!(out.iter().all(RateLimitDecision::is_allowed));
    let mut allowed_out: Vec<bool> = Vec::new();
    lim.check_handles_batch_allowed_at_ns_into(&[], 31, &mut allowed_out);
    assert!(allowed_out.is_empty());
    lim.check_handles_batch_allowed_at_ns_into(&handles, 31, &mut allowed_out);
    assert_eq!(allowed_out.len(), 13);
    assert!(allowed_out.iter().all(|v: &bool| *v));
    lim.check_handles_batch_allowed_at_ns_into(&handles, 32, &mut allowed_out);
    assert_eq!(allowed_out.len(), 13);
    assert!(allowed_out.iter().all(|v: &bool| *v));
    lim.check_handles_batch_allowed_at_ns_into(&handles[..3], 33, &mut allowed_out);
    assert_eq!(allowed_out.len(), 3);
    assert!(allowed_out.iter().all(|v: &bool| *v));
    let live_decs: Vec<RateLimitDecision> = lim.check_handles_batch(&handles[..5]);
    assert_eq!(live_decs.len(), 5);
    assert!(live_decs.iter().all(RateLimitDecision::is_allowed));
    lim.check_handles_batch_into(&handles[..5], &mut out);
    assert_eq!(out.len(), 5);
    assert!(out.iter().all(RateLimitDecision::is_allowed));
    let fw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(20_000, 10_000_000_000).unwrap();
    let fw_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(fw_cfg), 128).unwrap();
    let mut fw_handles: Vec<KeyHandle<String>> = Vec::with_capacity(9);
    for idx in 0..9usize {
        let k: String = format!("fw-hb-{idx}");
        assert!(fw_lim.check_at_ns(k.as_str(), 100).is_allowed());
        fw_handles.push(fw_lim.key_handle(k.as_str()));
    }
    for step in 0..6u64 {
        fw_lim.check_handles_batch_at_ns_into(&fw_handles, 100 + step, &mut out);
        assert_eq!(out.len(), 9);
        assert!(out.iter().all(RateLimitDecision::is_allowed));
    }
    let mt_cfg: GcraConfig = GcraConfig::from_emission_interval_ns(1, 20_000).unwrap();
    let mt_lim: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::Gcra(mt_cfg), 256).unwrap());
    let mt_keys: Arc<Vec<String>> = Arc::new(
        (0..16usize)
            .map(|i: usize| format!("mt-k-{i:02}"))
            .collect(),
    );
    for k in mt_keys.iter() {
        assert!(mt_lim.check_at_ns(k.as_str(), 0).is_allowed());
    }
    let mt_bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut mt_threads: Vec<JoinHandle<usize>> = Vec::with_capacity(4);
    for t in 0..4usize {
        let l: Arc<KeyedRateLimiter<String>> = Arc::clone(&mt_lim);
        let ks: Arc<Vec<String>> = Arc::clone(&mt_keys);
        let b: Arc<Barrier> = Arc::clone(&mt_bar);
        mt_threads.push(thread::spawn(move || {
            b.wait();
            let mut ok: usize = 0;
            for step in 0..400usize {
                if l.check_at_ns(ks[(step + t) & 15].as_str(), step as u64)
                    .is_allowed()
                {
                    ok += 1;
                }
            }
            ok
        }));
    }
    let mut mt_sum: usize = 0;
    for h in mt_threads {
        mt_sum += h.join().unwrap();
    }
    assert_eq!(mt_sum, 1_600);
    let prom_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(1_024, 10_000_000_000).unwrap();
    let prom_lim: Arc<KeyedRateLimiter<String>> =
        Arc::new(KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(prom_cfg), 128).unwrap());
    let prom_other: Arc<KeyedRateLimiter<String>> = Arc::clone(&prom_lim);
    thread::spawn(move || {
        assert!(prom_other.check_at_ns("prom-seed", 10).is_allowed());
    })
    .join()
    .unwrap();
    for k in ["prom-k0", "prom-k1", "prom-k2", "prom-k3"] {
        assert!(prom_lim.check_at_ns(k, 10).is_allowed());
        assert!(prom_lim.check_at_ns(k, 10).is_allowed());
    }
    assert!(prom_lim.check_n_at_ns("prom-k4", 10, 1_000).is_allowed());
    assert!(prom_lim.check_at_ns("prom-k4", 10).is_allowed());
}

#[test]
fn test_prehashed_cached_lease_hit_and_miss_deterministic() {
    let fw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(100_000, 10_000_000_000).unwrap();
    let lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::FixedWindow(fw_cfg), 128).unwrap();
    assert!(lim.check_at_ns("lease-hit", 100).is_allowed());
    assert!(lim.check_at_ns("lease-miss", 100).is_allowed());
    let peer: KeyedRateLimiter<String> = lim.clone();
    thread::spawn(move || {
        assert!(peer.check_at_ns("lease-hit", 100).is_allowed());
    })
    .join()
    .unwrap();
    assert!(lim.check_at_ns("lease-hit", 100).is_allowed());
    let hit_tok: PrehashedKey<String> = lim.prehash("lease-hit");
    let miss_tok: PrehashedKey<String> = lim.prehash("lease-miss");
    assert!(lim.check_prehashed_at_ns(&hit_tok, 100).is_allowed());
    assert!(lim.check_prehashed_at_ns(&hit_tok, 150).is_allowed());
    assert!(lim.check_prehashed_at_ns(&miss_tok, 150).is_allowed());
    assert!(
        lim.check_prehashed_at_ns(&hit_tok, 20_000_000_000)
            .is_allowed()
    );
}

#[test]
fn test_ext_lease_batch_and_prefetch_full_coverage() {
    let low_pad_lim: Arc<KeyedRateLimiter<InlineKey>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 500).unwrap()),
            4_096,
        )
        .unwrap(),
    );
    let pad_keys: Vec<String> = (0..192usize)
        .map(|i: usize| format!("low-pad-{i:03}"))
        .collect();
    let pad_refs: Vec<&str> = pad_keys.iter().map(String::as_str).collect();
    for &k in &pad_refs {
        let _: RateLimitDecision = low_pad_lim.check_str_at_ns(k, 0);
    }
    let bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut pad_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let l: Arc<KeyedRateLimiter<InlineKey>> = Arc::clone(&low_pad_lim);
        let b: Arc<Barrier> = Arc::clone(&bar);
        pad_handles.push(thread::spawn(move || {
            b.wait();
            for step in 0..10_000u64 {
                let _: RateLimitDecision = l.check_str_at_ns("low-pad-000", step);
            }
        }));
    }
    for h in pad_handles {
        h.join().unwrap();
    }
    let mut low_out: Vec<RateLimitDecision> = Vec::with_capacity(192);
    low_pad_lim.check_str_batch_at_ns_into(&pad_refs, 20_000, &mut low_out);
    assert_eq!(low_out.len(), 192);
    let low_col_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 500).unwrap()),
        4_096,
    )
    .unwrap();
    let col_keys: Vec<CollidingKey> = (0..40u32).map(CollidingKey).collect();
    let col_refs: Vec<&CollidingKey> = col_keys.iter().collect();
    for k in &col_keys {
        let _: RateLimitDecision = low_col_lim.check_at_ns(k, 0);
    }
    let col_res: Vec<RateLimitDecision> = low_col_lim.check_batch_at_ns(&col_refs, 100);
    assert_eq!(col_res.len(), 40);
    let race_lim: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(500, 10_000_000).unwrap()),
            4_096,
        )
        .unwrap(),
    );
    let race_keys: Arc<Vec<String>> = Arc::new(
        (0..40usize)
            .map(|i: usize| format!("race-pf-{i:02}"))
            .collect(),
    );
    for k in race_keys.iter() {
        let _: RateLimitDecision = race_lim.check_at_ns(k.as_str(), 10);
    }
    let r_bar: Arc<Barrier> = Arc::new(Barrier::new(2));
    let w_lim: Arc<KeyedRateLimiter<String>> = Arc::clone(&race_lim);
    let w_bar: Arc<Barrier> = Arc::clone(&r_bar);
    let writer: JoinHandle<()> = thread::spawn(move || {
        w_bar.wait();
        for step in 0..200u64 {
            let _: usize = w_lim.evict_older_than_ns(step);
            let _: RateLimitDecision = w_lim.check_at_ns(&format!("race-ins-{step}"), 100 + step);
        }
    });
    r_bar.wait();
    let race_refs: Vec<&str> = race_keys.iter().map(String::as_str).collect();
    let race_toks: Vec<PrehashedKey<String>> = race_refs
        .iter()
        .map(|k: &&str| race_lim.prehash(*k))
        .collect();
    let race_tok_refs: Vec<&PrehashedKey<String>> = race_toks.iter().collect();
    let mut race_out: Vec<RateLimitDecision> = Vec::with_capacity(40);
    for step in 0..400u64 {
        race_lim.check_batch_at_ns_into(&race_refs, 100 + step, &mut race_out);
        race_lim.check_prehashed_batch_at_ns_into(&race_tok_refs, 100 + step, &mut race_out);
    }
    writer.join().unwrap();
    let owned_ins_lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(500, 10_000_000).unwrap()),
        256,
    )
    .unwrap();
    assert!(owned_ins_lim.check_at_ns("owned-seed", 10).is_allowed());
    let fresh_tok: PrehashedKey<String> = owned_ins_lim.prehash("owned-fresh");
    assert!(
        owned_ins_lim
            .check_prehashed_at_ns(&fresh_tok, 10)
            .is_allowed()
    );
    let heap_ctrl_lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 500).unwrap()),
        4_096,
    )
    .unwrap();
    let heap_keys: Vec<String> = (0..2_100usize)
        .map(|i: usize| format!("heap-ctrl-{i:05}"))
        .collect();
    let heap_refs: Vec<&str> = heap_keys.iter().map(String::as_str).collect();
    let mut heap_out: Vec<RateLimitDecision> = Vec::with_capacity(2_100);
    heap_ctrl_lim.check_batch_at_ns_into(&heap_refs, 1_000, &mut heap_out);
    heap_ctrl_lim.check_batch_at_ns_into(&heap_refs, 2_000, &mut heap_out);
    assert_eq!(heap_out.len(), 2_100);
    let odd_lim: KeyedRateLimiter<InlineKey> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(1_024, 10_000_000_000).unwrap()),
        256,
    )
    .unwrap();
    let odd_keys: [&str; 5] = ["odd-0", "odd-1", "odd-2", "odd-3", "odd-4"];
    let mut odd_out: Vec<RateLimitDecision> = Vec::with_capacity(5);
    odd_lim.check_str_batch_at_ns_into(&odd_keys, 100, &mut odd_out);
    odd_lim.check_str_batch_at_ns_into(&odd_keys, 100, &mut odd_out);
    odd_lim.check_str_batch_at_ns_into(&odd_keys, 100, &mut odd_out);
    assert_eq!(odd_out.len(), 5);
    assert!(odd_out[4].is_allowed());
    assert!(
        odd_lim
            .check_str_n_at_ns("odd-exhaust", 100, 1_000)
            .is_allowed()
    );
    let ex_keys: [&str; 5] = ["odd-0", "odd-1", "odd-2", "odd-3", "odd-exhaust"];
    odd_lim.check_str_batch_at_ns_into(&ex_keys, 100, &mut odd_out);
    assert!(odd_out[4].is_allowed());
    let pre_lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(1_024, 10_000_000_000).unwrap()),
        256,
    )
    .unwrap();
    let other_pre_lim: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(1_024, 10_000_000_000).unwrap()),
        256,
    )
    .unwrap();
    let p_toks: Vec<PrehashedKey<String>> = (0..5usize)
        .map(|i: usize| pre_lim.prehash(&format!("pre-odd-{i}")))
        .collect();
    let p_refs: Vec<&PrehashedKey<String>> = p_toks.iter().collect();
    let mut p_out: Vec<RateLimitDecision> = Vec::with_capacity(5);
    pre_lim.check_prehashed_batch_at_ns_into(&p_refs, 100, &mut p_out);
    pre_lim.check_prehashed_batch_at_ns_into(&p_refs, 100, &mut p_out);
    pre_lim.check_prehashed_batch_at_ns_into(&p_refs, 100, &mut p_out);
    assert_eq!(p_out.len(), 5);
    assert!(p_out[4].is_allowed());
    let bad0: PrehashedKey<String> = other_pre_lim.prehash("bad-seed-0");
    let bad1: PrehashedKey<String> = other_pre_lim.prehash("bad-seed-1");
    let bad2: PrehashedKey<String> = other_pre_lim.prehash("bad-seed-2");
    let bad3: PrehashedKey<String> = other_pre_lim.prehash("bad-seed-3");
    let bad4: PrehashedKey<String> = other_pre_lim.prehash("bad-seed-4");
    let mix_refs: [&PrehashedKey<String>; 5] = [&bad0, &bad1, &p_toks[2], &p_toks[3], &bad4];
    pre_lim.check_prehashed_batch_at_ns_into(&mix_refs, 100, &mut p_out);
    assert_eq!(p_out.len(), 5);
    let mix_refs_hi: [&PrehashedKey<String>; 5] =
        [&p_toks[0], &p_toks[1], &bad2, &bad3, &p_toks[4]];
    pre_lim.check_prehashed_batch_at_ns_into(&mix_refs_hi, 100, &mut p_out);
    assert_eq!(p_out.len(), 5);
    assert!(
        pre_lim
            .check_n_at_ns("pre-exhaust", 100, 1_000)
            .is_allowed()
    );
    let ex_tok: PrehashedKey<String> = pre_lim.prehash("pre-exhaust");
    let ex_pre_refs: [&PrehashedKey<String>; 5] =
        [&p_toks[0], &p_toks[1], &p_toks[2], &p_toks[3], &ex_tok];
    pre_lim.check_prehashed_batch_at_ns_into(&ex_pre_refs, 100, &mut p_out);
    assert!(p_out[4].is_allowed());
    let pre_col_lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(1_024, 10_000_000_000).unwrap()),
        256,
    )
    .unwrap();
    let pc_keys: Vec<CollidingKey> = (0..6u32).map(CollidingKey).collect();
    for k in &pc_keys {
        assert!(pre_col_lim.check_at_ns(k, 100).is_allowed());
    }
    let pc_toks: Vec<PrehashedKey<CollidingKey>> = pc_keys
        .iter()
        .map(|k: &CollidingKey| pre_col_lim.prehash(k))
        .collect();
    let pc_refs: Vec<&PrehashedKey<CollidingKey>> = pc_toks.iter().collect();
    let mut pc_out: Vec<RateLimitDecision> = Vec::with_capacity(6);
    pre_col_lim.check_prehashed_batch_at_ns_into(&pc_refs, 100, &mut pc_out);
    pre_col_lim.check_prehashed_batch_at_ns_into(&pc_refs, 100, &mut pc_out);
    assert_eq!(pc_out.len(), 6);
    assert!(pc_out.iter().all(|d: &RateLimitDecision| d.is_allowed()));
}

#[test]
fn test_key_handle_self_healing_repin_and_eviction() {
    let lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(1_024, 10_000_000_000).unwrap()),
        256,
    )
    .unwrap();
    let handle: KeyHandle<CollidingKey> = lim.key_handle(&CollidingKey(1));
    let peek_absent: RateLimitDecision = handle.peek_at_ns(100);
    assert!(peek_absent.is_allowed());
    assert_eq!(peek_absent.get_remaining(), 1_024);
    let first: RateLimitDecision = handle.check_at_ns(100);
    assert!(first.is_allowed());
    let second: RateLimitDecision = handle.check_at_ns(100);
    assert!(second.is_allowed());
    assert!(lim.check_at_ns(&CollidingKey(2), 100).is_allowed());
    let peek_repin: RateLimitDecision = handle.peek_at_ns(100);
    assert!(peek_repin.is_allowed());
    let peek_pinned: RateLimitDecision = handle.peek_at_ns(100);
    assert!(peek_pinned.is_allowed());
    assert!(lim.check_at_ns(&CollidingKey(3), 100).is_allowed());
    let after_epoch: RateLimitDecision = handle.check_at_ns(20_000_000_000);
    assert!(after_epoch.is_allowed());
    let handles: Vec<KeyHandle<CollidingKey>> = (10..22u32)
        .map(|k: u32| lim.key_handle(&CollidingKey(k)))
        .collect();
    for h in &handles {
        assert!(h.check_at_ns(20_000_000_000).is_allowed());
    }
    let mut allowed_out: Vec<bool> = Vec::with_capacity(12);
    lim.check_handles_batch_allowed_at_ns_into(&handles, 20_000_000_000, &mut allowed_out);
    assert_eq!(allowed_out.len(), 12);
    assert!(allowed_out.iter().all(|v: &bool| *v));
    lim.clear();
    let peek_after_clear: RateLimitDecision = handle.peek_at_ns(20_000_000_100);
    assert!(peek_after_clear.is_allowed());
    let check_after_clear: RateLimitDecision = handle.check_at_ns(20_000_000_100);
    assert!(check_after_clear.is_allowed());
}

#[test]
fn test_wave25_keyed_evict_idle_prescan_coverage() {
    let lim: KeyedRateLimiter<CollidingKey> = KeyedRateLimiter::new(
        RateLimitPolicy::FixedWindow(FixedWindowConfig::from_nanos(10, 1_000).unwrap()),
        1_024,
    )
    .unwrap();
    for k in 1..=6u32 {
        assert!(lim.check_at_ns(&CollidingKey(k), 100).is_allowed());
    }
    assert_eq!(lim.evict_idle_at_ns(500), 0);
    for k in 1..=4u32 {
        assert!(lim.check_at_ns(&CollidingKey(k), 1_500).is_allowed());
    }
    assert_eq!(lim.evict_idle_at_ns(1_600), 2);
    assert_eq!(lim.len(), 4);
}
