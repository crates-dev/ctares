use super::*;

#[test]
fn test_cron_five_field_and_aliases() {
    let every5: CronSchedule = CronSchedule::parse("*/5 * * * *").unwrap();
    let t0: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 10 * 3600 + 2 * 60 + 30;
    let next: i64 = every5.next_after(t0).unwrap();
    let dt: UtcDateTime = UtcDateTime::from_unix_secs(next);
    assert_eq!(dt.get_year(), 2026);
    assert_eq!(dt.get_month(), 6);
    assert_eq!(dt.get_day(), 15);
    assert_eq!(dt.get_hour(), 10);
    assert_eq!(dt.get_minute(), 5);
    assert_eq!(dt.get_second(), 0);
    assert!(every5.matches_unix_secs(next));
    let daily: CronSchedule = CronSchedule::from_str("@daily").unwrap();
    let next_day: i64 = daily.next_after(t0).unwrap();
    let dt_day: UtcDateTime = UtcDateTime::from_unix_secs(next_day);
    assert_eq!(dt_day.get_day(), 16);
    assert_eq!(dt_day.get_hour(), 0);
    assert_eq!(dt_day.get_minute(), 0);
    assert_eq!(dt_day.get_second(), 0);
}

#[test]
fn test_cron_six_field_leap_day_and_names() {
    let leap: CronSchedule = CronSchedule::parse("30 15 8 29 FEB *").unwrap();
    let start: i64 = UtcDateTime::days_from_civil(2025, 1, 1) * 86_400;
    let hit: i64 = leap.next_after(start).unwrap();
    let dt: UtcDateTime = UtcDateTime::from_unix_secs(hit);
    assert_eq!(dt.get_year(), 2028);
    assert_eq!(dt.get_month(), 2);
    assert_eq!(dt.get_day(), 29);
    assert_eq!(dt.get_hour(), 8);
    assert_eq!(dt.get_minute(), 15);
    assert_eq!(dt.get_second(), 30);
    let mon_fri: CronSchedule = CronSchedule::parse("0 9 * * MON-FRI").unwrap();
    let sat: i64 = UtcDateTime::days_from_civil(2026, 6, 13) * 86_400 + 12 * 3600;
    let next_wd: UtcDateTime = UtcDateTime::from_unix_secs(mon_fri.next_after(sat).unwrap());
    assert_eq!(next_wd.get_day(), 15);
    assert_eq!(next_wd.get_weekday(), 1);
    assert_eq!(
        CronSchedule::parse("* * *").unwrap_err(),
        CronError::InvalidFieldCount
    );
    assert_eq!(
        CronSchedule::parse("*/0 * * * *").unwrap_err(),
        CronError::InvalidStep
    );
    assert_eq!(
        CronSchedule::parse("61 * * * *").unwrap_err(),
        CronError::ValueOutOfRange
    );
}

#[test]
fn test_cron_calendar_display_and_errors() {
    assert!(UtcDateTime::is_leap_year(2000));
    assert!(!UtcDateTime::is_leap_year(1900));
    assert!(UtcDateTime::is_leap_year(2024));
    assert!(!UtcDateTime::is_leap_year(2025));
    assert_eq!(UtcDateTime::days_in_month(2024, 2), 29);
    assert_eq!(UtcDateTime::days_in_month(2025, 2), 28);
    assert_eq!(UtcDateTime::days_in_month(2025, 1), 31);
    assert_eq!(UtcDateTime::days_in_month(2025, 0), 30);
    assert_eq!(UtcDateTime::days_in_month(2025, 13), 30);
    let leap_mar: i64 = UtcDateTime::days_from_civil(2024, 3, 1);
    assert_eq!(UtcDateTime::civil_from_days(leap_mar), (2024, 3, 1));
    assert_eq!(
        UtcDateTime::days_from_civil(2024, 0, 1),
        UtcDateTime::days_from_civil(2023, 12, 1)
    );
    let neg_days: i64 = UtcDateTime::days_from_civil(-1, 1, 1);
    assert_eq!(UtcDateTime::civil_from_days(neg_days), (-1, 1, 1));
    let very_neg: (i32, u8, u8) = UtcDateTime::civil_from_days(-800_000);
    assert_eq!(
        UtcDateTime::days_from_civil(very_neg.0, very_neg.1, very_neg.2),
        -800_000
    );
    let dt_std: UtcDateTime =
        UtcDateTime::from_unix_secs(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 3661);
    assert_eq!(
        dt_std.to_unix_secs(),
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 3661
    );
    assert_eq!(format!("{dt_std}"), "2026-06-15T01:01:01Z");
    let dt_neg: UtcDateTime = UtcDateTime::from_unix_secs(neg_days * 86_400);
    assert!(format!("{dt_neg}").starts_with("-001-01-01T"));
    let dt_far: UtcDateTime =
        UtcDateTime::from_unix_secs(UtcDateTime::days_from_civil(10000, 1, 1) * 86_400);
    assert_eq!(format!("{dt_far}"), "10000-01-01T00:00:00Z");
    assert!(!format!("{}", CronError::InvalidFieldCount).is_empty());
    assert!(!format!("{}", CronError::InvalidFieldSyntax).is_empty());
    assert!(!format!("{}", CronError::ValueOutOfRange).is_empty());
    assert!(!format!("{}", CronError::InvalidStep).is_empty());
}

