use super::*;

/// Reads the ARMv8 virtual timer count register in a single userspace instruction.
///
/// # Returns
///
/// - `u64` - Monotonic hardware counter value.
#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(debug_assertions), inline(always))]
fn read_hw_counter() -> u64 {
    let ticks: u64;
    unsafe {
        asm!(
            "mrs {}, cntvct_el0",
            out(reg) ticks,
            options(nomem, nostack, preserves_flags),
        );
    }
    ticks
}

/// Re-anchors the per-thread hardware counter calibration against `SystemTime::now()`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
/// - `u64` - Observed hardware counter ticks.
///
/// # Returns
///
/// - `(u64, u64)` - Tuple of `(total_seconds, subsec_nanos)`.
#[cfg(target_arch = "aarch64")]
#[cold]
#[inline(never)]
fn reanchor_hw_clock(cache: &mut TimeFormatCache, ticks: u64) -> (u64, u64) {
    let freq_raw: u64;
    unsafe {
        asm!(
            "mrs {}, cntfrq_el0",
            out(reg) freq_raw,
            options(nomem, nostack, preserves_flags),
        );
    }
    let freq: u64 = freq_raw.max(1_000);
    let base_ns: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let sec: u64 = base_ns / NANOS_PER_SEC;
    let subsec_ns: u64 = base_ns - sec * NANOS_PER_SEC;
    let max_resync: u64 = (freq / 1_000).max(1);
    let rem_ns_to_sec: u64 = NANOS_PER_SEC - subsec_ns;
    let ticks_to_sec: u64 =
        (((rem_ns_to_sec as u128) * (freq as u128)) / (NANOS_PER_SEC as u128)) as u64;
    cache.anchor_ticks = ticks;
    cache.resync_ticks = max_resync.min(ticks_to_sec);
    cache.ticks_to_ns_mul = (((NANOS_PER_SEC as u128) << 32) / (freq as u128)) as u64;
    cache.anchor_sec = sec;
    cache.anchor_subsec_ns = subsec_ns;
    (sec, subsec_ns)
}

/// Returns `(total_seconds, subsec_nanos)` using a 1ms-calibrated monotonic clock.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `(u64, u64)` - Whole Unix seconds and sub-second nanoseconds (`0..999_999_999`).
#[cfg_attr(not(debug_assertions), inline(always))]
fn cached_sec_and_subsec_ns(cache: &mut TimeFormatCache) -> (u64, u64) {
    #[cfg(target_arch = "aarch64")]
    {
        let ticks: u64 = read_hw_counter();
        let delta: u64 = ticks.wrapping_sub(cache.anchor_ticks);
        if delta < cache.resync_ticks {
            let elapsed_ns: u64 =
                (((delta as u128) * (cache.ticks_to_ns_mul as u128)) >> 32) as u64;
            return (cache.anchor_sec, cache.anchor_subsec_ns + elapsed_ns);
        }
        reanchor_hw_clock(cache, ticks)
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        let now_inst: Instant = Instant::now();
        if let Some(origin) = cache.clock_origin {
            let elapsed_ns: u64 = now_inst.duration_since(origin).as_nanos() as u64;
            if elapsed_ns < CLOCK_RESYNC_NS {
                let unix_ns: u64 = cache.anchor_unix_ns.saturating_add(elapsed_ns);
                let sec: u64 = unix_ns / NANOS_PER_SEC;
                return (sec, unix_ns - sec * NANOS_PER_SEC);
            }
        }
        let base_ns: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let sec: u64 = base_ns / NANOS_PER_SEC;
        let subsec_ns: u64 = base_ns - sec * NANOS_PER_SEC;
        cache.clock_origin = Some(now_inst);
        cache.anchor_unix_ns = base_ns;
        cache.anchor_sec = sec;
        cache.anchor_subsec_ns = subsec_ns;
        (sec, subsec_ns)
    }
}

/// Returns whole Unix seconds with zero division on sub-millisecond fast hits.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `u64` - Whole Unix seconds since `UNIX_EPOCH`.
#[cfg_attr(not(debug_assertions), inline(always))]
fn cached_unix_sec(cache: &mut TimeFormatCache) -> u64 {
    #[cfg(target_arch = "aarch64")]
    {
        let ticks: u64 = read_hw_counter();
        if ticks.wrapping_sub(cache.anchor_ticks) < cache.resync_ticks {
            return cache.anchor_sec;
        }
        reanchor_hw_clock(cache, ticks).0
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        cached_sec_and_subsec_ns(cache).0
    }
}

