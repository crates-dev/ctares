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
        let days: i64 = secs.div_euclid(86_400);
        let sod: u32 = secs.rem_euclid(86_400) as u32;
        let (year, month, day): (i32, u8, u8) = civil_from_days(days);
        let weekday: u8 = weekday_from_days(days);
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
        let days: i64 = days_from_civil(year, month, day);
        days * 86_400 + (hour as i64) * 3600 + (minute as i64) * 60 + (second as i64)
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
        if (0..=9999).contains(&year)
            && month <= 99
            && day <= 99
            && hour <= 99
            && minute <= 99
            && second <= 99
        {
            let y: usize = year as usize;
            let yh: usize = (y / 100) * 2;
            let yl: usize = (y % 100) * 2;
            let mo: usize = (month as usize) * 2;
            let da: usize = (day as usize) * 2;
            let hr: usize = (hour as usize) * 2;
            let mi: usize = (minute as usize) * 2;
            let se: usize = (second as usize) * 2;
            let buf: [u8; 20] = [
                DIGIT_PAIRS[yh],
                DIGIT_PAIRS[yh + 1],
                DIGIT_PAIRS[yl],
                DIGIT_PAIRS[yl + 1],
                b'-',
                DIGIT_PAIRS[mo],
                DIGIT_PAIRS[mo + 1],
                b'-',
                DIGIT_PAIRS[da],
                DIGIT_PAIRS[da + 1],
                b'T',
                DIGIT_PAIRS[hr],
                DIGIT_PAIRS[hr + 1],
                b':',
                DIGIT_PAIRS[mi],
                DIGIT_PAIRS[mi + 1],
                b':',
                DIGIT_PAIRS[se],
                DIGIT_PAIRS[se + 1],
                b'Z',
            ];
            let text: &str = unsafe { str::from_utf8_unchecked(&buf) };
            return f.write_str(text);
        }
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z",
        )
    }
}