#[test]
fn test_cron_parser_all_syntax_and_edges() {
    assert!(CronSchedule::parse("  * * * * *  ").is_ok());
    assert!(CronSchedule::parse("\u{00A0}* * * * *").is_ok());
    assert!(CronSchedule::parse("* * * * *\u{00A0}").is_ok());
    assert_eq!(
        CronSchedule::parse("").unwrap_err(),
        CronError::InvalidFieldCount
    );
    assert_eq!(
        CronSchedule::parse("   ").unwrap_err(),
        CronError::InvalidFieldCount
    );
    assert_eq!(
        CronSchedule::parse("@unknown").unwrap_err(),
        CronError::InvalidFieldCount
    );
    assert_eq!(
        CronSchedule::parse("* * * * * * *").unwrap_err(),
        CronError::InvalidFieldCount
    );
    assert_eq!(
        CronSchedule::parse("10 20 30 40 50 60 70").unwrap_err(),
        CronError::InvalidFieldCount
    );
    assert!(CronSchedule::parse("*/15\t8-20\t1,15\t*\tMON-FRI").is_ok());
    assert!(CronSchedule::parse("*/15  8-20 1,15 * MON-FRI").is_ok());
    assert!(CronSchedule::parse("0 0 1 1 1").is_ok());
    assert!(CronSchedule::parse("30 15 8 29 FEB *").is_ok());
    assert!(CronSchedule::parse("@yearly").is_ok());
    assert!(CronSchedule::parse("@annually").is_ok());
    assert!(CronSchedule::parse("@monthly").is_ok());
    assert!(CronSchedule::parse("@weekly").is_ok());
    assert!(CronSchedule::parse("@midnight").is_ok());
    assert!(CronSchedule::parse("@hourly").is_ok());
    assert!(CronSchedule::parse("0 0 ? * *").is_ok());
    assert!(CronSchedule::parse("0 0 ?/2 * *").is_ok());
    assert!(CronSchedule::parse("1,2,10-20/3,5/10 * * * *").is_ok());
    assert!(CronSchedule::parse("*/60 */4 * * *").is_ok());
    assert!(CronSchedule::parse("0-30/5 2-20/4 * * *").is_ok());
    assert!(CronSchedule::parse("0 0-12/4 * * *").is_ok());
    assert!(CronSchedule::parse("*/100,5 */24 * * *").is_ok());
    assert!(
        CronSchedule::parse(
            "0 0 */5 JAN,FEB,MAR,APR,MAY,JUN,JUL,AUG,SEP,OCT,NOV,DEC SUN,MON,TUE,WED,THU,FRI,SAT"
        )
        .is_ok()
    );
    assert!(CronSchedule::parse("0 0 * * 7").is_ok());
    assert!(CronSchedule::parse("0 0 * * 5-7").is_ok());
    assert!(CronSchedule::parse("0 0 * * 1-5/2").is_ok());
    assert_eq!(
        CronSchedule::parse("*/ * * * *").unwrap_err(),
        CronError::InvalidStep
    );
    assert_eq!(
        CronSchedule::parse("*/a * * * *").unwrap_err(),
        CronError::InvalidStep
    );
    assert_eq!(
        CronSchedule::parse("*/2x * * * *").unwrap_err(),
        CronError::InvalidStep
    );
    assert_eq!(
        CronSchedule::parse("100 * * * *").unwrap_err(),
        CronError::ValueOutOfRange
    );
    assert_eq!(
        CronSchedule::parse("100-200 * * * *").unwrap_err(),
        CronError::ValueOutOfRange
    );
    assert_eq!(
        CronSchedule::parse("1000 * * * *").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
    assert_eq!(
        CronSchedule::parse("256 * * * *").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
    assert_eq!(
        CronSchedule::parse("0 0 1 JA *").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
    assert_eq!(
        CronSchedule::parse("0 0 1 FOO *").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
    assert_eq!(
        CronSchedule::parse("0 0 * * BAR").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
    assert_eq!(
        CronSchedule::parse("1- * * * *").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
    assert_eq!(
        CronSchedule::parse("abc * * * *").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
    assert_eq!(
        CronSchedule::parse("0 0 0 * *").unwrap_err(),
        CronError::ValueOutOfRange
    );
    assert_eq!(
        CronSchedule::parse("10-5 * * * *").unwrap_err(),
        CronError::ValueOutOfRange
    );
    assert_eq!(
        CronSchedule::parse("1x * * * *").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
    assert_eq!(
        CronSchedule::parse("1, * * * *").unwrap_err(),
        CronError::InvalidFieldSyntax
    );
}

#[test]
fn test_cron_matching_and_next_after_branches() {
    let six_or: CronSchedule = CronSchedule::parse("30 15 8 15 6 1").unwrap();
    let exact: UtcDateTime = UtcDateTime::from_unix_secs(
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 8 * 3600 + 15 * 60 + 30,
    );
    assert!(six_or.matches_datetime(exact));
    assert!(six_or.matches_unix_secs(exact.to_unix_secs()));
    let bad_sec: UtcDateTime = UtcDateTime::from_unix_secs(exact.to_unix_secs() - 1);
    assert!(!six_or.matches_datetime(bad_sec));
    assert!(!six_or.matches_unix_secs(bad_sec.to_unix_secs()));
    let bad_min: UtcDateTime = UtcDateTime::from_unix_secs(exact.to_unix_secs() - 60);
    assert!(!six_or.matches_datetime(bad_min));
    assert!(!six_or.matches_unix_secs(bad_min.to_unix_secs()));
    let bad_hr: UtcDateTime = UtcDateTime::from_unix_secs(exact.to_unix_secs() - 3600);
    assert!(!six_or.matches_datetime(bad_hr));
    assert!(!six_or.matches_unix_secs(bad_hr.to_unix_secs()));
    let bad_mon: UtcDateTime = UtcDateTime::from_unix_secs(
        UtcDateTime::days_from_civil(2026, 7, 15) * 86_400 + 8 * 3600 + 15 * 60 + 30,
    );
    assert!(!six_or.matches_datetime(bad_mon));
    assert!(!six_or.matches_unix_secs(bad_mon.to_unix_secs()));
    let dom_only_hit: UtcDateTime = UtcDateTime::from_unix_secs(
        UtcDateTime::days_from_civil(2025, 6, 15) * 86_400 + 8 * 3600 + 15 * 60 + 30,
    );
    assert!(six_or.matches_datetime(dom_only_hit));
    let dow_only_hit: UtcDateTime = UtcDateTime::from_unix_secs(
        UtcDateTime::days_from_civil(2026, 6, 22) * 86_400 + 8 * 3600 + 15 * 60 + 30,
    );
    assert!(six_or.matches_datetime(dow_only_hit));
    let neither_day: UtcDateTime = UtcDateTime::from_unix_secs(
        UtcDateTime::days_from_civil(2026, 6, 16) * 86_400 + 8 * 3600 + 15 * 60 + 30,
    );
    assert!(!six_or.matches_datetime(neither_day));
    assert!(!six_or.matches_unix_secs(neither_day.to_unix_secs()));
    let dom_only_sched: CronSchedule = CronSchedule::parse("0 0 15 * *").unwrap();
    let pre_1970: i64 = UtcDateTime::days_from_civil(1969, 12, 15) * 86_400;
    assert!(dom_only_sched.matches_unix_secs(pre_1970));
    assert!(!dom_only_sched.matches_unix_secs(pre_1970 + 1));
    assert!(!dom_only_sched.matches_unix_secs(pre_1970 + 60));
    assert!(!dom_only_sched.matches_unix_secs(pre_1970 + 3600));
    assert!(dom_only_sched.matches_datetime(UtcDateTime::from_unix_secs(pre_1970)));
    assert!(!dom_only_sched.matches_datetime(UtcDateTime::from_unix_secs(pre_1970 + 86_400)));
    let dow_only_sched: CronSchedule = CronSchedule::parse("0 0 * * 1").unwrap();
    assert!(dow_only_sched.matches_datetime(UtcDateTime::from_unix_secs(
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400
    )));
    assert!(!dow_only_sched.matches_unix_secs(UtcDateTime::days_from_civil(2026, 6, 16) * 86_400));
    assert!(dow_only_sched.matches_unix_secs(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400));
    assert!(dow_only_sched.next_after(i64::MAX).is_none());
    let neg_next: i64 = dom_only_sched.next_after(pre_1970 - 3600).unwrap();
    assert_eq!(neg_next, pre_1970);
    let hms_sched: CronSchedule = CronSchedule::parse("30 15,20 8,10 * * *").unwrap();
    let day_base: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400;
    assert_eq!(
        hms_sched.next_after(day_base + 7 * 3600).unwrap(),
        day_base + 8 * 3600 + 15 * 60 + 30
    );
    assert_eq!(
        hms_sched
            .next_after(day_base + 8 * 3600 + 15 * 60 + 10)
            .unwrap(),
        day_base + 8 * 3600 + 15 * 60 + 30
    );
    assert_eq!(
        hms_sched
            .next_after(day_base + 8 * 3600 + 15 * 60 + 40)
            .unwrap(),
        day_base + 8 * 3600 + 20 * 60 + 30
    );
    assert_eq!(
        hms_sched
            .next_after(day_base + 8 * 3600 + 20 * 60 + 40)
            .unwrap(),
        day_base + 10 * 3600 + 15 * 60 + 30
    );
    assert_eq!(
        hms_sched.next_after(day_base + 8 * 3600 + 30 * 60).unwrap(),
        day_base + 10 * 3600 + 15 * 60 + 30
    );
    let month_dow_sched: CronSchedule = CronSchedule::parse("0 9 * JAN MON-FRI").unwrap();
    assert!(
        month_dow_sched
            .next_after(UtcDateTime::days_from_civil(2026, 2, 1) * 86_400)
            .is_some()
    );
    let month_dom_dow: CronSchedule = CronSchedule::parse("0 9 15 JAN MON").unwrap();
    assert!(
        month_dom_dow
            .next_after(UtcDateTime::days_from_civil(2026, 1, 1) * 86_400)
            .is_some()
    );
    let same_day_sched: CronSchedule = CronSchedule::parse("0 12 15,20 * *").unwrap();
    assert_eq!(
        same_day_sched
            .next_after(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 8 * 3600)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 12 * 3600
    );
    assert_eq!(
        same_day_sched
            .next_after(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 14 * 3600)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 6, 20) * 86_400 + 12 * 3600
    );
    assert_eq!(
        same_day_sched
            .next_after(UtcDateTime::days_from_civil(2026, 12, 20) * 86_400 + 14 * 3600)
            .unwrap(),
        UtcDateTime::days_from_civil(2027, 1, 15) * 86_400 + 12 * 3600
    );
    let impossible: CronSchedule = CronSchedule::parse("0 0 31 FEB *").unwrap();
    assert!(impossible.next_after(day_base).is_none());
    let feb_or_apr: CronSchedule = CronSchedule::parse("0 0 30 FEB,APR *").unwrap();
    assert_eq!(
        feb_or_apr
            .next_after(UtcDateTime::days_from_civil(2026, 1, 15) * 86_400)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 4, 30) * 86_400
    );
    let later_dom: CronSchedule = CronSchedule::parse("0 12 20 * *").unwrap();
    assert_eq!(
        later_dom
            .next_after(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 6, 20) * 86_400 + 12 * 3600
    );
    assert_eq!(
        later_dom
            .next_after(UtcDateTime::days_from_civil(2026, 6, 25) * 86_400)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 7, 20) * 86_400 + 12 * 3600
    );
    let wd_months: CronSchedule = CronSchedule::parse("0 9 15 JAN,MAR MON").unwrap();
    assert_eq!(
        wd_months
            .next_after(UtcDateTime::days_from_civil(2026, 1, 5) * 86_400 + 8 * 3600)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 1, 5) * 86_400 + 9 * 3600
    );
    assert_eq!(
        wd_months
            .next_after(UtcDateTime::days_from_civil(2026, 1, 5) * 86_400 + 10 * 3600)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 1, 12) * 86_400 + 9 * 3600
    );
    assert_eq!(
        wd_months
            .next_after(UtcDateTime::days_from_civil(2026, 1, 26) * 86_400 + 10 * 3600)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 3, 2) * 86_400 + 9 * 3600
    );
    assert_eq!(
        wd_months
            .next_after(UtcDateTime::days_from_civil(2026, 1, 30) * 86_400)
            .unwrap(),
        UtcDateTime::days_from_civil(2026, 3, 2) * 86_400 + 9 * 3600
    );
}

#[test]
fn test_cron_next_n_time_until_and_prev_before() {
    let sched: CronSchedule = CronSchedule::parse("0 */2 * * *").unwrap();
    let base: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 3600;
    assert_eq!(sched.time_until_next(base), Some(3600));
    assert_eq!(sched.time_until_next(i64::MAX), None);
    let next3: Vec<i64> = sched.next_n_after(base, 3);
    assert_eq!(next3, vec![base + 3600, base + 10_800, base + 18_000]);
    assert!(sched.next_n_after(base, 0).is_empty());
    assert_eq!(sched.prev_before(base), Some(base - 3600));
    assert_eq!(sched.prev_before(i64::MIN), None);
    let six: CronSchedule = CronSchedule::parse("30 15 8 * * *").unwrap();
    let day_mid: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 8 * 3600 + 15 * 60 + 30;
    assert_eq!(six.prev_before(day_mid + 5), Some(day_mid));
    assert_eq!(six.prev_before(day_mid), Some(day_mid - 86_400));
    let feb29: CronSchedule = CronSchedule::parse("0 0 29 2 *").unwrap();
    let after_leap: i64 = UtcDateTime::days_from_civil(2025, 3, 1) * 86_400;
    assert_eq!(
        feb29.prev_before(after_leap),
        Some(UtcDateTime::days_from_civil(2024, 2, 29) * 86_400)
    );
    let impossible: CronSchedule = CronSchedule::parse("0 0 31 2 *").unwrap();
    assert_eq!(impossible.prev_before(after_leap), None);
    assert!(impossible.next_n_after(after_leap, 2).is_empty());
    let dow_sched: CronSchedule = CronSchedule::parse("0 9 * * MON").unwrap();
    let tue: i64 = UtcDateTime::days_from_civil(2026, 6, 16) * 86_400;
    assert_eq!(
        dow_sched.prev_before(tue),
        Some(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 9 * 3600)
    );
    let hms_prev: CronSchedule = CronSchedule::parse("30 15,20 8,10 1,15 * *").unwrap();
    let jun15: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400;
    assert_eq!(
        hms_prev.prev_before(jun15 + 11 * 3600),
        Some(jun15 + 10 * 3600 + 20 * 60 + 30)
    );
    assert_eq!(
        hms_prev.prev_before(jun15 + 10 * 3600 + 25 * 60),
        Some(jun15 + 10 * 3600 + 20 * 60 + 30)
    );
    assert_eq!(
        hms_prev.prev_before(jun15 + 10 * 3600 + 20 * 60 + 10),
        Some(jun15 + 10 * 3600 + 15 * 60 + 30)
    );
    assert_eq!(
        hms_prev.prev_before(jun15 + 10 * 3600 + 15 * 60 + 10),
        Some(jun15 + 8 * 3600 + 20 * 60 + 30)
    );
    assert_eq!(
        hms_prev.prev_before(jun15 + 10 * 3600 + 5 * 60),
        Some(jun15 + 8 * 3600 + 20 * 60 + 30)
    );
    assert_eq!(
        hms_prev.prev_before(jun15 + 8 * 3600 + 15 * 60),
        Some(UtcDateTime::days_from_civil(2026, 6, 1) * 86_400 + 10 * 3600 + 20 * 60 + 30)
    );
    let midnight_sec: CronSchedule = CronSchedule::parse("30 0 0 1 * *").unwrap();
    let jun1: i64 = UtcDateTime::days_from_civil(2026, 6, 1) * 86_400;
    assert_eq!(
        midnight_sec.prev_before(jun1 + 10),
        Some(UtcDateTime::days_from_civil(2026, 5, 1) * 86_400 + 30)
    );
    let dow_prev_mon: CronSchedule = CronSchedule::parse("0 9 * JAN,MAR MON").unwrap();
    assert_eq!(
        dow_prev_mon.prev_before(UtcDateTime::days_from_civil(2026, 3, 1) * 86_400 + 100),
        Some(UtcDateTime::days_from_civil(2026, 1, 26) * 86_400 + 9 * 3600)
    );
    let feb_apr_30: CronSchedule = CronSchedule::parse("0 0 30 FEB,APR *").unwrap();
    assert_eq!(
        feb_apr_30.prev_before(UtcDateTime::days_from_civil(2026, 3, 1) * 86_400),
        Some(UtcDateTime::days_from_civil(2025, 4, 30) * 86_400)
    );
    let mar_only_30: CronSchedule = CronSchedule::parse("0 0 30 FEB,MAR *").unwrap();
    assert_eq!(
        mar_only_30.prev_before(UtcDateTime::days_from_civil(2026, 4, 1) * 86_400),
        Some(UtcDateTime::days_from_civil(2026, 3, 30) * 86_400)
    );
    assert_eq!(
        feb29.prev_before(UtcDateTime::days_from_civil(2025, 4, 15) * 86_400),
        Some(UtcDateTime::days_from_civil(2024, 2, 29) * 86_400)
    );
    let only_15th: CronSchedule = CronSchedule::parse("0 12 15 * *").unwrap();
    assert_eq!(
        only_15th.prev_before(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 3600),
        Some(UtcDateTime::days_from_civil(2026, 5, 15) * 86_400 + 12 * 3600)
    );
    let impossible_pair: CronSchedule = CronSchedule::parse("0 0 31 FEB,APR *").unwrap();
    assert_eq!(
        impossible_pair.prev_before(UtcDateTime::days_from_civil(2026, 5, 1) * 86_400),
        None
    );
    assert!(only_15th.prev_before(0).is_some());
}

#[test]
fn test_cron_next_n_after_stateful_cursor_exact_parity() {
    let patterns: [&str; 9] = [
        "*/5 * * * *",
        "0 9 * * 1-5",
        "0 0 15 * *",
        "30 8 1,15 * 1-5",
        "*/10 * * * * *",
        "59 59 23 * * *",
        "0 0 29 2 *",
        "0 0 30 FEB,APR *",
        "15,45 0,30 8,20 1,15 JAN,DEC MON",
    ];
    let starts: [i64; 3] = [
        UtcDateTime::days_from_civil(1969, 12, 30) * 86_400 + 85_000,
        UtcDateTime::days_from_civil(2026, 1, 15) * 86_400 + 28_800,
        UtcDateTime::days_from_civil(2095, 12, 31) * 86_400 + 86_390,
    ];
    for pat in patterns {
        let sched: CronSchedule = CronSchedule::parse(pat).unwrap();
        for &start in &starts {
            let one: Vec<i64> = sched.next_n_after(start, 1);
            assert_eq!(one, vec![sched.next_after(start).unwrap()]);
            let batch: Vec<i64> = sched.next_n_after(start, 40);
            let mut expected: Vec<i64> = Vec::with_capacity(40);
            let mut cur: i64 = start;
            for _ in 0..40usize {
                let nxt: i64 = sched.next_after(cur).unwrap();
                expected.push(nxt);
                cur = nxt;
            }
            assert_eq!(batch, expected, "mismatch for pattern {pat} at {start}");
        }
    }
}

#[test]
fn test_cron_branchless_hms_carry_borrow_and_benchmark() {
    let patterns: [&str; 8] = [
        "*/5 * * * *",
        "0 9 * * 1-5",
        "59 23 * * *",
        "0 0 * * *",
        "30 15,20 8,10 * * *",
        "59 59 23 * * *",
        "0 0 0 * * 0",
        "15 0 0 15 * *",
    ];
    let base: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400;
    let offsets: [i64; 10] = [
        0,
        1,
        59,
        60,
        3599,
        3600,
        8 * 3600 + 15 * 60 + 29,
        8 * 3600 + 15 * 60 + 30,
        86_398,
        86_399,
    ];
    for pat in patterns {
        let sched: CronSchedule = CronSchedule::parse(pat).unwrap();
        for &off in &offsets {
            let ts: i64 = base + off;
            let nxt: i64 = sched.next_after(ts).unwrap();
            assert!(nxt > ts);
            assert!(sched.matches_unix_secs(nxt));
            assert!(!sched.matches_unix_secs(nxt - 1) || nxt - 1 == ts);
            let prv: i64 = sched.prev_before(ts).unwrap();
            assert!(prv < ts);
            assert!(sched.matches_unix_secs(prv));
            assert_eq!(
                sched.prev_before(nxt).unwrap(),
                if sched.matches_unix_secs(ts) { ts } else { prv }
            );
        }
    }
    let pre_1970: i64 = UtcDateTime::days_from_civil(1969, 12, 31) * 86_400 + 10;
    let wd: CronSchedule = CronSchedule::parse("0 9 * * MON,FRI").unwrap();
    let prev_wd: i64 = wd.prev_before(pre_1970).unwrap();
    assert!(prev_wd < pre_1970);
    assert!(wd.matches_unix_secs(prev_wd));
    let six_mon: CronSchedule = CronSchedule::parse("30 0 9 * * MON").unwrap();
    let tue_ts: i64 = UtcDateTime::days_from_civil(2026, 6, 16) * 86_400;
    let nxt_mon: i64 = six_mon.next_after(tue_ts).unwrap();
    assert!(nxt_mon > tue_ts && six_mon.matches_unix_secs(nxt_mon));
    let daily: CronSchedule = CronSchedule::parse("*/15 8-18 * * 1-5").unwrap();
    let iters: usize = 50_000;
    let start_n: Instant = Instant::now();
    let mut acc: i64 = 0;
    let mut cur: i64 = base + 31_234;
    for _ in 0..iters {
        let nxt: i64 = daily.next_after(black_box(cur)).unwrap();
        acc = acc.wrapping_add(nxt);
        cur = nxt;
    }
    let next_ns: f64 = start_n.elapsed().as_nanos() as f64 / iters as f64;
    let start_p: Instant = Instant::now();
    for _ in 0..iters {
        let prv: i64 = daily.prev_before(black_box(cur)).unwrap();
        acc = acc.wrapping_add(prv);
        cur = prv;
    }
    let prev_ns: f64 = start_p.elapsed().as_nanos() as f64 / iters as f64;
    black_box(acc);
    let weekday_daily: CronSchedule = CronSchedule::parse("0 9 * * 1-5").unwrap();
    let mut reuse_buf: Vec<i64> = vec![1, 2, 3];
    weekday_daily.next_n_after_into(base, 0, &mut reuse_buf);
    assert!(reuse_buf.is_empty());
    let impossible_cron: CronSchedule = CronSchedule::parse("0 0 31 2 *").unwrap();
    impossible_cron.next_n_after_into(base, 5, &mut reuse_buf);
    assert!(reuse_buf.is_empty());
    for &n in &[1usize, 2, 3, 4, 5, 7, 8, 9, 32] {
        weekday_daily.next_n_after_into(base, n, &mut reuse_buf);
        assert_eq!(reuse_buf, weekday_daily.next_n_after(base, n));
    }
    let sun_only: CronSchedule = CronSchedule::parse("0 9 * * 0").unwrap();
    sun_only.next_n_after_into(base, 10, &mut reuse_buf);
    assert_eq!(reuse_buf, sun_only.next_n_after(base, 10));
    let mon_before_9am: i64 = base + 8 * 3600;
    assert_eq!(
        weekday_daily.prev_before(mon_before_9am),
        Some(UtcDateTime::days_from_civil(2026, 6, 12) * 86_400 + 9 * 3600)
    );
    let weekday_930: CronSchedule = CronSchedule::parse("30 9 * * 1-5").unwrap();
    assert_eq!(
        weekday_930.prev_before(base + 10 * 3600 + 15 * 60),
        Some(base + 9 * 3600 + 30 * 60)
    );
    let mut batch_buf: Vec<i64> = Vec::with_capacity(1024);
    let start_b: Instant = Instant::now();
    let mut b_acc: i64 = 0;
    for _ in 0..500usize {
        weekday_daily.next_n_after_into(black_box(base), 1024, &mut batch_buf);
        b_acc = b_acc.wrapping_add(batch_buf[1023]);
    }
    let batch_ns: f64 = start_b.elapsed().as_nanos() as f64 / (500 * 1024) as f64;
    let start_alloc: Instant = Instant::now();
    for _ in 0..500usize {
        let v: Vec<i64> = daily.next_n_after(black_box(base), 1024);
        b_acc = b_acc.wrapping_add(v[1023]);
    }
    let daily_alloc_ns: f64 = start_alloc.elapsed().as_nanos() as f64 / (500 * 1024) as f64;
    let start_into: Instant = Instant::now();
    for _ in 0..500usize {
        daily.next_n_after_into(black_box(base), 1024, &mut batch_buf);
        b_acc = b_acc.wrapping_add(batch_buf[1023]);
    }
    let daily_into_ns: f64 = start_into.elapsed().as_nanos() as f64 / (500 * 1024) as f64;
    black_box(b_acc);
    println!(
        "[bench utc-cron-expr] next_after={next_ns:.2}ns/op prev_before={prev_ns:.2}ns/op next_n_wd_into={batch_ns:.2}ns/op next_n_alloc={daily_alloc_ns:.2}ns/op next_n_into={daily_into_ns:.2}ns/op"
    );
}

#[test]
fn test_cron_uniform_stride_and_prev_n_before() {
    let uniform_cases: [&str; 12] = [
        "*/5 * * * *",
        "5,20,35,50 * * * *",
        "15 * * * *",
        "0 */2 * * *",
        "30 1-23/2 * * *",
        "30 9 * * *",
        "*/10 * * * * *",
        "5,20,35,50 * * * * *",
        "15 * * * * *",
        "@hourly",
        "@daily",
        "* * * * * *",
    ];
    let non_uniform_cases: [&str; 8] = [
        "*/7 * * * *",
        "10,20,30,40,50 * * * *",
        "0-30/5 * * * *",
        "0 */5 * * *",
        "0 4-20/4 * * *",
        "0 0-12/4 * * *",
        "0,30 8-18 * * *",
        "*/7 * * * * *",
    ];
    let non_uniform_sec: [&str; 3] = [
        "10,20,30,40,50 * * * * *",
        "0-30/10 * * * * *",
        "30 15 8 * * *",
    ];
    let base: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 1234;
    let mut buf: Vec<i64> = Vec::new();
    for pat in uniform_cases {
        let sched: CronSchedule = CronSchedule::parse(pat).unwrap();
        let first_next: i64 = sched.next_after(0).unwrap();
        assert!(sched.matches_unix_secs(first_next));
        assert!(sched.matches_datetime(UtcDateTime::from_unix_secs(first_next)));
        assert_eq!(sched.next_after(first_next - 1), Some(first_next));
        assert!(!sched.matches_unix_secs(first_next + 1) || pat == "* * * * * *");
        let early_prev: i64 = sched.prev_before(1).unwrap();
        assert!(early_prev < 1);
        assert!(sched.matches_datetime(UtcDateTime::from_unix_secs(early_prev)));
        let near_max: Option<i64> = sched.next_after(i64::MAX - 1);
        if pat == "* * * * * *" {
            assert_eq!(near_max, Some(i64::MAX));
        } else {
            assert!(near_max.is_none());
        }
        for &n in &[0usize, 1, 2, 3, 5, 16] {
            sched.next_n_after_into(base, n, &mut buf);
            assert_eq!(buf.len(), n);
            let mut cur: i64 = base;
            for &ts in &buf {
                assert!(ts > cur);
                assert!(sched.matches_datetime(UtcDateTime::from_unix_secs(ts)));
                assert!(sched.matches_unix_secs(ts));
                cur = ts;
            }
            let prevs: Vec<i64> = sched.prev_n_before(base, n);
            assert_eq!(prevs.len(), n);
            let mut pcur: i64 = base;
            for &ts in &prevs {
                assert!(ts < pcur);
                assert!(sched.matches_datetime(UtcDateTime::from_unix_secs(ts)));
                assert!(sched.matches_unix_secs(ts));
                pcur = ts;
            }
        }
    }
    for pat in non_uniform_cases.iter().chain(non_uniform_sec.iter()) {
        let sched: CronSchedule = CronSchedule::parse(pat).unwrap();
        let nexts: Vec<i64> = sched.next_n_after(base, 10);
        assert_eq!(nexts.len(), 10);
        let prevs: Vec<i64> = sched.prev_n_before(base, 10);
        assert_eq!(prevs.len(), 10);
        let mut pcur: i64 = base;
        for &ts in &prevs {
            assert!(ts < pcur);
            assert!(sched.matches_unix_secs(ts));
            pcur = ts;
        }
    }
    let impossible: CronSchedule = CronSchedule::parse("0 0 31 2 *").unwrap();
    assert!(impossible.prev_n_before(base, 4).is_empty());
    let daily_930: CronSchedule = CronSchedule::parse("30 9 * * *").unwrap();
    assert_eq!(daily_930.next_after(0), Some(9 * 3600 + 30 * 60));
    assert_eq!(
        daily_930.next_after(9 * 3600 + 30 * 60 - 1),
        Some(9 * 3600 + 30 * 60)
    );
    assert_eq!(
        daily_930.prev_before(100),
        Some(9 * 3600 + 30 * 60 - 86_400)
    );
    assert_eq!(
        daily_930.prev_before(9 * 3600 + 30 * 60 + 1),
        Some(9 * 3600 + 30 * 60)
    );
    let sec15: CronSchedule = CronSchedule::parse("15 * * * * *").unwrap();
    assert_eq!(sec15.next_after(0), Some(15));
    assert_eq!(sec15.prev_before(10), Some(-45));
    assert_eq!(sec15.prev_before(20), Some(15));
    let sec_non_uniform_off: CronSchedule = CronSchedule::parse("5,10 * * * * *").unwrap();
    assert_eq!(sec_non_uniform_off.next_after(10), Some(65));
    let non_uniform_daily_wrap: CronSchedule = CronSchedule::parse("5,17 8,14 * * *").unwrap();
    assert_eq!(
        non_uniform_daily_wrap.next_after(23 * 3600 + 55 * 60),
        Some(86_400 + 8 * 3600 + 5 * 60)
    );
    let every_5m: CronSchedule = CronSchedule::parse("*/5 * * * *").unwrap();
    assert_eq!(every_5m.prev_before(0), Some(-300));
    let sec_hour_9: CronSchedule = CronSchedule::parse("*/5 * 9 * * *").unwrap();
    assert!(sec_hour_9.matches_unix_secs(9 * 3600 + 5));
}

#[test]
fn test_cron_prev_n_before_stateful_cursor_exact_parity() {
    let patterns: [&str; 12] = [
        "30 9 * * 1-5",
        "0 8 * * 0",
        "15,45 9,17 * * 1-5",
        "15,45 8,14 * * *",
        "10,40 15,45 8,14 * * *",
        "10,40 15,45 8,14 * * 1-5",
        "0 9 31 * *",
        "0 9 15 1,6 *",
        "0 9 15 * 1",
        "0 9 * 1,3,12 5",
        "0 9 31 2,4,6 1",
        "5,25,50 10,30 6,18 1,15 * *",
    ];
    let anchors: [i64; 3] = [
        UtcDateTime::days_from_civil(2026, 3, 15) * 86_400 + 300,
        UtcDateTime::days_from_civil(2026, 1, 1) * 86_400 + 60,
        -86_400 * 5 - 123,
    ];
    for &pat in &patterns {
        let sched: CronSchedule = CronSchedule::parse(pat).unwrap();
        for &anchor in &anchors {
            for &count in &[0usize, 1, 2, 3, 5, 12] {
                let got: Vec<i64> = sched.prev_n_before(anchor, count);
                let mut expected: Vec<i64> = Vec::with_capacity(count);
                let mut cur: i64 = anchor;
                let mut k: usize = 0;
                while k < count {
                    let Some(p) = sched.prev_before(cur) else {
                        break;
                    };
                    expected.push(p);
                    cur = p;
                    k += 1;
                }
                assert_eq!(got, expected);
            }
        }
    }
    let non_uni_day: CronSchedule = CronSchedule::parse("15,45 8,14 * * *").unwrap();
    let midnight_plus_5m: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 300;
    let prev_day_ts: i64 = non_uni_day.prev_before(midnight_plus_5m).unwrap();
    assert_eq!(
        prev_day_ts,
        UtcDateTime::days_from_civil(2026, 6, 14) * 86_400 + 14 * 3600 + 45 * 60
    );
    let mid_hour_prev: i64 = non_uni_day
        .prev_before(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 14 * 3600 + 5 * 60)
        .unwrap();
    assert_eq!(
        mid_hour_prev,
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 8 * 3600 + 45 * 60
    );
}

#[test]
fn test_cron_next_n_into_simd_uniform_and_multi_hm_weekdays() {
    let base: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 12 * 3600 + 5 * 60;
    let uniform: CronSchedule = CronSchedule::parse("*/5 * * * *").unwrap();
    let mut out: Vec<i64> = Vec::new();
    for &n in &[0usize, 1, 5, 9, 17, 64, 1024] {
        uniform.next_n_into(base, n, &mut out);
        assert_eq!(out.len(), n);
        let mut cur: i64 = base;
        for &ts in &out {
            assert_eq!(ts, uniform.next_after(cur).unwrap());
            cur = ts;
        }
    }
    let biz: CronSchedule = CronSchedule::parse("0,15,30,45 9-17 * * 1-5").unwrap();
    let anchors: [i64; 3] = [
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 12 * 3600 + 5 * 60,
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 17 * 3600 + 40 * 60,
        UtcDateTime::days_from_civil(2026, 6, 19) * 86_400 + 20 * 3600,
    ];
    for &anchor in &anchors {
        for &n in &[16usize, 17, 37, 100, 1024] {
            biz.next_n_into(anchor, n, &mut out);
            assert_eq!(out.len(), n);
            let mut cur: i64 = anchor;
            for &ts in &out {
                assert_eq!(ts, biz.next_after(cur).unwrap());
                cur = ts;
            }
        }
    }
    let odd_per_day: CronSchedule = CronSchedule::parse("0,20,40 9,13,17 * * 1,3,5").unwrap();
    odd_per_day.next_n_into(base, 40, &mut out);
    assert_eq!(out.len(), 40);
    let mut cur: i64 = base;
    for &ts in &out {
        assert_eq!(ts, odd_per_day.next_after(cur).unwrap());
        cur = ts;
    }
    let dense_day: CronSchedule = CronSchedule::parse("*/2 * * * 1-5").unwrap();
    dense_day.next_n_into(base, 32, &mut out);
    assert_eq!(out.len(), 32);
    let mut dcur: i64 = base;
    for &ts in &out {
        assert_eq!(ts, dense_day.next_after(dcur).unwrap());
        dcur = ts;
    }
}

#[test]
fn test_cron_prev_n_and_six_field_subminute_simd_streaming() {
    let mut out: Vec<i64> = Vec::new();
    let biz: CronSchedule = CronSchedule::parse("0,15,30,45 9-17 * * 1-5").unwrap();
    let anchors: [i64; 3] = [
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 12 * 3600 + 5 * 60,
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 9 * 3600 + 5,
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 8 * 3600,
    ];
    for &anchor in &anchors {
        for &n in &[16usize, 17, 37, 256] {
            biz.prev_n_before_into(anchor, n, &mut out);
            assert_eq!(out.len(), n);
            let mut cur: i64 = anchor;
            for &ts in &out {
                assert_eq!(ts, biz.prev_before(cur).unwrap());
                cur = ts;
            }
        }
    }
    let six_daily: CronSchedule = CronSchedule::parse("0,30 0,30 9,12,15 * * 1,3,5").unwrap();
    let six_hourly: CronSchedule = CronSchedule::parse("0,15,30,45 */5 9-17 * * 1-5").unwrap();
    let six_dense: CronSchedule = CronSchedule::parse("*/1 */2 9-17 * * 1-5").unwrap();
    let six_single: CronSchedule = CronSchedule::parse("30 15 9 * * 1-5").unwrap();
    let test_anchors: [i64; 4] = [
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 12 * 3600 + 5 * 60 + 10,
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 9 * 3600 + 1,
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 17 * 3600 + 55 * 60 + 44,
        UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 17 * 3600 + 59 * 60 + 50,
    ];
    for sched in [&six_daily, &six_hourly, &six_dense, &six_single] {
        for &anchor in &test_anchors {
            for &n in &[16usize, 65] {
                sched.next_n_after_into(anchor, n, &mut out);
                assert_eq!(out.len(), n);
                let mut fcur: i64 = anchor;
                for &ts in &out {
                    assert_eq!(ts, sched.next_after(fcur).unwrap());
                    fcur = ts;
                }
                sched.prev_n_before_into(anchor, n, &mut out);
                assert_eq!(out.len(), n);
                let mut bcur: i64 = anchor;
                for &ts in &out {
                    assert_eq!(ts, sched.prev_before(bcur).unwrap());
                    bcur = ts;
                }
            }
        }
    }
    let anchor_wd: i64 = UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 8 * 3600;
    for pat in [
        "0 9 * * 1",
        "0 9 * * 1,4",
        "0 9 * * 1,3,5",
        "0 9 * * 1,2,4,5",
        "0 9 * * 1-5",
        "0 9 * * 1-6",
        "30 15 9 * * *",
    ] {
        let s: CronSchedule = CronSchedule::parse(pat).unwrap();
        s.next_n_into(anchor_wd, 35, &mut out);
        assert_eq!(out.len(), 35);
        let mut fcur: i64 = anchor_wd;
        for &ts in &out {
            assert_eq!(ts, s.next_after(fcur).unwrap());
            fcur = ts;
        }
        s.prev_n_before_into(anchor_wd, 35, &mut out);
        assert_eq!(out.len(), 35);
        let mut bcur: i64 = anchor_wd;
        for &ts in &out {
            assert_eq!(ts, s.prev_before(bcur).unwrap());
            bcur = ts;
        }
    }
    let dense_fri: CronSchedule = CronSchedule::parse("*/5 * * * 5").unwrap();
    let fri_late: i64 = UtcDateTime::days_from_civil(2026, 6, 19) * 86_400 + 23 * 3600 + 40 * 60;
    dense_fri.next_n_into(fri_late, 8, &mut out);
    assert_eq!(out.len(), 8);
    let mut fcur: i64 = fri_late;
    for &ts in &out {
        assert_eq!(ts, dense_fri.next_after(fcur).unwrap());
        fcur = ts;
    }
}

#[test]
fn test_cron_swar_short_parse_eaf_calendar_and_uniform_matches_r56() {
    let mut day: i64 = 0;
    while day <= 47_481 {
        let (y, m, d): (i32, u8, u8) = UtcDateTime::civil_from_days(day);
        assert_eq!(UtcDateTime::days_from_civil(y, m, d), day);
        day += 1;
    }
    assert!(
        CronSchedule::parse("0 0 * * 7")
            .unwrap()
            .matches_unix_secs(UtcDateTime::days_from_civil(2026, 6, 14) * 86_400)
    );
    assert!(CronSchedule::parse("0 0 0 * *").is_err());
    assert!(CronSchedule::parse("0 0 1 1 8").is_err());
    assert!(CronSchedule::parse("0 0 * * 7,1").is_ok());
    assert!(CronSchedule::parse("0 0 0,1 * *").is_err());
    assert!(CronSchedule::parse("0\t0\t0\t1\t1\t*").is_ok());
    assert!(CronSchedule::parse("0\t0\t0\t1\t1\t*\t*").is_err());
    assert!(CronSchedule::parse("x 0 * * *").is_err());
    assert!(CronSchedule::parse("60 0 * * *").is_err());
    assert!(CronSchedule::parse("0 0 00 * *").is_err());
    assert!(CronSchedule::parse("0\t0 * * *").is_ok());
    assert!(CronSchedule::parse("0  0 * * *").is_ok());
    assert!(CronSchedule::parse("0 0 * *").is_err());
    let uni_5f: CronSchedule = CronSchedule::parse("*/5 * * * *").unwrap();
    assert!(uni_5f.matches_unix_secs(0));
    assert!(!uni_5f.matches_unix_secs(1));
    assert!(!uni_5f.matches_unix_secs(4));
    assert!(!uni_5f.matches_unix_secs(60));
    assert!(uni_5f.matches_unix_secs(300));
    assert!(uni_5f.matches_unix_secs(-300));
    assert!(!uni_5f.matches_unix_secs(-1));
    let uni_6f: CronSchedule = CronSchedule::parse("*/10 * * * * *").unwrap();
    assert!(uni_6f.matches_unix_secs(0));
    assert!(uni_6f.matches_unix_secs(10));
    assert!(!uni_6f.matches_unix_secs(11));
    assert!(uni_6f.matches_unix_secs(-10));
    assert!(!uni_6f.matches_unix_secs(-9));
    let wday_5f: CronSchedule = CronSchedule::parse("0 9 * * 1-5").unwrap();
    assert!(!wday_5f.matches_unix_secs(1));
    assert!(!wday_5f.matches_unix_secs(4));
    assert!(!wday_5f.matches_unix_secs(60));
    assert!(
        wday_5f.matches_unix_secs(UtcDateTime::days_from_civil(2026, 6, 15) * 86_400 + 9 * 3600)
    );
}

#[test]
fn test_cron_calendar_simd_streaming_and_general_fallback_r59() {
    let base_2024: i64 = UtcDateTime::days_from_civil(2024, 1, 1) * 86_400;
    let base_2028: i64 = UtcDateTime::days_from_civil(2028, 12, 31) * 86_400;
    let cases: [(&str, usize); 9] = [
        ("0 9 1,15 * *", 40),
        ("0 9 29 2 *", 6),
        ("0 9 30 2,4 *", 12),
        ("0 9 15 1,4,7,10 MON", 40),
        ("0 9 * 1,6 MON", 40),
        ("*/30 9-11 1,15 * *", 48),
        ("0,30 15,45 9,10 15 1,4,7,10 MON", 96),
        ("0,30 15,45 9,10 30 2,4 *", 40),
        ("0,30 15,45 9,10 15 * *", 8),
    ];
    let mut out_fwd: Vec<i64> = Vec::new();
    let mut out_bwd: Vec<i64> = Vec::new();
    for (expr, count) in cases {
        let sched: CronSchedule = CronSchedule::parse(expr).unwrap();
        sched.next_n_after_into(base_2024, count, &mut out_fwd);
        assert_eq!(out_fwd.len(), count);
        let mut expected_fwd: Vec<i64> = Vec::with_capacity(count);
        let mut cur: i64 = base_2024;
        for _ in 0..count {
            let nxt: i64 = sched.next_after(cur).unwrap();
            expected_fwd.push(nxt);
            cur = nxt;
        }
        assert_eq!(out_fwd, expected_fwd);
        sched.prev_n_before_into(base_2028, count, &mut out_bwd);
        assert_eq!(out_bwd.len(), count);
        let mut expected_bwd: Vec<i64> = Vec::with_capacity(count);
        let mut pcur: i64 = base_2028;
        for _ in 0..count {
            let prv: i64 = sched.prev_before(pcur).unwrap();
            expected_bwd.push(prv);
            pcur = prv;
        }
        assert_eq!(out_bwd, expected_bwd);
    }
    let small_multi_dom: CronSchedule = CronSchedule::parse("0,30 9,10 30 2,4 *").unwrap();
    let mut small_out: Vec<i64> = Vec::new();
    small_multi_dom.next_n_after_into(base_2024, 12, &mut small_out);
    assert_eq!(small_out.len(), 12);
    small_multi_dom.prev_n_before_into(base_2028, 12, &mut small_out);
    assert_eq!(small_out.len(), 12);
    let small_multi_wd: CronSchedule = CronSchedule::parse("0,30 9,10 15 1,4 MON").unwrap();
    small_multi_wd.next_n_after_into(base_2024, 12, &mut small_out);
    assert_eq!(small_out.len(), 12);
    small_multi_wd.prev_n_before_into(base_2028, 12, &mut small_out);
    assert_eq!(small_out.len(), 12);
    let small_multi_6f: CronSchedule = CronSchedule::parse("0,30 0,30 9,10 15 1,12 *").unwrap();
    small_multi_6f.next_n_after_into(base_2024, 14, &mut small_out);
    assert_eq!(small_out.len(), 14);
    small_multi_6f.prev_n_before_into(base_2028, 14, &mut small_out);
    assert_eq!(small_out.len(), 14);
    let mid_day_start: i64 = UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 1800;
    let multi_mid: CronSchedule = CronSchedule::parse("*/30 9-11 1,15 * *").unwrap();
    multi_mid.next_n_after_into(mid_day_start, 20, &mut out_fwd);
    assert_eq!(out_fwd.len(), 20);
    multi_mid.prev_n_before_into(mid_day_start, 20, &mut out_bwd);
    assert_eq!(out_bwd.len(), 20);
    let last_slot_fwd: i64 = UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 11 * 3600 + 60;
    multi_mid.next_n_after_into(last_slot_fwd, 20, &mut out_fwd);
    assert_eq!(out_fwd.len(), 20);
    let first_slot_bwd: i64 = UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 60;
    multi_mid.prev_n_before_into(first_slot_bwd, 20, &mut out_bwd);
    assert_eq!(out_bwd.len(), 20);
    let same_day_fill: CronSchedule = CronSchedule::parse("*/30 0-15 1 * *").unwrap();
    same_day_fill.next_n_after_into(base_2024 - 1, 16, &mut out_fwd);
    assert_eq!(out_fwd.len(), 16);
    same_day_fill.prev_n_before_into(
        UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 20 * 3600,
        16,
        &mut out_bwd,
    );
    assert_eq!(out_bwd.len(), 16);
    let dense_cal: CronSchedule = CronSchedule::parse("*/5 * 1 1,4,7,10 MON").unwrap();
    let jan_last_mon: i64 = UtcDateTime::days_from_civil(2024, 1, 29) * 86_400 + 22 * 3600;
    dense_cal.next_n_after_into(jan_last_mon, 320, &mut out_fwd);
    assert_eq!(out_fwd.len(), 320);
    let oct_first_mon: i64 = UtcDateTime::days_from_civil(2028, 10, 2) * 86_400 + 2 * 3600;
    dense_cal.prev_n_before_into(oct_first_mon, 320, &mut out_bwd);
    assert_eq!(out_bwd.len(), 320);
}

#[test]
fn test_cron_short_step_range_and_general_step_paths_r61() {
    for ok_expr in [
        "*/1 * * * *",
        "*/5 */2 */3 */4 */2",
        "1-5 2-6 1-9 1-9 1-6",
        "0 0 * * 0-7",
        "*/10 */12 */15 */10 */10",
        "*/59 */23 * * *",
        "*/60 * * * *",
        "8-18 0-23 1-15 1-12 *",
        "0 0 * * 0-07",
        "0-59/5 0-23/2 * * *",
        "0-59/60 0-23/24 * * *",
    ] {
        assert!(CronSchedule::parse(ok_expr).is_ok());
    }
    for bad_expr in [
        "*/0 * * * *",
        "*/a * * * *",
        "*a5 * * * *",
        "a-5 * * * *",
        "1-a * * * *",
        "0 0 0-5 * *",
        "5-2 * * * *",
        "0 0 * * 1-9",
        "*/00 * * * *",
        "*/a5 * * * *",
        "*/5a * * * *",
        "*123 * * * *",
        "a-10 * * * *",
        "1-a0 * * * *",
        "1-1a * * * *",
        "0 0 0-10 * *",
        "0 1-25 * * *",
        "9-05 * * * *",
    ] {
        assert!(CronSchedule::parse(bad_expr).is_err());
    }
}

#[test]
fn test_cron_simd33_64_named_ranges_dd_dd_and_numeric_lists_r63() {
    for ok_expr in [
        "0 0,15,30,45 9-17 * JAN-DEC MON-FRI",
        "0 0,5,10,15,20,25,30,35,40,45,50,55 10-20 10-25 10-12 1-5",
        "0\t0,15,30,45 9-17 * JAN-DEC MON-FRI",
        "0 10-20 10-25 10-12 MON",
        "0 0 * JAN MON-FRI",
        "0 0 * JAN,MAR MON,WED",
        "0 0 * * 1,7",
        "0 0 * * 7-7",
        "0,15,30,45 09-17 * JAN-DEC MON-FRI",
        "1-2/3 0 * * *",
        "1,2-5 0 * * *",
    ] {
        assert!(CronSchedule::parse(ok_expr).is_ok());
    }
    for bad_expr in [
        "1,2, 0 * * *",
        "1,a 0 * * *",
        "1,99 0 * * *",
        "1,100 0 * * *",
        "1a-20 0 * * *",
        "10-2a 0 * * *",
        "00-99 0 * * *",
        "20-10 0 * * *",
        "0 0 * JAN-FOO *",
        "0 0 * DEC-JAN *",
        "0 0 * * FRI-MON",
        "0 0 * * FOO-BAR",
        "0 0 * FOO *",
        "0 0 * * FOO",
        "0 0 00-10 * *",
        "foo-bar * * * *",
    ] {
        assert!(CronSchedule::parse(bad_expr).is_err());
    }
}

#[test]
fn test_cron_calendar_hourly_simd_streaming_r66() {
    let mut out_fwd: Vec<i64> = Vec::new();
    let mut out_bwd: Vec<i64> = Vec::new();
    let cases: [(&str, i64, i64, usize); 8] = [
        (
            "*/5 * 1-15 * *",
            UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 2 * 3600 + 12 * 60,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 22 * 3600 + 48 * 60,
            600,
        ),
        (
            "*/5 * 1-15 * *",
            UtcDateTime::days_from_civil(2024, 1, 10) * 86_400 + 2 * 3600 + 12 * 60,
            UtcDateTime::days_from_civil(2024, 1, 10) * 86_400 + 23 * 3600 + 55 * 60,
            20,
        ),
        (
            "*/15 * * 1-15 * *",
            UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 3600,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 3600,
            20,
        ),
        (
            "*/5 * 30 2,4 *",
            UtcDateTime::days_from_civil(2024, 1, 1) * 86_400,
            UtcDateTime::days_from_civil(2025, 12, 31) * 86_400,
            600,
        ),
        (
            "*/5 * 15 1,12 MON",
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 23 * 3600 + 50 * 60,
            UtcDateTime::days_from_civil(2025, 1, 2) * 86_400,
            600,
        ),
        (
            "0,30 */2 * 1 1,12 *",
            UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 23 * 3600 + 55 * 60,
            UtcDateTime::days_from_civil(2025, 1, 1) * 86_400 + 20 * 60,
            40,
        ),
        (
            "*/2 * 1 * *",
            UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 10 * 60,
            UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 50 * 60,
            16,
        ),
        (
            "*/5 * 1 * *",
            UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 58 * 60,
            UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 2 * 3600 + 2 * 60,
            24,
        ),
    ];
    for (expr, fwd_start, bwd_start, count) in cases {
        let sched: CronSchedule = CronSchedule::parse(expr).unwrap();
        sched.next_n_after_into(fwd_start, count, &mut out_fwd);
        assert_eq!(out_fwd.len(), count);
        let mut fcur: i64 = fwd_start;
        for &ts in &out_fwd {
            assert_eq!(ts, sched.next_after(fcur).unwrap());
            fcur = ts;
        }
        sched.prev_n_before_into(bwd_start, count, &mut out_bwd);
        assert_eq!(out_bwd.len(), count);
        let mut bcur: i64 = bwd_start;
        for &ts in &out_bwd {
            assert_eq!(ts, sched.prev_before(bcur).unwrap());
            bcur = ts;
        }
    }
}

#[test]
fn test_cron_minutely_simd_6field_r67() {
    let mut out_fwd: Vec<i64> = Vec::new();
    let mut out_bwd: Vec<i64> = Vec::new();
    let cases: [(&str, i64, i64, usize); 17] = [
        (
            "*/2 * 9,10 * * 1,5",
            UtcDateTime::days_from_civil(2024, 1, 5) * 86_400 + 9 * 3600,
            UtcDateTime::days_from_civil(2024, 1, 5) * 86_400 + 10 * 3600 + 58,
            16,
        ),
        (
            "*/5 * 9,10 15 1 *",
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 54,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 59 * 60 + 1,
            20,
        ),
        (
            "*/5 * 9,10,11 15 1 *",
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 11 * 3600 + 1,
            40,
        ),
        (
            "*/5 * 9,10,11 * * 1,5",
            UtcDateTime::days_from_civil(2024, 1, 5) * 86_400 + 9 * 3600 + 59 * 60 + 50,
            UtcDateTime::days_from_civil(2024, 1, 5) * 86_400 + 11 * 3600 + 5,
            750,
        ),
        (
            "*/5 * 9,10 * * 1,5",
            UtcDateTime::days_from_civil(2024, 1, 5) * 86_400 + 10 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 1, 8) * 86_400 + 9 * 3600 + 1,
            1500,
        ),
        (
            "*/5 * 9,10 * * 1,5",
            UtcDateTime::days_from_civil(2024, 1, 5) * 86_400 + 9 * 3600 + 59 * 60 + 50,
            UtcDateTime::days_from_civil(2024, 1, 5) * 86_400 + 10 * 3600 + 5,
            40,
        ),
        (
            "*/2 * 9 15 1 *",
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 58,
            16,
        ),
        (
            "*/5 * 9,10,11 14,15 1 *",
            UtcDateTime::days_from_civil(2024, 1, 14) * 86_400 + 9 * 3600 + 58 * 60,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 11 * 3600 + 60 + 55,
            2300,
        ),
        (
            "*/5 * 9,10 15 1 *",
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 59 * 60 + 50,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 10 * 3600 + 5,
            40,
        ),
        (
            "*/5 * 9 15 1 *",
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 59 * 60 + 55,
            5,
        ),
        (
            "*/5 * 9 14,15 1 *",
            UtcDateTime::days_from_civil(2024, 1, 14) * 86_400 + 9 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 1,
            40,
        ),
        (
            "*/5 * 9 31 1,2,3 *",
            UtcDateTime::days_from_civil(2024, 1, 31) * 86_400 + 9 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 3, 31) * 86_400 + 9 * 3600 + 1,
            40,
        ),
        (
            "*/5 * 9 31 1,12 *",
            UtcDateTime::days_from_civil(2024, 12, 31) * 86_400 + 9 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 1, 31) * 86_400 + 9 * 3600 + 1,
            40,
        ),
        (
            "*/5 * 9,10 31 1,2,12 1-5",
            UtcDateTime::days_from_civil(2024, 12, 31) * 86_400 + 10 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 1, 31) * 86_400 + 9 * 3600 + 1,
            40,
        ),
        (
            "*/5 * 9 * 1,3 1-5",
            UtcDateTime::days_from_civil(2024, 1, 31) * 86_400 + 9 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 3, 1) * 86_400 + 9 * 3600 + 1,
            40,
        ),
        (
            "*/5 * 9 30 2,4 1-5",
            UtcDateTime::days_from_civil(2024, 4, 30) * 86_400 + 9 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 4, 30) * 86_400 + 9 * 3600 + 1,
            40,
        ),
        (
            "*/5 * 9 14,15 1 1-5",
            UtcDateTime::days_from_civil(2024, 1, 14) * 86_400 + 9 * 3600 + 59 * 60 + 54,
            UtcDateTime::days_from_civil(2024, 1, 15) * 86_400 + 9 * 3600 + 1,
            40,
        ),
    ];
    for (expr, fwd_start, bwd_start, count) in cases {
        let sched: CronSchedule = CronSchedule::parse(expr).unwrap();
        sched.next_n_after_into(fwd_start, count, &mut out_fwd);
        assert_eq!(out_fwd.len(), count);
        let mut fcur: i64 = fwd_start;
        for &ts in &out_fwd {
            assert_eq!(ts, sched.next_after(fcur).unwrap());
            fcur = ts;
        }
        sched.prev_n_before_into(bwd_start, count, &mut out_bwd);
        assert_eq!(out_bwd.len(), count);
        let mut bcur: i64 = bwd_start;
        for &ts in &out_bwd {
            assert_eq!(ts, sched.prev_before(bcur).unwrap());
            bcur = ts;
        }
    }
}

