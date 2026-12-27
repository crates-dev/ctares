use super::*;

#[test]
fn test_sliding_window_rate_threshold_and_expiration() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_threshold(None)
        .with_failure_rate(0.5)
        .unwrap()
        .with_minimum_calls(4)
        .with_window_ns(1_600)
        .with_cooldown_ns(500);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    cb.record_failure_at_ns(0);
    cb.record_failure_at_ns(100);
    cb.record_success_at_ns(200);
    assert_eq!(cb.state(), CircuitState::Closed);
    let snap1: CircuitSnapshot = cb.snapshot_at_ns(200);
    assert_eq!(snap1.get_window_successes(), 1);
    assert_eq!(snap1.get_window_failures(), 2);
    assert_eq!(snap1.total_calls(), 3);
    assert!((snap1.failure_rate() - (2.0 / 3.0)).abs() < 1e-9);
    cb.record_success_at_ns(300);
    assert_eq!(cb.state(), CircuitState::Closed);
    cb.record_failure_at_ns(350);
    assert_eq!(cb.state(), CircuitState::Open);
    cb.reset();
    cb.record_failure_at_ns(0);
    cb.record_failure_at_ns(50);
    cb.record_success_at_ns(1_600);
    cb.record_success_at_ns(1_650);
    let snap2: CircuitSnapshot = cb.snapshot_at_ns(1_650);
    assert_eq!(snap2.get_window_failures(), 0);
    assert_eq!(snap2.get_window_successes(), 2);
    assert_eq!(cb.state(), CircuitState::Closed);
    let count_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(None)
        .with_failure_threshold(Some(3))
        .with_minimum_calls(5)
        .with_window_ns(1_600)
        .with_cooldown_ns(500);
    let count_cb: CircuitBreaker = CircuitBreaker::new(count_cfg).unwrap();
    count_cb.record_failure_at_ns(10);
    count_cb.record_failure_at_ns(20);
    count_cb.record_failure_at_ns(30);
    assert_eq!(count_cb.state(), CircuitState::Closed);
    count_cb.record_success_at_ns(40);
    assert_eq!(count_cb.state(), CircuitState::Closed);
    count_cb.record_failure_at_ns(50);
    assert_eq!(count_cb.state(), CircuitState::Open);
}

