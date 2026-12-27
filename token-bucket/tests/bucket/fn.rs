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

#[test]
fn test_token_bucket_edge_paths_step_tokens_rewind_and_clock() {
    let def_clock: MonotonicClock = MonotonicClock::default();
    let _: u64 = def_clock.now_ns();
    let from_clock: MonotonicClock = MonotonicClock::from_instant(Instant::now());
    let _: u64 = from_clock.elapsed_ns_at(Instant::now());
    assert_eq!(
        TokenBucketConfig::new(10, 1, Duration::ZERO),
        Err(RateLimitError::ZeroPeriod)
    );
    assert_eq!(
        TokenBucketConfig::new(10, 1, Duration::MAX),
        Err(RateLimitError::Overflow)
    );
    let dur_cfg: TokenBucketConfig =
        TokenBucketConfig::new(10, 2, Duration::from_millis(10)).unwrap();
    let clocked: TokenBucketLimiter =
        TokenBucketLimiter::with_clock(dur_cfg, MonotonicClock::new());
    assert!(clocked.check().is_allowed());
    clocked.reset();
    let step_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(100, 3, 10).unwrap();
    assert_eq!(step_cfg.get_step_tokens(), 3);
    assert_eq!(step_cfg.get_step_ns(), 10);
    let cell: TokenBucketCell = TokenBucketCell::full(&step_cfg);
    assert!(cell.is_idle_at_ns(&step_cfg, 0));
    let drained: RateLimitDecision = cell.check_n_at_ns(&step_cfg, 0, 100);
    assert!(drained.is_allowed());
    assert!(!cell.is_idle_at_ns(&step_cfg, 0));
    let empty_peek: RateLimitDecision = cell.peek_at_ns(&step_cfg, 0);
    assert!(!empty_peek.is_allowed());
    assert!(empty_peek.get_retry_after_ns() > 0);
    let denied_step: RateLimitDecision = cell.check_n_at_ns(&step_cfg, 0, 5);
    assert!(!denied_step.is_allowed());
    assert!(denied_step.get_retry_after_ns() > 0);
    assert_eq!(cell.peek_at_ns(&step_cfg, 20).get_remaining(), 6);
    assert_eq!(cell.peek_at_ns(&step_cfg, 500).get_remaining(), 100);
    let refilled_part: RateLimitDecision = cell.check_n_at_ns(&step_cfg, 20, 2);
    assert!(refilled_part.is_allowed());
    assert_eq!(refilled_part.get_remaining(), 4);
    let refilled_full: RateLimitDecision = cell.check_n_at_ns(&step_cfg, 600, 10);
    assert!(refilled_full.is_allowed());
    assert_eq!(refilled_full.get_remaining(), 90);
    let zero_cost: RateLimitDecision = cell.check_n_at_ns(&step_cfg, 600, 0);
    assert!(zero_cost.is_allowed());
    let over_cap: RateLimitDecision = cell.check_n_at_ns(&step_cfg, 600, 101);
    assert!(!over_cap.is_allowed());
    assert_eq!(over_cap.get_retry_after_ns(), u64::MAX);
    let rewind_peek: RateLimitDecision = cell.peek_at_ns(&step_cfg, 0);
    assert!(rewind_peek.is_allowed());
    assert_eq!(rewind_peek.get_remaining(), 90);
    let rewind_ok: RateLimitDecision = cell.check_n_at_ns(&step_cfg, 0, 85);
    assert!(rewind_ok.is_allowed());
    assert_eq!(rewind_ok.get_remaining(), 5);
    let rewind_deny: RateLimitDecision = cell.check_n_at_ns(&step_cfg, 0, 10);
    assert!(!rewind_deny.is_allowed());
    let unit_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(10, 1, 10).unwrap();
    let unit_cell: TokenBucketCell = TokenBucketCell::full(&unit_cfg);
    assert!(unit_cell.check_n_at_ns(&unit_cfg, 0, 10).is_allowed());
    assert_eq!(unit_cell.peek_at_ns(&unit_cfg, 30).get_remaining(), 3);
    let conc_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(10_000, 1, 1_000).unwrap();
    let conc_lim: Arc<TokenBucketLimiter> = Arc::new(TokenBucketLimiter::new(conc_cfg));
    let _: RateLimitDecision = conc_lim.check_at_ns(100_000);
    let bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for tid in 0..8usize {
        let lim: Arc<TokenBucketLimiter> = Arc::clone(&conc_lim);
        let b: Arc<Barrier> = Arc::clone(&bar);
        handles.push(thread::spawn(move || {
            b.wait();
            for _ in 0..1_000usize {
                if tid.is_multiple_of(2) {
                    let _: RateLimitDecision = lim.check_at_ns(0);
                } else {
                    let _: u64 = lim.refund_at_ns(100_000, 1);
                }
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let fwd_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(8_000, 1, 1_000_000).unwrap();
    let fwd_lim: Arc<TokenBucketLimiter> = Arc::new(TokenBucketLimiter::new(fwd_cfg));
    let bar_fwd: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut fwd_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<TokenBucketLimiter> = Arc::clone(&fwd_lim);
        let b: Arc<Barrier> = Arc::clone(&bar_fwd);
        fwd_handles.push(thread::spawn(move || {
            b.wait();
            for _ in 0..1_000usize {
                let _: RateLimitDecision = lim.check_at_ns(0);
            }
        }));
    }
    for handle in fwd_handles {
        handle.join().unwrap();
    }
    assert!(TokenBucketLimiter::per_second(0, 1).is_err());
    let ps_lim: TokenBucketLimiter = TokenBucketLimiter::per_second(10, 100).unwrap();
    assert!(ps_lim.check_at_ns(0).is_allowed());
    let fast_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(10, 1, 1).unwrap();
    let fast_lim: TokenBucketLimiter = TokenBucketLimiter::new(fast_cfg);
    assert!(fast_lim.check_n_at_ns(0, 0).is_allowed());
    assert!(!fast_lim.check_n_at_ns(0, 11).is_allowed());
    assert!(fast_lim.check_n_at_ns(100, 6).is_allowed());
    assert!(fast_lim.check_n_at_ns(102, 2).is_allowed());
    assert!(!fast_lim.check_n_at_ns(102, 5).is_allowed());
    assert!(fast_lim.check_n_at_ns(120, 3).is_allowed());
    assert!(fast_lim.check_n_at_ns(50, 2).is_allowed());
    let fast_two_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(10, 2, 1).unwrap();
    let fast_two_lim: TokenBucketLimiter = TokenBucketLimiter::new(fast_two_cfg);
    assert!(fast_two_lim.check_at_ns(0).is_allowed());
    let fast_conc_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(100_000, 1, 1).unwrap();
    let fast_conc_lim: Arc<TokenBucketLimiter> = Arc::new(TokenBucketLimiter::new(fast_conc_cfg));
    let bar_fast: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut fast_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<TokenBucketLimiter> = Arc::clone(&fast_conc_lim);
        let b: Arc<Barrier> = Arc::clone(&bar_fast);
        fast_handles.push(thread::spawn(move || {
            b.wait();
            for _ in 0..4_000usize {
                let _: RateLimitDecision = lim.check_at_ns(0);
            }
        }));
    }
    for handle in fast_handles {
        handle.join().unwrap();
    }
    let batch_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(5, 1, 100).unwrap();
    let batch_lim: TokenBucketLimiter = TokenBucketLimiter::new(batch_cfg);
    assert_eq!(batch_lim.try_acquire_batch_at_ns(0, 0), (0, 5));
    assert_eq!(batch_lim.try_acquire_batch_at_ns(0, 3), (3, 2));
    assert_eq!(batch_lim.try_acquire_batch_at_ns(0, 10), (2, 0));
    assert_eq!(batch_lim.try_acquire_batch_at_ns(0, 1), (0, 0));
    assert_eq!(batch_lim.try_acquire_batch_at_ns(300, 2), (2, 1));
    let _: (u64, u64) = batch_lim.try_acquire_batch(1);
    let ts_batch: [u64; 8] = [1000, 1000, 1000, 1000, 1000, 1000, 1100, 1100];
    let lim_a: TokenBucketLimiter = TokenBucketLimiter::new(batch_cfg);
    let lim_b: TokenBucketLimiter = TokenBucketLimiter::new(batch_cfg);
    let mut out_a: Vec<RateLimitDecision> = Vec::new();
    lim_a.check_batch_at_ns_into(&ts_batch, &mut out_a);
    let out_b: Vec<RateLimitDecision> = ts_batch
        .iter()
        .map(|&t: &u64| lim_b.check_at_ns(t))
        .collect();
    assert_eq!(out_a, out_b);
    let mut empty_out: Vec<RateLimitDecision> = vec![out_a[0]];
    lim_a.check_batch_at_ns_into(&[], &mut empty_out);
    assert!(empty_out.is_empty());
    let non_mono: [u64; 3] = [2000, 1900, 2000];
    lim_a.check_batch_at_ns_into(&non_mono, &mut out_a);
    let non_mono_b: Vec<RateLimitDecision> = non_mono
        .iter()
        .map(|&t: &u64| lim_b.check_at_ns(t))
        .collect();
    assert_eq!(out_a, non_mono_b);
    let mut deny_only: Vec<RateLimitDecision> = Vec::new();
    let lim_empty: TokenBucketLimiter = TokenBucketLimiter::with_initial_tokens(batch_cfg, 0);
    lim_empty.check_batch_at_ns_into(&[0, 0], &mut deny_only);
    assert!(
        deny_only
            .iter()
            .all(|d: &RateLimitDecision| !d.is_allowed())
    );
    let unit_ns_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(4, 1, 1).unwrap();
    let lim_u1: TokenBucketLimiter = TokenBucketLimiter::new(unit_ns_cfg);
    let lim_u2: TokenBucketLimiter = TokenBucketLimiter::new(unit_ns_cfg);
    let u_ts: [u64; 6] = [0, 0, 0, 0, 0, 1];
    lim_u1.check_batch_at_ns_into(&u_ts, &mut out_a);
    let u_exp: Vec<RateLimitDecision> = u_ts.iter().map(|&t: &u64| lim_u2.check_at_ns(t)).collect();
    assert_eq!(out_a, u_exp);
    lim_u1.check_batch_at_ns_into(&[10], &mut out_a);
    assert_eq!(out_a.len(), 1);
    lim_u1.check_batch_at_ns_into(&[20, 15], &mut out_a);
    assert_eq!(out_a.len(), 2);
    let mut now_batch: Vec<RateLimitDecision> = Vec::new();
    lim_u1.check_batch_into(3, &mut now_batch);
    assert_eq!(now_batch.len(), 3);
    let lim_rew_a: TokenBucketLimiter = TokenBucketLimiter::new(batch_cfg);
    let lim_rew_b: TokenBucketLimiter = TokenBucketLimiter::new(batch_cfg);
    let _: RateLimitDecision = lim_rew_a.check_at_ns(5_000);
    let _: RateLimitDecision = lim_rew_b.check_at_ns(5_000);
    lim_rew_a.check_batch_at_ns_into(&[100, 200], &mut out_a);
    let rew_exp: Vec<RateLimitDecision> = [100u64, 200]
        .iter()
        .map(|&t: &u64| lim_rew_b.check_at_ns(t))
        .collect();
    assert_eq!(out_a, rew_exp);
    let multi_step_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(10, 4, 2).unwrap();
    let lim_ms: TokenBucketLimiter = TokenBucketLimiter::new(multi_step_cfg);
    lim_ms.check_batch_at_ns_into(&[0, 1, 2], &mut out_a);
    assert_eq!(out_a.len(), 3);
    let conc_batch_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(1_000_000, 1, 1).unwrap();
    let conc_batch_lim: Arc<TokenBucketLimiter> = Arc::new(TokenBucketLimiter::new(conc_batch_cfg));
    let conc_bar: Arc<Barrier> = Arc::new(Barrier::new(2));
    let conc_lim_t: Arc<TokenBucketLimiter> = Arc::clone(&conc_batch_lim);
    let conc_bar_t: Arc<Barrier> = Arc::clone(&conc_bar);
    let t_writer: thread::JoinHandle<()> = thread::spawn(move || {
        conc_bar_t.wait();
        for _ in 0..16_000usize {
            let _: RateLimitDecision = conc_lim_t.check_at_ns(100_000);
        }
    });
    conc_bar.wait();
    let mut conc_out: Vec<RateLimitDecision> = Vec::with_capacity(64);
    let conc_ts: [u64; 64] = [100_000u64; 64];
    for _ in 0..8_000usize {
        conc_batch_lim.check_batch_at_ns_into(&conc_ts, &mut conc_out);
        assert_eq!(conc_out.len(), 64);
    }
    t_writer.join().unwrap();
    let mut mut_tb: TokenBucketLimiter =
        TokenBucketLimiter::new(TokenBucketConfig::from_nanos(3, 1, 10).unwrap());
    let mut mut_tb_cell: TokenBucketCell = TokenBucketCell::full(mut_tb.get_config());
    let tb_cfg_m: TokenBucketConfig = *mut_tb.get_config();
    assert_eq!(mut_tb_cell.check_at_ns_mut(&tb_cfg_m, 0).get_remaining(), 2);
    assert!(mut_tb.check_at_ns_mut(0).is_allowed());
    assert!(mut_tb.check_n_at_ns_mut(0, 2).is_allowed());
    assert!(!mut_tb.check_at_ns_mut(0).is_allowed());
    assert!(mut_tb.check_at_ns_mut(100).is_allowed());
    assert!(mut_tb.check_at_ns_mut(0).is_allowed());
    assert!(mut_tb.check_n_at_ns_mut(100, 0).is_allowed());
    assert!(!mut_tb.check_n_at_ns_mut(100, 4).is_allowed());
    let mut unit_tb: TokenBucketLimiter =
        TokenBucketLimiter::new(TokenBucketConfig::from_nanos(4, 1, 1).unwrap());
    assert!(unit_tb.check_at_ns_mut(5).is_allowed());
    let mut ms_tb: TokenBucketLimiter =
        TokenBucketLimiter::new(TokenBucketConfig::from_nanos(10, 4, 2).unwrap());
    assert!(ms_tb.check_at_ns_mut(0).is_allowed());
    let jump_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(3, 1, 100).unwrap();
    let jump_a: TokenBucketLimiter = TokenBucketLimiter::new(jump_cfg);
    let jump_b: TokenBucketLimiter = TokenBucketLimiter::new(jump_cfg);
    let jump_ts: [u64; 8] = [0, 10, 20, 30, 150, 650, u64::MAX, u64::MAX];
    jump_a.check_batch_at_ns_into(&jump_ts, &mut out_a);
    let jump_exp: Vec<RateLimitDecision> = jump_ts
        .iter()
        .map(|&t: &u64| jump_b.check_at_ns(t))
        .collect();
    assert_eq!(out_a, jump_exp);
    let ovf_cfg: TokenBucketConfig =
        TokenBucketConfig::from_nanos(2_000_000_000, 1, 10_000_000_000).unwrap();
    let ovf_a: TokenBucketLimiter = TokenBucketLimiter::with_initial_tokens(ovf_cfg, 1);
    let ovf_b: TokenBucketLimiter = TokenBucketLimiter::with_initial_tokens(ovf_cfg, 1);
    let ovf_ts: [u64; 3] = [0, 10, 20];
    ovf_a.check_batch_at_ns_into(&ovf_ts, &mut out_a);
    let ovf_exp: Vec<RateLimitDecision> =
        ovf_ts.iter().map(|&t: &u64| ovf_b.check_at_ns(t)).collect();
    assert_eq!(out_a, ovf_exp);
}

#[test]
fn test_wave25_same_ts_batch_and_try_acquire_batch_coverage() {
    let unit_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(4, 1, 1).unwrap();
    let unit_lim: TokenBucketLimiter = TokenBucketLimiter::new(unit_cfg);
    assert_eq!(unit_lim.try_acquire_batch_at_ns(0, 0), (0, 4));
    assert_eq!(unit_lim.try_acquire_batch_at_ns(0, 4), (4, 0));
    assert_eq!(unit_lim.try_acquire_batch_at_ns(0, 2), (0, 0));
    assert_eq!(unit_lim.try_acquire_batch_at_ns(10, 2), (2, 2));
    assert_eq!(unit_lim.try_acquire_batch_at_ns(0, 1), (1, 1));
    let multi_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(6, 3, 10).unwrap();
    let multi_lim: TokenBucketLimiter = TokenBucketLimiter::new(multi_cfg);
    assert_eq!(multi_lim.try_acquire_batch_at_ns(0, 6), (6, 0));
    assert_eq!(multi_lim.try_acquire_batch_at_ns(0, 2), (0, 0));
    let mut out: Vec<RateLimitDecision> = Vec::new();
    let batch_unit: TokenBucketLimiter = TokenBucketLimiter::new(unit_cfg);
    batch_unit.check_batch_into(0, &mut out);
    assert!(out.is_empty());
    batch_unit.check_batch_into(2, &mut out);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|d: &RateLimitDecision| d.is_allowed()));
    batch_unit.check_batch_into(6, &mut out);
    assert_eq!(out.len(), 6);
    assert!(out[0].is_allowed());
    assert!(!out[5].is_allowed());
    let drained_unit: TokenBucketLimiter = TokenBucketLimiter::with_initial_tokens(
        TokenBucketConfig::from_nanos(4, 1, 1_000_000_000).unwrap(),
        0,
    );
    drained_unit.check_batch_into(3, &mut out);
    assert_eq!(out.len(), 3);
    assert!(out.iter().all(|d: &RateLimitDecision| !d.is_allowed()));
    let batch_multi: TokenBucketLimiter =
        TokenBucketLimiter::new(TokenBucketConfig::from_nanos(4, 3, 10_000_000_000).unwrap());
    batch_multi.check_batch_into(6, &mut out);
    assert_eq!(out.len(), 6);
    assert!(out[3].is_allowed());
    assert!(!out[4].is_allowed());
    batch_multi.check_batch_into(2, &mut out);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|d: &RateLimitDecision| !d.is_allowed()));
    let rewind_lim: TokenBucketLimiter =
        TokenBucketLimiter::new(TokenBucketConfig::from_nanos(10, 1, 1_000_000_000).unwrap());
    let _: RateLimitDecision = rewind_lim.check_at_ns(1_000_000_000_000_000);
    rewind_lim.check_batch_into(4, &mut out);
    assert_eq!(out.len(), 4);
    assert!(out.iter().all(|d: &RateLimitDecision| d.is_allowed()));
    let conc_acq_lim: Arc<TokenBucketLimiter> = Arc::new(TokenBucketLimiter::new(
        TokenBucketConfig::from_nanos(1_000_000, 1, 1_000).unwrap(),
    ));
    let acq_bar: Arc<Barrier> = Arc::new(Barrier::new(3));
    let acq_stop: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let mut acq_writers: Vec<JoinHandle<()>> = Vec::with_capacity(2);
    for _ in 0..2usize {
        let l: Arc<TokenBucketLimiter> = Arc::clone(&conc_acq_lim);
        let b: Arc<Barrier> = Arc::clone(&acq_bar);
        let s: Arc<AtomicBool> = Arc::clone(&acq_stop);
        acq_writers.push(thread::spawn(move || {
            b.wait();
            while !s.load(Ordering::Relaxed) {
                let _: (u64, u64) = l.try_acquire_batch_at_ns(10_000, 1);
                let _: u64 = l.refund_at_ns(10_000, 1);
            }
        }));
    }
    acq_bar.wait();
    for _ in 0..16_384usize {
        let _: (u64, u64) = conc_acq_lim.try_acquire_batch_at_ns(10_000, 1);
    }
    acq_stop.store(true, Ordering::Relaxed);
    for w in acq_writers {
        w.join().unwrap();
    }
    let conc_lim: Arc<TokenBucketLimiter> = Arc::new(TokenBucketLimiter::new(
        TokenBucketConfig::from_nanos(1_000_000, 1, 1_000_000_000).unwrap(),
    ));
    let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let stop: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let mut writers: Vec<JoinHandle<()>> = Vec::with_capacity(3);
    for _ in 0..3usize {
        let l: Arc<TokenBucketLimiter> = Arc::clone(&conc_lim);
        let b: Arc<Barrier> = Arc::clone(&bar);
        let s: Arc<AtomicBool> = Arc::clone(&stop);
        writers.push(thread::spawn(move || {
            b.wait();
            while !s.load(Ordering::Relaxed) {
                let _: (u64, u64) = l.try_acquire_batch_at_ns(0, 1);
                let _: u64 = l.refund_at_ns(0, 1);
            }
        }));
    }
    bar.wait();
    for _ in 0..32_768usize {
        conc_lim.check_batch_into(1, &mut out);
    }
    stop.store(true, Ordering::Relaxed);
    for w in writers {
        w.join().unwrap();
    }
}

