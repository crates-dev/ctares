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
    println!(
        "[bench token-bucket] gcra={gcra_ns:.2}ns/op fixed_window={fw_ns:.2}ns/op token_bucket={tb_ns:.2}ns/op keyed_64shard={keyed_ns:.2}ns/op"
    );
}
