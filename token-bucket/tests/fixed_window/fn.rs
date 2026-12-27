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

#[test]
fn test_fixed_window_edge_paths_rewind_and_contention() {
    assert_eq!(
        FixedWindowConfig::new(10, Duration::MAX),
        Err(RateLimitError::Overflow)
    );
    let max_win_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(10, u64::MAX).unwrap();
    assert_eq!(max_win_cfg.get_window_ns(), u64::MAX);
    let big_win: u64 = 1_000_000_000_000_000_000;
    let big_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(10, big_win).unwrap();
    let big_lim: FixedWindowLimiter =
        FixedWindowLimiter::with_clock(big_cfg, MonotonicClock::new());
    assert!(big_lim.check_n_at_ns(18 * big_win, 10).is_allowed());
    assert!(!big_lim.check_at_ns(18 * big_win + 1).is_allowed());
    big_lim.reset();
    assert!(big_lim.check_n(2).is_allowed());
    assert!(big_lim.peek().is_allowed());
    let cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(4, 1_000).unwrap();
    let cell: FixedWindowCell = FixedWindowCell::default();
    assert!(cell.is_idle_at_ns(&cfg, 0));
    assert!(cell.check_n_at_ns(&cfg, 5_000, 4).is_allowed());
    assert!(!cell.check_n_at_ns(&cfg, 5_100, 1).is_allowed());
    assert!(!cell.is_idle_at_ns(&cfg, 5_000));
    assert!(cell.is_idle_at_ns(&cfg, 6_000));
    assert!(!cell.is_idle_at_ns(&cfg, 0));
    let ahead_peek: RateLimitDecision = cell.peek_at_ns(&cfg, 0);
    assert!(!ahead_peek.is_allowed());
    assert!(ahead_peek.get_retry_after_ns() > 1_000);
    let ahead_zero: RateLimitDecision = cell.check_n_at_ns(&cfg, 0, 0);
    assert!(ahead_zero.is_allowed());
    assert!(ahead_zero.get_reset_after_ns() > 1_000);
    let ahead_over: RateLimitDecision = cell.check_n_at_ns(&cfg, 0, 5);
    assert!(!ahead_over.is_allowed());
    assert!(ahead_over.get_reset_after_ns() > 1_000);
    let ahead_deny: RateLimitDecision = cell.check_n_at_ns(&cfg, 0, 1);
    assert!(!ahead_deny.is_allowed());
    assert!(ahead_deny.get_retry_after_ns() > 1_000);
    let conc_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(100_000, 1_000).unwrap();
    let conc_lim: Arc<FixedWindowLimiter> = Arc::new(FixedWindowLimiter::new(conc_cfg));
    let _: RateLimitDecision = conc_lim.check_at_ns(1_000);
    let bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<FixedWindowLimiter> = Arc::clone(&conc_lim);
        let b: Arc<Barrier> = Arc::clone(&bar);
        handles.push(thread::spawn(move || {
            b.wait();
            for step in 1..=1_500u64 {
                let _: RateLimitDecision = lim.check_at_ns(1_000);
                let _: RateLimitDecision = lim.check_at_ns((step + 2) * 1_000);
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let fast_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(50_000, 1_000_000).unwrap();
    let fast_lim: Arc<FixedWindowLimiter> = Arc::new(FixedWindowLimiter::new(fast_cfg));
    let bar_fast: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut fast_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<FixedWindowLimiter> = Arc::clone(&fast_lim);
        let b: Arc<Barrier> = Arc::clone(&bar_fast);
        fast_handles.push(thread::spawn(move || {
            b.wait();
            for _ in 0..4_000usize {
                let _: RateLimitDecision = lim.check_at_ns(500);
            }
        }));
    }
    for handle in fast_handles {
        handle.join().unwrap();
    }
    let big_conc_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(50_000, big_win).unwrap();
    let big_conc_lim: Arc<FixedWindowLimiter> = Arc::new(FixedWindowLimiter::new(big_conc_cfg));
    let _: RateLimitDecision = big_conc_lim.check_at_ns(18 * big_win);
    let bar_big: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut big_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let lim: Arc<FixedWindowLimiter> = Arc::clone(&big_conc_lim);
        let b: Arc<Barrier> = Arc::clone(&bar_big);
        big_handles.push(thread::spawn(move || {
            b.wait();
            for _ in 0..4_000usize {
                let _: RateLimitDecision = lim.check_at_ns(18 * big_win);
            }
        }));
    }
    for handle in big_handles {
        handle.join().unwrap();
    }
    let fast_add_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(8_192, 1_000_000).unwrap();
    let fast_add_lim: FixedWindowLimiter = FixedWindowLimiter::new(fast_add_cfg);
    assert!(fast_add_lim.check_n_at_ns(0, 8_191).is_allowed());
    assert!(fast_add_lim.check_at_ns(0).is_allowed());
    let denied_fast_add: RateLimitDecision = fast_add_lim.check_at_ns(0);
    assert!(!denied_fast_add.is_allowed());
    assert_eq!(denied_fast_add.get_remaining(), 0);
    let mut mut_fw: FixedWindowLimiter =
        FixedWindowLimiter::new(FixedWindowConfig::from_nanos(2, 100).unwrap());
    let mut mut_fw_cell: FixedWindowCell = FixedWindowCell::new();
    let fw_cfg_m: FixedWindowConfig = *mut_fw.get_config();
    assert_eq!(
        mut_fw_cell.check_at_ns_mut(&fw_cfg_m, 10).get_remaining(),
        1
    );
    assert!(mut_fw.check_at_ns_mut(10).is_allowed());
    assert!(mut_fw.check_n_at_ns_mut(20, 1).is_allowed());
    assert!(!mut_fw.check_at_ns_mut(30).is_allowed());
    assert!(mut_fw.check_at_ns_mut(100).is_allowed());
    assert!(mut_fw.check_at_ns_mut(120).is_allowed());
    assert!(!mut_fw.check_at_ns_mut(130).is_allowed());
    assert!(mut_fw.check_n_at_ns_mut(130, 0).is_allowed());
    assert!(!mut_fw.check_n_at_ns_mut(130, 3).is_allowed());
    let mut wrap_fw: FixedWindowLimiter =
        FixedWindowLimiter::new(FixedWindowConfig::from_nanos(2, u64::MAX).unwrap());
    assert!(wrap_fw.check_at_ns_mut(u64::MAX).is_allowed());
    assert!(wrap_fw.check_at_ns_mut(u64::MAX).is_allowed());
    let mw_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(2, 100).unwrap();
    let mw_a: FixedWindowLimiter = FixedWindowLimiter::new(mw_cfg);
    let mw_b: FixedWindowLimiter = FixedWindowLimiter::new(mw_cfg);
    let mw_ts: [u64; 10] = [10, 20, 30, 105, 110, 120, 400, 410, 420, 430];
    let mut mw_out: Vec<RateLimitDecision> = Vec::new();
    mw_a.check_batch_at_ns_into(&mw_ts, &mut mw_out);
    let mw_exp: Vec<RateLimitDecision> = mw_ts.iter().map(|&t: &u64| mw_b.check_at_ns(t)).collect();
    assert_eq!(mw_out, mw_exp);
    let mw_nonmono_ts: [u64; 4] = [500, 610, 550, 700];
    mw_a.check_batch_at_ns_into(&mw_nonmono_ts, &mut mw_out);
    let mw_nonmono_exp: Vec<RateLimitDecision> = mw_nonmono_ts
        .iter()
        .map(|&t: &u64| mw_b.check_at_ns(t))
        .collect();
    assert_eq!(mw_out, mw_nonmono_exp);
    let mw_ahead_a: FixedWindowLimiter = FixedWindowLimiter::new(mw_cfg);
    let mw_ahead_b: FixedWindowLimiter = FixedWindowLimiter::new(mw_cfg);
    let _: RateLimitDecision = mw_ahead_a.check_at_ns(500);
    let _: RateLimitDecision = mw_ahead_b.check_at_ns(500);
    let mw_ahead_ts: [u64; 3] = [10, 110, 210];
    mw_ahead_a.check_batch_at_ns_into(&mw_ahead_ts, &mut mw_out);
    let mw_ahead_exp: Vec<RateLimitDecision> = mw_ahead_ts
        .iter()
        .map(|&t: &u64| mw_ahead_b.check_at_ns(t))
        .collect();
    assert_eq!(mw_out, mw_ahead_exp);
    let mw_ovf_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(2, 1_000_000_000).unwrap();
    let mw_ovf_a: FixedWindowLimiter = FixedWindowLimiter::new(mw_ovf_cfg);
    let mw_ovf_b: FixedWindowLimiter = FixedWindowLimiter::new(mw_ovf_cfg);
    let mw_ovf_ts: [u64; 4] = [0, u64::MAX - 50, u64::MAX - 20, u64::MAX];
    mw_ovf_a.check_batch_at_ns_into(&mw_ovf_ts, &mut mw_out);
    let mw_ovf_exp: Vec<RateLimitDecision> = mw_ovf_ts
        .iter()
        .map(|&t: &u64| mw_ovf_b.check_at_ns(t))
        .collect();
    assert_eq!(mw_out, mw_ovf_exp);
    let mw_conc_cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(1_000_000, 100).unwrap();
    let mw_conc_lim: Arc<FixedWindowLimiter> = Arc::new(FixedWindowLimiter::new(mw_conc_cfg));
    let mw_bar: Arc<Barrier> = Arc::new(Barrier::new(3));
    let mw_stop: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let mw_ts_shared: Arc<AtomicU64> = Arc::new(AtomicU64::new(10_000));
    let mut mw_writers: Vec<JoinHandle<()>> = Vec::with_capacity(2);
    for _ in 0..2usize {
        let mw_lim_t: Arc<FixedWindowLimiter> = Arc::clone(&mw_conc_lim);
        let mw_bar_t: Arc<Barrier> = Arc::clone(&mw_bar);
        let mw_stop_t: Arc<AtomicBool> = Arc::clone(&mw_stop);
        let mw_ts_t: Arc<AtomicU64> = Arc::clone(&mw_ts_shared);
        mw_writers.push(thread::spawn(move || {
            mw_bar_t.wait();
            while !mw_stop_t.load(Ordering::Relaxed) {
                let cur_ts: u64 = mw_ts_t.load(Ordering::Relaxed);
                let _: RateLimitDecision = mw_lim_t.check_at_ns(cur_ts);
            }
        }));
    }
    mw_bar.wait();
    let mut mw_conc_out: Vec<RateLimitDecision> = Vec::with_capacity(2_048);
    let mut mw_conc_ts: Vec<u64> = vec![0u64; 2_048];
    for round in 1..=200u64 {
        let base_ts: u64 = round * 500_000;
        mw_ts_shared.store(base_ts, Ordering::Relaxed);
        for (idx, slot) in mw_conc_ts.iter_mut().enumerate() {
            *slot = base_ts + (idx as u64) * 100;
        }
        mw_conc_lim.check_batch_at_ns_into(&mw_conc_ts, &mut mw_conc_out);
        assert_eq!(mw_conc_out.len(), 2_048);
    }
    mw_stop.store(true, Ordering::Relaxed);
    for mw_writer in mw_writers {
        mw_writer.join().unwrap();
    }
}

#[test]
fn test_wave25_fixed_window_denied_tail_non_monotonic_coverage() {
    let cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(2, 1_000).unwrap();
    let lim_a: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let lim_b: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let mut out: Vec<RateLimitDecision> = Vec::new();
    let rewind_ts: [u64; 5] = [100, 110, 120, 115, 130];
    lim_a.check_batch_at_ns_into(&rewind_ts, &mut out);
    let exp_rewind: Vec<RateLimitDecision> = rewind_ts
        .iter()
        .map(|&t: &u64| lim_b.check_at_ns(t))
        .collect();
    assert_eq!(out, exp_rewind);
    let lim_c: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let lim_d: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let cross_ts: [u64; 5] = [100, 110, 120, 150, 130];
    lim_c.check_batch_at_ns_into(&cross_ts, &mut out);
    let exp_cross: Vec<RateLimitDecision> = cross_ts
        .iter()
        .map(|&t: &u64| lim_d.check_at_ns(t))
        .collect();
    assert_eq!(out, exp_cross);
}

#[test]
fn test_wave30_fixed_window_quad_unrolled_allow_deny_and_non_monotonic_coverage() {
    let cfg: FixedWindowConfig = FixedWindowConfig::from_nanos(5, 1_000).unwrap();
    let lim_a: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let lim_b: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let mut out: Vec<RateLimitDecision> = Vec::new();
    let mixed_ts: [u64; 10] = [100, 110, 120, 130, 140, 150, 160, 170, 180, 190];
    lim_a.check_batch_at_ns_into(&mixed_ts, &mut out);
    let exp_mixed: Vec<RateLimitDecision> = mixed_ts
        .iter()
        .map(|&t: &u64| lim_b.check_at_ns(t))
        .collect();
    assert_eq!(out, exp_mixed);
    let lim_c: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let lim_d: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let non_mono_allow: [u64; 6] = [100, 120, 110, 130, 140, 150];
    lim_c.check_batch_at_ns_into(&non_mono_allow, &mut out);
    let exp_allow: Vec<RateLimitDecision> = non_mono_allow
        .iter()
        .map(|&t: &u64| lim_d.check_at_ns(t))
        .collect();
    assert_eq!(out, exp_allow);
    let lim_e: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let lim_f: FixedWindowLimiter = FixedWindowLimiter::new(cfg);
    let non_mono_deny: [u64; 10] = [100, 110, 120, 130, 140, 150, 170, 160, 180, 190];
    lim_e.check_batch_at_ns_into(&non_mono_deny, &mut out);
    let exp_deny: Vec<RateLimitDecision> = non_mono_deny
        .iter()
        .map(|&t: &u64| lim_f.check_at_ns(t))
        .collect();
    assert_eq!(out, exp_deny);
}
