use super::*;

/// Parsing, matching, and next-occurrence computation for [`CronSchedule`].
impl CronSchedule {
    /// Advances `*pos` past ASCII whitespace and returns the next non-whitespace token slice.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Trimmed cron expression bytes.
    /// - `&mut usize` - Scan cursor advanced to the end of the returned token.
    ///
    /// # Returns
    ///
    /// - `Option<&'a [u8]>` - Next whitespace-delimited field slice, or `None` at end of input.
    #[inline(always)]
    fn next_field<'a>(bytes: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
        let len: usize = bytes.len();
        let mut p: usize = *pos;
        while p < len && unsafe { *bytes.get_unchecked(p) }.is_ascii_whitespace() {
            p += 1;
        }
        if p >= len {
            *pos = len;
            return None;
        }
        let start: usize = p;
        p += 1;
        while p < len && !unsafe { *bytes.get_unchecked(p) }.is_ascii_whitespace() {
            p += 1;
        }
        *pos = p;
        Some(unsafe { bytes.get_unchecked(start..p) })
    }

    /// Parses a 5-field (`min hr dom mon dow`), 6-field (`sec min hr dom mon dow`), or `@alias` cron expression.
    ///
    /// # Arguments
    ///
    /// - `&str` - Cron expression string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, CronError>` - Compiled bitmask schedule or syntax error.
    #[inline]
    pub fn parse(expr: &str) -> Result<Self, CronError> {
        let raw_bytes: &[u8] = expr.as_bytes();
        let mut start: usize = 0;
        let mut end: usize = raw_bytes.len();
        while start < end && unsafe { *raw_bytes.get_unchecked(start) }.is_ascii_whitespace() {
            start += 1;
        }
        while end > start && unsafe { *raw_bytes.get_unchecked(end - 1) }.is_ascii_whitespace() {
            end -= 1;
        }
        let bytes: &[u8] = if start < end
            && (unsafe { *raw_bytes.get_unchecked(start) } >= 0x80
                || unsafe { *raw_bytes.get_unchecked(end - 1) } >= 0x80)
        {
            expr.trim().as_bytes()
        } else {
            unsafe { raw_bytes.get_unchecked(start..end) }
        };
        if bytes.is_empty() {
            return Err(CronError::InvalidFieldCount);
        }
        if unsafe { *bytes.get_unchecked(0) } == CRON_AT_BYTE {
            let trimmed: &str = unsafe { str::from_utf8_unchecked(bytes) };
            return match trimmed {
                ALIAS_YEARLY | ALIAS_ANNUALLY => Ok(SCHEDULE_YEARLY),
                ALIAS_MONTHLY => Ok(SCHEDULE_MONTHLY),
                ALIAS_WEEKLY => Ok(SCHEDULE_WEEKLY),
                ALIAS_DAILY | ALIAS_MIDNIGHT => Ok(SCHEDULE_DAILY),
                ALIAS_HOURLY => Ok(SCHEDULE_HOURLY),
                _ => Err(CronError::InvalidFieldCount),
            };
        }
        let mut pos: usize = 0;
        let f0: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        let f1: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        let f2: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        let f3: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        let f4: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        if pos == bytes.len() {
            let (minutes, _): (u64, bool) = parse_cron_field_bytes::<0, 59, CRON_MODE_NUMERIC>(f0)?;
            let (hours, _): (u64, bool) = parse_cron_field_bytes::<0, 23, CRON_MODE_NUMERIC>(f1)?;
            let (days, dom_wild): (u64, bool) =
                parse_cron_field_bytes::<1, 31, CRON_MODE_NUMERIC>(f2)?;
            let (months, _): (u64, bool) = parse_cron_field_bytes::<1, 12, CRON_MODE_MONTHS>(f3)?;
            let (weekdays, dow_wild): (u64, bool) =
                parse_cron_field_bytes::<0, 6, CRON_MODE_WEEKDAYS>(f4)?;
            return Ok(Self {
                seconds: 1,
                minutes,
                hours,
                days,
                months,
                weekdays,
                day_restricted: !dom_wild,
                weekday_restricted: !dow_wild,
            });
        }
        let f5: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        if pos != bytes.len() {
            return Err(CronError::InvalidFieldCount);
        }
        let (seconds, _): (u64, bool) = parse_cron_field_bytes::<0, 59, CRON_MODE_NUMERIC>(f0)?;
        let (minutes, _): (u64, bool) = parse_cron_field_bytes::<0, 59, CRON_MODE_NUMERIC>(f1)?;
        let (hours, _): (u64, bool) = parse_cron_field_bytes::<0, 23, CRON_MODE_NUMERIC>(f2)?;
        let (days, dom_wild): (u64, bool) = parse_cron_field_bytes::<1, 31, CRON_MODE_NUMERIC>(f3)?;
        let (months, _): (u64, bool) = parse_cron_field_bytes::<1, 12, CRON_MODE_MONTHS>(f4)?;
        let (weekdays, dow_wild): (u64, bool) =
            parse_cron_field_bytes::<0, 6, CRON_MODE_WEEKDAYS>(f5)?;
        Ok(Self {
            seconds,
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_restricted: !dom_wild,
            weekday_restricted: !dow_wild,
        })
    }

    /// Tests whether a UTC day `(day_of_month, weekday)` matches standard POSIX cron day semantics.
    ///
    /// When both day-of-month and day-of-week are restricted, either matching triggers (OR).
    ///
    /// # Arguments
    ///
    /// - `u8` - Day of month (`1..=31`).
    /// - `u8` - Day of week (`0..=6`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the day matches.
    #[inline(always)]
    fn day_matches(&self, day: u8, weekday: u8) -> bool {
        let Self {
            days,
            weekdays,
            day_restricted,
            weekday_restricted,
            ..
        } = self;
        let dom_hit: bool = (*days & (1u64 << day)) != 0;
        let dow_hit: bool = (*weekdays & (1u64 << weekday)) != 0;
        if *day_restricted && *weekday_restricted {
            dom_hit || dow_hit
        } else {
            dom_hit && dow_hit
        }
    }

    /// Tests in O(1) time whether `dt` matches this cron schedule.
    ///
    /// # Arguments
    ///
    /// - `UtcDateTime` - Decomposed UTC timestamp.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every field matches.
    #[inline(always)]
    pub fn matches_datetime(&self, dt: UtcDateTime) -> bool {
        let Self {
            seconds,
            minutes,
            hours,
            months,
            ..
        } = self;
        (*seconds & (1u64 << dt.get_second())) != 0
            && (*minutes & (1u64 << dt.get_minute())) != 0
            && (*hours & (1u64 << dt.get_hour())) != 0
            && (*months & (1u64 << dt.get_month())) != 0
            && self.day_matches(dt.get_day(), dt.get_weekday())
    }

    /// Tests in O(1) time whether `unix_secs` matches this cron schedule.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `unix_secs` matches.
    #[inline(always)]
    pub fn matches_unix_secs(&self, unix_secs: i64) -> bool {
        let Self {
            seconds,
            minutes,
            hours,
            months,
            weekdays,
            day_restricted,
            ..
        } = self;
        let (days, sod): (i64, u32) = if unix_secs >= 0 {
            let u: u64 = unix_secs as u64;
            let d: u64 = u / 86_400;
            (d as i64, (u - d * 86_400) as u32)
        } else {
            (
                unix_secs.div_euclid(86_400),
                unix_secs.rem_euclid(86_400) as u32,
            )
        };
        let hr: u32 = sod / 3_600;
        let rem: u32 = sod - hr * 3_600;
        let min: u32 = rem / 60;
        let sec: u32 = rem - min * 60;
        if ((*seconds & (1u64 << sec)) == 0)
            || ((*minutes & (1u64 << min)) == 0)
            || ((*hours & (1u64 << hr)) == 0)
        {
            return false;
        }
        if *months == ALL_MONTHS_MASK && !*day_restricted {
            let dow: u8 = weekday_from_days(days);
            return (*weekdays & (1u64 << dow)) != 0;
        }
        let (_, month, day): (i32, u8, u8) = civil_from_days(days);
        (*months & (1u64 << month)) != 0 && self.day_matches(day, weekday_from_days(days))
    }

    /// Computes the next Unix timestamp strictly greater than `after_unix_secs` matching this schedule.
    ///
    /// Uses direct bitmask field jumps (O(1) per field carry) rather than second-by-second stepping.
    ///
    /// # Arguments
    ///
    /// - `i64` - Exclusive lower bound Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<i64>` - Next matching Unix timestamp in seconds, or `None` if unreachable within 100 years.
    #[inline]
    pub fn next_after(&self, after_unix_secs: i64) -> Option<i64> {
        let start_secs: i64 = after_unix_secs.checked_add(1)?;
        let (start_days, sod): (i64, u32) = if start_secs >= 0 {
            let u: u64 = start_secs as u64;
            let d: u64 = u / 86_400;
            (d as i64, (u - d * 86_400) as u32)
        } else {
            (
                start_secs.div_euclid(86_400),
                start_secs.rem_euclid(86_400) as u32,
            )
        };
        let Self {
            seconds,
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_restricted,
            weekday_restricted,
        } = self;
        let first_sec: u8 = next_set_bit(*seconds, 0)?;
        let first_min: u8 = next_set_bit(*minutes, 0)?;
        let first_hr: u8 = next_set_bit(*hours, 0)?;
        let first_hms_secs: i64 =
            i64::from(first_hr) * 3600 + i64::from(first_min) * 60 + i64::from(first_sec);
        let mut hour: u8 = (sod / 3600) as u8;
        let rem: u32 = sod - (hour as u32) * 3600;
        let mut minute: u8 = (rem / 60) as u8;
        let mut second: u8 = (rem - (minute as u32) * 60) as u8;
        let w7: u64 = *weekdays & 0x7f;
        if *months == ALL_MONTHS_MASK && !*day_restricted {
            let dow: u8 = weekday_from_days(start_days);
            if (w7 & (1u64 << dow)) != 0
                && let Some((h, m, s)) =
                    next_hms_same_day(self, first_min, first_sec, hour, minute, second)
            {
                return Some(
                    start_days * 86_400 + i64::from(h) * 3600 + i64::from(m) * 60 + i64::from(s),
                );
            }
            let w14: u64 = w7 | (w7 << 7);
            let delta_days: i64 = i64::from((w14 >> (dow + 1)).trailing_zeros()) + 1;
            return Some((start_days + delta_days) * 86_400 + first_hms_secs);
        }
        let first_month: u8 = next_set_bit(*months, 1)?;
        let (mut year, mut month, mut day): (i32, u8, u8) = civil_from_days(start_days);
        let max_year: i32 = year.saturating_add(MAX_SEARCH_YEARS);
        let mut month_start_days: i64 = start_days - i64::from(day - 1);
        let mut cached_year: i32 = year;
        let mut cached_month: u8 = month;
        while year <= max_year {
            match next_set_bit(*months, month) {
                Some(next_m) if next_m == month => {}
                Some(next_m) => {
                    month = next_m;
                    day = 1;
                    hour = first_hr;
                    minute = first_min;
                    second = first_sec;
                }
                None => {
                    year += 1;
                    month = first_month;
                    day = 1;
                    hour = first_hr;
                    minute = first_min;
                    second = first_sec;
                    continue;
                }
            }
            if year != cached_year || month != cached_month {
                month_start_days = days_from_civil(year, month, 1);
            }
            let dim: u8 = days_in_month(year, month);
            let first_dow: u8 = weekday_from_days(month_start_days);
            let valid_days: u64 = month_day_mask(
                *days,
                *weekdays,
                *day_restricted,
                *weekday_restricted,
                first_dow,
                dim,
            );
            if let Some(matched_day) = next_set_bit(valid_days, day) {
                if matched_day == day {
                    if let Some((h, m, s)) =
                        next_hms_same_day(self, first_min, first_sec, hour, minute, second)
                    {
                        let day_unix: i64 =
                            (month_start_days + i64::from(matched_day - 1)) * 86_400;
                        return Some(
                            day_unix + i64::from(h) * 3600 + i64::from(m) * 60 + i64::from(s),
                        );
                    }
                    if let Some(next_day) = next_set_bit(valid_days, matched_day + 1) {
                        let day_unix: i64 = (month_start_days + i64::from(next_day - 1)) * 86_400;
                        return Some(day_unix + first_hms_secs);
                    }
                } else {
                    let day_unix: i64 = (month_start_days + i64::from(matched_day - 1)) * 86_400;
                    return Some(day_unix + first_hms_secs);
                }
            }
            month_start_days += i64::from(dim);
            if month == 12 {
                year += 1;
                month = 1;
            } else {
                month += 1;
            }
            cached_year = year;
            cached_month = month;
            day = 1;
            hour = first_hr;
            minute = first_min;
            second = first_sec;
        }
        None
    }
}

/// Parses a [`CronSchedule`] via [`FromStr`].
impl FromStr for CronSchedule {
    type Err = CronError;

    /// Parses `s` into a [`CronSchedule`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Cron expression string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed cron schedule or error.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}