/// Writes a two-digit decimal integer (`00`..=`99`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer.
/// - `usize` - The starting write index.
/// - `u64` - The value in `0..=99` to format.
#[cfg_attr(not(debug_assertions), inline(always))]
fn write_two_digits(buf: &mut [u8], pos: usize, value: u64) {
    let idx: usize = (value as usize) * 2;
    buf[pos] = DIGIT_PAIRS[idx];
    buf[pos + 1] = DIGIT_PAIRS[idx + 1];
}

/// Writes a three-digit decimal integer (`000`..=`999`) to raw pointer `dst`.
///
/// # Arguments
///
/// - `*mut u8` - Destination pointer with at least 3 writable bytes.
/// - `u64` - The value in `0..=999` to format.
#[cfg_attr(not(debug_assertions), inline(always))]
unsafe fn write_three_digits_ptr(dst: *mut u8, value: u64) {
    let hundreds: u64 = (value * 41) >> 12;
    let rem: usize = ((value - hundreds * 100) as usize) * 2;
    unsafe {
        *dst = ASCII_ZERO + (hundreds as u8);
        *dst.add(1) = DIGIT_PAIRS[rem];
        *dst.add(2) = DIGIT_PAIRS[rem + 1];
    }
}

/// Writes a four-digit decimal integer (`0000`..=`9999`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - The destination ASCII byte buffer.
/// - `usize` - The starting write index.
/// - `u64` - The value in `0..=9999` to format.
#[cfg_attr(not(debug_assertions), inline(always))]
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
#[cfg_attr(not(debug_assertions), inline(always))]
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

/// Allocates a `String` directly from an ASCII byte slice in one copy.
///
/// # Arguments
///
/// - `*const u8` - Source ASCII bytes pointer.
/// - `usize` - Exact byte length.
///
/// # Returns
///
/// - `String` - Newly allocated string.
#[cfg_attr(not(debug_assertions), inline(always))]
unsafe fn alloc_ascii_string(src: *const u8, len: usize) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(len);
    unsafe {
        copy_nonoverlapping(src, vec.as_mut_ptr(), len);
        vec.set_len(len);
        String::from_utf8_unchecked(vec)
    }
}

/// Ensures `cache.datetime_buf` holds `YYYY-MM-DD HH:MM:SS` for `total_seconds`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local cache reference.
/// - `u64` - Whole Unix timestamp seconds.
#[cfg_attr(not(debug_assertions), inline(always))]
fn ensure_cached_datetime(cache: &mut TimeFormatCache, total_seconds: u64) {
    if cache.datetime_sec == total_seconds {
        return;
    }
    let days_since_epoch: u64 = total_seconds / SECONDS_PER_DAY;
    if cache.ymd_day != days_since_epoch {
        cache.ymd = compute_date(days_since_epoch);
        cache.ymd_day = days_since_epoch;
    }
    let (year, month, day): (u64, u64, u64) = cache.ymd;
    let clamped_year: u64 = year.min(MAX_FOUR_DIGIT_YEAR);
    let remaining_seconds: u64 = total_seconds - days_since_epoch * SECONDS_PER_DAY;
    let timezone_offset: u64 = from_env_var().value();
    let hour: u64 = ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY;
    let minute: u64 = (remaining_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second: u64 = remaining_seconds % SECONDS_PER_MINUTE;
    write_datetime_prefix(
        &mut cache.datetime_buf,
        clamped_year,
        month,
        day,
        hour,
        minute,
        second,
    );
    cache.datetime_sec = total_seconds;
}

/// Returns the cached civil `(year, month, day)` triple for the current calibrated day.
///
/// # Returns
///
/// - `(u64, u64, u64)` - Tuple containing year, month, and day.
#[cfg_attr(not(debug_assertions), inline(always))]
fn now_cached_ymd() -> (u64, u64, u64) {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let days_since_epoch: u64 = cached_unix_sec(cache) / SECONDS_PER_DAY;
        if cache.ymd_day != days_since_epoch {
            cache.ymd = compute_date(days_since_epoch);
            cache.ymd_day = days_since_epoch;
        }
        cache.ymd
    })
}

/// Gets the time zone offset from the system environment variable.
///
/// # Returns
///
/// - `Lang` - The corresponding `Lang` value based on the `LANG` environment variable.
#[cfg_attr(not(debug_assertions), inline(always))]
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
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn is_leap_year(year: u64) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

