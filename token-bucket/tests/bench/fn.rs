use super::*;

#[test]
fn test_token_bucket_throughput_benchmark() {
    let iterations: usize = 500_000;
    let gcra: GcraLimiter =
        GcraLimiter::new(GcraConfig::from_emission_interval_ns(1, u64::MAX / 4).unwrap());
    let start_gcra: Instant = Instant::now();
    let mut gcra_allowed: usize = 0;
    let mut idx: u64 = 0;
    while (idx as usize) < iterations {
        if gcra.check_at_ns(black_box(idx * 2)).is_allowed() {
            gcra_allowed += 1;
        }
        idx += 1;
    }
    let gcra_ns: f64 = start_gcra.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(gcra_allowed, iterations);
    let fw: FixedWindowLimiter =
        FixedWindowLimiter::new(FixedWindowConfig::from_nanos(1_000_000, 1_000_000_000).unwrap());
    let start_fw: Instant = Instant::now();
    let mut fw_allowed: usize = 0;
    let mut f_idx: u64 = 0;
    while (f_idx as usize) < iterations {
        if fw.check_at_ns(black_box(f_idx)).is_allowed() {
            fw_allowed += 1;
        }
        f_idx += 1;
    }
    let fw_ns: f64 = start_fw.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(fw_allowed, iterations);
    let tb: TokenBucketLimiter =
        TokenBucketLimiter::new(TokenBucketConfig::from_nanos(1_000_000, 1, 1).unwrap());
    let start_tb: Instant = Instant::now();
    let mut tb_allowed: usize = 0;
    let mut t_idx: u64 = 0;
    while (t_idx as usize) < iterations {
        if tb.check_at_ns(black_box(t_idx)).is_allowed() {
            tb_allowed += 1;
        }
        t_idx += 1;
    }
    let tb_ns: f64 = start_tb.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(tb_allowed, iterations);
    let keyed: KeyedRateLimiter<String> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 1_000_000).unwrap()),
        4096,
    )
    .unwrap();
    let mut keys: Vec<String> = Vec::with_capacity(1024);
    let mut k_idx: usize = 0;
    while k_idx < 1024 {
        let key: String = format!("10.0.{}.{}", k_idx / 256, k_idx % 256);
        let _: RateLimitDecision = keyed.check_at_ns(key.as_str(), 0);
        keys.push(key);
        k_idx += 1;
    }
    let start_keyed: Instant = Instant::now();
    let mut keyed_allowed: usize = 0;
    let mut r_idx: usize = 0;
    while r_idx < iterations {
        let key: &str = keys[r_idx & 1023].as_str();
        if keyed
            .check_at_ns(black_box(key), black_box(r_idx as u64))
            .is_allowed()
        {
            keyed_allowed += 1;
        }
        r_idx += 1;
    }
    let keyed_ns: f64 = start_keyed.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(keyed_allowed, iterations);
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let batch_iters: usize = 512;
    let start_batch: Instant = Instant::now();
    let mut batch_allowed: usize = 0;
    let mut b_idx: usize = 0;
    while b_idx < batch_iters {
        let decs: Vec<RateLimitDecision> =
            keyed.check_batch_at_ns(black_box(&key_refs), black_box(b_idx as u64 + 1_000_000));
        batch_allowed += decs.len();
        b_idx += 1;
    }
    let batch_ns: f64 = start_batch.elapsed().as_nanos() as f64 / (batch_iters * 1024) as f64;
    assert_eq!(batch_allowed, batch_iters * 1024);
    let inline_keyed: KeyedRateLimiter<InlineKey> = KeyedRateLimiter::new(
        RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 1_000_000).unwrap()),
        4096,
    )
    .unwrap();
    for &k in &key_refs {
        let _: RateLimitDecision = inline_keyed.check_str_at_ns(k, 0);
    }
    let start_inline: Instant = Instant::now();
    let mut inline_allowed: usize = 0;
    let mut in_idx: usize = 0;
    while in_idx < iterations {
        let key: &str = key_refs[in_idx & 1023];
        if inline_keyed
            .check_str_at_ns(black_box(key), black_box(in_idx as u64))
            .is_allowed()
        {
            inline_allowed += 1;
        }
        in_idx += 1;
    }
    let inline_ns: f64 = start_inline.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(inline_allowed, iterations);
    let mut inline_batch_out: Vec<RateLimitDecision> = Vec::with_capacity(1024);
    let start_inline_batch: Instant = Instant::now();
    let mut ib_idx: usize = 0;
    while ib_idx < batch_iters {
        inline_keyed.check_str_batch_at_ns_into(
            black_box(&key_refs),
            black_box(ib_idx as u64 + 1_000_000),
            &mut inline_batch_out,
        );
        ib_idx += 1;
    }
    let inline_batch_ns: f64 =
        start_inline_batch.elapsed().as_nanos() as f64 / (batch_iters * 1024) as f64;
    let pre_tokens: Vec<PrehashedKey<InlineKey>> = key_refs
        .iter()
        .map(|k: &&str| inline_keyed.prehash_str(k))
        .collect();
    let pre_refs: Vec<&PrehashedKey<InlineKey>> = pre_tokens.iter().collect();
    let start_pre: Instant = Instant::now();
    let mut pre_allowed: usize = 0;
    let mut pre_idx: usize = 0;
    while pre_idx < iterations {
        let tok: &PrehashedKey<InlineKey> = &pre_tokens[pre_idx & 1023];
        if inline_keyed
            .check_prehashed_str_at_ns(black_box(tok), black_box(pre_idx as u64 + 2_000_000))
            .is_allowed()
        {
            pre_allowed += 1;
        }
        pre_idx += 1;
    }
    let pre_ns: f64 = start_pre.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(pre_allowed, iterations);
    let mut pre_batch_out: Vec<RateLimitDecision> = Vec::with_capacity(1024);
    let start_pre_batch: Instant = Instant::now();
    let mut pb_idx: usize = 0;
    while pb_idx < batch_iters {
        inline_keyed.check_prehashed_str_batch_at_ns_into(
            black_box(&pre_refs),
            black_box(pb_idx as u64 + 3_000_000),
            &mut pre_batch_out,
        );
        pb_idx += 1;
    }
    let pre_batch_ns: f64 =
        start_pre_batch.elapsed().as_nanos() as f64 / (batch_iters * 1024) as f64;
    let key_handles: Vec<KeyHandle<InlineKey>> = key_refs
        .iter()
        .map(|k: &&str| inline_keyed.key_handle_str(k))
        .collect();
    let start_handle: Instant = Instant::now();
    let mut handle_allowed: usize = 0;
    let mut h_idx: usize = 0;
    while h_idx < iterations {
        let h: &KeyHandle<InlineKey> = &key_handles[h_idx & 1023];
        if h.check_at_ns(black_box(h_idx as u64 + 4_000_000))
            .is_allowed()
        {
            handle_allowed += 1;
        }
        h_idx += 1;
    }
    let handle_ns: f64 = start_handle.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(handle_allowed, iterations);
    let mut handle_batch_out: Vec<RateLimitDecision> = Vec::with_capacity(1024);
    let start_handle_batch: Instant = Instant::now();
    let mut hb_idx: usize = 0;
    while hb_idx < batch_iters {
        inline_keyed.check_handles_batch_at_ns_into(
            black_box(&key_handles),
            black_box(hb_idx as u64 + 4_500_000),
            &mut handle_batch_out,
        );
        hb_idx += 1;
    }
    assert_eq!(handle_batch_out.len(), 1024);
    let handle_batch_ns: f64 =
        start_handle_batch.elapsed().as_nanos() as f64 / (batch_iters * 1024) as f64;
    let mut handle_allowed_out: Vec<bool> = Vec::with_capacity(1024);
    let start_handle_allowed: Instant = Instant::now();
    let mut ha_idx: usize = 0;
    while ha_idx < batch_iters {
        inline_keyed.check_handles_batch_allowed_at_ns_into(
            black_box(&key_handles),
            black_box(ha_idx as u64 + 4_600_000),
            &mut handle_allowed_out,
        );
        ha_idx += 1;
    }
    assert_eq!(handle_allowed_out.len(), 1024);
    let handle_allowed_ns: f64 =
        start_handle_allowed.elapsed().as_nanos() as f64 / (batch_iters * 1024) as f64;
    let hot_handle: KeyHandle<InlineKey> = inline_keyed.key_handle_str(key_refs[0]);
    let start_hot_handle: Instant = Instant::now();
    let mut hot_handle_allowed: usize = 0;
    let mut hh_idx: usize = 0;
    while hh_idx < iterations {
        if hot_handle
            .check_at_ns(black_box(hh_idx as u64 + 5_000_000))
            .is_allowed()
        {
            hot_handle_allowed += 1;
        }
        hh_idx += 1;
    }
    let hot_handle_ns: f64 = start_hot_handle.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(hot_handle_allowed, iterations);
    let shared_keyed: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 1_000_000).unwrap()),
            4096,
        )
        .unwrap(),
    );
    let shared_keys: Arc<Vec<String>> = Arc::new(keys);
    for k in shared_keys.iter() {
        let _: RateLimitDecision = shared_keyed.check_at_ns(k.as_str(), 0);
    }
    let threads: usize = 8;
    let per_thread: usize = 200_000;
    let bar: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let start_mt: Instant = Instant::now();
    let mut handles: Vec<JoinHandle<usize>> = Vec::with_capacity(threads);
    let mut t: usize = 0;
    while t < threads {
        let lim: Arc<KeyedRateLimiter<String>> = Arc::clone(&shared_keyed);
        let ks: Arc<Vec<String>> = Arc::clone(&shared_keys);
        let b: Arc<Barrier> = Arc::clone(&bar);
        let offset: usize = t * 128;
        handles.push(thread::spawn(move || {
            b.wait();
            let mut ok: usize = 0;
            let mut idx: usize = 0;
            while idx < per_thread {
                let k: &str = ks[(idx + offset) & 1023].as_str();
                if lim
                    .check_at_ns(black_box(k), black_box(idx as u64))
                    .is_allowed()
                {
                    ok += 1;
                }
                idx += 1;
            }
            ok
        }));
        t += 1;
    }
    let mut mt_total: usize = 0;
    for h in handles {
        mt_total += h.join().unwrap();
    }
    let mt_elapsed_ns: f64 = start_mt.elapsed().as_nanos() as f64;
    let mt_mops: f64 = (threads * per_thread) as f64 * 1_000.0 / mt_elapsed_ns;
    assert_eq!(mt_total, threads * per_thread);
    let hot4_keyed: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::Gcra(GcraConfig::from_emission_interval_ns(1, 10_000_000).unwrap()),
            256,
        )
        .unwrap(),
    );
    let hot4_keys: Arc<[String; 4]> = Arc::new([
        String::from("hot-api-0"),
        String::from("hot-api-1"),
        String::from("hot-api-2"),
        String::from("hot-api-3"),
    ]);
    for k in hot4_keys.iter() {
        let _: RateLimitDecision = hot4_keyed.check_at_ns(k.as_str(), 0);
    }
    let hot4_bar: Arc<Barrier> = Arc::new(Barrier::new(threads));
    let start_hot4: Instant = Instant::now();
    let mut hot4_handles: Vec<JoinHandle<usize>> = Vec::with_capacity(threads);
    let mut ht: usize = 0;
    while ht < threads {
        let lim: Arc<KeyedRateLimiter<String>> = Arc::clone(&hot4_keyed);
        let ks: Arc<[String; 4]> = Arc::clone(&hot4_keys);
        let b: Arc<Barrier> = Arc::clone(&hot4_bar);
        hot4_handles.push(thread::spawn(move || {
            b.wait();
            let mut ok: usize = 0;
            let mut idx: usize = 0;
            while idx < per_thread {
                let k: &str = ks[(idx + ht) & 3].as_str();
                if lim
                    .check_at_ns(black_box(k), black_box(idx as u64))
                    .is_allowed()
                {
                    ok += 1;
                }
                idx += 1;
            }
            ok
        }));
        ht += 1;
    }
    let mut hot4_total: usize = 0;
    for h in hot4_handles {
        hot4_total += h.join().unwrap();
    }
    let hot4_mops: f64 =
        (threads * per_thread) as f64 * 1_000.0 / start_hot4.elapsed().as_nanos() as f64;
    assert_eq!(hot4_total, threads * per_thread);
    println!(
        "[bench token-bucket] gcra={gcra_ns:.2}ns/op fixed_window={fw_ns:.2}ns/op token_bucket={tb_ns:.2}ns/op keyed_64shard={keyed_ns:.2}ns/op keyed_batch={batch_ns:.2}ns/op keyed_inline={inline_ns:.2}ns/op keyed_inline_batch={inline_batch_ns:.2}ns/op keyed_prehashed={pre_ns:.2}ns/op keyed_prehashed_batch={pre_batch_ns:.2}ns/op keyed_handle={handle_ns:.2}ns/op keyed_handles_batch={handle_batch_ns:.2}ns/op keyed_handles_allowed={handle_allowed_ns:.2}ns/op keyed_handle_hot1={hot_handle_ns:.2}ns/op keyed_8t={mt_mops:.1}Mops/s keyed_8t_4hot={hot4_mops:.1}Mops/s"
    );
}