#[test]
fn test_cron_calendar_contiguous_simd_and_display_r73() {
    let mut out_fwd: Vec<i64> = Vec::new();
    let mut out_bwd: Vec<i64> = Vec::new();
    let start: i64 = UtcDateTime::days_from_civil(2024, 1, 1) * 86_400;
    let end: i64 = UtcDateTime::days_from_civil(2025, 1, 1) * 86_400;
    for expr in ["0 9 * 1,6,12 *", "0 9 1-3 1,6 *", "0 9 1,10,20 1,6 *"] {
        let sched: CronSchedule = CronSchedule::parse(expr).unwrap();
        sched.next_n_after_into(start, 64, &mut out_fwd);
        assert_eq!(out_fwd.len(), 64);
        let mut cur: i64 = start;
        for &ts in &out_fwd {
            assert_eq!(ts, sched.next_after(cur).unwrap());
            cur = ts;
        }
        sched.prev_n_before_into(end, 64, &mut out_bwd);
        assert_eq!(out_bwd.len(), 64);
        let mut pcur: i64 = end;
        for &ts in &out_bwd {
            assert_eq!(ts, sched.prev_before(pcur).unwrap());
            pcur = ts;
        }
    }
    let dt_leap: UtcDateTime = UtcDateTime::from_unix_secs(1_709_208_345);
    assert_eq!(format!("{dt_leap}"), "2024-02-29T12:05:45Z");
    let dt_epoch: UtcDateTime = UtcDateTime::from_unix_secs(0);
    assert_eq!(format!("{dt_epoch}"), "1970-01-01T00:00:00Z");
}

