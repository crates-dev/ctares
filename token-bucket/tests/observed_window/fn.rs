use super::*;

#[test]
fn stale_first_window_debit_rechecks_the_live_limit() {
    let config: FixedWindowConfig = FixedWindowConfig::from_nanos(5, 100).unwrap();
    let cell: FixedWindowCell = FixedWindowCell::new();
    let packed: &AtomicU64 = cell.get_packed();
    let observed: u64 = packed.load(Ordering::Relaxed);
    assert_eq!(
        cell.check_n_at_ns(&config, 20, 4).as_tuple(),
        (true, 1, 80, 0)
    );
    let denied: RateLimitDecision =
        FixedWindowCell::check_first_window_from_snapshot(packed, &config, 21, 2, observed);
    assert_eq!(denied.as_tuple(), (false, 1, 79, 79));
    let allowed: RateLimitDecision =
        FixedWindowCell::check_first_window_from_snapshot(packed, &config, 22, 1, observed);
    assert_eq!(allowed.as_tuple(), (true, 0, 78, 0));
    assert_eq!(cell.peek_at_ns(&config, 99).get_remaining(), 0);
    assert_eq!(
        cell.check_n_at_ns(&config, 100, 5).as_tuple(),
        (true, 0, 100, 0)
    );
}

#[test]
fn stale_direct_window_debit_preserves_the_competing_writer_after_rollover() {
    let config: FixedWindowConfig = FixedWindowConfig::from_nanos(4, 100).unwrap();
    let cell: FixedWindowCell = FixedWindowCell::new();
    assert_eq!(
        cell.check_n_at_ns(&config, 110, 1).as_tuple(),
        (true, 3, 90, 0)
    );
    let packed: &AtomicU64 = cell.get_packed();
    let observed: u64 = packed.load(Ordering::Relaxed);
    assert_eq!(
        cell.check_n_at_ns(&config, 115, 2).as_tuple(),
        (true, 1, 85, 0)
    );
    let denied: RateLimitDecision =
        FixedWindowCell::check_window_from_snapshot(packed, config, 120, 2, observed);
    assert_eq!(denied.as_tuple(), (false, 1, 80, 80));
    let allowed: RateLimitDecision =
        FixedWindowCell::check_window_from_snapshot(packed, config, 125, 1, observed);
    assert_eq!(allowed.as_tuple(), (true, 0, 75, 0));
    assert_eq!(cell.peek_at_ns(&config, 199).get_remaining(), 0);
}
