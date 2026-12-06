use super::*;

pub(crate) const ALIAS_YEARLY: &str = "@yearly";
pub(crate) const ALIAS_ANNUALLY: &str = "@annually";
pub(crate) const ALIAS_MONTHLY: &str = "@monthly";
pub(crate) const ALIAS_WEEKLY: &str = "@weekly";
pub(crate) const ALIAS_DAILY: &str = "@daily";
pub(crate) const ALIAS_MIDNIGHT: &str = "@midnight";
pub(crate) const ALIAS_HOURLY: &str = "@hourly";
pub(crate) const MAX_SEARCH_YEARS: i32 = 100;

/// Full bitmask for allowed hours (`0..=23`).
pub(crate) const ALL_HOURS_MASK: u64 = (1u64 << 24) - 1;

/// Full bitmask for allowed days of month (`1..=31`).
pub(crate) const ALL_DAYS_MASK: u64 = ((1u64 << 31) - 1) << 1;

/// Full bitmask for allowed months (`1..=12`).
pub(crate) const ALL_MONTHS_MASK: u64 = ((1u64 << 12) - 1) << 1;

/// Full bitmask for allowed weekdays (`0..=6`).
pub(crate) const ALL_WEEKDAYS_MASK: u64 = (1u64 << 7) - 1;

/// Precompiled schedule for `@yearly` / `@annually` (`0 0 0 1 1 *`).
pub(crate) const SCHEDULE_YEARLY: CronSchedule = CronSchedule {
    seconds: 1,
    minutes: 1,
    hours: 1,
    days: 1u64 << 1,
    months: 1u64 << 1,
    weekdays: ALL_WEEKDAYS_MASK,
    day_restricted: true,
    weekday_restricted: false,
};

/// Precompiled schedule for `@monthly` (`0 0 0 1 * *`).
pub(crate) const SCHEDULE_MONTHLY: CronSchedule = CronSchedule {
    seconds: 1,
    minutes: 1,
    hours: 1,
    days: 1u64 << 1,
    months: ALL_MONTHS_MASK,
    weekdays: ALL_WEEKDAYS_MASK,
    day_restricted: true,
    weekday_restricted: false,
};

/// Precompiled schedule for `@weekly` (`0 0 0 * * 0`).
pub(crate) const SCHEDULE_WEEKLY: CronSchedule = CronSchedule {
    seconds: 1,
    minutes: 1,
    hours: 1,
    days: ALL_DAYS_MASK,
    months: ALL_MONTHS_MASK,
    weekdays: 1,
    day_restricted: false,
    weekday_restricted: true,
};

/// Precompiled schedule for `@daily` / `@midnight` (`0 0 0 * * *`).
pub(crate) const SCHEDULE_DAILY: CronSchedule = CronSchedule {
    seconds: 1,
    minutes: 1,
    hours: 1,
    days: ALL_DAYS_MASK,
    months: ALL_MONTHS_MASK,
    weekdays: ALL_WEEKDAYS_MASK,
    day_restricted: false,
    weekday_restricted: false,
};

/// ASCII `@` prefix for cron macro aliases.
pub(crate) const CRON_AT_BYTE: u8 = b'@';

/// ASCII `*` wildcard byte.
pub(crate) const CRON_STAR_BYTE: u8 = b'*';

/// ASCII `?` wildcard byte.
pub(crate) const CRON_QUESTION_BYTE: u8 = b'?';

/// ASCII `,` list separator byte.
pub(crate) const CRON_COMMA_BYTE: u8 = b',';

/// ASCII `/` step separator byte.
pub(crate) const CRON_SLASH_BYTE: u8 = b'/';

/// ASCII `-` range separator byte.
pub(crate) const CRON_DASH_BYTE: u8 = b'-';

/// ASCII `0` digit zero byte.
pub(crate) const CRON_ZERO_BYTE: u8 = b'0';

/// Numeric-only cron field parsing mode.
pub(crate) const CRON_MODE_NUMERIC: u8 = 0;

/// Month-name-enabled cron field parsing mode.
pub(crate) const CRON_MODE_MONTHS: u8 = 1;

/// Weekday-name-enabled cron field parsing mode.
pub(crate) const CRON_MODE_WEEKDAYS: u8 = 2;

/// ASCII case-folding bitmask converting `A..=Z` to `a..=z`.
pub(crate) const CRON_LOWER_MASK: u8 = 0x20;

/// Packed lowercase 3-byte code for January.
pub(crate) const MONTH_JAN: u32 = (b'j' as u32) | ((b'a' as u32) << 8) | ((b'n' as u32) << 16);

/// Packed lowercase 3-byte code for February.
pub(crate) const MONTH_FEB: u32 = (b'f' as u32) | ((b'e' as u32) << 8) | ((b'b' as u32) << 16);

