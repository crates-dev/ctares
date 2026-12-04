use super::*;

/// Reads the current system duration since the Unix epoch.
///
/// # Returns
///
/// - `Duration` - The elapsed duration since `UNIX_EPOCH`.
#[inline(always)]
fn now_duration() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// Writes a two-digit decimal integer (`00`..=`99`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer.
/// - `usize` - The starting write index.
/// - `u64` - The value in `0..=99` to format.
#[inline(always)]
fn write_two_digits(buf: &mut [u8], pos: usize, value: u64) {
    let idx: usize = (value as usize) * 2;
    buf[pos] = DIGIT_PAIRS[idx];
    buf[pos + 1] = DIGIT_PAIRS[idx + 1];
}

/// Writes a three-digit decimal integer (`000`..=`999`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer.
/// - `usize` - The starting write index.
/// - `u64` - The value in `0..=999` to format.
#[inline(always)]
fn write_three_digits(buf: &mut [u8], pos: usize, value: u64) {
    let hundreds: u8 = (value / 100) as u8;
    buf[pos] = ASCII_ZERO + hundreds;
    write_two_digits(buf, pos + 1, value % 100);
}

/// Writes a four-digit decimal integer (`0000`..=`9999`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer.
/// - `usize` - The starting write index.
/// - `u64` - The value in `0..=9999` to format.
#[inline(always)]
fn write_four_digits(buf: &mut [u8], pos: usize, value: u64) {
    write_two_digits(buf, pos, value / 100);
    write_two_digits(buf, pos + 2, value % 100);
}

/// Writes `YYYY-MM-DD HH:MM:SS` into the first 19 bytes of `buf`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer (at least 19 bytes).
/// - `u64` - The 4-digit year (`0..=9999`).
/// - `u64` - The month (`1..=12`).
/// - `u64` - The day (`1..=31`).
/// - `u64` - The hour (`0..=23`).
/// - `u64` - The minute (`0..=59`).
/// - `u64` - The second (`0..=59`).
#[inline(always)]
fn write_datetime_prefix(
    buf: &mut [u8],
    year: u64,
    month: u64,
    day: u64,
    hour: u64,
    minute: u64,
    second: u64,
) {
    write_four_digits(buf, 0, year);
    buf[4] = DATE_DASH;
    write_two_digits(buf, 5, month);
    buf[7] = DATE_DASH;
    write_two_digits(buf, 8, day);
    buf[10] = DATE_TIME_SEP;
    write_two_digits(buf, 11, hour);
    buf[13] = TIME_COLON;
    write_two_digits(buf, 14, minute);
    buf[16] = TIME_COLON;
    write_two_digits(buf, 17, second);
}

/// Converts a stack ASCII byte buffer into a `String` in a single exact-sized allocation.
///
/// # Arguments
///
/// - `&[u8]` - Valid ASCII bytes.
///
/// # Returns
///
/// - `String` - Newly allocated string containing those bytes.
#[inline(always)]
fn ascii_bytes_to_string(bytes: &[u8]) -> String {
    let vec: Vec<u8> = bytes.to_vec();
    unsafe { String::from_utf8_unchecked(vec) }
}

/// Returns the cached civil `(year, month, day)` triple for `days_since_epoch`.
///
/// # Arguments
///
/// - `u64` - Number of whole UTC days since `1970-01-01`.
///
/// # Returns
///
/// - `(u64, u64, u64)` - Tuple containing year, month, and day.
#[inline(always)]
fn cached_ymd(days_since_epoch: u64) -> (u64, u64, u64) {
    TIME_FORMAT_CACHE.with(|cell: &RefCell<TimeFormatCache>| {
        let mut cache: RefMut<'_, TimeFormatCache> = cell.borrow_mut();
        if cache.ymd_day != days_since_epoch {
            cache.ymd = compute_date(days_since_epoch);
            cache.ymd_day = days_since_epoch;
        }
        cache.ymd
    })
}

