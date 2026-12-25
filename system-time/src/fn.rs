use super::*;

/// Reads the ARMv8 virtual timer count register in a single userspace instruction.
///
/// # Returns
///
/// - `u64` - Monotonic hardware counter value.
#[cfg(target_arch = "aarch64")]
#[inline]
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
    if cache.formatted_sec != sec {
        populate_formatted_buffers(cache, sec);
    }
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
#[inline]
pub(crate) fn cached_sec_and_subsec_ns(cache: &mut TimeFormatCache) -> (u64, u64) {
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
            if elapsed_ns < cache.resync_ns {
                return (cache.anchor_sec, cache.anchor_subsec_ns + elapsed_ns);
            }
        }
        let base_ns: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let sec: u64 = base_ns / NANOS_PER_SEC;
        let subsec_ns: u64 = base_ns - sec * NANOS_PER_SEC;
        cache.clock_origin = Some(now_inst);
        cache.resync_ns = CLOCK_RESYNC_NS.min(NANOS_PER_SEC - subsec_ns);
        cache.anchor_sec = sec;
        cache.anchor_subsec_ns = subsec_ns;
        if cache.formatted_sec != sec {
            populate_formatted_buffers(cache, sec);
        }
        (sec, subsec_ns)
    }
}

/// Ensures the per-thread calibrated clock and formatted buffers are current for the active second.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local timestamp cache.
///
/// # Returns
///
/// - `u64` - Whole Unix seconds since `UNIX_EPOCH`.
#[inline]
pub(crate) fn cached_unix_sec(cache: &mut TimeFormatCache) -> u64 {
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
#[inline]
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
#[inline]
pub(crate) unsafe fn write_three_digits_ptr(dst: *mut u8, value: u64) {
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
#[inline]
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
#[inline]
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
#[inline]
pub(crate) unsafe fn alloc_ascii_string(src: *const u8, len: usize) -> String {
    let mut vec: Vec<u8> = Vec::with_capacity(len);
    unsafe {
        copy_nonoverlapping(src, vec.as_mut_ptr(), len);
        vec.set_len(len);
        String::from_utf8_unchecked(vec)
    }
}

/// Populates `ymd`, `date_buf`, `datetime_buf`, and `gmt_buf` for `total_seconds`.
///
/// # Arguments
///
/// - `&mut TimeFormatCache` - Thread-local cache reference.
/// - `u64` - Whole Unix timestamp seconds.
#[cold]
#[inline(never)]
fn populate_formatted_buffers(cache: &mut TimeFormatCache, total_seconds: u64) {
    let days_since_epoch: u64 = total_seconds / SECONDS_PER_DAY;
    let (year, month, day): (u64, u64, u64) = SystemClock::compute_date(days_since_epoch);
    cache.ymd = (year, month, day);
    let clamped_year: u64 = year.min(MAX_FOUR_DIGIT_YEAR);
    let remaining_seconds: u64 = total_seconds - days_since_epoch * SECONDS_PER_DAY;
    let timezone_offset: u64 = Lang::from_env_var().value();
    let local_hour: u64 =
        ((remaining_seconds + timezone_offset) / SECONDS_PER_HOUR) % HOURS_PER_DAY;
    let utc_hour: u64 = remaining_seconds / SECONDS_PER_HOUR;
    let minute: u64 = (remaining_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second: u64 = remaining_seconds % SECONDS_PER_MINUTE;
    cache.formatted_sec = total_seconds;
    cache.tz_offset = timezone_offset;
    cache.local_hour = local_hour;
    cache.minute = minute;
    cache.second = second;
    write_datetime_prefix(
        &mut cache.datetime_buf,
        clamped_year,
        month,
        day,
        local_hour,
        minute,
        second,
    );
    cache
        .date_buf
        .copy_from_slice(&cache.datetime_buf[..DATE_BUF_LEN]);
    let weekday: usize = ((days_since_epoch + 4) % 7) as usize;
    let day_name: &[u8; 3] = &DAYS[weekday];
    let month_name: &[u8; 3] = &MONTHS[month as usize - 1];
    let gmt_buf: &mut [u8; GMT_BUF_LEN] = &mut cache.gmt_buf;
    gmt_buf[0..3].copy_from_slice(day_name);
    gmt_buf[3] = GMT_COMMA;
    gmt_buf[4] = DATE_TIME_SEP;
    write_two_digits(gmt_buf, 5, day);
    gmt_buf[7] = DATE_TIME_SEP;
    gmt_buf[8..11].copy_from_slice(month_name);
    gmt_buf[11] = DATE_TIME_SEP;
    write_four_digits(gmt_buf, 12, clamped_year);
    gmt_buf[16] = DATE_TIME_SEP;
    write_two_digits(gmt_buf, 17, utc_hour);
    gmt_buf[19] = TIME_COLON;
    write_two_digits(gmt_buf, 20, minute);
    gmt_buf[22] = TIME_COLON;
    write_two_digits(gmt_buf, 23, second);
    gmt_buf[25..29].copy_from_slice(&GMT_SUFFIX);
}

/// Returns the cached civil `(year, month, day)` triple for the current calibrated day.
///
/// # Returns
///
/// - `(u64, u64, u64)` - Tuple containing year, month, and day.
#[inline]
pub(crate) fn now_cached_ymd() -> (u64, u64, u64) {
    TIME_FORMAT_CACHE.with(|cell: &UnsafeCell<TimeFormatCache>| {
        let cache: &mut TimeFormatCache = unsafe { &mut *cell.get() };
        let _: u64 = cached_unix_sec(cache);
        cache.ymd
    })
}