/// Packed lowercase 3-byte code for March.
pub(crate) const MONTH_MAR: u32 = (b'm' as u32) | ((b'a' as u32) << 8) | ((b'r' as u32) << 16);

/// Packed lowercase 3-byte code for April.
pub(crate) const MONTH_APR: u32 = (b'a' as u32) | ((b'p' as u32) << 8) | ((b'r' as u32) << 16);

/// Packed lowercase 3-byte code for May.
pub(crate) const MONTH_MAY: u32 = (b'm' as u32) | ((b'a' as u32) << 8) | ((b'y' as u32) << 16);

/// Packed lowercase 3-byte code for June.
pub(crate) const MONTH_JUN: u32 = (b'j' as u32) | ((b'u' as u32) << 8) | ((b'n' as u32) << 16);

/// Packed lowercase 3-byte code for July.
pub(crate) const MONTH_JUL: u32 = (b'j' as u32) | ((b'u' as u32) << 8) | ((b'l' as u32) << 16);

/// Packed lowercase 3-byte code for August.
pub(crate) const MONTH_AUG: u32 = (b'a' as u32) | ((b'u' as u32) << 8) | ((b'g' as u32) << 16);

/// Packed lowercase 3-byte code for September.
pub(crate) const MONTH_SEP: u32 = (b's' as u32) | ((b'e' as u32) << 8) | ((b'p' as u32) << 16);

/// Packed lowercase 3-byte code for October.
pub(crate) const MONTH_OCT: u32 = (b'o' as u32) | ((b'c' as u32) << 8) | ((b't' as u32) << 16);

/// Packed lowercase 3-byte code for November.
pub(crate) const MONTH_NOV: u32 = (b'n' as u32) | ((b'o' as u32) << 8) | ((b'v' as u32) << 16);

/// Packed lowercase 3-byte code for December.
pub(crate) const MONTH_DEC: u32 = (b'd' as u32) | ((b'e' as u32) << 8) | ((b'c' as u32) << 16);

/// Packed lowercase 3-byte code for Sunday.
pub(crate) const WDAY_SUN: u32 = (b's' as u32) | ((b'u' as u32) << 8) | ((b'n' as u32) << 16);

/// Packed lowercase 3-byte code for Monday.
pub(crate) const WDAY_MON: u32 = (b'm' as u32) | ((b'o' as u32) << 8) | ((b'n' as u32) << 16);

/// Packed lowercase 3-byte code for Tuesday.
pub(crate) const WDAY_TUE: u32 = (b't' as u32) | ((b'u' as u32) << 8) | ((b'e' as u32) << 16);

/// Packed lowercase 3-byte code for Wednesday.
pub(crate) const WDAY_WED: u32 = (b'w' as u32) | ((b'e' as u32) << 8) | ((b'd' as u32) << 16);

/// Packed lowercase 3-byte code for Thursday.
pub(crate) const WDAY_THU: u32 = (b't' as u32) | ((b'h' as u32) << 8) | ((b'u' as u32) << 16);

/// Packed lowercase 3-byte code for Friday.
pub(crate) const WDAY_FRI: u32 = (b'f' as u32) | ((b'r' as u32) << 8) | ((b'i' as u32) << 16);

/// Packed lowercase 3-byte code for Saturday.
pub(crate) const WDAY_SAT: u32 = (b's' as u32) | ((b'a' as u32) << 8) | ((b't' as u32) << 16);

/// Precomputed bitmasks for `*/step` across `0..=59`.
pub(crate) const STEP_MASKS_60: [u64; 60] = {
    let mut table: [u64; 60] = [0u64; 60];
    let mut step: usize = 1;
    while step < 60 {
        let mut mask: u64 = 0;
        let mut cur: usize = 0;
        while cur < 60 {
            mask |= 1u64 << cur;
            cur += step;
        }
        table[step] = mask;
        step += 1;
    }
    table
};

/// Precomputed bitmasks for `*/step` across `0..=23`.
pub(crate) const STEP_MASKS_24: [u64; 24] = {
    let mut table: [u64; 24] = [0u64; 24];
    let mut step: usize = 1;
    while step < 24 {
        let mut mask: u64 = 0;
        let mut cur: usize = 0;
        while cur < 24 {
            mask |= 1u64 << cur;
            cur += step;
        }
        table[step] = mask;
        step += 1;
    }
    table
};

/// Precompiled schedule for `@hourly` (`0 0 * * * *`).
pub(crate) const SCHEDULE_HOURLY: CronSchedule = CronSchedule {
    seconds: 1,
    minutes: 1,
    hours: ALL_HOURS_MASK,
    days: ALL_DAYS_MASK,
    months: ALL_MONTHS_MASK,
    weekdays: ALL_WEEKDAYS_MASK,
    day_restricted: false,
    weekday_restricted: false,
};
