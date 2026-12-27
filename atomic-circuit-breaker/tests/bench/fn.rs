use super::*;

#[test]
fn test_circuit_breaker_throughput_benchmark() {
    let iterations: usize = 500_000;
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(100))
        .with_failure_rate_bps(Some(9_500))
        .with_minimum_calls(1_000_000)
        .with_window_ns(10_000_000_000)
        .with_cooldown_ns(1_000_000_000);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    let start_allow: Instant = Instant::now();
    let mut allowed: usize = 0;
    let mut i: u64 = 0;
    while (i as usize) < iterations {
        if cb.allow_at_ns(black_box(i)) {
            allowed += 1;
        }
        i += 1;
    }
    let allow_ns: f64 = start_allow.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(allowed, iterations);
    let start_ok: Instant = Instant::now();
    let mut j: u64 = 0;
    while (j as usize) < iterations {
        cb.record_success_at_ns(black_box(j * 100));
        j += 1;
    }
    let ok_ns: f64 = start_ok.elapsed().as_nanos() as f64 / iterations as f64;
    let start_fail: Instant = Instant::now();
    let fail_iters: usize = 100_000;
    let cb_fail: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(None)
            .with_failure_rate_bps(Some(10_000))
            .with_minimum_calls(1_000_000)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(1_000_000_000),
    )
    .unwrap();
    let mut k: u64 = 0;
    while (k as usize) < fail_iters {
        cb_fail.record_failure_at_ns(black_box(k * 100));
        k += 1;
    }
    let fail_ns: f64 = start_fail.elapsed().as_nanos() as f64 / fail_iters as f64;
    cb.force_open_at_ns(0);
    let start_open: Instant = Instant::now();
    let mut rejected: usize = 0;
    let mut m: u64 = 0;
    while (m as usize) < iterations {
        if !cb.allow_at_ns(black_box(m)) {
            rejected += 1;
        }
        m += 1;
    }
    let open_ns: f64 = start_open.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(rejected, iterations);
    let live_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(None)
            .with_failure_rate_bps(Some(10_000))
            .with_minimum_calls(1_000_000)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(60_000_000_000),
    )
    .unwrap();
    let start_live_ok: Instant = Instant::now();
    let mut l_idx: usize = 0;
    while l_idx < iterations {
        live_cb.record_success();
        l_idx += 1;
    }
    let live_ok_ns: f64 = start_live_ok.elapsed().as_nanos() as f64 / iterations as f64;
    live_cb.force_open();
    let start_live_open: Instant = Instant::now();
    let mut live_rejected: usize = 0;
    let mut lo_idx: usize = 0;
    while lo_idx < iterations {
        if !live_cb.allow() {
            live_rejected += 1;
        }
        lo_idx += 1;
    }
    let live_open_ns: f64 = start_live_open.elapsed().as_nanos() as f64 / iterations as f64;
    assert_eq!(live_rejected, iterations);
    let batch_cb: CircuitBreaker = CircuitBreaker::new(
        CircuitBreakerConfig::new()
            .with_consecutive_failure_threshold(None)
            .with_failure_rate_bps(Some(10_000))
            .with_minimum_calls(1_000_000_000)
            .with_window_ns(10_000_000_000)
            .with_cooldown_ns(60_000_000_000),
    )
    .unwrap();
    let batch_rounds: usize = 50_000;
    let batch_size: u64 = 64;
    let start_live_ok_b: Instant = Instant::now();
    let mut bok_idx: usize = 0;
    while bok_idx < batch_rounds {
        batch_cb.record_success_batch(black_box(batch_size));
        bok_idx += 1;
    }
    let live_ok_b_ns: f64 =
        start_live_ok_b.elapsed().as_nanos() as f64 / (batch_rounds as u64 * batch_size) as f64;
    let start_live_fail_b: Instant = Instant::now();
    let mut bfail_idx: usize = 0;
    while bfail_idx < batch_rounds {
        batch_cb.record_failure_batch(black_box(batch_size));
        bfail_idx += 1;
    }
    let live_fail_b_ns: f64 =
        start_live_fail_b.elapsed().as_nanos() as f64 / (batch_rounds as u64 * batch_size) as f64;
    let allow_batch_size: usize = 64;
    let start_allow_b: Instant = Instant::now();
    let mut allow_b_total: usize = 0;
    let mut ab_idx: usize = 0;
    while ab_idx < batch_rounds {
        allow_b_total =
            allow_b_total.wrapping_add(batch_cb.allow_batch(black_box(allow_batch_size)));
        ab_idx += 1;
    }
    assert_eq!(allow_b_total, batch_rounds * allow_batch_size);
    let allow_b_ns: f64 =
        start_allow_b.elapsed().as_nanos() as f64 / (batch_rounds * allow_batch_size) as f64;
    let start_acq_b: Instant = Instant::now();
    let mut acq_b_total: usize = 0;
    let mut aq_idx: usize = 0;
    while aq_idx < batch_rounds {
        let (admitted, decision): (usize, CircuitDecision) =
            batch_cb.try_acquire_batch(black_box(allow_batch_size));
        acq_b_total = acq_b_total.wrapping_add(admitted + usize::from(decision.is_allowed()));
        aq_idx += 1;
    }
    assert_eq!(acq_b_total, batch_rounds * (allow_batch_size + 1));
    let acq_b_ns: f64 =
        start_acq_b.elapsed().as_nanos() as f64 / (batch_rounds * allow_batch_size) as f64;
    let start_fused_b: Instant = Instant::now();
    let mut fused_b_total: usize = 0;
    let mut fb_idx: usize = 0;
    while fb_idx < batch_rounds {
        fused_b_total = fused_b_total
            .wrapping_add(batch_cb.allow_and_record_success_batch(black_box(allow_batch_size)));
        fb_idx += 1;
    }
    assert_eq!(fused_b_total, batch_rounds * allow_batch_size);
    let fused_b_ns: f64 =
        start_fused_b.elapsed().as_nanos() as f64 / (batch_rounds * allow_batch_size) as f64;
    println!(
        "[bench atomic-circuit-breaker] allow_closed={allow_ns:.2}ns/op record_success={ok_ns:.2}ns/op record_failure={fail_ns:.2}ns/op allow_open_reject={open_ns:.2}ns/op live_ok={live_ok_ns:.2}ns/op live_open_reject={live_open_ns:.2}ns/op live_ok_batch={live_ok_b_ns:.3}ns/op live_fail_batch={live_fail_b_ns:.3}ns/op allow_batch={allow_b_ns:.4}ns/op try_acquire_batch={acq_b_ns:.4}ns/op fused_allow_ok_batch={fused_b_ns:.4}ns/op"
    );
}