#[test]
fn test_cron_periodic_general_simd_calendar_and_hourly_r75() {
    let mut out_fwd: Vec<i64> = Vec::new();
    let mut out_bwd: Vec<i64> = Vec::new();
    let t0: i64 = UtcDateTime::days_from_civil(2024, 3, 10) * 86_400 + 12 * 3600 + 345;
    let cases: [(&str, usize); 14] = [
        ("0 9,17 * * *", 45),
        ("0 8,12,16 * * *", 47),
        ("0 1,3,5,7,9 * * *", 43),
        ("0 1,2,3,4,5,6,7,8,9 * * *", 49),
        ("0 9,17 * * 1-4", 45),
        ("0 9,17 * * 1-5", 45),
        ("0 9,17 * * 1-6", 45),
        ("0 9,12,17 * * 1-5", 47),
        ("0,30 9-17 * * 1-5", 32),
        ("0 9,17 1-15 * *", 90),
        ("0 9,17 1-3 * *", 40),
        ("0 9,17 1,10,20 * *", 40),
        ("*/5 * * * *", 60),
        ("0,5,10,15,20,25,30,35,40 * * * *", 50),
    ];
    for (expr, count) in cases {
        let sched: CronSchedule = CronSchedule::parse(expr).unwrap();
        sched.next_n_after_into(t0, count, &mut out_fwd);
        assert_eq!(out_fwd.len(), count);
        let mut cur: i64 = t0;
        for &ts in &out_fwd {
            assert_eq!(ts, sched.next_after(cur).unwrap());
            cur = ts;
        }
        sched.prev_n_before_into(t0, count, &mut out_bwd);
        assert_eq!(out_bwd.len(), count);
        let mut pcur: i64 = t0;
        for &ts in &out_bwd {
            assert_eq!(ts, sched.prev_before(pcur).unwrap());
            pcur = ts;
        }
    }
    let hourly_edge_cases: [(&str, usize); 9] = [
        ("0,30 0-7 * * *", 40),
        ("0,5,15,20,30,35,45,50 * * * *", 20),
        ("0,5,15,20,30,35,45,50 * * * *", 40),
        ("0,1,2,3,4,5,6 * * * *", 60),
        ("*/2 0-10 * * *", 40),
        ("*/5 0-23 * * 1-5", 40),
        ("0,10,20,30,45 * * * * *", 40),
        ("0 9,17 31 1,2,12 *", 8),
        ("0 9,17 * 1,2,12 1-5", 8),
    ];
    for (expr, count) in hourly_edge_cases {
        let sched: CronSchedule = CronSchedule::parse(expr).unwrap();
        sched.next_n_after_into(t0, count, &mut out_fwd);
        assert_eq!(out_fwd.len(), count);
        let mut cur: i64 = t0;
        for &ts in &out_fwd {
            assert_eq!(ts, sched.next_after(cur).unwrap());
            cur = ts;
        }
        sched.prev_n_before_into(t0, count, &mut out_bwd);
        assert_eq!(out_bwd.len(), count);
        let mut pcur: i64 = t0;
        for &ts in &out_bwd {
            assert_eq!(ts, sched.prev_before(pcur).unwrap());
            pcur = ts;
        }
    }
    let cal_fwd_t: i64 = UtcDateTime::days_from_civil(2024, 1, 31) * 86_400 + 10 * 3600;
    let cal_bwd_t: i64 = UtcDateTime::days_from_civil(2024, 2, 1) * 86_400 + 10 * 3600;
    for expr in [
        "0 9,17 31 1,2,3 *",
        "0 9,17 31 1,2,12 *",
        "0 9,17 31 1,2,12 1-5",
        "0 9,17 * 1,2,12 1-5",
    ] {
        let sched: CronSchedule = CronSchedule::parse(expr).unwrap();
        sched.next_n_after_into(cal_fwd_t, 8, &mut out_fwd);
        assert_eq!(out_fwd.len(), 8);
        let mut cur: i64 = cal_fwd_t;
        for &ts in &out_fwd {
            assert_eq!(ts, sched.next_after(cur).unwrap());
            cur = ts;
        }
        sched.prev_n_before_into(cal_bwd_t, 8, &mut out_bwd);
        assert_eq!(out_bwd.len(), 8);
        let mut pcur: i64 = cal_bwd_t;
        for &ts in &out_bwd {
            assert_eq!(ts, sched.prev_before(pcur).unwrap());
            pcur = ts;
        }
    }
}

