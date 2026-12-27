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
        RetryAfterHeader::parse_retry_after_at("120", 1_000),
        Some(Duration::from_secs(120))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 06 Nov 1994 08:49:37 GMT", 784_111_700),
        Some(Duration::from_secs(77))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("not-a-date", 1_000),
        None
    );
}

#[test]
fn test_policy_defaults_getters_raw_delay_and_slow_paths() {
    let def: RetryPolicy = RetryPolicy::default();
    assert_eq!(def.get_max_retries(), DEFAULT_MAX_RETRIES);
    assert_eq!(def.get_initial_delay_ms(), DEFAULT_INITIAL_DELAY_MS);
    assert_eq!(def.get_max_delay_ms(), DEFAULT_MAX_DELAY_MS);
    let clamped: RetryPolicy = RetryPolicy::new(4, 100, 1_000).with_multiplier_tenths(5);
    assert_eq!(clamped.raw_delay_ms(0), 100);
    assert_eq!(clamped.raw_delay_ms(5), 100);
    assert_eq!(def.raw_delay_ms(0), 100);
    assert_eq!(def.raw_delay_ms(2), 400);
    let custom: RetryPolicy = RetryPolicy::new(10, 100, 250).with_multiplier_tenths(15);
    assert_eq!(custom.raw_delay_ms(0), 100);
    assert_eq!(custom.raw_delay_ms(1), 150);
    assert_eq!(custom.raw_delay_ms(5), 250);
    let full_long: RetryPolicy = RetryPolicy::new(33, 1, 10).with_jitter(JitterMode::Full);
    let mut full_long_s: RetrySchedule = full_long.start_with_seed(1);
    for _ in 0..33u32 {
        assert!(full_long_s.next_delay().is_some());
    }
    assert_eq!(full_long_s.attempts_used(), 33);
    assert!(full_long_s.next_delay().is_none());
    let full_slow_long: RetryPolicy = RetryPolicy::new(33, 1, 10)
        .with_jitter(JitterMode::Full)
        .with_total_timeout_ms(1_000_000);
    let mut full_slow_s: RetrySchedule = full_slow_long.start_with_seed(2);
    for _ in 0..33u32 {
        assert!(full_slow_s.next_delay().is_some());
    }
    let full_custom: RetryPolicy = RetryPolicy::new(2, 10, 100)
        .with_jitter(JitterMode::Full)
        .with_multiplier_tenths(15);
    let mut full_custom_s: RetrySchedule = full_custom.start_with_seed(3);
    assert!(full_custom_s.next_delay().is_some());
    let none_long: RetryPolicy = RetryPolicy::new(33, 1, 10).with_jitter(JitterMode::None);
    let mut none_long_s: RetrySchedule = none_long.start_with_seed(4);
    for _ in 0..33u32 {
        assert!(none_long_s.next_delay().is_some());
    }
    let none_custom: RetryPolicy = RetryPolicy::new(2, 10, 100)
        .with_jitter(JitterMode::None)
        .with_multiplier_tenths(15);
    let mut none_custom_s: RetrySchedule = none_custom.start_with_seed(5);
    assert_eq!(none_custom_s.next_delay(), Some(Duration::from_millis(10)));
    assert_eq!(none_custom_s.next_delay(), Some(Duration::from_millis(15)));
    let eq_long: RetryPolicy = RetryPolicy::new(33, 2, 10).with_jitter(JitterMode::Equal);
    let mut eq_long_s: RetrySchedule = eq_long.start_with_seed(6);
    for _ in 0..33u32 {
        assert!(eq_long_s.next_delay().is_some());
    }
    let eq_custom: RetryPolicy = RetryPolicy::new(2, 10, 100)
        .with_jitter(JitterMode::Equal)
        .with_multiplier_tenths(15);
    let mut eq_custom_s: RetrySchedule = eq_custom.start_with_seed(7);
    assert!(eq_custom_s.next_delay().is_some());
    let timeout_hit: RetryPolicy = RetryPolicy::new(3, 500, 1_000)
        .with_jitter(JitterMode::None)
        .with_total_timeout_ms(100);
    let mut timeout_s: RetrySchedule = timeout_hit.start_with_seed(8);
    assert_eq!(timeout_s.next_delay(), None);
    let huge_ms: u64 = (u32::MAX as u64) + 100;
    let huge_policy: RetryPolicy =
        RetryPolicy::new(2, huge_ms, huge_ms).with_jitter(JitterMode::Full);
    let mut huge_s: RetrySchedule = huge_policy.start_with_seed(9);
    assert!(huge_s.next_delay().is_some());
    let huge_none: RetryPolicy =
        RetryPolicy::new(1, huge_ms, huge_ms).with_jitter(JitterMode::None);
    let mut huge_none_s: RetrySchedule = huge_none.start_with_seed(10);
    assert_eq!(
        huge_none_s.next_delay(),
        Some(Duration::from_millis(huge_ms))
    );
    let max_policy: RetryPolicy =
        RetryPolicy::new(1, u64::MAX, u64::MAX).with_jitter(JitterMode::Full);
    let mut max_s: RetrySchedule = max_policy.start_with_seed(11);
    assert!(max_s.next_delay().is_some());
    let hint_policy: RetryPolicy = RetryPolicy::new(2, 10, 500)
        .with_jitter(JitterMode::None)
        .with_total_timeout_ms(200);
    let mut hint_s: RetrySchedule = hint_policy.start_with_seed(12);
    assert_eq!(
        hint_s.next_delay_with_hint(Some(Duration::from_millis(50))),
        Some(Duration::from_millis(50))
    );
    assert_eq!(
        hint_s.next_delay_with_hint(Some(Duration::from_millis(400))),
        None
    );
    assert_eq!(hint_s.next_delay_with_hint(None), None);
    let hint_no_deadline: RetryPolicy = RetryPolicy::new(2, 10, 500).with_jitter(JitterMode::None);
    let mut hint_nd_s: RetrySchedule = hint_no_deadline.start_with_seed(13);
    assert_eq!(
        hint_nd_s.next_delay_with_hint(None),
        Some(Duration::from_millis(10))
    );
    let non_retry: Result<u32, &'static str> =
        RetryPolicy::new(3, 1, 10).execute_sync(|| Err("fatal"), |e: &&'static str| *e == "temp");
    assert_eq!(non_retry, Err("fatal"));
    let exhausted: Result<u32, &'static str> = RetryPolicy::new(1, 1, 1)
        .with_jitter(JitterMode::None)
        .execute_sync(|| Err("temp"), |e: &&'static str| *e == "temp");
    assert_eq!(exhausted, Err("temp"));
}

#[test]
fn test_retry_budget_full_deposit_and_concurrent_contention() {
    let full_budget: RetryBudget = RetryBudget::new(20, 4);
    full_budget.deposit();
    assert_eq!(full_budget.available_retries(), 4);
    let budget: Arc<RetryBudget> = Arc::new(RetryBudget::new(100, 100_000));
    for _ in 0..50_000usize {
        assert!(budget.try_withdraw());
    }
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for _ in 0..8usize {
        let budget_ref: Arc<RetryBudget> = Arc::clone(&budget);
        let bar_ref: Arc<Barrier> = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            bar_ref.wait();
            for _ in 0..10_000usize {
                budget_ref.deposit();
                let _: bool = budget_ref.try_withdraw();
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    assert!(budget.available_retries() <= 100_000);
}

#[test]
fn test_parse_retry_after_edge_cases_and_slow_dates() {
    assert_eq!(RetryAfterHeader::parse_retry_after_at("", 1_000), None);
    assert_eq!(RetryAfterHeader::parse_retry_after_at("   ", 1_000), None);
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at(" 120", 1_000),
        Some(Duration::from_secs(120))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("120 ", 1_000),
        Some(Duration::from_secs(120))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("\u{00a0}120", 1_000),
        Some(Duration::from_secs(120))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("120\u{00a0}", 1_000),
        Some(Duration::from_secs(120))
    );
    assert_eq!(RetryAfterHeader::parse_retry_after_at("12a", 1_000), None);
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("18446744073709551615", 1_000),
        Some(Duration::from_secs(u64::MAX))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("1000000000000000000a", 1_000),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("99999999999999999999", 1_000),
        None
    );
    assert_eq!(RetryAfterHeader::parse_retry_after(""), None);
    assert_eq!(
        RetryAfterHeader::parse_retry_after("42"),
        Some(Duration::from_secs(42))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after("Sun, 06 Nov 1994 08:49:37 GMT"),
        Some(Duration::from_secs(0))
    );
    assert!(RetryAfterHeader::parse_retry_after("Thu, 01 Jan 2099 00:00:00 GMT").is_some());
    assert_eq!(RetryAfterHeader::parse_retry_after("invalid"), None);
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun; 06 Nov 1994 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at(",un, 06 Nov 1994 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("S,n, 06 Nov 1994 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Su,, 06 Nov 1994 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 06 Foo 1994 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 0a Nov 1994 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 32 Nov 1994 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 06 Nov 1969 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 06 Nov 1994 24:00:00 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 06 Nov 1994 08:60:00 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 06 Nov 1994 08:49:61 GMT", 0),
        None
    );
    let months: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    for month in months {
        let date: String = format!("Sun, 6 {month} 2026 8:49:37 GMT");
        assert!(RetryAfterHeader::parse_retry_after_at(&date, 0).is_some());
    }
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Foo 2026 8:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 2026 :49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 20260 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6a Jan 2026 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 2026 08:49:37 GMT extra", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 2026 08:49:37 UTC", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 2026 08:49:37:00 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 0 Jan 2026 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 1969 08:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 2026 24:49:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 2026 08:60:37 GMT", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("Sun, 6 Jan 2026 08:49:61 GMT", 0),
        None
    );
}

#[test]
fn test_general_multipliers_overflow_and_execute_sync_all_branches() {
    let flat: RetryPolicy = RetryPolicy::new(3, 50, 500)
        .with_jitter(JitterMode::None)
        .with_multiplier_tenths(10);
    let mut flat_s: RetrySchedule = flat.start_with_seed(1);
    assert_eq!(flat_s.next_delay(), Some(Duration::from_millis(50)));
    assert_eq!(flat_s.next_delay(), Some(Duration::from_millis(50)));
    let mult13: RetryPolicy = RetryPolicy::new(4, 100, 180)
        .with_jitter(JitterMode::None)
        .with_multiplier_tenths(13);
    assert_eq!(mult13.raw_delay_ms(0), 100);
    assert_eq!(mult13.raw_delay_ms(1), 130);
    assert_eq!(mult13.raw_delay_ms(2), 169);
    assert_eq!(mult13.raw_delay_ms(3), 180);
    let mut mult13_s: RetrySchedule = mult13.start_with_seed(2);
    assert_eq!(mult13_s.next_delay(), Some(Duration::from_millis(100)));
    assert_eq!(mult13_s.next_delay(), Some(Duration::from_millis(130)));
    assert_eq!(mult13_s.next_delay(), Some(Duration::from_millis(169)));
    assert_eq!(mult13_s.next_delay(), Some(Duration::from_millis(180)));
    let mult15_cap: RetryPolicy = RetryPolicy::new(6, 100, 180)
        .with_jitter(JitterMode::None)
        .with_multiplier_tenths(15);
    assert_eq!(mult15_cap.raw_delay_ms(3), 180);
    let huge_mult: RetryPolicy = RetryPolicy::new(3, u64::MAX / 2, u64::MAX)
        .with_jitter(JitterMode::None)
        .with_multiplier_tenths(25);
    assert_eq!(huge_mult.raw_delay_ms(1), u64::MAX);
    let mut huge_mult_s: RetrySchedule = huge_mult.start_with_seed(3);
    assert_eq!(
        huge_mult_s.next_delay(),
        Some(Duration::from_millis(u64::MAX / 2))
    );
    assert_eq!(
        huge_mult_s.next_delay(),
        Some(Duration::from_millis(u64::MAX))
    );
    let huge_dec: RetryPolicy =
        RetryPolicy::new(2, 100, u64::MAX).with_jitter(JitterMode::Decorrelated);
    let mut huge_dec_s: RetrySchedule = huge_dec.start_with_seed(4);
    let d_huge: Duration = huge_dec_s.next_delay().unwrap();
    assert!(d_huge >= Duration::from_millis(100));
    fn run_case(policy: RetryPolicy, outcomes: &[Result<u32, u8>]) -> Result<u32, u8> {
        let mut idx: usize = 0;
        policy.execute_sync(
            || {
                let res: Result<u32, u8> = outcomes[idx];
                idx += 1;
                res
            },
            |code: &u8| *code == 1,
        )
    }
    let zero_p: RetryPolicy = RetryPolicy::new(2, 0, 0).with_jitter(JitterMode::None);
    assert_eq!(run_case(zero_p, &[Err(1), Ok(7)]), Ok(7));
    assert_eq!(run_case(zero_p, &[Err(2)]), Err(2));
    let one_ms_p: RetryPolicy = RetryPolicy::new(1, 1, 1).with_jitter(JitterMode::None);
    assert_eq!(run_case(one_ms_p, &[Err(1), Err(1)]), Err(1));
}

#[test]
fn test_retry_schedule_remaining_reset_and_iterator() {
    let policy: RetryPolicy = RetryPolicy::new(3, 10, 100)
        .with_jitter(JitterMode::None)
        .with_total_timeout_ms(5_000);
    let mut sched: RetrySchedule = policy.start_with_seed(1);
    assert_eq!(sched.remaining_attempts(), 3);
    assert_eq!(sched.next(), Some(Duration::from_millis(10)));
    assert_eq!(sched.remaining_attempts(), 2);
    assert_eq!(sched.next(), Some(Duration::from_millis(20)));
    assert_eq!(sched.remaining_attempts(), 1);
    sched.reset();
    assert_eq!(sched.attempts_used(), 0);
    assert_eq!(sched.remaining_attempts(), 3);
    let collected: Vec<Duration> = sched.collect();
    assert_eq!(
        collected,
        vec![
            Duration::from_millis(10),
            Duration::from_millis(20),
            Duration::from_millis(40),
        ]
    );
    let unbounded: RetryPolicy = RetryPolicy::new(1, 5, 50).with_jitter(JitterMode::None);
    let mut sched_u: RetrySchedule = unbounded.start_with_seed(2);
    let _: Option<Duration> = sched_u.next();
    sched_u.reset();
    assert_eq!(sched_u.remaining_attempts(), 1);
}

#[test]
fn test_delay_batch_into_all_modes_and_benchmark() {
    let mut out: Vec<u64> = Vec::new();
    let none_p: RetryPolicy = RetryPolicy::new(5, 100, 1_000).with_jitter(JitterMode::None);
    none_p.delay_batch_into(2, 7, 0, &mut out);
    assert!(out.is_empty());
    none_p.delay_batch_into(2, 7, 5, &mut out);
    assert_eq!(out, vec![400, 400, 400, 400, 400]);
    let full_p: RetryPolicy = RetryPolicy::new(5, 100, 1_000).with_jitter(JitterMode::Full);
    for n in [1usize, 3, 4, 7, 8, 13, 64] {
        full_p.delay_batch_into(2, 42, n, &mut out);
        assert_eq!(out.len(), n);
        for &ms in &out {
            assert!(ms <= 400);
        }
    }
    let full_huge_ms: u64 = u64::from(u32::MAX) + 100;
    let full_huge: RetryPolicy =
        RetryPolicy::new(2, full_huge_ms, full_huge_ms).with_jitter(JitterMode::Full);
    for n in [3usize, 5] {
        full_huge.delay_batch_into(0, 77, n, &mut out);
        assert_eq!(out.len(), n);
        for &ms in &out {
            assert!(ms <= full_huge_ms);
        }
    }
    let full_max: RetryPolicy =
        RetryPolicy::new(2, u64::MAX, u64::MAX).with_jitter(JitterMode::Full);
    full_max.delay_batch_into(0, 99, 5, &mut out);
    assert_eq!(out.len(), 5);
    let eq_p: RetryPolicy = RetryPolicy::new(5, 100, 1_000).with_jitter(JitterMode::Equal);
    for n in [1usize, 5, 13, 16] {
        eq_p.delay_batch_into(2, 13, n, &mut out);
        assert_eq!(out.len(), n);
        for &ms in &out {
            assert!((200..=400).contains(&ms));
        }
    }
    let eq_huge_ms: u64 = u64::from(u32::MAX) * 3;
    let eq_huge: RetryPolicy =
        RetryPolicy::new(2, eq_huge_ms, eq_huge_ms).with_jitter(JitterMode::Equal);
    let eq_half: u64 = eq_huge_ms >> 1;
    for n in [3usize, 5] {
        eq_huge.delay_batch_into(0, 29, n, &mut out);
        assert_eq!(out.len(), n);
        for &ms in &out {
            assert!((eq_half..=eq_huge_ms).contains(&ms));
        }
    }
    let dec_p: RetryPolicy = RetryPolicy::new(5, 100, 800).with_jitter(JitterMode::Decorrelated);
    for n in [1usize, 4, 6, 8] {
        dec_p.delay_batch_into(0, 17, n, &mut out);
        assert_eq!(out.len(), n);
        for &ms in &out {
            assert!((100..=800).contains(&ms));
        }
    }
    let dec_huge_ms: u64 = u64::from(u32::MAX);
    let dec_huge: RetryPolicy =
        RetryPolicy::new(5, 100, dec_huge_ms).with_jitter(JitterMode::Decorrelated);
    dec_huge.delay_batch_into(0, 19, 5, &mut out);
    assert_eq!(out.len(), 5);
    for &ms in &out {
        assert!((100..=dec_huge_ms).contains(&ms));
    }
    let mut sched_a: RetrySchedule = full_p.start_with_seed(55);
    let sched_b: RetrySchedule = full_p.start_with_seed(55);
    let mut dur_out: Vec<Duration> = Vec::new();
    sched_a.delay_batch_into(0, &mut dur_out);
    assert!(dur_out.is_empty());
    sched_a.delay_batch_into(10, &mut dur_out);
    let expected: Vec<Duration> = sched_b.collect();
    assert_eq!(dur_out, expected);
    sched_a.delay_batch_into(4, &mut dur_out);
    assert!(dur_out.is_empty());
    let full_long: RetryPolicy = RetryPolicy::new(12, 100, 400).with_jitter(JitterMode::Full);
    let mut sched_long_a: RetrySchedule = full_long.start_with_seed(88);
    let sched_long_b: RetrySchedule = full_long.start_with_seed(88);
    sched_long_a.delay_batch_into(12, &mut dur_out);
    let expected_long: Vec<Duration> = sched_long_b.collect();
    assert_eq!(dur_out, expected_long);
    let full_max_sched_p: RetryPolicy =
        RetryPolicy::new(6, u64::MAX, u64::MAX).with_jitter(JitterMode::Full);
    let mut sched_max_a: RetrySchedule = full_max_sched_p.start_with_seed(91);
    let sched_max_b: RetrySchedule = full_max_sched_p.start_with_seed(91);
    sched_max_a.delay_batch_into(6, &mut dur_out);
    let expected_max: Vec<Duration> = sched_max_b.collect();
    assert_eq!(dur_out, expected_max);
    let mut sched_eq_a: RetrySchedule = eq_p.start_with_seed(73);
    let sched_eq_b: RetrySchedule = eq_p.start_with_seed(73);
    sched_eq_a.delay_batch_into(5, &mut dur_out);
    let expected_eq: Vec<Duration> = sched_eq_b.collect();
    assert_eq!(dur_out, expected_eq);
    let mut sched_full_short_a: RetrySchedule = full_p.start_with_seed(77);
    let sched_full_short_b: RetrySchedule = full_p.start_with_seed(77);
    sched_full_short_a.delay_batch_into(2, &mut dur_out);
    let expected_short: Vec<Duration> = sched_full_short_b.take(2).collect();
    assert_eq!(dur_out, expected_short);
    let timeout_p: RetryPolicy = RetryPolicy::new(4, 500, 1_000)
        .with_jitter(JitterMode::None)
        .with_total_timeout_ms(100);
    let mut timeout_s: RetrySchedule = timeout_p.start_with_seed(1);
    timeout_s.delay_batch_into(4, &mut dur_out);
    assert!(dur_out.is_empty());
    let timeout_ok_p: RetryPolicy = RetryPolicy::new(2, 10, 100)
        .with_jitter(JitterMode::None)
        .with_total_timeout_ms(60_000);
    let mut timeout_ok_s: RetrySchedule = timeout_ok_p.start_with_seed(1);
    timeout_ok_s.delay_batch_into(2, &mut dur_out);
    assert_eq!(dur_out.len(), 2);
    let slow_grow_p: RetryPolicy = RetryPolicy::new(40, 10, u64::MAX / 2)
        .with_multiplier_tenths(11)
        .with_jitter(JitterMode::Full);
    let mut slow_grow_s: RetrySchedule = slow_grow_p.start_with_seed(77);
    slow_grow_s.delay_batch_into(36, &mut dur_out);
    assert_eq!(dur_out.len(), 36);
    let mut slow_short_s: RetrySchedule = slow_grow_p.start_with_seed(78);
    slow_short_s.delay_batch_into(3, &mut dur_out);
    assert_eq!(dur_out.len(), 3);
    let double_long_p: RetryPolicy =
        RetryPolicy::new(40, 1, u64::MAX - 1).with_jitter(JitterMode::Full);
    let mut double_long_s: RetrySchedule = double_long_p.start_with_seed(79);
    double_long_s.delay_batch_into(36, &mut dur_out);
    assert_eq!(dur_out.len(), 36);
    let double_i32_p: RetryPolicy =
        RetryPolicy::new(40, 1, 1_000_000_000).with_jitter(JitterMode::Full);
    let mut double_i32_s: RetrySchedule = double_i32_p.start_with_seed(80);
    double_i32_s.delay_batch_into(36, &mut dur_out);
    assert_eq!(dur_out.len(), 36);
    let mut double_i32_ref: RetrySchedule = double_i32_p.start_with_seed(80);
    let expected_i32: Vec<Duration> = (0..36usize)
        .filter_map(|_: usize| double_i32_ref.next())
        .collect();
    assert_eq!(dur_out, expected_i32);
    let mut double_i32_short_s: RetrySchedule = double_i32_p.start_with_seed(81);
    double_i32_short_s.delay_batch_into(3, &mut dur_out);
    assert_eq!(dur_out.len(), 3);
    let dec_zero_p: RetryPolicy = RetryPolicy::new(8, 0, 500).with_jitter(JitterMode::Decorrelated);
    dec_zero_p.delay_batch_into(0, 81, 9, &mut out);
    assert_eq!(out.len(), 9);
    for &ms in &out {
        assert!(ms <= 500);
    }
    let rounds: usize = 50_000;
    let batch_len: usize = 64;
    let mut acc: u64 = 0;
    let start_full: Instant = Instant::now();
    for r in 0..rounds {
        full_p.delay_batch_into(2, black_box(r as u64), batch_len, &mut out);
        acc = acc.wrapping_add(out[batch_len - 1]);
    }
    let full_ns: f64 = start_full.elapsed().as_nanos() as f64 / (rounds * batch_len) as f64;
    let start_eq: Instant = Instant::now();
    for r in 0..rounds {
        eq_p.delay_batch_into(2, black_box(r as u64), batch_len, &mut out);
        acc = acc.wrapping_add(out[batch_len - 1]);
    }
    let eq_ns: f64 = start_eq.elapsed().as_nanos() as f64 / (rounds * batch_len) as f64;
    let start_dec: Instant = Instant::now();
    for r in 0..rounds {
        dec_p.delay_batch_into(2, black_box(r as u64), batch_len, &mut out);
        acc = acc.wrapping_add(out[batch_len - 1]);
    }
    let dec_ns: f64 = start_dec.elapsed().as_nanos() as f64 / (rounds * batch_len) as f64;
    let sched_p: RetryPolicy = RetryPolicy::new(64, 100, 30_000).with_jitter(JitterMode::Full);
    let mut sched_dur: Vec<Duration> = Vec::with_capacity(64);
    let start_sched: Instant = Instant::now();
    for r in 0..rounds {
        let mut s: RetrySchedule = sched_p.start_with_seed(black_box(r as u64));
        s.delay_batch_into(64, &mut sched_dur);
        acc = acc.wrapping_add(sched_dur[63].as_millis() as u64);
    }
    let sched_ns: f64 = start_sched.elapsed().as_nanos() as f64 / (rounds * batch_len) as f64;
    black_box(acc);
    println!(
        "[bench jitter-backoff] delay_batch_full={full_ns:.3}ns/op delay_batch_equal={eq_ns:.3}ns/op delay_batch_decorr={dec_ns:.3}ns/op sched_delay_batch={sched_ns:.3}ns/op"
    );
}

#[test]
fn test_schedule_delay_batch_modes_parity_and_swar_header_parsing() {
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("12345", 0),
        Some(Duration::from_secs(12_345))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("123456789", 0),
        Some(Duration::from_secs(123_456_789))
    );
    assert_eq!(RetryAfterHeader::parse_retry_after_at("12a45", 0), None);
    let mut dur_out: Vec<Duration> = Vec::new();
    let none_cap_p: RetryPolicy = RetryPolicy::new(40, 100, 800).with_jitter(JitterMode::None);
    for count in [3usize, 11, 36] {
        let mut s_batch: RetrySchedule = none_cap_p.start_with_seed(11);
        let s_ref: RetrySchedule = none_cap_p.start_with_seed(11);
        s_batch.delay_batch_into(count, &mut dur_out);
        let expected: Vec<Duration> = s_ref.take(count).collect();
        assert_eq!(dur_out, expected);
    }
    let none_slow_p: RetryPolicy = RetryPolicy::new(40, 10, u64::MAX / 2)
        .with_multiplier_tenths(11)
        .with_jitter(JitterMode::None);
    let mut none_slow_batch: RetrySchedule = none_slow_p.start_with_seed(12);
    let none_slow_ref: RetrySchedule = none_slow_p.start_with_seed(12);
    none_slow_batch.delay_batch_into(36, &mut dur_out);
    let expected_none_slow: Vec<Duration> = none_slow_ref.take(36).collect();
    assert_eq!(dur_out, expected_none_slow);
    let eq_cap_p: RetryPolicy = RetryPolicy::new(40, 100, 800).with_jitter(JitterMode::Equal);
    for count in [3usize, 7, 11, 15, 36] {
        let mut s_batch: RetrySchedule = eq_cap_p.start_with_seed(21);
        let s_ref: RetrySchedule = eq_cap_p.start_with_seed(21);
        s_batch.delay_batch_into(count, &mut dur_out);
        let expected: Vec<Duration> = s_ref.take(count).collect();
        assert_eq!(dur_out, expected);
    }
    let huge_cap: u64 = u64::from(i32::MAX as u32) + 1_000;
    let eq_huge_p: RetryPolicy =
        RetryPolicy::new(40, huge_cap, huge_cap).with_jitter(JitterMode::Equal);
    for count in [3usize, 7, 11, 15] {
        let mut s_batch: RetrySchedule = eq_huge_p.start_with_seed(22);
        let s_ref: RetrySchedule = eq_huge_p.start_with_seed(22);
        s_batch.delay_batch_into(count, &mut dur_out);
        let expected: Vec<Duration> = s_ref.take(count).collect();
        assert_eq!(dur_out, expected);
    }
    let eq_slow_p: RetryPolicy = RetryPolicy::new(40, 10, u64::MAX / 2)
        .with_multiplier_tenths(11)
        .with_jitter(JitterMode::Equal);
    let mut eq_slow_batch: RetrySchedule = eq_slow_p.start_with_seed(23);
    let eq_slow_ref: RetrySchedule = eq_slow_p.start_with_seed(23);
    eq_slow_batch.delay_batch_into(36, &mut dur_out);
    let expected_eq_slow: Vec<Duration> = eq_slow_ref.take(36).collect();
    assert_eq!(dur_out, expected_eq_slow);
    let eq_max_p: RetryPolicy =
        RetryPolicy::new(10, u64::MAX, u64::MAX).with_jitter(JitterMode::Equal);
    let mut eq_max_batch: RetrySchedule = eq_max_p.start_with_seed(24);
    let eq_max_ref: RetrySchedule = eq_max_p.start_with_seed(24);
    eq_max_batch.delay_batch_into(10, &mut dur_out);
    let expected_eq_max: Vec<Duration> = eq_max_ref.take(10).collect();
    assert_eq!(dur_out, expected_eq_max);
    let dec_cap_p: RetryPolicy =
        RetryPolicy::new(20, 100, 800).with_jitter(JitterMode::Decorrelated);
    for count in [1usize, 3, 4, 7, 11] {
        let mut s_batch: RetrySchedule = dec_cap_p.start_with_seed(31);
        let s_ref: RetrySchedule = dec_cap_p.start_with_seed(31);
        s_batch.delay_batch_into(count, &mut dur_out);
        let expected: Vec<Duration> = s_ref.take(count).collect();
        assert_eq!(dur_out, expected);
    }
    let dec_huge_p: RetryPolicy =
        RetryPolicy::new(12, 100, huge_cap).with_jitter(JitterMode::Decorrelated);
    for count in [3usize, 7, 11] {
        let mut s_batch: RetrySchedule = dec_huge_p.start_with_seed(32);
        let s_ref: RetrySchedule = dec_huge_p.start_with_seed(32);
        s_batch.delay_batch_into(count, &mut dur_out);
        let expected: Vec<Duration> = s_ref.take(count).collect();
        assert_eq!(dur_out, expected);
    }
    let dec_max_p: RetryPolicy =
        RetryPolicy::new(8, 100, u64::MAX).with_jitter(JitterMode::Decorrelated);
    let mut dec_max_batch: RetrySchedule = dec_max_p.start_with_seed(33);
    let dec_max_ref: RetrySchedule = dec_max_p.start_with_seed(33);
    dec_max_batch.delay_batch_into(8, &mut dur_out);
    let expected_dec_max: Vec<Duration> = dec_max_ref.take(8).collect();
    assert_eq!(dur_out, expected_dec_max);
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("7", 0),
        Some(Duration::from_secs(7))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("42", 0),
        Some(Duration::from_secs(42))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("120", 0),
        Some(Duration::from_secs(120))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("178", 0),
        Some(Duration::from_secs(178))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("789", 0),
        Some(Duration::from_secs(789))
    );
    assert_eq!(RetryAfterHeader::parse_retry_after_at("1x", 0), None);
    assert_eq!(RetryAfterHeader::parse_retry_after_at("1x2", 0), None);
    assert_eq!(RetryAfterHeader::parse_retry_after_at("12x", 0), None);
    assert_eq!(RetryAfterHeader::parse_retry_after_at("1234x", 0), None);
    let eq_long_ramp_p: RetryPolicy =
        RetryPolicy::new(40, 1, 1_000_000_000).with_jitter(JitterMode::Equal);
    let mut eq_long_ramp_batch: RetrySchedule = eq_long_ramp_p.start_with_seed(34);
    let eq_long_ramp_ref: RetrySchedule = eq_long_ramp_p.start_with_seed(34);
    eq_long_ramp_batch.delay_batch_into(36, &mut dur_out);
    let expected_eq_long_ramp: Vec<Duration> = eq_long_ramp_ref.take(36).collect();
    assert_eq!(dur_out, expected_eq_long_ramp);
    for (input, expected_val) in [
        ("1234", 1_234u64),
        ("12345", 12_345u64),
        ("123456", 123_456u64),
        ("1234567", 1_234_567u64),
        ("12345678", 12_345_678u64),
        ("123456789", 123_456_789u64),
        ("1234567890", 1_234_567_890u64),
        ("12345678901", 12_345_678_901u64),
        ("123456789012", 123_456_789_012u64),
        ("1234567890123", 1_234_567_890_123u64),
        ("12345678901234", 12_345_678_901_234u64),
        ("123456789012345", 123_456_789_012_345u64),
        ("1234567890123456", 1_234_567_890_123_456u64),
        ("12345678901234567", 12_345_678_901_234_567u64),
        ("123456789012345678", 123_456_789_012_345_678u64),
        ("1234567890123456789", 1_234_567_890_123_456_789u64),
    ] {
        assert_eq!(
            RetryAfterHeader::parse_retry_after_at(input, 0),
            Some(Duration::from_secs(expected_val))
        );
    }
    for bad in [
        "1234567x",
        "12345678x",
        "12345678123x",
        "123456781234567x",
        "123456781234567x9",
        "1234567812345678x",
        "12345678123456781x",
        "123456781234567812x",
    ] {
        assert_eq!(RetryAfterHeader::parse_retry_after_at(bad, 0), None);
    }
    let full_15x_p: RetryPolicy = RetryPolicy::new(40, 10, 100_000)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::Full);
    for count in [3usize, 7, 11, 36] {
        let mut s_batch: RetrySchedule = full_15x_p.start_with_seed(41);
        let s_ref: RetrySchedule = full_15x_p.start_with_seed(41);
        s_batch.delay_batch_into(count, &mut dur_out);
        let expected: Vec<Duration> = s_ref.take(count).collect();
        assert_eq!(dur_out, expected);
    }
    let full_15x_long_p: RetryPolicy = RetryPolicy::new(40, 10, 1_000_000_000)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::Full);
    let mut full_15x_long_b: RetrySchedule = full_15x_long_p.start_with_seed(42);
    let full_15x_long_r: RetrySchedule = full_15x_long_p.start_with_seed(42);
    full_15x_long_b.delay_batch_into(36, &mut dur_out);
    let expected_15x_long: Vec<Duration> = full_15x_long_r.take(36).collect();
    assert_eq!(dur_out, expected_15x_long);
    let full_15x_huge_p: RetryPolicy = RetryPolicy::new(12, 100, huge_cap)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::Full);
    let mut full_15x_huge_b: RetrySchedule = full_15x_huge_p.start_with_seed(43);
    let full_15x_huge_r: RetrySchedule = full_15x_huge_p.start_with_seed(43);
    full_15x_huge_b.delay_batch_into(12, &mut dur_out);
    let expected_15x_huge: Vec<Duration> = full_15x_huge_r.take(12).collect();
    assert_eq!(dur_out, expected_15x_huge);
    let none_long_p: RetryPolicy =
        RetryPolicy::new(40, 1, 1_000_000_000).with_jitter(JitterMode::None);
    let mut none_long_b: RetrySchedule = none_long_p.start_with_seed(44);
    let none_long_r: RetrySchedule = none_long_p.start_with_seed(44);
    none_long_b.delay_batch_into(36, &mut dur_out);
    let expected_none_long: Vec<Duration> = none_long_r.take(36).collect();
    assert_eq!(dur_out, expected_none_long);
    let none_huge_p: RetryPolicy =
        RetryPolicy::new(12, 100, huge_cap).with_jitter(JitterMode::None);
    let mut none_huge_b: RetrySchedule = none_huge_p.start_with_seed(45);
    let none_huge_r: RetrySchedule = none_huge_p.start_with_seed(45);
    none_huge_b.delay_batch_into(12, &mut dur_out);
    let none_huge_b_out: Vec<Duration> = none_huge_r.take(12).collect();
    assert_eq!(dur_out, none_huge_b_out);
}

