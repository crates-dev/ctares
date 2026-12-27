use super::*;

#[test]
fn test_x86_clock_reanchor_calibration_paths() {
    let freq: AtomicU64 = AtomicU64::new(0);
    let mut cache: X86ClockCache = X86ClockCache {
        anchor_ticks: 0,
        resync_ticks: 0,
        anchor_ns: 0,
        ticks_to_ns_mul: 0,
        calib_origin: None,
    };
    let t0: Instant = Instant::now();
    let _: u64 = CircuitClock::reanchor_x86_clock_at(&mut cache, 10_000, t0, &freq);
    assert_eq!(freq.load(Ordering::Relaxed), 0);
    assert!(cache.get_calib_origin().is_some());
    let _: u64 = CircuitClock::reanchor_x86_clock_at(&mut cache, 10_100, t0, &freq);
    assert_eq!(freq.load(Ordering::Relaxed), 0);
    let t1: Instant = t0 + Duration::from_nanos(X86_TSC_CALIB_MIN_NS + 100_000);
    let _: u64 = CircuitClock::reanchor_x86_clock_at(&mut cache, 3_010_000, t1, &freq);
    assert!(freq.load(Ordering::Relaxed) >= 1_000);
    assert!(cache.get_resync_ticks() >= 1);
    let t2: Instant = t1 + Duration::from_nanos(500_000);
    let _: u64 = CircuitClock::reanchor_x86_clock_at(&mut cache, 4_510_000, t2, &freq);
    assert!(cache.get_ticks_to_ns_mul() > 0);
}
