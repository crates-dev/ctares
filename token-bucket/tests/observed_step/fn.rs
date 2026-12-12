use super::*;

#[test]
fn stale_observation_rechecks_the_balance_without_overwriting_a_competing_debit() {
    let config: TokenBucketConfig = TokenBucketConfig::from_nanos(5, 1, 1).unwrap();
    let cell: TokenBucketCell = TokenBucketCell::full(&config);
    let packed: &AtomicU64 = cell.get_packed();
    let observed: u64 = packed.load(Ordering::Relaxed);
    let winner: RateLimitDecision = cell.check_n_at_ns(&config, 0, 4);
    assert_eq!(winner.as_tuple(), (true, 1, 4, 0));
    let denied: RateLimitDecision =
        TokenBucketCell::check_unit_step_from_snapshot(packed, &config, 0, 2, observed);
    assert_eq!(denied.as_tuple(), (false, 1, 4, 1));
    assert_eq!(cell.peek_at_ns(&config, 0).get_remaining(), 1);
    let allowed: RateLimitDecision =
        TokenBucketCell::check_unit_step_from_snapshot(packed, &config, 0, 1, observed);
    assert_eq!(allowed.as_tuple(), (true, 0, 5, 0));
    assert_eq!(cell.peek_at_ns(&config, 0).get_remaining(), 0);
    assert_eq!(
        cell.check_n_at_ns(&config, 1, 1).as_tuple(),
        (true, 0, 5, 0)
    );
}