#[test]
fn test_cron_name_list_fast_and_general_stepped_ranges_r80() {
    let named: CronSchedule = CronSchedule::parse("0 9 * JAN,APR,JUL,OCT MON,WED,FRI").unwrap();
    assert!(named.matches_unix_secs(UtcDateTime::days_from_civil(2026, 1, 5) * 86_400 + 9 * 3600));
    assert!(!named.matches_unix_secs(UtcDateTime::days_from_civil(2026, 2, 2) * 86_400 + 9 * 3600));
    assert!(CronSchedule::parse("0 9 * * MON,XYZ,FRI").is_err());
    let mixed_name: CronSchedule = CronSchedule::parse("0 9 * * MON,WED-FRI").unwrap();
    assert!(
        mixed_name.matches_unix_secs(UtcDateTime::days_from_civil(2026, 1, 8) * 86_400 + 9 * 3600)
    );
    let stepped: CronSchedule = CronSchedule::parse("5-55/5 9-17/2 1-31/2 1-12/3 1-5/2").unwrap();
    assert!(
        stepped
            .matches_unix_secs(UtcDateTime::days_from_civil(2026, 1, 5) * 86_400 + 9 * 3600 + 300)
    );
    let large_step: CronSchedule = CronSchedule::parse("5-55/65 * * * *").unwrap();
    assert!(large_step.matches_unix_secs(300));
    assert!(!large_step.matches_unix_secs(600));
    let sun7_step: CronSchedule = CronSchedule::parse("0 0 * * 1-7/2").unwrap();
    assert!(sun7_step.matches_unix_secs(UtcDateTime::days_from_civil(2026, 1, 4) * 86_400));
    assert!(!sun7_step.matches_unix_secs(UtcDateTime::days_from_civil(2026, 1, 6) * 86_400));
}