/// Gets the current time, including the date and time.
///
/// # Returns
///
/// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS`
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn time() -> String {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let total_seconds: u64 = cached_unix_sec(cache);
        ensure_cached_datetime(cache, total_seconds);
        unsafe { alloc_ascii_string(cache.datetime_buf.as_ptr(), 19) }
    })
}

/// Gets the current day, without the time.
///
/// # Returns
///
/// - `String` - The formatted date as `YYYY-MM-DD`
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn date() -> String {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let days_since_epoch: u64 = cached_unix_sec(cache) / SECONDS_PER_DAY;
        if cache.date_day != days_since_epoch {
            if cache.ymd_day != days_since_epoch {
                cache.ymd = compute_date(days_since_epoch);
                cache.ymd_day = days_since_epoch;
            }
            let (year, month, day): (u64, u64, u64) = cache.ymd;
            write_four_digits(&mut cache.date_buf, 0, year.min(MAX_FOUR_DIGIT_YEAR));
            cache.date_buf[4] = DATE_DASH;
            write_two_digits(&mut cache.date_buf, 5, month);
            cache.date_buf[7] = DATE_DASH;
            write_two_digits(&mut cache.date_buf, 8, day);
            cache.date_day = days_since_epoch;
        }
        unsafe { alloc_ascii_string(cache.date_buf.as_ptr(), 10) }
    })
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
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn compute_date(days_since_epoch: u64) -> (u64, u64, u64) {
    let z: u64 = days_since_epoch.saturating_add(HINNANT_EPOCH_OFFSET);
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
    (year, month, day)
}

/// Gets the current date and time in GMT format.
///
/// # Returns
///
/// - `String` - The current date and time in GMT format.
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn gmt() -> String {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let timestamp: u64 = cached_unix_sec(cache);
        if cache.gmt_sec != timestamp {
            let days_since_epoch: u64 = timestamp / SECONDS_PER_DAY;
            if cache.ymd_day != days_since_epoch {
                cache.ymd = compute_date(days_since_epoch);
                cache.ymd_day = days_since_epoch;
            }
            let (year, month, day): (u64, u64, u64) = cache.ymd;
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
            write_four_digits(buf, 12, year.min(MAX_FOUR_DIGIT_YEAR));
            buf[16] = DATE_TIME_SEP;
            write_two_digits(buf, 17, hours);
            buf[19] = TIME_COLON;
            write_two_digits(buf, 20, minutes);
            buf[22] = TIME_COLON;
            write_two_digits(buf, 23, seconds);
            buf[25..29].copy_from_slice(&GMT_SUFFIX);
            cache.gmt_sec = timestamp;
        }
        unsafe { alloc_ascii_string(cache.gmt_buf.as_ptr(), 29) }
    })
}

/// Gets the current year.
///
/// # Returns
///
/// - `u64` - The current year
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn year() -> u64 {
    now_cached_ymd().0
}

/// Gets the current month.
///
/// # Returns
///
/// - `u64` - The current month (1-12)
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn month() -> u64 {
    now_cached_ymd().1
}

/// Gets the current day.
///
/// # Returns
///
/// - `u64` - The current day of the month
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn day() -> u64 {
    now_cached_ymd().2
}

/// Gets the current hour.
///
/// # Returns
///
/// - `u64` - The current hour (0-23)
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn hour() -> u64 {
    let remaining_seconds: u64 = TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        cached_unix_sec(cache)
    }) % SECONDS_PER_DAY;
    let timezone_offset: u64 = from_env_var().value();
    ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY
}

/// Gets the current minute.
///
/// # Returns
///
/// - `u64` - The current minute (0-59)
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn minute() -> u64 {
    let secs: u64 = TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        cached_unix_sec(cache)
    });
    (secs % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE
}

/// Gets the current second.
///
/// # Returns
///
/// - `u64` - The current second (0-59)
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn second() -> u64 {
    let secs: u64 = TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        cached_unix_sec(cache)
    });
    secs % SECONDS_PER_MINUTE
}

/// Gets the current sub-second milliseconds.
///
/// # Returns
///
/// - `u64` - Milliseconds in current second (`0..=999`)
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn millis() -> u64 {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        cached_sec_and_subsec_ns(cache).1 / NANOS_PER_MILLI
    })
}