#[test]
fn test_wave25_ramp_15x_simd_and_http_date_cache_coverage() {
    let mut dur_out: Vec<Duration> = Vec::new();
    let huge_cap: u64 = u64::from(i32::MAX as u32) + 1_000;
    let none_15x_cap: RetryPolicy = RetryPolicy::new(40, 10, 100_000)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::None);
    for count in [3usize, 5, 11, 36] {
        let mut s_batch: RetrySchedule = none_15x_cap.start_with_seed(51);
        let s_ref: RetrySchedule = none_15x_cap.start_with_seed(51);
        s_batch.delay_batch_into(count, &mut dur_out);
        let expected: Vec<Duration> = s_ref.take(count).collect();
        assert_eq!(dur_out, expected);
    }
    let none_15x_tight: RetryPolicy = RetryPolicy::new(12, 10, 20)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::None);
    let mut none_tight_b: RetrySchedule = none_15x_tight.start_with_seed(52);
    let none_tight_r: RetrySchedule = none_15x_tight.start_with_seed(52);
    none_tight_b.delay_batch_into(8, &mut dur_out);
    let expected_none_tight: Vec<Duration> = none_tight_r.take(8).collect();
    assert_eq!(dur_out, expected_none_tight);
    let none_15x_long: RetryPolicy = RetryPolicy::new(40, 1, 1_000_000_000)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::None);
    let mut none_long_b: RetrySchedule = none_15x_long.start_with_seed(53);
    let none_long_r: RetrySchedule = none_15x_long.start_with_seed(53);
    none_long_b.delay_batch_into(36, &mut dur_out);
    let expected_none_long: Vec<Duration> = none_long_r.take(36).collect();
    assert_eq!(dur_out, expected_none_long);
    let none_15x_huge: RetryPolicy = RetryPolicy::new(12, 100, huge_cap)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::None);
    let mut none_huge_b: RetrySchedule = none_15x_huge.start_with_seed(54);
    let none_huge_r: RetrySchedule = none_15x_huge.start_with_seed(54);
    none_huge_b.delay_batch_into(12, &mut dur_out);
    let expected_none_huge: Vec<Duration> = none_huge_r.take(12).collect();
    assert_eq!(dur_out, expected_none_huge);
    let eq_15x_cap: RetryPolicy = RetryPolicy::new(40, 10, 100_000)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::Equal);
    for count in [3usize, 5, 11, 36] {
        let mut s_batch: RetrySchedule = eq_15x_cap.start_with_seed(61);
        let s_ref: RetrySchedule = eq_15x_cap.start_with_seed(61);
        s_batch.delay_batch_into(count, &mut dur_out);
        let expected: Vec<Duration> = s_ref.take(count).collect();
        assert_eq!(dur_out, expected);
    }
    let eq_15x_tight: RetryPolicy = RetryPolicy::new(12, 10, 20)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::Equal);
    let mut eq_tight_b: RetrySchedule = eq_15x_tight.start_with_seed(62);
    let eq_tight_r: RetrySchedule = eq_15x_tight.start_with_seed(62);
    eq_tight_b.delay_batch_into(8, &mut dur_out);
    let expected_eq_tight: Vec<Duration> = eq_tight_r.take(8).collect();
    assert_eq!(dur_out, expected_eq_tight);
    let eq_15x_long: RetryPolicy = RetryPolicy::new(40, 1, 1_000_000_000)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::Equal);
    let mut eq_long_b: RetrySchedule = eq_15x_long.start_with_seed(63);
    let eq_long_r: RetrySchedule = eq_15x_long.start_with_seed(63);
    eq_long_b.delay_batch_into(36, &mut dur_out);
    let expected_eq_long: Vec<Duration> = eq_long_r.take(36).collect();
    assert_eq!(dur_out, expected_eq_long);
    let eq_15x_huge: RetryPolicy = RetryPolicy::new(12, 100, huge_cap)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::Equal);
    let mut eq_huge_b: RetrySchedule = eq_15x_huge.start_with_seed(64);
    let eq_huge_r: RetrySchedule = eq_15x_huge.start_with_seed(64);
    eq_huge_b.delay_batch_into(12, &mut dur_out);
    let expected_eq_huge: Vec<Duration> = eq_huge_r.take(12).collect();
    assert_eq!(dur_out, expected_eq_huge);
    let first_http: Option<Duration> =
        RetryAfterHeader::parse_retry_after("Wed, 21 Oct 2099 07:28:00 GMT");
    let second_http: Option<Duration> =
        RetryAfterHeader::parse_retry_after("Wed, 21 Oct 2099 07:28:00 GMT");
    assert!(first_http.is_some());
    assert!(second_http.is_some());
    thread::sleep(Duration::from_millis(2));
    let third_http: Option<Duration> =
        RetryAfterHeader::parse_retry_after("Wed, 21 Oct 2099 07:28:00 GMT");
    assert!(third_http.is_some());
    let policy: RetryPolicy = RetryPolicy::new(4, 10, 100);
    let mut s1: RetrySchedule = policy.start();
    let mut s2: RetrySchedule = policy.start();
    assert!(s1.next_delay().is_some());
    assert!(s2.next_delay().is_some());
}