#[test]
fn test_cron_cal_hourly_contiguous_simd_next_and_prev_r81() {
    let cal_contig: CronSchedule = CronSchedule::parse("0 */5 * 1-20 1-6 *").unwrap();
    let cal_sparse: CronSchedule = CronSchedule::parse("0 */5 * 1,5,10,15 1-6 *").unwrap();
    let start_next: i64 = UtcDateTime::days_from_civil(2026, 1, 1) * 86_400;
    let start_prev: i64 = UtcDateTime::days_from_civil(2026, 6, 25) * 86_400;
    let mut batch: Vec<i64> = Vec::new();
    for sched in [&cal_contig, &cal_sparse] {
        for &count in &[3usize, 12, 120, 600] {
            sched.next_n_after_into(start_next, count, &mut batch);
            assert_eq!(batch.len(), count);
            let mut cur: i64 = start_next;
            for &ts in &batch {
                let exp: i64 = sched.next_after(cur).unwrap();
                assert_eq!(ts, exp);
                cur = ts;
            }
            sched.prev_n_before_into(start_prev, count, &mut batch);
            assert_eq!(batch.len(), count);
            let mut pcur: i64 = start_prev;
            for &ts in &batch {
                let exp: i64 = sched.prev_before(pcur).unwrap();
                assert_eq!(ts, exp);
                pcur = ts;
            }
        }
    }
}

