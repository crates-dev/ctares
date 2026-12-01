use super::*;

#[test]
fn test_backoff_modes_and_caps() {
    let policy: RetryPolicy = RetryPolicy::new(4, 100, 500).with_jitter(JitterMode::None);
    let mut sched: RetrySchedule = policy.start_with_seed(1);
    assert_eq!(sched.next_delay(), Some(Duration::from_millis(100)));
    assert_eq!(sched.next_delay(), Some(Duration::from_millis(200)));
    assert_eq!(sched.next_delay(), Some(Duration::from_millis(400)));
    assert_eq!(sched.next_delay(), Some(Duration::from_millis(500)));
    assert_eq!(sched.next_delay(), None);
    let full: RetryPolicy = RetryPolicy::new(3, 100, 1000).with_jitter(JitterMode::Full);
    let mut full_s: RetrySchedule = full.start_with_seed(42);
    let d0: Duration = full_s.next_delay().unwrap();
    assert!(d0 <= Duration::from_millis(100));
    let eq_p: RetryPolicy = RetryPolicy::new(2, 100, 1000).with_jitter(JitterMode::Equal);
    let mut eq_s: RetrySchedule = eq_p.start_with_seed(7);
    let d1: Duration = eq_s.next_delay().unwrap();
    assert!(d1 >= Duration::from_millis(50) && d1 <= Duration::from_millis(100));
    let dec_p: RetryPolicy = RetryPolicy::new(3, 100, 800).with_jitter(JitterMode::Decorrelated);
    let mut dec_s: RetrySchedule = dec_p.start_with_seed(9);
    let d2: Duration = dec_s.next_delay().unwrap();
    assert!(d2 >= Duration::from_millis(100) && d2 <= Duration::from_millis(800));
}

#[test]
fn test_execute_sync_and_budget() {
    let policy: RetryPolicy = RetryPolicy::new(3, 0, 0).with_jitter(JitterMode::None);
    let mut calls: u32 = 0;
    let res: Result<u32, &'static str> = policy.execute_sync(
        || {
            calls += 1;
            if calls < 3 { Err("transient") } else { Ok(99) }
        },
        |e: &&'static str| *e == "transient",
    );
    assert_eq!(res, Ok(99));
    assert_eq!(calls, 3);
    let budget: RetryBudget = RetryBudget::new(20, 2);
    assert_eq!(budget.available_retries(), 2);
    assert!(budget.try_withdraw());
    assert!(budget.try_withdraw());
    assert!(!budget.try_withdraw());
    for _ in 0..5usize {
        budget.deposit();
    }
    assert!(budget.try_withdraw());
}

#[test]
fn test_parse_retry_after_seconds_and_http_date() {
    assert_eq!(
        parse_retry_after_at("120", 1_000),
        Some(Duration::from_secs(120))
    );
    assert_eq!(
        parse_retry_after_at("Sun, 06 Nov 1994 08:49:37 GMT", 784_111_700),
        Some(Duration::from_secs(77))
    );
    assert_eq!(parse_retry_after_at("not-a-date", 1_000), None);
}