#[test]
fn test_wave26_retry_after_20digit_and_15x_raw_delay_coverage() {
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("18446744073709551615", 0),
        Some(Duration::from_secs(u64::MAX))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("18446744073709551614", 0),
        Some(Duration::from_secs(u64::MAX - 1))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("00000000000000000042", 0),
        Some(Duration::from_secs(42))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("18446744073709551616", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("18446744073709560000", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("1844674407370955161a", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("000000000000000000007", 0),
        Some(Duration::from_secs(7))
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("00000000000000000000a", 0),
        None
    );
    assert_eq!(
        RetryAfterHeader::parse_retry_after_at("999999999999999999999", 0),
        None
    );
    let zero_15x: RetryPolicy = RetryPolicy::new(5, 0, 1_000)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::None);
    assert_eq!(zero_15x.raw_delay_ms(4), 0);
    let cap_in_4x: RetryPolicy = RetryPolicy::new(10, 100, 300)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::None);
    assert_eq!(cap_in_4x.raw_delay_ms(5), 300);
    let cap_in_rem: RetryPolicy = RetryPolicy::new(10, 100, 600)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::None);
    assert_eq!(cap_in_rem.raw_delay_ms(5), 600);
    let uncapped_15x: RetryPolicy = RetryPolicy::new(10, 100, 100_000)
        .with_multiplier_tenths(15)
        .with_jitter(JitterMode::None);
    assert_eq!(uncapped_15x.raw_delay_ms(5), 757);
    assert_eq!(uncapped_15x.raw_delay_ms(2), 225);
}