#[test]
fn test_cron_minutely_hierarchical_simd_r84() {
    let s_all: CronSchedule = CronSchedule::parse("0,5,10,20,30,40,50 * * * * *").unwrap();
    let s_wk: CronSchedule = CronSchedule::parse("0,5,10,20,30,40,50 * 9-17 * * 1-5").unwrap();
    let s_noncontig: CronSchedule =
        CronSchedule::parse("0,5,10,15,20,25,30,35,40,45,50,55 0-20,25-59 0,2,4-10 * * 1,3,5")
            .unwrap();
    let s_cal_contig: CronSchedule =
        CronSchedule::parse("0,5,10,20,30,40,50 * 9-17 1-15 * *").unwrap();
    let s_cal_sparse: CronSchedule =
        CronSchedule::parse("0,5,10,20,30,40,50 * 9-17 1,3,5,7,9 * *").unwrap();
    let start_next: i64 = UtcDateTime::days_from_civil(2026, 1, 2) * 86_400 + 10 * 3_600 + 1815;
    let start_prev: i64 = UtcDateTime::days_from_civil(2026, 1, 15) * 86_400 + 14 * 3_600 + 1815;
    let mut batch: Vec<i64> = Vec::new();
    for sched in [&s_all, &s_wk, &s_noncontig, &s_cal_contig, &s_cal_sparse] {
        for &count in &[12usize, 600, 12_000] {
            sched.next_n_after_into(start_next, count, &mut batch);
            assert_eq!(batch.len(), count);
            let mut cur: i64 = start_next;
            let verify_n: usize = count.min(4_500);
            for &ts in &batch[..verify_n] {
                let exp: i64 = sched.next_after(cur).unwrap();
                assert_eq!(ts, exp);
                cur = ts;
            }
            if count > verify_n {
                let last_prev: i64 = batch[count - 2];
                assert_eq!(sched.next_after(last_prev).unwrap(), batch[count - 1]);
            }
            sched.prev_n_before_into(start_prev, count, &mut batch);
            assert_eq!(batch.len(), count);
            let mut pcur: i64 = start_prev;
            for &ts in &batch[..verify_n] {
                let exp: i64 = sched.prev_before(pcur).unwrap();
                assert_eq!(ts, exp);
                pcur = ts;
            }
            if count > verify_n {
                let last_prev: i64 = batch[count - 2];
                assert_eq!(sched.prev_before(last_prev).unwrap(), batch[count - 1]);
            }
        }
    }
    s_wk.next_n_after_into(start_next, 24_000, &mut batch);
    assert_eq!(batch.len(), 24_000);
    assert_eq!(sched_step_check(&s_wk, batch[23_998], true), batch[23_999]);
    s_wk.prev_n_before_into(start_prev + 86_400 * 14, 24_000, &mut batch);
    assert_eq!(batch.len(), 24_000);
    assert_eq!(sched_step_check(&s_wk, batch[23_998], false), batch[23_999]);
    s_all.next_n_after_into(start_next, 22_000, &mut batch);
    assert_eq!(batch.len(), 22_000);
    assert_eq!(sched_step_check(&s_all, batch[21_998], true), batch[21_999]);
    s_all.prev_n_before_into(start_prev, 22_000, &mut batch);
    assert_eq!(batch.len(), 22_000);
    assert_eq!(
        sched_step_check(&s_all, batch[21_998], false),
        batch[21_999]
    );
    let start_short_fwd: i64 =
        UtcDateTime::days_from_civil(2026, 1, 2) * 86_400 + 10 * 3_600 + 1815;
    s_all.next_n_after_into(start_short_fwd, 16, &mut batch);
    assert_eq!(batch.len(), 16);
    let mut cur_s: i64 = start_short_fwd;
    for &ts in &batch {
        cur_s = s_all.next_after(cur_s).unwrap();
        assert_eq!(ts, cur_s);
    }
    let start_short_prev: i64 =
        UtcDateTime::days_from_civil(2026, 1, 15) * 86_400 + 14 * 3_600 + 1835;
    s_all.prev_n_before_into(start_short_prev, 16, &mut batch);
    assert_eq!(batch.len(), 16);
    let mut pcur_s: i64 = start_short_prev;
    for &ts in &batch {
        pcur_s = s_all.prev_before(pcur_s).unwrap();
        assert_eq!(ts, pcur_s);
    }
}