#[test]
fn test_wave26_token_bucket_same_step_batch_coverage() {
    let cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(3, 1, 10_000).unwrap();
    let cell: TokenBucketCell = TokenBucketCell::full(&cfg);
    let mut out: Vec<RateLimitDecision> = Vec::new();
    let same_step_mixed: [u64; 5] = [10_100, 10_200, 10_300, 10_400, 10_500];
    cell.check_batch_at_ns_into(&cfg, &same_step_mixed, &mut out);
    assert_eq!(out.len(), 5);
    assert!(out[0].is_allowed());
    assert!(out[1].is_allowed());
    assert!(out[2].is_allowed());
    assert!(!out[3].is_allowed());
    assert!(!out[4].is_allowed());
    cell.check_batch_at_ns_into(&cfg, &[10_600, 10_700, 10_800], &mut out);
    assert_eq!(out.len(), 3);
    assert!(out.iter().all(|d: &RateLimitDecision| !d.is_allowed()));
    cell.reset_at_ns(&cfg, 10_000);
    let non_mono_allow_back: [u64; 4] = [10_200, 10_100, 10_300, 10_400];
    cell.check_batch_at_ns_into(&cfg, &non_mono_allow_back, &mut out);
    assert_eq!(out.len(), 4);
    assert!(out[0].is_allowed());
    assert!(out[1].is_allowed());
    assert!(out[2].is_allowed());
    assert!(!out[3].is_allowed());
    cell.reset_at_ns(&cfg, 10_000);
    let non_mono_allow_gt_last: [u64; 4] = [10_100, 10_500, 10_600, 10_400];
    cell.check_batch_at_ns_into(&cfg, &non_mono_allow_gt_last, &mut out);
    assert_eq!(out.len(), 4);
    cell.reset_at_ns(&cfg, 10_000);
    let non_mono_deny_back: [u64; 5] = [10_100, 10_200, 10_300, 10_250, 10_400];
    cell.check_batch_at_ns_into(&cfg, &non_mono_deny_back, &mut out);
    assert_eq!(out.len(), 5);
    assert!(!out[3].is_allowed());
    assert!(!out[4].is_allowed());
    cell.reset_at_ns(&cfg, 10_000);
    let non_mono_deny_gt_last: [u64; 5] = [10_100, 10_200, 10_300, 10_500, 10_400];
    cell.check_batch_at_ns_into(&cfg, &non_mono_deny_gt_last, &mut out);
    assert_eq!(out.len(), 5);
    cell.reset_at_ns(&cfg, 10_000);
    let last_before_first: [u64; 3] = [10_500, 10_600, 10_200];
    cell.check_batch_at_ns_into(&cfg, &last_before_first, &mut out);
    assert_eq!(out.len(), 3);
    let big_cfg: TokenBucketConfig =
        TokenBucketConfig::from_nanos(1_000_000, 1, 100_000_000_000_000).unwrap();
    let big_cell: TokenBucketCell = TokenBucketCell::full(&big_cfg);
    big_cell.check_batch_at_ns_into(&big_cfg, &[1_000, 2_000], &mut out);
    assert_eq!(out.len(), 2);
    assert!(out[0].is_allowed());
    assert!(out[1].is_allowed());
    let near_max_ts: [u64; 2] = [u64::MAX - 10, u64::MAX - 5];
    cell.check_batch_at_ns_into(&cfg, &near_max_ts, &mut out);
    assert_eq!(out.len(), 2);
}