/// Populates `dst` with cached `YYYY-MM-DD HH:MM:SS` for `total_seconds` when year fits 4 digits.
///
/// # Arguments
///
/// - `u64` - Whole Unix timestamp seconds.
/// - `&mut [u8; 19]` - Destination 19-byte ASCII buffer.
///
/// # Returns
///
/// - `bool` - `true` if the 4-digit fast path filled `dst`, `false` if year exceeds `9999`.
#[inline(always)]
fn fill_cached_datetime(total_seconds: u64, dst: &mut [u8; 19]) -> bool {
    TIME_FORMAT_CACHE.with(|cell: &RefCell<TimeFormatCache>| {
        let mut cache: RefMut<'_, TimeFormatCache> = cell.borrow_mut();
        if cache.datetime_sec == total_seconds {
            *dst = cache.datetime_buf;
            return true;
        }
        let days_since_epoch: u64 = total_seconds / SECONDS_PER_DAY;
        if cache.ymd_day != days_since_epoch {
            cache.ymd = compute_date(days_since_epoch);
            cache.ymd_day = days_since_epoch;
        }
        let (year, month, day): (u64, u64, u64) = cache.ymd;
        if year > MAX_FOUR_DIGIT_YEAR {
            return false;
        }
        let remaining_seconds: u64 = total_seconds - days_since_epoch * SECONDS_PER_DAY;
        let timezone_offset: u64 = from_env_var().value();
        let hour: u64 = ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY;
        let minute: u64 = (remaining_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
        let second: u64 = remaining_seconds % SECONDS_PER_MINUTE;
        write_datetime_prefix(
            &mut cache.datetime_buf,
            year,
            month,
            day,
            hour,
            minute,
            second,
        );
        cache.datetime_sec = total_seconds;
        *dst = cache.datetime_buf;
        true
    })
}

/// Gets the time zone offset from the system environment variable.
///
/// This function retrieves the `LANG` environment variable and attempts to
/// parse it into a `Lang` value. If the variable is not set or cannot be
/// parsed, it defaults to `Lang::default()`.
///
/// # Returns
///
/// - `Lang` - The corresponding `Lang` value based on the `LANG` environment variable.
#[inline(always)]
pub fn from_env_var() -> Lang {
    *CACHED_LANG.get_or_init(|| {
        env::var_os(LANG_ENV_VAR)
            .and_then(|value: OsString| Lang::from_bytes(value.as_encoded_bytes()))
            .unwrap_or_default()
    })
}

/// Determines if a year is a leap year.
///
/// # Arguments
///
/// - `u64` - The year to check.
///
/// # Returns
///
/// - `bool` - Whether the year is a leap year.
#[inline(always)]
pub fn is_leap_year(year: u64) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

/// Gets the current time, including the date and time.
///
/// # Returns
///
/// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS`
pub fn time() -> String {
    let total_seconds: u64 = now_duration().as_secs();
    let mut buf: [u8; 19] = [0u8; 19];
    if fill_cached_datetime(total_seconds, &mut buf) {
        return ascii_bytes_to_string(&buf);
    }
    let (year, month, day): (u64, u64, u64) = compute_date(total_seconds / SECONDS_PER_DAY);
    let remaining_seconds: u64 = total_seconds % SECONDS_PER_DAY;
    let timezone_offset: u64 = from_env_var().value();
    let hour: u64 = ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY;
    let minute: u64 = (remaining_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second: u64 = remaining_seconds % SECONDS_PER_MINUTE;
    let mut date_time: String = String::with_capacity(24);
    let _: fmt::Result = write!(
        &mut date_time,
        "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"
    );
    date_time
}

/// Gets the current day, without the time.
///
/// # Returns
///
/// - `String` - The formatted date as `YYYY-MM-DD`
pub fn date() -> String {
    let days_since_epoch: u64 = now_duration().as_secs() / SECONDS_PER_DAY;
    let mut cached_out: Option<String> = None;
    TIME_FORMAT_CACHE.with(|cell: &RefCell<TimeFormatCache>| {
        let mut cache: RefMut<'_, TimeFormatCache> = cell.borrow_mut();
        if cache.date_day == days_since_epoch {
            cached_out = Some(ascii_bytes_to_string(&cache.date_buf));
            return;
        }
        if cache.ymd_day != days_since_epoch {
            cache.ymd = compute_date(days_since_epoch);
            cache.ymd_day = days_since_epoch;
        }
        let (year, month, day): (u64, u64, u64) = cache.ymd;
        if year <= MAX_FOUR_DIGIT_YEAR {
            write_four_digits(&mut cache.date_buf, 0, year);
            cache.date_buf[4] = DATE_DASH;
            write_two_digits(&mut cache.date_buf, 5, month);
            cache.date_buf[7] = DATE_DASH;
            write_two_digits(&mut cache.date_buf, 8, day);
            cache.date_day = days_since_epoch;
            cached_out = Some(ascii_bytes_to_string(&cache.date_buf));
        }
    });
    if let Some(formatted) = cached_out {
        return formatted;
    }
    let (year, month, day): (u64, u64, u64) = compute_date(days_since_epoch);
    let mut date_time: String = String::with_capacity(16);
    let _: fmt::Result = write!(&mut date_time, "{year:04}-{month:02}-{day:02}");
    date_time
}

/// Computes the year, month, and day from days since Unix epoch (1970-01-01).
///
/// # Arguments
///
/// - `u64` - Number of days since Unix epoch.
///
/// # Returns
///
/// - `(u64, u64, u64)` - Tuple containing year, month and day.
#[inline(always)]
pub fn compute_date(days_since_epoch: u64) -> (u64, u64, u64) {
    if let Some(z) = days_since_epoch.checked_add(HINNANT_EPOCH_OFFSET) {
        let era: u64 = z / DAYS_PER_ERA;
        let doe: u32 = (z - era * DAYS_PER_ERA) as u32;
        let yoe: u32 = (doe - doe / DAYS_PER_4_YEARS + doe / DAYS_PER_100_YEARS
            - doe / DAYS_PER_ERA_MINUS_1)
            / DAYS_PER_YEAR;
        let y: u64 = yoe as u64 + era * YEARS_PER_ERA;
        let doy: u32 = doe - (DAYS_PER_YEAR * yoe + yoe / 4 - yoe / 100);
        let mp: u32 = (5 * doy + 2) / 153;
        let day: u64 = (doy - (153 * mp + 2) / 5 + 1) as u64;
        let month: u64 = if mp < 10 { mp + 3 } else { mp - 9 } as u64;
        let year: u64 = y + u64::from(month <= 2);
        return (year, month, day);
    }
    let z: u128 = days_since_epoch as u128 + HINNANT_EPOCH_OFFSET as u128;
    let era: u128 = z / DAYS_PER_ERA as u128;
    let doe: u32 = (z - era * DAYS_PER_ERA as u128) as u32;
    let yoe: u32 = (doe - doe / DAYS_PER_4_YEARS + doe / DAYS_PER_100_YEARS
        - doe / DAYS_PER_ERA_MINUS_1)
        / DAYS_PER_YEAR;
    let y: u128 = yoe as u128 + era * YEARS_PER_ERA as u128;
    let doy: u32 = doe - (DAYS_PER_YEAR * yoe + yoe / 4 - yoe / 100);
    let mp: u32 = (5 * doy + 2) / 153;
    let day: u64 = (doy - (153 * mp + 2) / 5 + 1) as u64;
    let month: u64 = if mp < 10 { mp + 3 } else { mp - 9 } as u64;
    let year: u64 = (y + u128::from(month <= 2)) as u64;
    (year, month, day)
}

/// Gets the current date and time in GMT format.
///
/// # Returns
///
/// - `String` - The current date and time in GMT format.
pub fn gmt() -> String {
    let timestamp: u64 = now_duration().as_secs();
    let mut cached_out: Option<String> = None;
    TIME_FORMAT_CACHE.with(|cell: &RefCell<TimeFormatCache>| {
        let mut cache: RefMut<'_, TimeFormatCache> = cell.borrow_mut();
        if cache.gmt_sec == timestamp {
            cached_out = Some(ascii_bytes_to_string(&cache.gmt_buf));
            return;
        }
        let days_since_epoch: u64 = timestamp / SECONDS_PER_DAY;
        if cache.ymd_day != days_since_epoch {
            cache.ymd = compute_date(days_since_epoch);
            cache.ymd_day = days_since_epoch;
        }
        let (year, month, day): (u64, u64, u64) = cache.ymd;
        if year <= MAX_FOUR_DIGIT_YEAR {
            let seconds_of_day: u64 = timestamp - days_since_epoch * SECONDS_PER_DAY;
            let hours: u64 = seconds_of_day / SECONDS_PER_HOUR;
            let minutes: u64 = (seconds_of_day % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
            let seconds: u64 = seconds_of_day % SECONDS_PER_MINUTE;
            let weekday: usize = ((days_since_epoch + 4) % 7) as usize;
            let day_name: &[u8; 3] = &DAYS[weekday];
            let month_name: &[u8; 3] = &MONTHS[month as usize - 1];
            let buf: &mut [u8; 29] = &mut cache.gmt_buf;
            buf[0..3].copy_from_slice(day_name);
            buf[3] = GMT_COMMA;
            buf[4] = DATE_TIME_SEP;
            write_two_digits(buf, 5, day);
            buf[7] = DATE_TIME_SEP;
            buf[8..11].copy_from_slice(month_name);
            buf[11] = DATE_TIME_SEP;
            write_four_digits(buf, 12, year);
            buf[16] = DATE_TIME_SEP;
            write_two_digits(buf, 17, hours);
            buf[19] = TIME_COLON;
            write_two_digits(buf, 20, minutes);
            buf[22] = TIME_COLON;
            write_two_digits(buf, 23, seconds);
            buf[25..29].copy_from_slice(&GMT_SUFFIX);
            cache.gmt_sec = timestamp;
            cached_out = Some(ascii_bytes_to_string(&cache.gmt_buf));
        }
    });
    if let Some(formatted) = cached_out {
        return formatted;
    }
    let days_since_epoch: u64 = timestamp / SECONDS_PER_DAY;
    let seconds_of_day: u64 = timestamp % SECONDS_PER_DAY;
    let hours: u64 = seconds_of_day / SECONDS_PER_HOUR;
    let minutes: u64 = (seconds_of_day % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let seconds: u64 = seconds_of_day % SECONDS_PER_MINUTE;
    let (year, month, day): (u64, u64, u64) = compute_date(days_since_epoch);
    let weekday: usize = ((days_since_epoch + 4) % 7) as usize;
    let day_name: &[u8; 3] = &DAYS[weekday];
    let month_name: &[u8; 3] = &MONTHS[month as usize - 1];
    let day_str: &str = unsafe { from_utf8_unchecked(day_name) };
    let month_str: &str = unsafe { from_utf8_unchecked(month_name) };
    format!("{day_str}, {day:02} {month_str} {year} {hours:02}:{minutes:02}:{seconds:02} GMT")
}

/// Gets the current year.
///
/// # Returns
///
/// - `u64` - The current year
#[inline(always)]
pub fn year() -> u64 {
    cached_ymd(now_duration().as_secs() / SECONDS_PER_DAY).0
}

/// Gets the current month.
///
/// # Returns
///
/// - `u64` - The current month (1-12)
#[inline(always)]
pub fn month() -> u64 {
    cached_ymd(now_duration().as_secs() / SECONDS_PER_DAY).1
}

/// Gets the current day.
///
/// # Returns
///
/// - `u64` - The current day of the month
#[inline(always)]
pub fn day() -> u64 {
    cached_ymd(now_duration().as_secs() / SECONDS_PER_DAY).2
}

/// Gets the current hour.
///
/// # Returns
///
/// - `u64` - The current hour (0-23)
#[inline(always)]
pub fn hour() -> u64 {
    let remaining_seconds: u64 = now_duration().as_secs() % SECONDS_PER_DAY;
    let timezone_offset: u64 = from_env_var().value();
    ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY
}

/// Gets the current minute.
///
/// # Returns
///
/// - `u64` - The current minute (0-59)
#[inline(always)]
pub fn minute() -> u64 {
    (now_duration().as_secs() % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE
}

/// Gets the current second.
///
/// # Returns
///
/// - `u64` - The current second (0-59)
#[inline(always)]
pub fn second() -> u64 {
    now_duration().as_secs() % SECONDS_PER_MINUTE
}

/// Gets the current timestamp in milliseconds.
///
/// # Returns
///
/// - `u64` - The current timestamp in milliseconds since Unix epoch
#[inline(always)]
pub fn millis() -> u64 {
    now_duration().subsec_millis() as u64
}

/// Gets the current timestamp in microseconds.
///
/// # Returns
///
/// - `u64` - The current timestamp in microseconds since Unix epoch
#[inline(always)]
pub fn micros() -> u64 {
    now_duration().subsec_micros() as u64
}

/// Calculates the current year, month, day, hour, minute, second, millisecond and microsecond.
///
/// # Returns
///
/// - `(u64, u64, u64, u64, u64, u64, u64, u64)` - Tuple containing:
///   - Year
///   - Month
///   - Day
///   - Hour (0-23)
///   - Minute (0-59)
///   - Second (0-59)
///   - Milliseconds in current second
///   - Microseconds in current second
#[inline(always)]
pub fn calculate_time() -> (u64, u64, u64, u64, u64, u64, u64, u64) {
    let duration: Duration = now_duration();
    let total_seconds: u64 = duration.as_secs();
    let nanoseconds: u64 = duration.subsec_nanos() as u64;
    let milliseconds: u64 = nanoseconds / 1_000_000;
    let microseconds: u64 = nanoseconds / 1_000;
    let days_since_epoch: u64 = total_seconds / SECONDS_PER_DAY;
    let (year, month, day): (u64, u64, u64) = cached_ymd(days_since_epoch);
    let remaining_seconds: u64 = total_seconds - days_since_epoch * SECONDS_PER_DAY;
    let timezone_offset: u64 = from_env_var().value();
    let hour: u64 = ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY;
    let minute: u64 = (remaining_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second: u64 = remaining_seconds % SECONDS_PER_MINUTE;
    (
        year,
        month,
        day,
        hour,
        minute,
        second,
        milliseconds,
        microseconds,
    )
}

/// Gets the current time with milliseconds, including the date and time.
///
/// # Returns
///
/// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS.sss`
pub fn time_millis() -> String {
    let duration: Duration = now_duration();
    let total_seconds: u64 = duration.as_secs();
    let millisecond: u64 = duration.subsec_millis() as u64;
    let mut prefix: [u8; 19] = [0u8; 19];
    if fill_cached_datetime(total_seconds, &mut prefix) {
        let mut buf: [u8; 23] = [0u8; 23];
        buf[..19].copy_from_slice(&prefix);
        buf[19] = TIME_DOT;
        write_three_digits(&mut buf, 20, millisecond);
        return ascii_bytes_to_string(&buf);
    }
    let (year, month, day): (u64, u64, u64) = compute_date(total_seconds / SECONDS_PER_DAY);
    let remaining_seconds: u64 = total_seconds % SECONDS_PER_DAY;
    let timezone_offset: u64 = from_env_var().value();
    let hour: u64 = ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY;
    let minute: u64 = (remaining_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second: u64 = remaining_seconds % SECONDS_PER_MINUTE;
    let mut date_time: String = String::with_capacity(28);
    let _: fmt::Result = write!(
        &mut date_time,
        "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{millisecond:03}"
    );
    date_time
}

/// Gets the current time with microseconds, including the date and time.
///
/// # Returns
///
/// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS.ssssss`
pub fn time_micros() -> String {
    let duration: Duration = now_duration();
    let total_seconds: u64 = duration.as_secs();
    let microseconds: u64 = duration.subsec_micros() as u64;
    let mut prefix: [u8; 19] = [0u8; 19];
    if fill_cached_datetime(total_seconds, &mut prefix) {
        let mut buf: [u8; 26] = [0u8; 26];
        buf[..19].copy_from_slice(&prefix);
        buf[19] = TIME_DOT;
        write_three_digits(&mut buf, 20, microseconds / 1_000);
        write_three_digits(&mut buf, 23, microseconds % 1_000);
        return ascii_bytes_to_string(&buf);
    }
    let (year, month, day): (u64, u64, u64) = compute_date(total_seconds / SECONDS_PER_DAY);
    let remaining_seconds: u64 = total_seconds % SECONDS_PER_DAY;
    let timezone_offset: u64 = from_env_var().value();
    let hour: u64 = ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY;
    let minute: u64 = (remaining_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second: u64 = remaining_seconds % SECONDS_PER_MINUTE;
    let mut date_time: String = String::with_capacity(32);
    let _: fmt::Result = write!(
        &mut date_time,
        "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{microseconds:06}"
    );
    date_time
}

/// Gets the current timestamp in seconds since Unix epoch.
///
/// # Returns
///
/// - `u64` - The current timestamp in seconds
#[inline(always)]
pub fn timestamp() -> u64 {
    let timezone_offset: u64 = from_env_var().value();
    now_duration().as_secs().saturating_add(timezone_offset)
}

/// Gets the current timestamp in milliseconds since Unix epoch.
///
/// # Returns
///
/// - `u64` - The current timestamp in milliseconds
#[inline(always)]
pub fn timestamp_millis() -> u64 {
    let timezone_offset: u64 = from_env_var().value();
    let duration: Duration = now_duration();
    (duration.as_secs().saturating_add(timezone_offset)) * 1000 + duration.subsec_millis() as u64
}

/// Gets the current timestamp in microseconds since Unix epoch.
///
/// # Returns
///
/// - `u64` - The current timestamp in microseconds
#[inline(always)]
pub fn timestamp_micros() -> u64 {
    let timezone_offset: u64 = from_env_var().value();
    let duration: Duration = now_duration();
    (duration.as_secs().saturating_add(timezone_offset)) * 1_000_000
        + duration.subsec_micros() as u64
}