/// Gets the current sub-second microseconds.
///
/// # Returns
///
/// - `u64` - Microseconds in current second (`0..=999_999`)
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn micros() -> u64 {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        cached_sec_and_subsec_ns(cache).1 / NANOS_PER_MICRO
    })
}

/// Calculates the current year, month, day, hour, minute, second, millisecond and microsecond.
///
/// # Returns
///
/// - `(u64, u64, u64, u64, u64, u64, u64, u64)` - Calendar and sub-second components.
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn calculate_time() -> (u64, u64, u64, u64, u64, u64, u64, u64) {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let (total_seconds, nanoseconds): (u64, u64) = cached_sec_and_subsec_ns(cache);
        let milliseconds: u64 = nanoseconds / NANOS_PER_MILLI;
        let microseconds: u64 = nanoseconds / NANOS_PER_MICRO;
        let days_since_epoch: u64 = total_seconds / SECONDS_PER_DAY;
        if cache.ymd_day != days_since_epoch {
            cache.ymd = compute_date(days_since_epoch);
            cache.ymd_day = days_since_epoch;
        }
        let (year, month, day): (u64, u64, u64) = cache.ymd;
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
    })
}

/// Gets the current time with milliseconds, including the date and time.
///
/// # Returns
///
/// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS.sss`
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn time_millis() -> String {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let (total_seconds, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
        let millisecond: u64 = subsec_ns / NANOS_PER_MILLI;
        ensure_cached_datetime(cache, total_seconds);
        let mut vec: Vec<u8> = Vec::with_capacity(23);
        let dst: *mut u8 = vec.as_mut_ptr();
        unsafe {
            copy_nonoverlapping(cache.datetime_buf.as_ptr(), dst, 19);
            *dst.add(19) = TIME_DOT;
            write_three_digits_ptr(dst.add(20), millisecond);
            vec.set_len(23);
            String::from_utf8_unchecked(vec)
        }
    })
}

/// Gets the current time with microseconds, including the date and time.
///
/// # Returns
///
/// - `String` - The formatted time as `YYYY-MM-DD HH:MM:SS.ssssss`
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn time_micros() -> String {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let (total_seconds, subsec_ns): (u64, u64) = cached_sec_and_subsec_ns(cache);
        let microseconds: u64 = subsec_ns / NANOS_PER_MICRO;
        ensure_cached_datetime(cache, total_seconds);
        let millis_part: u64 = microseconds / 1_000;
        let micros_rem: u64 = microseconds - millis_part * 1_000;
        let mut vec: Vec<u8> = Vec::with_capacity(26);
        let dst: *mut u8 = vec.as_mut_ptr();
        unsafe {
            copy_nonoverlapping(cache.datetime_buf.as_ptr(), dst, 19);
            *dst.add(19) = TIME_DOT;
            write_three_digits_ptr(dst.add(20), millis_part);
            write_three_digits_ptr(dst.add(23), micros_rem);
            vec.set_len(26);
            String::from_utf8_unchecked(vec)
        }
    })
}

/// Gets the current timestamp in seconds since Unix epoch.
///
/// # Returns
///
/// - `u64` - The current timestamp in seconds
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn timestamp() -> u64 {
    let timezone_offset: u64 = from_env_var().value();
    let secs: u64 = TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        cached_unix_sec(cache)
    });
    secs.saturating_add(timezone_offset)
}

/// Gets the current timestamp in milliseconds since Unix epoch.
///
/// # Returns
///
/// - `u64` - The current timestamp in milliseconds
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn timestamp_millis() -> u64 {
    let timezone_offset: u64 = from_env_var().value();
    let (secs, subsec_ns): (u64, u64) =
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            cached_sec_and_subsec_ns(cache)
        });
    secs.saturating_add(timezone_offset) * 1_000 + (subsec_ns / NANOS_PER_MILLI)
}

/// Gets the current timestamp in microseconds since Unix epoch.
///
/// # Returns
///
/// - `u64` - The current timestamp in microseconds
#[cfg_attr(not(debug_assertions), inline(always))]
pub fn timestamp_micros() -> u64 {
    let timezone_offset: u64 = from_env_var().value();
    let (secs, subsec_ns): (u64, u64) =
        TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
            let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
            cached_sec_and_subsec_ns(cache)
        });
    secs.saturating_add(timezone_offset) * 1_000_000 + (subsec_ns / NANOS_PER_MICRO)
}