#[test]
fn test_wave27_raw_delay_general_4x_and_decorrelated_batch_coverage() {
    let uncapped_13x: RetryPolicy = RetryPolicy::new(10, 100, 100_000)
        .with_multiplier_tenths(13)
        .with_jitter(JitterMode::None);
    assert_eq!(uncapped_13x.raw_delay_ms(5), 369);
    let cap_in_4x_13x: RetryPolicy = RetryPolicy::new(10, 500, 1_000)
        .with_multiplier_tenths(13)
        .with_jitter(JitterMode::None);
    assert_eq!(cap_in_4x_13x.raw_delay_ms(5), 1_000);
    let cap_in_rem_13x: RetryPolicy = RetryPolicy::new(10, 900, 1_000)
        .with_multiplier_tenths(13)
        .with_jitter(JitterMode::None);
    assert_eq!(cap_in_rem_13x.raw_delay_ms(2), 1_000);
    let high_mult: RetryPolicy = RetryPolicy::new(10, 100, 100_000)
        .with_multiplier_tenths(120)
        .with_jitter(JitterMode::None);
    assert_eq!(high_mult.raw_delay_ms(3), 100_000);
    let dec_policy: RetryPolicy =
        RetryPolicy::new(25, 100, 10_000).with_jitter(JitterMode::Decorrelated);
    let mut sched_batch: RetrySchedule = dec_policy.start_with_seed(77);
    let mut sched_single: RetrySchedule = dec_policy.start_with_seed(77);
    let mut batch_out: Vec<Duration> = Vec::new();
    sched_batch.delay_batch_into(25, &mut batch_out);
    let single_out: Vec<Duration> = (0..25usize)
        .map(|_: usize| sched_single.next_delay().unwrap())
        .collect();
    assert_eq!(batch_out, single_out);
}

