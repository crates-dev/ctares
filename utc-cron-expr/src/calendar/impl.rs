use super::*;

/// Construction and conversion methods for [`UtcDateTime`].
impl UtcDateTime {
    /// Decomposes Unix epoch seconds into a [`UtcDateTime`].
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Self` - Decomposed UTC civil date and time.
    #[inline(always)]
    pub const fn from_unix_secs(secs: i64) -> Self {
        if secs >= 0 && (secs as u64) <= FAST_MAX_SECS_2099 {
            let u: u64 = secs as u64;
            let days32: u32 = (u / 86_400) as u32;
            let sod: u32 = (u - (days32 as u64) * 86_400) as u32;
            let d68: u32 = days32 + 671;
            let n4: u32 = (d68 << 2) + 3;
            let y_off: u32 = ((n4 as u64 * 2_939_745) >> 32) as u32;
            let doy: u32 = (n4 - y_off * 1461) >> 2;
            let mp: u32 = ((5 * doy + 2) * 1714) >> 18;
            let day: u8 = (doy - (DAYS_BEFORE_MARCH_MONTH[mp as usize] as u32) + 1) as u8;
            let month: u8 = if mp < 10 {
                (mp + 3) as u8
            } else {
                (mp - 9) as u8
            };
            let year: i32 = (1968 + y_off + (mp >= 10) as u32) as i32;
            let weekday: u8 = ((days32 + 4) % 7) as u8;
            let hour: u8 = (sod / 3600) as u8;
            let rem: u32 = sod - (hour as u32) * 3600;
            let minute: u8 = (rem / 60) as u8;
            let second: u8 = (rem - (minute as u32) * 60) as u8;
            return Self {
                year,
                month,
                day,
                weekday,
                hour,
                minute,
                second,
            };
        }
        let (days, sod): (i64, u32) = if secs >= 0 {
            let u: u64 = secs as u64;
            ((u / 86_400) as i64, (u % 86_400) as u32)
        } else {
            (secs.div_euclid(86_400), secs.rem_euclid(86_400) as u32)
        };
        let (year, month, day): (i32, u8, u8) = Self::civil_from_days(days);
        let weekday: u8 = Self::weekday_from_days(days);
        let hour: u8 = (sod / 3600) as u8;
        let rem: u32 = sod - (hour as u32) * 3600;
        let minute: u8 = (rem / 60) as u8;
        let second: u8 = (rem - (minute as u32) * 60) as u8;
        Self {
            year,
            month,
            day,
            weekday,
            hour,
            minute,
            second,
        }
    }

    /// Converts this [`UtcDateTime`] back to Unix epoch seconds.
    ///
    /// # Returns
    ///
    /// - `i64` - Signed Unix timestamp in seconds.
    #[inline(always)]
    pub const fn to_unix_secs(self) -> i64 {
        let Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            ..
        } = self;
        let days: i64 = Self::days_from_civil(year, month, day);
        days * 86_400 + (hour as i64) * 3600 + (minute as i64) * 60 + (second as i64)
    }

    /// Reports whether Gregorian `year` is a leap year.
    ///
    /// # Arguments
    ///
    /// - `i32` - Full Gregorian year.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for leap years.
    #[inline(always)]
    pub const fn is_leap_year(year: i32) -> bool {
        (year & 3) == 0 && (year % 100 != 0 || year % 400 == 0)
    }

    /// Returns the number of days in Gregorian `(year, month)`.
    ///
    /// # Arguments
    ///
    /// - `i32` - Full Gregorian year.
    /// - `u8` - Month in `1..=12`.
    ///
    /// # Returns
    ///
    /// - `u8` - Number of days (`28`, `29`, `30`, or `31`).
    #[inline(always)]
    pub const fn days_in_month(year: i32, month: u8) -> u8 {
        if month == 2 {
            return 28 + Self::is_leap_year(year) as u8;
        }
        if month >= 1 && month <= 12 {
            DAYS_IN_MONTH_COMMON[month as usize]
        } else {
            30
        }
    }

    /// Returns the number of days elapsed in `year` before day 1 of `month` (`1..=12`).
    ///
    /// # Arguments
    ///
    /// - `i32` - Full Gregorian year.
    /// - `u8` - Month in `1..=12`.
    ///
    /// # Returns
    ///
    /// - `i64` - Day offset within `year` (`0` for January, `31` for February, etc.).
    #[inline(always)]
    pub(crate) const fn month_offset_in_year(year: i32, month: u8) -> i64 {
        let leap_adj: u16 = if month > 2 && Self::is_leap_year(year) {
            1
        } else {
            0
        };
        (DAYS_BEFORE_MONTH_COMMON[month as usize] + leap_adj) as i64
    }

    /// Converts a proleptic Gregorian date to days since `1970-01-01` (Howard Hinnant algorithm).
    ///
    /// # Arguments
    ///
    /// - `i32` - Full year.
    /// - `u8` - Month (`1..=12`).
    /// - `u8` - Day (`1..=31`).
    ///
    /// # Returns
    ///
    /// - `i64` - Signed days since `1970-01-01`.
    #[inline(always)]
    pub const fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
        if year >= 1970 && year <= 2099 && month.wrapping_sub(1) < 12 {
            let y: u32 = (year - 1970) as u32;
            let leaps: u32 = (y + 1) >> 2;
            let leap_cur: u32 = if month > 2 && (year & 3) == 0 { 1 } else { 0 };
            let base: u32 = y * 365 + leaps + (DAYS_BEFORE_MONTH_COMMON[month as usize] as u32);
            return (base + leap_cur + (day as u32) - 1) as i64;
        }
        let y: i64 = (year as i64) - if month <= 2 { 1 } else { 0 };
        let era: i64 = if y >= 0 { y } else { y - 399 } / 400;
        let yoe: u32 = (y - era * 400) as u32;
        let m: u32 = if month > 2 {
            (month - 3) as u32
        } else {
            (month + 9) as u32
        };
        let doy: u32 = (153 * m + 2) / 5 + (day as u32) - 1;
        let doe: u32 = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + (doe as i64) - 719_468
    }

    /// Converts days since `1970-01-01` back to `(year, month, day)` (Howard Hinnant algorithm).
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed days since `1970-01-01`.
    ///
    /// # Returns
    ///
    /// - `(i32, u8, u8)` - `(year, month, day)`.
    #[inline(always)]
    pub const fn civil_from_days(days: i64) -> (i32, u8, u8) {
        if days >= 0 && days <= FAST_MAX_DAYS_2099 {
            let d68: u32 = (days as u32) + 671;
            let n4: u32 = (d68 << 2) + 3;
            let y_off: u32 = ((n4 as u64 * 2_939_745) >> 32) as u32;
            let doy: u32 = (n4 - y_off * 1461) >> 2;
            let mp: u32 = ((5 * doy + 2) * 1714) >> 18;
            let d: u8 = (doy - (DAYS_BEFORE_MARCH_MONTH[mp as usize] as u32) + 1) as u8;
            let m: u8 = if mp < 10 {
                (mp + 3) as u8
            } else {
                (mp - 9) as u8
            };
            let year: i32 = (1968 + y_off + (mp >= 10) as u32) as i32;
            return (year, m, d);
        }
        let z: i64 = days + 719_468;
        let era: i64 = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe: u32 = (z - era * 146_097) as u32;
        let yoe: u32 = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y: i64 = (yoe as i64) + era * 400;
        let doy: u32 = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp: u32 = (5 * doy + 2) / 153;
        let d: u8 = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m: u8 = if mp < 10 {
            (mp + 3) as u8
        } else {
            (mp - 9) as u8
        };
        let year: i32 = (y + if m <= 2 { 1 } else { 0 }) as i32;
        (year, m, d)
    }

    /// Computes the day of week (`0 = Sunday ..= 6 = Saturday`) from days since `1970-01-01`.
    ///
    /// # Arguments
    ///
    /// - `i64` - Days since `1970-01-01` (Thursday = 4).
    ///
    /// # Returns
    ///
    /// - `u8` - Weekday in `0..=6`.
    #[inline(always)]
    pub const fn weekday_from_days(days: i64) -> u8 {
        let shifted: i64 = days + 4;
        if shifted >= 0 {
            ((shifted as u64) % 7) as u8
        } else {
            shifted.rem_euclid(7) as u8
        }
    }

    /// Returns the full Gregorian year.
    ///
    /// # Returns
    ///
    /// - `i32` - Year.
    #[inline(always)]
    pub const fn get_year(self) -> i32 {
        let Self { year, .. } = self;
        year
    }

    /// Returns the month (`1..=12`).
    ///
    /// # Returns
    ///
    /// - `u8` - Month.
    #[inline(always)]
    pub const fn get_month(self) -> u8 {
        let Self { month, .. } = self;
        month
    }

    /// Returns the day of month (`1..=31`).
    ///
    /// # Returns
    ///
    /// - `u8` - Day of month.
    #[inline(always)]
    pub const fn get_day(self) -> u8 {
        let Self { day, .. } = self;
        day
    }

    /// Returns the weekday (`0 = Sunday ..= 6 = Saturday`).
    ///
    /// # Returns
    ///
    /// - `u8` - Weekday.
    #[inline(always)]
    pub const fn get_weekday(self) -> u8 {
        let Self { weekday, .. } = self;
        weekday
    }

    /// Returns the hour (`0..=23`).
    ///
    /// # Returns
    ///
    /// - `u8` - Hour.
    #[inline(always)]
    pub const fn get_hour(self) -> u8 {
        let Self { hour, .. } = self;
        hour
    }

    /// Returns the minute (`0..=59`).
    ///
    /// # Returns
    ///
    /// - `u8` - Minute.
    #[inline(always)]
    pub const fn get_minute(self) -> u8 {
        let Self { minute, .. } = self;
        minute
    }

    /// Returns the second (`0..=59`).
    ///
    /// # Returns
    ///
    /// - `u8` - Second.
    #[inline(always)]
    pub const fn get_second(self) -> u8 {
        let Self { second, .. } = self;
        second
    }
}

/// Formats [`UtcDateTime`] as an ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`).
impl fmt::Display for UtcDateTime {
    /// Writes the UTC timestamp to the formatter.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let year: i32 = self.get_year();
        let month: u8 = self.get_month();
        let day: u8 = self.get_day();
        let hour: u8 = self.get_hour();
        let minute: u8 = self.get_minute();
        let second: u8 = self.get_second();
        if (0..=9999).contains(&year) {
            let y: usize = year as usize;
            let yh: u64 = u64::from(DIGIT_PAIRS_U16[y / 100]);
            let yl: u64 = u64::from(DIGIT_PAIRS_U16[y % 100]);
            let mo: u64 = u64::from(DIGIT_PAIRS_U16[month as usize]);
            let da: u64 = u64::from(DIGIT_PAIRS_U16[day as usize]);
            let hr: u64 = u64::from(DIGIT_PAIRS_U16[hour as usize]);
            let mi: u64 = u64::from(DIGIT_PAIRS_U16[minute as usize]);
            let se: u32 = u32::from(DIGIT_PAIRS_U16[second as usize]);
            let w0: u64 =
                yh + (yl << 16) + (u64::from(b'-') << 32) + (mo << 40) + (u64::from(b'-') << 56);
            let w1: u64 =
                da + (u64::from(b'T') << 16) + (hr << 24) + (u64::from(b':') << 40) + (mi << 48);
            let w2: u32 = u32::from(b':') + (se << 8) + (u32::from(b'Z') << 24);
            let mut buf: MaybeUninit<[u8; 20]> = MaybeUninit::uninit();
            let dst: *mut u8 = buf.as_mut_ptr().cast::<u8>();
            let text: &str = unsafe {
                write_unaligned(dst.cast::<u64>(), w0.to_le());
                write_unaligned(dst.add(8).cast::<u64>(), w1.to_le());
                write_unaligned(dst.add(16).cast::<u32>(), w2.to_le());
                str::from_utf8_unchecked(from_raw_parts(dst.cast_const(), 20))
            };
            return f.write_str(text);
        }
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z",
        )
    }
}