fn sched_step_check(sched: &CronSchedule, ts: i64, forward: bool) -> i64 {
    if forward {
        sched.next_after(ts).unwrap()
    } else {
        sched.prev_before(ts).unwrap()
    }
}

#[test]
fn test_utc_datetime_fast_1970_2099_and_packed_display_r93() {
    let dt_epoch: UtcDateTime = UtcDateTime::from_unix_secs(0);
    assert_eq!(dt_epoch.to_string(), "1970-01-01T00:00:00Z");
    assert_eq!(dt_epoch.get_weekday(), 4);
    let dt_mar: UtcDateTime = UtcDateTime::from_unix_secs(
        UtcDateTime::days_from_civil(2026, 3, 15) * 86_400 + 13 * 3600 + 45 * 60 + 59,
    );
    assert_eq!(dt_mar.to_string(), "2026-03-15T13:45:59Z");
    let dt_max_fast: UtcDateTime = UtcDateTime::from_unix_secs(4_102_444_799);
    assert_eq!(dt_max_fast.to_string(), "2099-12-31T23:59:59Z");
    let dt_after_fast: UtcDateTime = UtcDateTime::from_unix_secs(4_102_444_800);
    assert_eq!(dt_after_fast.to_string(), "2100-01-01T00:00:00Z");
    let dt_neg: UtcDateTime = UtcDateTime::from_unix_secs(-86_400);
    assert_eq!(dt_neg.to_string(), "1969-12-31T00:00:00Z");
    let dt_far: UtcDateTime = UtcDateTime::from_unix_secs(253_402_300_800);
    assert_eq!(dt_far.to_string(), "10000-01-01T00:00:00Z");
}

#[test]
fn test_stepped_range_fast_and_calendar_small_batch_r99() {
    let cal: CronSchedule = CronSchedule::parse("0,15,30,45 9-17 1,15 1,4,7,10 *").unwrap();
    let mut out: Vec<i64> = Vec::new();
    let morning: i64 = UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 8 * 3600;
    cal.next_n_after_into(morning, 8, &mut out);
    assert_eq!(out.len(), 8);
    let mut cur: i64 = morning;
    for &ts in &out {
        cur = cal.next_after(cur).unwrap();
        assert_eq!(ts, cur);
    }
    let evening: i64 = UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 18 * 3600;
    cal.prev_n_before_into(evening, 8, &mut out);
    assert_eq!(out.len(), 8);
    let mut pcur: i64 = evening;
    for &ts in &out {
        pcur = cal.prev_before(pcur).unwrap();
        assert_eq!(ts, pcur);
    }
    let late: i64 = UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 17 * 3600 + 10 * 60;
    cal.next_n_after_into(late, 8, &mut out);
    assert_eq!(out.len(), 8);
    let early: i64 = UtcDateTime::days_from_civil(2024, 1, 1) * 86_400 + 9 * 3600 + 20 * 60;
    cal.prev_n_before_into(early, 8, &mut out);
    assert_eq!(out.len(), 8);
    assert!(CronSchedule::parse("10-50/15 * * * *").is_ok());
    assert!(CronSchedule::parse("0-59/60 * * * *").is_ok());
    assert!(CronSchedule::parse("0-59/65 * * * *").is_ok());
    assert!(CronSchedule::parse("0-5/1 * * * *").is_ok());
    assert!(CronSchedule::parse("1-5/100 * * * *").is_ok());
    for bad in [
        "a-5/2 * * * *",
        "1x-5/2 * * * *",
        "12x-5/2 * * * *",
        "1-5/ * * * *",
        "1-x/2 * * * *",
        "1-2x/2 * * * *",
        "1-23x2 * * * *",
        "1-23/ * * * *",
        "1-5/x * * * *",
        "1-5/1x * * * *",
        "1-5/x1 * * * *",
        "1-5/0 * * * *",
        "* * 0-5/2 * *",
        "0-65/5 * * * *",
        "10-5/2 * * * *",
    ] {
        assert!(CronSchedule::parse(bad).is_err(), "{bad}");
    }
}
