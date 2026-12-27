use super::*;

pub(crate) const ALIAS_YEARLY: &str = "@yearly";
pub(crate) const ALIAS_ANNUALLY: &str = "@annually";
pub(crate) const ALIAS_MONTHLY: &str = "@monthly";
pub(crate) const ALIAS_WEEKLY: &str = "@weekly";
pub(crate) const ALIAS_DAILY: &str = "@daily";
pub(crate) const ALIAS_MIDNIGHT: &str = "@midnight";
pub(crate) const ALIAS_HOURLY: &str = "@hourly";
pub(crate) const MAX_SEARCH_YEARS: i32 = 100;

/// Full bitmask for allowed minutes (`0..=59`).
pub(crate) const ALL_MINUTES_MASK: u64 = (1u64 << 60) - 1;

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
    uniform_step_secs: 0,
    uniform_offset_units: 0,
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
    uniform_step_secs: 0,
    uniform_offset_units: 0,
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
    uniform_step_secs: 0,
    uniform_offset_units: 0,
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
    uniform_step_secs: 86_400,
    uniform_offset_units: 0,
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

/// Multiplicative hash constant for 3-letter weekday lookup.
pub(crate) const WDAY_HASH_MUL: u32 = 0x137;

/// Right-shift amount for 3-letter weekday perfect hash.
pub(crate) const WDAY_HASH_SHIFT: u32 = 8;

/// Expected packed lowercase 3-byte codes for the 8-slot weekday hash table.
pub(crate) const WDAY_HASH_CODES: [u32; 8] = [
    0, WDAY_FRI, WDAY_SAT, WDAY_WED, WDAY_THU, WDAY_MON, WDAY_SUN, WDAY_TUE,
];

/// Weekday numbers (`0 = Sunday ..= 6 = Saturday`) matching [`WDAY_HASH_CODES`].
pub(crate) const WDAY_HASH_VALS: [u8; 8] = [0, 5, 6, 3, 4, 1, 0, 2];

/// Multiplicative hash constant for 3-letter month lookup.
pub(crate) const MONTH_HASH_MUL: u32 = 0x755;

/// Right-shift amount for 3-letter month perfect hash.
pub(crate) const MONTH_HASH_SHIFT: u32 = 14;

/// Expected packed lowercase 3-byte codes for the 16-slot month hash table.
pub(crate) const MONTH_HASH_CODES: [u32; 16] = [
    MONTH_JAN, MONTH_MAR, 0, MONTH_JUL, MONTH_OCT, MONTH_FEB, 0, MONTH_APR, 0, MONTH_DEC, 0,
    MONTH_JUN, MONTH_NOV, MONTH_MAY, MONTH_AUG, MONTH_SEP,
];

/// Month numbers (`1..=12`) matching [`MONTH_HASH_CODES`].
pub(crate) const MONTH_HASH_VALS: [u8; 16] = [1, 3, 0, 7, 10, 2, 0, 4, 0, 12, 0, 6, 11, 5, 8, 9];

/// Bit weights for packing a 16-byte NEON mask into a 16-bit integer via pairwise adds.
#[cfg(target_arch = "aarch64")]
pub(crate) const NEON_BIT_WEIGHTS: [u8; 16] =
    [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

/// ASCII space byte (`0x20`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
pub(crate) const CRON_SPACE_BYTE: u8 = b' ';

/// ASCII printable lower bound (`0x21`, `'!'`).
pub(crate) const CRON_PRINTABLE_MIN: u8 = 0x21;

/// Width of printable ASCII range `0x21..=0x7E` (`94`).
pub(crate) const CRON_PRINTABLE_SPAN: u8 = 0x5E;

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

/// Multiplicative inverse of `15` modulo `2^64` for division-free exact divisibility by `60`.
pub(crate) const INV_15_MOD_2_64: u64 = 0xEEEE_EEEE_EEEE_EEEF;

/// Maximum quotient `(i64::MAX as u64) / 60` certifying exact `u % 60 == 0` via `INV_15_MOD_2_64`.
pub(crate) const MAX_NONNEG_TOTAL_MINS: u64 = (i64::MAX as u64) / 60;

/// Broadcast `0x01` byte pattern for 8-byte SWAR zero-byte detection.
pub(crate) const SWAR_LO: u64 = 0x0101_0101_0101_0101;

/// Broadcast `0x80` byte pattern for 8-byte SWAR high-bit testing.
pub(crate) const SWAR_HI: u64 = 0x8080_8080_8080_8080;

/// Broadcast `0x20` ASCII space pattern for 8-byte SWAR space detection.
pub(crate) const SWAR_SPACE: u64 = 0x2020_2020_2020_2020;

/// Multiplier packing 8 high-bit lane flags (`sp >> 7`) into the top byte (`bits 56..64`).
pub(crate) const SWAR_PACK_BITS: u64 = 0x0102_0408_1020_4080;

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
    uniform_step_secs: 3_600,
    uniform_offset_units: 0,
};