#[test]
fn test_window_power_of_two_stale_cycle_and_stale_generation() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(None)
        .with_failure_threshold(Some(1_000_000))
        .with_minimum_calls(1_000_000)
        .with_window_ns(256)
        .with_cooldown_ns(10)
        .with_half_open_max_probes(1)
        .with_half_open_success_threshold(1);
    let cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    cb.record_failure_at_ns(512);
    cb.record_failure_at_ns(0);
    assert_eq!(cb.snapshot_at_ns(512).get_window_failures(), 1);
    cb.record_success_at_ns(512);
    cb.record_success_at_ns(0);
    assert_eq!(cb.snapshot_at_ns(512).get_window_successes(), 1);
    let gen_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    gen_cb.record_failure_at_ns(0);
    for cycle in 0..171u64 {
        let base: u64 = cycle * 100;
        gen_cb.force_open_at_ns(base);
        let probe: CircuitDecision = gen_cb.try_acquire_at_ns(base + 20);
        assert!(probe.is_allowed());
        gen_cb.record_success_for_at_ns(probe, base + 30);
    }
    assert_eq!(gen_cb.state(), CircuitState::Closed);
    gen_cb.record_failure_at_ns(0);
    assert_eq!(gen_cb.snapshot_at_ns(0).get_window_failures(), 0);
    let mt_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    mt_cb.record_failure_at_ns(16);
    mt_cb.record_failure_at_ns(32);
    let peer_cb: Arc<CircuitBreaker> = Arc::clone(&mt_cb);
    let peer: JoinHandle<()> = thread::spawn(move || {
        peer_cb.record_failure_at_ns(16);
        peer_cb.record_failure_at_ns(32);
        peer_cb.record_success_at_ns(16);
    });
    peer.join().unwrap();
    let mt_snap: CircuitSnapshot = mt_cb.snapshot_at_ns(32);
    assert_eq!(mt_snap.get_window_failures(), 4);
    assert_eq!(mt_snap.get_window_successes(), 1);
    mt_cb.reset();
    let cleared: CircuitSnapshot = mt_cb.snapshot_at_ns(32);
    assert_eq!(cleared.get_window_failures(), 0);
    assert_eq!(cleared.get_window_successes(), 0);
    let batch_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    batch_cb.record_success_at_ns(16);
    batch_cb.record_failure_at_ns(16);
    batch_cb.record_success_batch_at_ns(10, 16);
    batch_cb.record_failure_batch_at_ns(5, 16);
    batch_cb.record_success_batch_at_ns(3, 512);
    batch_cb.record_failure_batch_at_ns(2, 512);
    let b_peer: Arc<CircuitBreaker> = Arc::clone(&batch_cb);
    let bh: JoinHandle<()> = thread::spawn(move || {
        b_peer.record_success_batch_at_ns(4, 512);
        b_peer.record_failure_batch_at_ns(3, 512);
    });
    bh.join().unwrap();
    let b_snap: CircuitSnapshot = batch_cb.snapshot_at_ns(512);
    assert_eq!(b_snap.get_window_successes(), 7);
    assert_eq!(b_snap.get_window_failures(), 5);
    let fail_first_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    fail_first_cb.record_failure_at_ns(16);
    fail_first_cb.record_success_batch_at_ns(4, 16);
    assert_eq!(fail_first_cb.snapshot_at_ns(16).get_window_successes(), 4);
    let ok_first_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    ok_first_cb.record_success_at_ns(16);
    ok_first_cb.record_failure_batch_at_ns(3, 16);
    assert_eq!(ok_first_cb.snapshot_at_ns(16).get_window_failures(), 3);
    let ok_ep0_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    ok_ep0_cb.record_success_at_ns(0);
    ok_ep0_cb.record_failure_at_ns(0);
    ok_ep0_cb.record_failure_batch_at_ns(2, 0);
    assert_eq!(ok_ep0_cb.snapshot_at_ns(0).get_window_failures(), 3);
    let rate_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(Some(5_000))
        .with_minimum_calls(10)
        .with_window_ns(16_000)
        .with_cooldown_ns(1_000);
    let owner_rate_cb: CircuitBreaker = CircuitBreaker::new(rate_cfg).unwrap();
    owner_rate_cb.record_success_at_ns(1);
    owner_rate_cb.record_failure_at_ns(2);
    owner_rate_cb.record_failure_at_ns(3);
    assert_eq!(owner_rate_cb.state(), CircuitState::Closed);
    let shared_rate_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(rate_cfg).unwrap());
    shared_rate_cb.record_failure_at_ns(1);
    let sr_peer: Arc<CircuitBreaker> = Arc::clone(&shared_rate_cb);
    let srh: JoinHandle<()> = thread::spawn(move || {
        sr_peer.record_success_at_ns(2);
    });
    srh.join().unwrap();
    shared_rate_cb.record_failure_at_ns(3);
    assert_eq!(shared_rate_cb.state(), CircuitState::Closed);
    let consec_cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(Some(10))
        .with_failure_rate_bps(None)
        .with_failure_threshold(None)
        .with_minimum_calls(1)
        .with_window_ns(1_600)
        .with_cooldown_ns(500);
    let consec_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(consec_cfg).unwrap());
    consec_cb.record_failure_at_ns(0);
    let c_peer: Arc<CircuitBreaker> = Arc::clone(&consec_cb);
    let ch: JoinHandle<()> = thread::spawn(move || {
        c_peer.record_failure_at_ns(4);
    });
    ch.join().unwrap();
    assert_eq!(consec_cb.snapshot_at_ns(8).get_consecutive_failures(), 2);
    consec_cb.record_failure_at_ns(8);
    assert_eq!(consec_cb.snapshot_at_ns(8).get_consecutive_failures(), 3);
    consec_cb.record_success_at_ns(12);
    assert_eq!(consec_cb.snapshot_at_ns(12).get_consecutive_failures(), 0);
    consec_cb.record_failure_at_ns(16);
    assert_eq!(consec_cb.snapshot_at_ns(16).get_consecutive_failures(), 1);
    consec_cb.record_success_at_ns(20);
    consec_cb.record_failure_at_ns(3_200);
    assert_eq!(
        consec_cb.snapshot_at_ns(3_200).get_consecutive_failures(),
        1
    );
    let cross_reset_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(consec_cfg).unwrap());
    cross_reset_cb.record_success_at_ns(0);
    cross_reset_cb.record_failure_at_ns(4);
    assert_eq!(
        cross_reset_cb.snapshot_at_ns(4).get_consecutive_failures(),
        1
    );
    let cr_peer: Arc<CircuitBreaker> = Arc::clone(&cross_reset_cb);
    thread::spawn(move || {
        cr_peer.record_success_at_ns(8);
    })
    .join()
    .unwrap();
    assert_eq!(
        cross_reset_cb.snapshot_at_ns(8).get_consecutive_failures(),
        0
    );
    cross_reset_cb.record_failure_at_ns(12);
    assert_eq!(
        cross_reset_cb.snapshot_at_ns(12).get_consecutive_failures(),
        1
    );
    let fresh_batch_fail_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    fresh_batch_fail_cb.record_failure_batch_at_ns(3, 0);
    fresh_batch_fail_cb.record_failure_batch_at_ns(4, 0);
    assert_eq!(
        fresh_batch_fail_cb.snapshot_at_ns(0).get_window_failures(),
        7
    );
    let trip_batch_cb: CircuitBreaker = CircuitBreaker::new(consec_cfg).unwrap();
    trip_batch_cb.record_failure_batch_at_ns(3, 0);
    assert_eq!(trip_batch_cb.state(), CircuitState::Closed);
    trip_batch_cb.record_failure_batch_at_ns(10, 0);
    assert_eq!(trip_batch_cb.state(), CircuitState::Open);
    fresh_batch_fail_cb.record_failure_batch_at_ns(2, 512);
    fresh_batch_fail_cb.record_failure_batch_at_ns(1, 0);
    assert_eq!(
        fresh_batch_fail_cb
            .snapshot_at_ns(512)
            .get_window_failures(),
        2
    );
    let fresh_batch_ok_cb: CircuitBreaker = CircuitBreaker::new(cfg).unwrap();
    fresh_batch_ok_cb.record_success_batch_at_ns(5, 0);
    fresh_batch_ok_cb.record_success_batch_at_ns(6, 0);
    fresh_batch_ok_cb.record_success_batch_at_ns(4, 512);
    fresh_batch_ok_cb.record_success_batch_at_ns(2, 0);
    assert_eq!(
        fresh_batch_ok_cb.snapshot_at_ns(512).get_window_successes(),
        4
    );
    let shared_batch_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(consec_cfg).unwrap());
    shared_batch_cb.record_failure_batch_at_ns(2, 0);
    let sb_peer: Arc<CircuitBreaker> = Arc::clone(&shared_batch_cb);
    thread::spawn(move || {
        sb_peer.record_failure_batch_at_ns(3, 0);
        sb_peer.record_success_batch_at_ns(2, 16);
        sb_peer.record_success_batch_at_ns(2, 16);
    })
    .join()
    .unwrap();
    shared_batch_cb.record_failure_batch_at_ns(1, 0);
    shared_batch_cb.record_failure_batch_at_ns(2, 16);
    shared_batch_cb.record_failure_batch_at_ns(1, 16);
    assert_eq!(
        shared_batch_cb
            .snapshot_at_ns(16)
            .get_consecutive_failures(),
        4
    );
    let shared_ep0_cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    shared_ep0_cb.record_failure_batch_at_ns(1, 0);
    let se_peer: Arc<CircuitBreaker> = Arc::clone(&shared_ep0_cb);
    thread::spawn(move || {
        se_peer.record_failure_batch_at_ns(2, 0);
    })
    .join()
    .unwrap();
    shared_ep0_cb.record_failure_batch_at_ns(3, 1024);
    shared_ep0_cb.record_failure_batch_at_ns(4, 1024);
    assert_eq!(shared_ep0_cb.snapshot_at_ns(1024).get_window_failures(), 7);
    let ep0_shared_first: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    ep0_shared_first.record_failure_batch_at_ns(2, 0);
    let esf_peer: Arc<CircuitBreaker> = Arc::clone(&ep0_shared_first);
    thread::spawn(move || {
        esf_peer.record_failure_batch_at_ns(1, 0);
    })
    .join()
    .unwrap();
    ep0_shared_first.record_failure_batch_at_ns(3, 0);
    assert_eq!(ep0_shared_first.snapshot_at_ns(0).get_window_failures(), 6);
}

