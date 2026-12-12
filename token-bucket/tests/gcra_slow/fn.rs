use super::*;

#[test]
fn stale_arrival_rechecks_debt_before_granting_a_burst() {
    let config: GcraConfig = GcraConfig::from_emission_interval_ns(100, 5).unwrap();
    let tat: AtomicU64 = AtomicU64::new(0);
    let observed: u64 = tat.load(Ordering::Relaxed);
    let first: RateLimitDecision = GcraCell::check_n_atomic(&tat, &config, 1_000, 4);
    assert_eq!(first.as_tuple(), (true, 1, 400, 0));
    let denied: RateLimitDecision =
        GcraCell::check_arrival_from_snapshot(&tat, &config, 1_000, 2, observed);
    assert_eq!(denied.as_tuple(), (false, 1, 400, 100));
    assert_eq!(tat.load(Ordering::Relaxed), 1_400);
    let allowed: RateLimitDecision =
        GcraCell::check_arrival_from_snapshot(&tat, &config, 1_000, 1, observed);
    assert_eq!(allowed.as_tuple(), (true, 0, 500, 0));
    assert_eq!(tat.load(Ordering::Relaxed), 1_500);
}

#[test]
fn slow_admission_accounts_for_existing_debt_and_exact_burst_boundary() {
    let config: GcraConfig = GcraConfig::from_emission_interval_ns(100, 5).unwrap();
    let tat: AtomicU64 = AtomicU64::new(900);
    let idle: RateLimitDecision = GcraCell::check_n_atomic_slow(&tat, config, 1_000, 2);
    assert_eq!(idle.as_tuple(), (true, 3, 200, 0));
    assert_eq!(tat.load(Ordering::Relaxed), 1_200);
    let full: RateLimitDecision = GcraCell::check_n_atomic_slow(&tat, config, 1_000, 3);
    assert_eq!(full.as_tuple(), (true, 0, 500, 0));
    assert_eq!(tat.load(Ordering::Relaxed), 1_500);
    let denied: RateLimitDecision = GcraCell::check_n_atomic_slow(&tat, config, 1_099, 1);
    assert_eq!(denied.as_tuple(), (false, 0, 401, 1));
    assert_eq!(tat.load(Ordering::Relaxed), 1_500);
    let recovered: RateLimitDecision = GcraCell::check_n_atomic_slow(&tat, config, 1_100, 1);
    assert_eq!(recovered.as_tuple(), (true, 0, 500, 0));
    assert_eq!(tat.load(Ordering::Relaxed), 1_600);
}