#[test]
fn test_wave27_token_bucket_same_step_deny_max_step_and_cas_contention() {
    let cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(2, 1, 1_000).unwrap();
    let mut cell: TokenBucketCell = TokenBucketCell::full(&cfg);
    assert!(cell.check_n_at_ns_mut(&cfg, 100, 2).is_allowed());
    let denied: RateLimitDecision = cell.check_n_at_ns_mut(&cfg, 150, 1);
    assert!(!denied.is_allowed());
    assert_eq!(denied.get_remaining(), 0);
    let max_cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(2, 1, 1_000_000_000).unwrap();
    let mut max_cell: TokenBucketCell = TokenBucketCell::full(&max_cfg);
    assert!(
        max_cell
            .check_n_at_ns_mut(&max_cfg, u64::MAX, 1)
            .is_allowed()
    );
    assert!(
        max_cell
            .check_n_at_ns_mut(&max_cfg, u64::MAX, 1)
            .is_allowed()
    );
    let max_lim: KeyedRateLimiter<String> =
        KeyedRateLimiter::new(RateLimitPolicy::TokenBucket(max_cfg), 64).unwrap();
    assert!(max_lim.check_at_ns("max-key", u64::MAX).is_allowed());
    assert!(max_lim.check_at_ns("max-key", u64::MAX).is_allowed());
    assert!(!max_lim.check_at_ns("max-key", u64::MAX).is_allowed());
    assert!(max_lim.check_at_ns("deny-key", 100).is_allowed());
    assert!(max_lim.check_at_ns("deny-key", 110).is_allowed());
    assert!(!max_lim.check_at_ns("deny-key", 120).is_allowed());

    let stress_lim: Arc<KeyedRateLimiter<String>> = Arc::new(
        KeyedRateLimiter::new(
            RateLimitPolicy::TokenBucket(TokenBucketConfig::from_nanos(8, 1, 1_000_000).unwrap()),
            64,
        )
        .unwrap(),
    );
    assert!(stress_lim.check_at_ns("hot", 0).is_allowed());
    let bar: Arc<Barrier> = Arc::new(Barrier::new(4));
    let mut handles: Vec<JoinHandle<usize>> = Vec::with_capacity(4);
    for _ in 0..4usize {
        let lim_ref: Arc<KeyedRateLimiter<String>> = Arc::clone(&stress_lim);
        let bar_ref: Arc<Barrier> = Arc::clone(&bar);
        handles.push(thread::spawn(move || {
            bar_ref.wait();
            let mut ok_count: usize = 0;
            for step in 0..32_768u64 {
                let ts: u64 = (step >> 2) * 1_000_000 + 100;
                if lim_ref.check_at_ns("hot", ts).is_allowed() {
                    ok_count += 1;
                }
            }
            ok_count
        }));
    }
    let mut total_ok: usize = 0;
    for h in handles {
        total_ok += h.join().unwrap();
    }
    assert!(total_ok > 0);
}