#[test]
fn test_wave28_const_multiplier_delay_batch_parity() {
    for mode in [JitterMode::Full, JitterMode::None, JitterMode::Equal] {
        let policy: RetryPolicy = RetryPolicy::new(16, 250, 30_000)
            .with_multiplier_tenths(10)
            .with_jitter(mode);
        let mut sched_batch: RetrySchedule = policy.start_with_seed(99);
        let mut sched_single: RetrySchedule = policy.start_with_seed(99);
        let mut batch_out: Vec<Duration> = Vec::new();
        sched_batch.delay_batch_into(16, &mut batch_out);
        let single_out: Vec<Duration> = (0..16usize)
            .map(|_: usize| sched_single.next_delay().unwrap())
            .collect();
        assert_eq!(batch_out, single_out);
    }
}

#[test]
fn test_wave31_execute_sync_timeout_and_retry_ok_coverage() {
    let policy: RetryPolicy = RetryPolicy::new(3, 1, 10)
        .with_jitter(JitterMode::None)
        .with_total_timeout_ms(5_000);
    let immediate: Result<u32, u8> = policy.execute_sync(|| Ok(99u32), |code: &u8| *code == 1);
    assert_eq!(immediate, Ok(99));
    let mut attempts: u32 = 0;
    let res: Result<u32, u8> = policy.execute_sync(
        || {
            attempts += 1;
            if attempts < 2 { Err(1u8) } else { Ok(42u32) }
        },
        |code: &u8| *code == 1,
    );
    assert_eq!(res, Ok(42));
    assert_eq!(attempts, 2);
}
