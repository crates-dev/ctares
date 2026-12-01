use super::*;

#[test]
fn test_cron_five_field_and_aliases() {
    let every5: CronSchedule = CronSchedule::parse("*/5 * * * *").unwrap();
    let t0: i64 = days_from_civil(2026, 6, 15) * 86_400 + 10 * 3600 + 2 * 60 + 30;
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
    let start: i64 = days_from_civil(2025, 1, 1) * 86_400;
    let hit: i64 = leap.next_after(start).unwrap();
    let dt: UtcDateTime = UtcDateTime::from_unix_secs(hit);
    assert_eq!(dt.get_year(), 2028);
    assert_eq!(dt.get_month(), 2);
    assert_eq!(dt.get_day(), 29);
    assert_eq!(dt.get_hour(), 8);
    assert_eq!(dt.get_minute(), 15);
    assert_eq!(dt.get_second(), 30);
    let mon_fri: CronSchedule = CronSchedule::parse("0 9 * * MON-FRI").unwrap();
    let sat: i64 = days_from_civil(2026, 6, 13) * 86_400 + 12 * 3600;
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