#[test]
fn test_wave30_token_bucket_quad_unrolled_allow_deny_and_non_monotonic_coverage() {
    let cfg: TokenBucketConfig = TokenBucketConfig::from_nanos(5, 1, 10_000).unwrap();
    let cell_a: TokenBucketCell = TokenBucketCell::full(&cfg);
    let cell_b: TokenBucketCell = TokenBucketCell::full(&cfg);
    let mut out: Vec<RateLimitDecision> = Vec::new();
    let mixed_ts: [u64; 10] = [
        10_100, 10_200, 10_300, 10_400, 10_500, 10_600, 10_700, 10_800, 10_900, 11_000,
    ];
    cell_a.check_batch_at_ns_into(&cfg, &mixed_ts, &mut out);
    let exp_mixed: Vec<RateLimitDecision> = mixed_ts
        .iter()
        .map(|&t: &u64| cell_b.check_n_at_ns(&cfg, t, 1))
        .collect();
    assert_eq!(out, exp_mixed);
    cell_a.reset_at_ns(&cfg, 10_000);
    cell_b.reset_at_ns(&cfg, 10_000);
    let non_mono_allow: [u64; 6] = [10_100, 10_300, 10_200, 10_400, 10_500, 10_600];
    cell_a.check_batch_at_ns_into(&cfg, &non_mono_allow, &mut out);
    let exp_allow: Vec<RateLimitDecision> = non_mono_allow
        .iter()
        .map(|&t: &u64| cell_b.check_n_at_ns(&cfg, t, 1))
        .collect();
    assert_eq!(out, exp_allow);
    cell_a.reset_at_ns(&cfg, 10_000);
    cell_b.reset_at_ns(&cfg, 10_000);
    let non_mono_deny: [u64; 10] = [
        10_100, 10_200, 10_300, 10_400, 10_500, 10_600, 10_800, 10_700, 10_900, 11_000,
    ];
    cell_a.check_batch_at_ns_into(&cfg, &non_mono_deny, &mut out);
    let exp_deny: Vec<RateLimitDecision> = non_mono_deny
        .iter()
        .map(|&t: &u64| cell_b.check_n_at_ns(&cfg, t, 1))
        .collect();
    assert_eq!(out, exp_deny);
    let empty_ts: [u64; 5] = [11_100, 11_200, 11_300, 11_400, 11_500];
    cell_a.check_batch_at_ns_into(&cfg, &empty_ts, &mut out);
    assert_eq!(out.len(), 5);
    assert!(out.iter().all(|d: &RateLimitDecision| !d.is_allowed()));
}