#[test]
fn test_wave28_shared_stripe_even_prev_start_coverage() {
    let cfg: CircuitBreakerConfig = CircuitBreakerConfig::new()
        .with_consecutive_failure_threshold(None)
        .with_failure_rate_bps(None)
        .with_failure_threshold(Some(1_000_000))
        .with_minimum_calls(1_000_000)
        .with_window_ns(256)
        .with_cooldown_ns(10);
    let cb: Arc<CircuitBreaker> = Arc::new(CircuitBreaker::new(cfg).unwrap());
    cb.record_success_at_ns(0);
    let peer: Arc<CircuitBreaker> = Arc::clone(&cb);
    thread::spawn(move || {
        for ep in 0..=18u64 {
            peer.record_success_at_ns(ep * 16);
            peer.record_failure_at_ns(ep * 16);
        }
    })
    .join()
    .unwrap();
    let snap18: CircuitSnapshot = cb.snapshot_at_ns(18 * 16);
    assert_eq!(snap18.get_window_successes(), 16);
    assert_eq!(snap18.get_window_failures(), 16);
    let peer2: Arc<CircuitBreaker> = Arc::clone(&cb);
    thread::spawn(move || {
        peer2.record_success_at_ns(19 * 16);
        peer2.record_failure_at_ns(19 * 16);
    })
    .join()
    .unwrap();
    let snap19: CircuitSnapshot = cb.snapshot_at_ns(19 * 16);
    assert_eq!(snap19.get_window_successes(), 16);
    assert_eq!(snap19.get_window_failures(), 16);
}
