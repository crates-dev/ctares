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

    /// Splits trimmed cron expression bytes into 5 or 6 fields using scalar whitespace scanning.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Trimmed cron expression bytes.
    ///
    /// # Returns
    ///
    /// - `Result<([&[u8]; 6], bool), CronError>` - Fixed 6-slot field array and 6-field flag.
    #[inline(always)]
    fn split_fields_scalar(bytes: &[u8]) -> Result<([&[u8]; 6], bool), CronError> {
        let len: usize = bytes.len();
        let mut pos: usize = 0;
        let p0: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        let p1: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        let p2: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        let p3: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        let p4: &[u8] = Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
        if pos == len {
            Ok(([p0, p1, p2, p3, p4, &[]], false))
        } else {
            let p5: &[u8] =
                Self::next_field(bytes, &mut pos).ok_or(CronError::InvalidFieldCount)?;
            if pos != len {
                return Err(CronError::InvalidFieldCount);
            }
            Ok(([p0, p1, p2, p3, p4, p5], true))
        }
    }

    /// Parses five standard cron fields (`min hr dom mon dow`) into a [`CronSchedule`].
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Minute field bytes (`0..=59`).
    /// - `&[u8]` - Hour field bytes (`0..=23`).
    /// - `&[u8]` - Day-of-month field bytes (`1..=31`).
    /// - `&[u8]` - Month field bytes (`1..=12` or `JAN..=DEC`).
    /// - `&[u8]` - Day-of-week field bytes (`0..=7` or `SUN..=SAT`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, CronError>` - Compiled 5-field schedule or syntax error.
    #[inline(always)]
    fn parse_five_fields(
        f0: &[u8],
        f1: &[u8],
        f2: &[u8],
        f3: &[u8],
        f4: &[u8],
    ) -> Result<Self, CronError> {
        let (minutes, _): (u64, bool) = parse_cron_field_bytes(f0, 0, 59, CRON_MODE_NUMERIC)?;
        let (hours, _): (u64, bool) = parse_cron_field_bytes(f1, 0, 23, CRON_MODE_NUMERIC)?;
        let (days, dom_wild): (u64, bool) = parse_cron_field_bytes(f2, 1, 31, CRON_MODE_NUMERIC)?;
        let (months, _): (u64, bool) = parse_cron_field_bytes(f3, 1, 12, CRON_MODE_MONTHS)?;
        let (weekdays, dow_wild): (u64, bool) =
            parse_cron_field_bytes(f4, 0, 6, CRON_MODE_WEEKDAYS)?;
        let (uniform_step_secs, uniform_offset_units): (u32, u16) =
            detect_uniform_stride(1, minutes, hours, months, weekdays, !dom_wild);
        Ok(Self {
            seconds: 1,
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_restricted: !dom_wild,
            weekday_restricted: !dow_wild,
            uniform_step_secs,
            uniform_offset_units,
        })
    }

    /// Parses six extended cron fields (`sec min hr dom mon dow`) into a [`CronSchedule`].
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Second field bytes (`0..=59`).
    /// - `&[u8]` - Minute field bytes (`0..=59`).
    /// - `&[u8]` - Hour field bytes (`0..=23`).
    /// - `&[u8]` - Day-of-month field bytes (`1..=31`).
    /// - `&[u8]` - Month field bytes (`1..=12` or `JAN..=DEC`).
    /// - `&[u8]` - Day-of-week field bytes (`0..=7` or `SUN..=SAT`).
    ///
    /// # Returns
    ///
    /// - `Result<Self, CronError>` - Compiled 6-field schedule or syntax error.
    #[inline(always)]
    fn parse_six_fields(
        f0: &[u8],
        f1: &[u8],
        f2: &[u8],
        f3: &[u8],
        f4: &[u8],
        f5: &[u8],
    ) -> Result<Self, CronError> {
        let (seconds, _): (u64, bool) = parse_cron_field_bytes(f0, 0, 59, CRON_MODE_NUMERIC)?;
        let (minutes, _): (u64, bool) = parse_cron_field_bytes(f1, 0, 59, CRON_MODE_NUMERIC)?;
        let (hours, _): (u64, bool) = parse_cron_field_bytes(f2, 0, 23, CRON_MODE_NUMERIC)?;
        let (days, dom_wild): (u64, bool) = parse_cron_field_bytes(f3, 1, 31, CRON_MODE_NUMERIC)?;
        let (months, _): (u64, bool) = parse_cron_field_bytes(f4, 1, 12, CRON_MODE_MONTHS)?;
        let (weekdays, dow_wild): (u64, bool) =
            parse_cron_field_bytes(f5, 0, 6, CRON_MODE_WEEKDAYS)?;
        let (uniform_step_secs, uniform_offset_units): (u32, u16) =
            detect_uniform_stride(seconds, minutes, hours, months, weekdays, !dom_wild);
        Ok(Self {
            seconds,
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_restricted: !dom_wild,
            weekday_restricted: !dow_wild,
            uniform_step_secs,
            uniform_offset_units,
        })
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
        let raw_len: usize = raw_bytes.len();
        if raw_len == 0 {
            return Err(CronError::InvalidFieldCount);
        }
        let first_b: u8 = unsafe { *raw_bytes.get_unchecked(0) };
        let last_b: u8 = unsafe { *raw_bytes.get_unchecked(raw_len - 1) };
        let bytes: &[u8] = if first_b.wrapping_sub(CRON_PRINTABLE_MIN) < CRON_PRINTABLE_SPAN
            && last_b.wrapping_sub(CRON_PRINTABLE_MIN) < CRON_PRINTABLE_SPAN
        {
            raw_bytes
        } else {
            let mut start: usize = 0;
            let mut end: usize = raw_len;
            while start < end && unsafe { *raw_bytes.get_unchecked(start) }.is_ascii_whitespace() {
                start += 1;
            }
            while end > start && unsafe { *raw_bytes.get_unchecked(end - 1) }.is_ascii_whitespace()
            {
                end -= 1;
            }
            if start >= end {
                return Err(CronError::InvalidFieldCount);
            }
            if unsafe { *raw_bytes.get_unchecked(start) } >= 0x80
                || unsafe { *raw_bytes.get_unchecked(end - 1) } >= 0x80
            {
                expr.trim().as_bytes()
            } else {
                unsafe { raw_bytes.get_unchecked(start..end) }
            }
        };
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
        #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
        let (fields, is_six): ([&[u8]; 6], bool) = {
            let len: usize = bytes.len();
            let space_mask: Option<u64> = if (8..=15).contains(&len) {
                space_mask_swar_8_15(bytes).map(u64::from)
            } else if (16..=32).contains(&len) {
                space_mask_simd_16_32(bytes).map(u64::from)
            } else if (33..=64).contains(&len) {
                space_mask_simd_33_64(bytes)
            } else {
                None
            };
            if let Some(ws) = space_mask
                && (ws & (ws >> 1)) == 0
            {
                let spaces: u32 = ws.count_ones();
                if spaces == 4 {
                    let s0: usize = ws.trailing_zeros() as usize;
                    let m1: u64 = ws & (ws - 1);
                    let s1: usize = m1.trailing_zeros() as usize;
                    let m2: u64 = m1 & (m1 - 1);
                    let s2: usize = m2.trailing_zeros() as usize;
                    let m3: u64 = m2 & (m2 - 1);
                    let s3: usize = m3.trailing_zeros() as usize;
                    (
                        [
                            unsafe { bytes.get_unchecked(..s0) },
                            unsafe { bytes.get_unchecked(s0 + 1..s1) },
                            unsafe { bytes.get_unchecked(s1 + 1..s2) },
                            unsafe { bytes.get_unchecked(s2 + 1..s3) },
                            unsafe { bytes.get_unchecked(s3 + 1..len) },
                            &[],
                        ],
                        false,
                    )
                } else if spaces == 5 {
                    let s0: usize = ws.trailing_zeros() as usize;
                    let m1: u64 = ws & (ws - 1);
                    let s1: usize = m1.trailing_zeros() as usize;
                    let m2: u64 = m1 & (m1 - 1);
                    let s2: usize = m2.trailing_zeros() as usize;
                    let m3: u64 = m2 & (m2 - 1);
                    let s3: usize = m3.trailing_zeros() as usize;
                    let m4: u64 = m3 & (m3 - 1);
                    let s4: usize = m4.trailing_zeros() as usize;
                    (
                        [
                            unsafe { bytes.get_unchecked(..s0) },
                            unsafe { bytes.get_unchecked(s0 + 1..s1) },
                            unsafe { bytes.get_unchecked(s1 + 1..s2) },
                            unsafe { bytes.get_unchecked(s2 + 1..s3) },
                            unsafe { bytes.get_unchecked(s3 + 1..s4) },
                            unsafe { bytes.get_unchecked(s4 + 1..len) },
                        ],
                        true,
                    )
                } else {
                    return Err(CronError::InvalidFieldCount);
                }
            } else {
                Self::split_fields_scalar(bytes)?
            }
        };
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let (fields, is_six): ([&[u8]; 6], bool) = Self::split_fields_scalar(bytes)?;
        if is_six {
            Self::parse_six_fields(
                fields[0], fields[1], fields[2], fields[3], fields[4], fields[5],
            )
        } else {
            Self::parse_five_fields(fields[0], fields[1], fields[2], fields[3], fields[4])
        }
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
            uniform_step_secs,
            uniform_offset_units,
            ..
        } = self;
        let step_u32: u32 = *uniform_step_secs;
        if step_u32 != 0 {
            if unix_secs >= 0 {
                let u: u64 = unix_secs as u64;
                if *seconds == 1 {
                    let mins: u64 = (u >> 2).wrapping_mul(INV_15_MOD_2_64);
                    if ((u & 3) != 0) | (mins > MAX_NONNEG_TOTAL_MINS) {
                        return false;
                    }
                    return (mins % u64::from(step_u32 / 60)) == u64::from(*uniform_offset_units);
                }
                return (u % u64::from(step_u32)) == u64::from(*uniform_offset_units);
            }
            let offset_secs: i64 = if *seconds == 1 {
                i64::from(*uniform_offset_units) * 60
            } else {
                i64::from(*uniform_offset_units)
            };
            return unix_secs.rem_euclid(i64::from(step_u32)) == offset_secs;
        }
        let days: i64 = if unix_secs >= 0 {
            let u: u64 = unix_secs as u64;
            let total_mins: u64 = if *seconds == 1 {
                let mins: u64 = (u >> 2).wrapping_mul(INV_15_MOD_2_64);
                if ((u & 3) != 0) | (mins > MAX_NONNEG_TOTAL_MINS) {
                    return false;
                }
                mins
            } else {
                let mins: u64 = u / 60;
                let sec: u32 = (u - mins * 60) as u32;
                if (*seconds & (1u64 << sec)) == 0 {
                    return false;
                }
                mins
            };
            let total_hrs: u64 = total_mins / 60;
            let min: u32 = (total_mins - total_hrs * 60) as u32;
            if (*minutes & (1u64 << min)) == 0 {
                return false;
            }
            let d: u64 = total_hrs / 24;
            let hr: u32 = (total_hrs - d * 24) as u32;
            if (*hours & (1u64 << hr)) == 0 {
                return false;
            }
            d as i64
        } else {
            let d: i64 = unix_secs.div_euclid(86_400);
            let sod: u32 = unix_secs.rem_euclid(86_400) as u32;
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
            d
        };
        if *months == ALL_MONTHS_MASK && !*day_restricted {
            let dow: u8 = UtcDateTime::weekday_from_days(days);
            return (*weekdays & (1u64 << dow)) != 0;
        }
        let (_, month, day): (i32, u8, u8) = UtcDateTime::civil_from_days(days);
        (*months & (1u64 << month)) != 0
            && self.day_matches(day, UtcDateTime::weekday_from_days(days))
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
        let Self {
            seconds,
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_restricted,
            weekday_restricted,
            uniform_step_secs,
            uniform_offset_units,
        } = self;
        if *uniform_step_secs != 0 && after_unix_secs >= 0 {
            let step: u64 = u64::from(*uniform_step_secs);
            let off: u64 = if *seconds == 1 {
                u64::from(*uniform_offset_units) * 60
            } else {
                u64::from(*uniform_offset_units)
            };
            let u: u64 = start_secs as u64;
            let next: u64 = if u <= off {
                off
            } else {
                let rem: u64 = (u - off) % step;
                if rem == 0 { u } else { u + (step - rem) }
            };
            return i64::try_from(next).ok();
        }
        if *seconds == 1 && *months == ALL_MONTHS_MASK && !*day_restricted && after_unix_secs >= 0 {
            let u_next: u64 = (after_unix_secs as u64) + 60;
            let start_days: u64 = u_next / 86_400;
            let sod: u32 = (u_next - start_days * 86_400) as u32;
            let w7: u64 = *weekdays;
            let hour: u32 = sod / 3_600;
            let minute: u32 = (sod - hour * 3_600) / 60;
            if w7 == ALL_WEEKDAYS_MASK {
                let m_rem: u64 = *minutes & (!0u64 << minute);
                let h_cur: u64 = *hours & (!0u64 << hour);
                let h_nxt: u64 = *hours & (!0u64 << (hour + 1));
                let h_rem: u64 = if m_rem != 0 { h_cur } else { h_nxt };
                if h_rem != 0 {
                    let h: u32 = h_rem.trailing_zeros();
                    let m_mask: u64 = if h == hour { m_rem } else { *minutes };
                    let m: u32 = m_mask.trailing_zeros();
                    return Some(
                        (start_days as i64) * 86_400 + i64::from(h) * 3_600 + i64::from(m) * 60,
                    );
                }
                let first_hm_secs: i64 = i64::from(hours.trailing_zeros()) * 3_600
                    + i64::from(minutes.trailing_zeros()) * 60;
                return Some(((start_days as i64) + 1) * 86_400 + first_hm_secs);
            }
            let dow: u8 = ((start_days + 4) % 7) as u8;
            if (w7 & (1u64 << dow)) != 0 {
                let m_rem: u64 = *minutes & (!0u64 << minute);
                let h_cur: u64 = *hours & (!0u64 << hour);
                let h_nxt: u64 = *hours & (!0u64 << (hour + 1));
                let h_rem: u64 = if m_rem != 0 { h_cur } else { h_nxt };
                if h_rem != 0 {
                    let h: u32 = h_rem.trailing_zeros();
                    let m_mask: u64 = if h == hour { m_rem } else { *minutes };
                    let m: u32 = m_mask.trailing_zeros();
                    return Some(
                        (start_days as i64) * 86_400 + i64::from(h) * 3_600 + i64::from(m) * 60,
                    );
                }
            }
            let first_hm_secs: i64 = i64::from(hours.trailing_zeros()) * 3_600
                + i64::from(minutes.trailing_zeros()) * 60;
            let w14: u64 = w7 | (w7 << 7);
            let delta_days: i64 = i64::from((w14 >> (dow + 1)).trailing_zeros()) + 1;
            return Some(((start_days as i64) + delta_days) * 86_400 + first_hm_secs);
        }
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
        let first_sec: u8 = seconds.trailing_zeros() as u8;
        let first_min: u8 = minutes.trailing_zeros() as u8;
        let first_hr: u8 = hours.trailing_zeros() as u8;
        if *months == ALL_MONTHS_MASK && !*day_restricted {
            let w7: u64 = *weekdays;
            let dow: u8 = UtcDateTime::weekday_from_days(start_days);
            if (w7 & (1u64 << dow)) != 0 {
                let hour: u8 = (sod / 3600) as u8;
                let rem: u32 = sod - (hour as u32) * 3600;
                let minute: u8 = (rem / 60) as u8;
                let second: u8 = (rem - (minute as u32) * 60) as u8;
                if let Some((h, m, s)) = next_hms_same_day(self, hour, minute, second) {
                    return Some(
                        start_days * 86_400
                            + i64::from(h) * 3600
                            + i64::from(m) * 60
                            + i64::from(s),
                    );
                }
            }
            let first_hms_secs: i64 =
                i64::from(first_hr) * 3600 + i64::from(first_min) * 60 + i64::from(first_sec);
            let w14: u64 = w7 | (w7 << 7);
            let delta_days: i64 = i64::from((w14 >> (dow + 1)).trailing_zeros()) + 1;
            return Some((start_days + delta_days) * 86_400 + first_hms_secs);
        }
        let first_hms_secs: i64 =
            i64::from(first_hr) * 3600 + i64::from(first_min) * 60 + i64::from(first_sec);
        let first_month: u8 = months.trailing_zeros() as u8;
        let (mut year, mut month, day): (i32, u8, u8) = UtcDateTime::civil_from_days(start_days);
        let max_year: i32 = year.saturating_add(MAX_SEARCH_YEARS);
        if !*weekday_restricted {
            if (*months & (1u64 << month)) != 0 {
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid_days: u64 = *days & (((1u64 << dim) - 1) << 1);
                if let Some(matched_day) = next_set_bit(valid_days, day) {
                    if matched_day == day {
                        let hour: u8 = (sod / 3600) as u8;
                        let rem: u32 = sod - (hour as u32) * 3600;
                        let minute: u8 = (rem / 60) as u8;
                        let second: u8 = (rem - (minute as u32) * 60) as u8;
                        if let Some((h, m, s)) = next_hms_same_day(self, hour, minute, second) {
                            return Some(
                                start_days * 86_400
                                    + i64::from(h) * 3600
                                    + i64::from(m) * 60
                                    + i64::from(s),
                            );
                        }
                        if let Some(next_day) = next_set_bit(valid_days, day + 1) {
                            return Some(
                                (start_days + i64::from(next_day - day)) * 86_400 + first_hms_secs,
                            );
                        }
                    } else {
                        return Some(
                            (start_days + i64::from(matched_day - day)) * 86_400 + first_hms_secs,
                        );
                    }
                }
            }
            match next_set_bit(*months, month + 1) {
                Some(next_m) => month = next_m,
                None => {
                    year += 1;
                    month = first_month;
                }
            }
            while year <= max_year {
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid_days: u64 = *days & (((1u64 << dim) - 1) << 1);
                if valid_days != 0 {
                    let matched_day: u8 = valid_days.trailing_zeros() as u8;
                    return Some(
                        UtcDateTime::days_from_civil(year, month, matched_day) * 86_400
                            + first_hms_secs,
                    );
                }
                match next_set_bit(*months, month + 1) {
                    Some(next_m) => month = next_m,
                    None => {
                        year += 1;
                        month = first_month;
                    }
                }
            }
            return None;
        }
        if (*months & (1u64 << month)) != 0 {
            let month_start_days: i64 = start_days - i64::from(day - 1);
            let dim: u8 = UtcDateTime::days_in_month(year, month);
            let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
            let valid_days: u64 =
                month_day_mask_weekday(*days, *weekdays, *day_restricted, first_dow, dim);
            if let Some(matched_day) = next_set_bit(valid_days, day) {
                if matched_day == day {
                    let hour: u8 = (sod / 3600) as u8;
                    let rem: u32 = sod - (hour as u32) * 3600;
                    let minute: u8 = (rem / 60) as u8;
                    let second: u8 = (rem - (minute as u32) * 60) as u8;
                    if let Some((h, m, s)) = next_hms_same_day(self, hour, minute, second) {
                        return Some(
                            start_days * 86_400
                                + i64::from(h) * 3600
                                + i64::from(m) * 60
                                + i64::from(s),
                        );
                    }
                    if let Some(next_day) = next_set_bit(valid_days, day + 1) {
                        return Some(
                            (start_days + i64::from(next_day - day)) * 86_400 + first_hms_secs,
                        );
                    }
                } else {
                    return Some(
                        (start_days + i64::from(matched_day - day)) * 86_400 + first_hms_secs,
                    );
                }
            }
        }
        match next_set_bit(*months, month + 1) {
            Some(next_m) => month = next_m,
            None => {
                year += 1;
                month = first_month;
            }
        }
        let next_month_start: i64 = UtcDateTime::days_from_civil(year, month, 1);
        let dim: u8 = UtcDateTime::days_in_month(year, month);
        let first_dow: u8 = UtcDateTime::weekday_from_days(next_month_start);
        let valid_days: u64 =
            month_day_mask_weekday(*days, *weekdays, *day_restricted, first_dow, dim);
        let matched_day: u8 = valid_days.trailing_zeros() as u8;
        Some((next_month_start + i64::from(matched_day - 1)) * 86_400 + first_hms_secs)
    }

    /// Fills `dst[0..count]` with an arithmetic progression `first_ts + i * step` using 16-byte-aligned 8-way SIMD stores.
    ///
    /// Starts at `dst[0]` so every 128-bit/256-bit SIMD store is naturally aligned to `Vec`'s allocation boundary
    /// with zero cache-line-splitting unaligned stores.
    ///
    /// # Arguments
    ///
    /// - `i64` - First matching timestamp written at `dst[0]`.
    /// - `i64` - Constant step in seconds between consecutive timestamps (positive or negative).
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn fill_uniform_stride(first_ts: i64, step: i64, count: usize, dst: *mut i64) {
        let mut written: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if count >= 16 {
            let s2: i64 = step * 2;
            let s3: i64 = step * 3;
            let s4: i64 = step * 4;
            let s5: i64 = step * 5;
            let s6: i64 = step * 6;
            let s7: i64 = step * 7;
            let s8: i64 = step * 8;
            let s16: i64 = step * 16;
            let init0: [i64; 2] = [first_ts, first_ts + step];
            let init1: [i64; 2] = [first_ts + s2, first_ts + s3];
            let init2: [i64; 2] = [first_ts + s4, first_ts + s5];
            let init3: [i64; 2] = [first_ts + s6, first_ts + s7];
            unsafe {
                let vstep8: int64x2_t = vdupq_n_s64(s8);
                let vstep16: int64x2_t = vdupq_n_s64(s16);
                let mut v0: int64x2_t = vld1q_s64(init0.as_ptr());
                let mut v1: int64x2_t = vld1q_s64(init1.as_ptr());
                let mut v2: int64x2_t = vld1q_s64(init2.as_ptr());
                let mut v3: int64x2_t = vld1q_s64(init3.as_ptr());
                let mut v4: int64x2_t = vaddq_s64(v0, vstep8);
                let mut v5: int64x2_t = vaddq_s64(v1, vstep8);
                let mut v6: int64x2_t = vaddq_s64(v2, vstep8);
                let mut v7: int64x2_t = vaddq_s64(v3, vstep8);
                while written + 16 <= count {
                    vst1q_s64(dst.add(written), v0);
                    vst1q_s64(dst.add(written + 2), v1);
                    vst1q_s64(dst.add(written + 4), v2);
                    vst1q_s64(dst.add(written + 6), v3);
                    vst1q_s64(dst.add(written + 8), v4);
                    vst1q_s64(dst.add(written + 10), v5);
                    vst1q_s64(dst.add(written + 12), v6);
                    vst1q_s64(dst.add(written + 14), v7);
                    v0 = vaddq_s64(v0, vstep16);
                    v1 = vaddq_s64(v1, vstep16);
                    v2 = vaddq_s64(v2, vstep16);
                    v3 = vaddq_s64(v3, vstep16);
                    v4 = vaddq_s64(v4, vstep16);
                    v5 = vaddq_s64(v5, vstep16);
                    v6 = vaddq_s64(v6, vstep16);
                    v7 = vaddq_s64(v7, vstep16);
                    written += 16;
                }
                if written + 8 <= count {
                    vst1q_s64(dst.add(written), v0);
                    vst1q_s64(dst.add(written + 2), v1);
                    vst1q_s64(dst.add(written + 4), v2);
                    vst1q_s64(dst.add(written + 6), v3);
                    written += 8;
                }
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        if count >= 16 {
            let s2: i64 = step * 2;
            let s3: i64 = step * 3;
            let s4: i64 = step * 4;
            let s8: i64 = step * 8;
            let s16: i64 = step * 16;
            unsafe {
                let vstep4: __m256i = _mm256_set1_epi64x(s4);
                let vstep8: __m256i = _mm256_set1_epi64x(s8);
                let vstep16: __m256i = _mm256_set1_epi64x(s16);
                let mut v0: __m256i =
                    _mm256_set_epi64x(first_ts + s3, first_ts + s2, first_ts + step, first_ts);
                let mut v1: __m256i = _mm256_add_epi64(v0, vstep4);
                let mut v2: __m256i = _mm256_add_epi64(v0, vstep8);
                let mut v3: __m256i = _mm256_add_epi64(v1, vstep8);
                while written + 16 <= count {
                    _mm256_storeu_si256(dst.add(written).cast::<__m256i>(), v0);
                    _mm256_storeu_si256(dst.add(written + 4).cast::<__m256i>(), v1);
                    _mm256_storeu_si256(dst.add(written + 8).cast::<__m256i>(), v2);
                    _mm256_storeu_si256(dst.add(written + 12).cast::<__m256i>(), v3);
                    v0 = _mm256_add_epi64(v0, vstep16);
                    v1 = _mm256_add_epi64(v1, vstep16);
                    v2 = _mm256_add_epi64(v2, vstep16);
                    v3 = _mm256_add_epi64(v3, vstep16);
                    written += 16;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        if written + 8 <= count {
            let cur_base: i64 = first_ts + (written as i64) * step;
            let s2: i64 = step * 2;
            let s3: i64 = step * 3;
            let s4: i64 = step * 4;
            let s5: i64 = step * 5;
            let s6: i64 = step * 6;
            let s7: i64 = step * 7;
            let s8: i64 = step * 8;
            unsafe {
                let mut v0: __m128i = _mm_set_epi64x(cur_base + step, cur_base);
                let mut v1: __m128i = _mm_set_epi64x(cur_base + s3, cur_base + s2);
                let mut v2: __m128i = _mm_set_epi64x(cur_base + s5, cur_base + s4);
                let mut v3: __m128i = _mm_set_epi64x(cur_base + s7, cur_base + s6);
                let vstep8: __m128i = _mm_set1_epi64x(s8);
                while written + 8 <= count {
                    _mm_storeu_si128(dst.add(written).cast::<__m128i>(), v0);
                    _mm_storeu_si128(dst.add(written + 2).cast::<__m128i>(), v1);
                    _mm_storeu_si128(dst.add(written + 4).cast::<__m128i>(), v2);
                    _mm_storeu_si128(dst.add(written + 6).cast::<__m128i>(), v3);
                    v0 = _mm_add_epi64(v0, vstep8);
                    v1 = _mm_add_epi64(v1, vstep8);
                    v2 = _mm_add_epi64(v2, vstep8);
                    v3 = _mm_add_epi64(v3, vstep8);
                    written += 8;
                }
            }
        }
        let mut base: i64 = first_ts + (written as i64) * step;
        let s2: i64 = step * 2;
        let s3: i64 = step * 3;
        let s4: i64 = step * 4;
        unsafe {
            while written + 4 <= count {
                dst.add(written).write(base);
                dst.add(written + 1).write(base + step);
                dst.add(written + 2).write(base + s2);
                dst.add(written + 3).write(base + s3);
                base += s4;
                written += 4;
            }
            while written < count {
                dst.add(written).write(base);
                base += step;
                written += 1;
            }
        }
    }

    /// Streams `dst[..n]` as `day_base + offsets[..n]` using 8x/4x-unrolled NEON/AVX2/SSE2 `i64` vector additions.
    ///
    /// # Arguments
    ///
    /// - `i64` - Midnight Unix timestamp of the target day in seconds.
    /// - `*const i64` - Pointer to `n` precomputed intra-day second offsets.
    /// - `usize` - Number of timestamps to write (`<= offsets.len()`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= n`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn add_day_offsets_simd(day_base: i64, offsets: *const i64, n: usize, dst: *mut i64) {
        let mut k: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let vbase: int64x2_t = vdupq_n_s64(day_base);
            while k + 16 <= n {
                let o0: int64x2_t = vld1q_s64(offsets.add(k));
                let o1: int64x2_t = vld1q_s64(offsets.add(k + 2));
                let o2: int64x2_t = vld1q_s64(offsets.add(k + 4));
                let o3: int64x2_t = vld1q_s64(offsets.add(k + 6));
                let o4: int64x2_t = vld1q_s64(offsets.add(k + 8));
                let o5: int64x2_t = vld1q_s64(offsets.add(k + 10));
                let o6: int64x2_t = vld1q_s64(offsets.add(k + 12));
                let o7: int64x2_t = vld1q_s64(offsets.add(k + 14));
                vst1q_s64(dst.add(k), vaddq_s64(vbase, o0));
                vst1q_s64(dst.add(k + 2), vaddq_s64(vbase, o1));
                vst1q_s64(dst.add(k + 4), vaddq_s64(vbase, o2));
                vst1q_s64(dst.add(k + 6), vaddq_s64(vbase, o3));
                vst1q_s64(dst.add(k + 8), vaddq_s64(vbase, o4));
                vst1q_s64(dst.add(k + 10), vaddq_s64(vbase, o5));
                vst1q_s64(dst.add(k + 12), vaddq_s64(vbase, o6));
                vst1q_s64(dst.add(k + 14), vaddq_s64(vbase, o7));
                k += 16;
            }
            while k + 2 <= n {
                let o0: int64x2_t = vld1q_s64(offsets.add(k));
                vst1q_s64(dst.add(k), vaddq_s64(vbase, o0));
                k += 2;
            }
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        unsafe {
            let vbase: __m256i = _mm256_set1_epi64x(day_base);
            while k + 16 <= n {
                let o0: __m256i = _mm256_loadu_si256(offsets.add(k).cast::<__m256i>());
                let o1: __m256i = _mm256_loadu_si256(offsets.add(k + 4).cast::<__m256i>());
                let o2: __m256i = _mm256_loadu_si256(offsets.add(k + 8).cast::<__m256i>());
                let o3: __m256i = _mm256_loadu_si256(offsets.add(k + 12).cast::<__m256i>());
                _mm256_storeu_si256(dst.add(k).cast::<__m256i>(), _mm256_add_epi64(vbase, o0));
                _mm256_storeu_si256(
                    dst.add(k + 4).cast::<__m256i>(),
                    _mm256_add_epi64(vbase, o1),
                );
                _mm256_storeu_si256(
                    dst.add(k + 8).cast::<__m256i>(),
                    _mm256_add_epi64(vbase, o2),
                );
                _mm256_storeu_si256(
                    dst.add(k + 12).cast::<__m256i>(),
                    _mm256_add_epi64(vbase, o3),
                );
                k += 16;
            }
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let vbase: __m128i = _mm_set1_epi64x(day_base);
            while k + 8 <= n {
                let o0: __m128i = _mm_loadu_si128(offsets.add(k).cast::<__m128i>());
                let o1: __m128i = _mm_loadu_si128(offsets.add(k + 2).cast::<__m128i>());
                let o2: __m128i = _mm_loadu_si128(offsets.add(k + 4).cast::<__m128i>());
                let o3: __m128i = _mm_loadu_si128(offsets.add(k + 6).cast::<__m128i>());
                _mm_storeu_si128(dst.add(k).cast::<__m128i>(), _mm_add_epi64(vbase, o0));
                _mm_storeu_si128(dst.add(k + 2).cast::<__m128i>(), _mm_add_epi64(vbase, o1));
                _mm_storeu_si128(dst.add(k + 4).cast::<__m128i>(), _mm_add_epi64(vbase, o2));
                _mm_storeu_si128(dst.add(k + 6).cast::<__m128i>(), _mm_add_epi64(vbase, o3));
                k += 8;
            }
            while k + 2 <= n {
                let o0: __m128i = _mm_loadu_si128(offsets.add(k).cast::<__m128i>());
                _mm_storeu_si128(dst.add(k).cast::<__m128i>(), _mm_add_epi64(vbase, o0));
                k += 2;
            }
        }
        unsafe {
            while k < n {
                dst.add(k).write(day_base + *offsets.add(k));
                k += 1;
            }
        }
    }

    /// Streams periodic `i64` timestamps repeating every `period` entries (`8`, `10`, or `12`) with 16-byte-aligned SIMD stores.
    ///
    /// Expects `dst[0..period]` to already hold the first complete period so every SIMD load and store
    /// starts on an even index aligned to `Vec`'s 16-byte allocation boundary.
    ///
    /// # Arguments
    ///
    /// - `*mut i64` - Destination buffer with `dst[0..period]` already initialized and capacity `>= count`.
    /// - `usize` - Even repetition period (`8`, `10`, or `12`).
    /// - `i64` - Exact signed second offset added per repetition period.
    /// - `usize` - Total output count (`>= period`).
    ///
    /// # Returns
    ///
    /// - `usize` - Number of timestamps written (`<= count`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn stream_periodic_simd(
        dst: *mut i64,
        period: usize,
        stride_secs: i64,
        count: usize,
    ) -> usize {
        let mut written: usize = period;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let vstride: int64x2_t = vdupq_n_s64(stride_secs);
            let mut v0: int64x2_t = vaddq_s64(vld1q_s64(dst), vstride);
            let mut v1: int64x2_t = vaddq_s64(vld1q_s64(dst.add(2)), vstride);
            let mut v2: int64x2_t = vaddq_s64(vld1q_s64(dst.add(4)), vstride);
            let mut v3: int64x2_t = vaddq_s64(vld1q_s64(dst.add(6)), vstride);
            if period == 8 {
                while written + 8 <= count {
                    vst1q_s64(dst.add(written), v0);
                    vst1q_s64(dst.add(written + 2), v1);
                    vst1q_s64(dst.add(written + 4), v2);
                    vst1q_s64(dst.add(written + 6), v3);
                    v0 = vaddq_s64(v0, vstride);
                    v1 = vaddq_s64(v1, vstride);
                    v2 = vaddq_s64(v2, vstride);
                    v3 = vaddq_s64(v3, vstride);
                    written += 8;
                }
            } else if period == 10 {
                let mut v4: int64x2_t = vaddq_s64(vld1q_s64(dst.add(8)), vstride);
                while written + 10 <= count {
                    vst1q_s64(dst.add(written), v0);
                    vst1q_s64(dst.add(written + 2), v1);
                    vst1q_s64(dst.add(written + 4), v2);
                    vst1q_s64(dst.add(written + 6), v3);
                    vst1q_s64(dst.add(written + 8), v4);
                    v0 = vaddq_s64(v0, vstride);
                    v1 = vaddq_s64(v1, vstride);
                    v2 = vaddq_s64(v2, vstride);
                    v3 = vaddq_s64(v3, vstride);
                    v4 = vaddq_s64(v4, vstride);
                    written += 10;
                }
            } else {
                let mut v4: int64x2_t = vaddq_s64(vld1q_s64(dst.add(8)), vstride);
                let mut v5: int64x2_t = vaddq_s64(vld1q_s64(dst.add(10)), vstride);
                while written + 12 <= count {
                    vst1q_s64(dst.add(written), v0);
                    vst1q_s64(dst.add(written + 2), v1);
                    vst1q_s64(dst.add(written + 4), v2);
                    vst1q_s64(dst.add(written + 6), v3);
                    vst1q_s64(dst.add(written + 8), v4);
                    vst1q_s64(dst.add(written + 10), v5);
                    v0 = vaddq_s64(v0, vstride);
                    v1 = vaddq_s64(v1, vstride);
                    v2 = vaddq_s64(v2, vstride);
                    v3 = vaddq_s64(v3, vstride);
                    v4 = vaddq_s64(v4, vstride);
                    v5 = vaddq_s64(v5, vstride);
                    written += 12;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let vstride: __m128i = _mm_set1_epi64x(stride_secs);
            let mut v0: __m128i = _mm_add_epi64(_mm_loadu_si128(dst.cast::<__m128i>()), vstride);
            let mut v1: __m128i =
                _mm_add_epi64(_mm_loadu_si128(dst.add(2).cast::<__m128i>()), vstride);
            let mut v2: __m128i =
                _mm_add_epi64(_mm_loadu_si128(dst.add(4).cast::<__m128i>()), vstride);
            let mut v3: __m128i =
                _mm_add_epi64(_mm_loadu_si128(dst.add(6).cast::<__m128i>()), vstride);
            if period == 8 {
                while written + 8 <= count {
                    _mm_storeu_si128(dst.add(written).cast::<__m128i>(), v0);
                    _mm_storeu_si128(dst.add(written + 2).cast::<__m128i>(), v1);
                    _mm_storeu_si128(dst.add(written + 4).cast::<__m128i>(), v2);
                    _mm_storeu_si128(dst.add(written + 6).cast::<__m128i>(), v3);
                    v0 = _mm_add_epi64(v0, vstride);
                    v1 = _mm_add_epi64(v1, vstride);
                    v2 = _mm_add_epi64(v2, vstride);
                    v3 = _mm_add_epi64(v3, vstride);
                    written += 8;
                }
            } else if period == 10 {
                let mut v4: __m128i =
                    _mm_add_epi64(_mm_loadu_si128(dst.add(8).cast::<__m128i>()), vstride);
                while written + 10 <= count {
                    _mm_storeu_si128(dst.add(written).cast::<__m128i>(), v0);
                    _mm_storeu_si128(dst.add(written + 2).cast::<__m128i>(), v1);
                    _mm_storeu_si128(dst.add(written + 4).cast::<__m128i>(), v2);
                    _mm_storeu_si128(dst.add(written + 6).cast::<__m128i>(), v3);
                    _mm_storeu_si128(dst.add(written + 8).cast::<__m128i>(), v4);
                    v0 = _mm_add_epi64(v0, vstride);
                    v1 = _mm_add_epi64(v1, vstride);
                    v2 = _mm_add_epi64(v2, vstride);
                    v3 = _mm_add_epi64(v3, vstride);
                    v4 = _mm_add_epi64(v4, vstride);
                    written += 10;
                }
            } else {
                let mut v4: __m128i =
                    _mm_add_epi64(_mm_loadu_si128(dst.add(8).cast::<__m128i>()), vstride);
                let mut v5: __m128i =
                    _mm_add_epi64(_mm_loadu_si128(dst.add(10).cast::<__m128i>()), vstride);
                while written + 12 <= count {
                    _mm_storeu_si128(dst.add(written).cast::<__m128i>(), v0);
                    _mm_storeu_si128(dst.add(written + 2).cast::<__m128i>(), v1);
                    _mm_storeu_si128(dst.add(written + 4).cast::<__m128i>(), v2);
                    _mm_storeu_si128(dst.add(written + 6).cast::<__m128i>(), v3);
                    _mm_storeu_si128(dst.add(written + 8).cast::<__m128i>(), v4);
                    _mm_storeu_si128(dst.add(written + 10).cast::<__m128i>(), v5);
                    v0 = _mm_add_epi64(v0, vstride);
                    v1 = _mm_add_epi64(v1, vstride);
                    v2 = _mm_add_epi64(v2, vstride);
                    v3 = _mm_add_epi64(v3, vstride);
                    v4 = _mm_add_epi64(v4, vstride);
                    v5 = _mm_add_epi64(v5, vstride);
                    written += 12;
                }
            }
        }
        unsafe {
            while written < count {
                let prev: i64 = *dst.add(written - period);
                dst.add(written).write(prev + stride_secs);
                written += 1;
            }
        }
        written
    }

    /// Streams periodic timestamps for any `period >= 8` by reading `dst[written - period]` in 8-lane SIMD batches.
    ///
    /// # Arguments
    ///
    /// - `*mut i64` - Destination buffer whose first `period` entries are already initialized.
    /// - `usize` - Repetition period (`>= 8`).
    /// - `i64` - Signed constant timestamp offset added per `period` entries.
    /// - `usize` - Total output count (`> period`).
    #[inline(never)]
    unsafe fn stream_periodic_general_simd(
        dst: *mut i64,
        period: usize,
        stride_secs: i64,
        count: usize,
    ) {
        if period == 8 || period == 10 || period == 12 {
            let _: usize = unsafe { Self::stream_periodic_simd(dst, period, stride_secs, count) };
            return;
        }
        let mut written: usize = period;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let vstride: int64x2_t = vdupq_n_s64(stride_secs);
            while written + 8 <= count {
                let src: *const i64 = dst.add(written - period);
                let out: *mut i64 = dst.add(written);
                let v0: int64x2_t = vaddq_s64(vld1q_s64(src), vstride);
                let v1: int64x2_t = vaddq_s64(vld1q_s64(src.add(2)), vstride);
                let v2: int64x2_t = vaddq_s64(vld1q_s64(src.add(4)), vstride);
                let v3: int64x2_t = vaddq_s64(vld1q_s64(src.add(6)), vstride);
                vst1q_s64(out, v0);
                vst1q_s64(out.add(2), v1);
                vst1q_s64(out.add(4), v2);
                vst1q_s64(out.add(6), v3);
                written += 8;
            }
            while written + 2 <= count {
                let v: int64x2_t = vaddq_s64(vld1q_s64(dst.add(written - period)), vstride);
                vst1q_s64(dst.add(written), v);
                written += 2;
            }
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let vstride: __m128i = _mm_set1_epi64x(stride_secs);
            while written + 8 <= count {
                let src: *const i64 = dst.add(written - period);
                let out: *mut i64 = dst.add(written);
                let v0: __m128i = _mm_add_epi64(_mm_loadu_si128(src.cast::<__m128i>()), vstride);
                let v1: __m128i =
                    _mm_add_epi64(_mm_loadu_si128(src.add(2).cast::<__m128i>()), vstride);
                let v2: __m128i =
                    _mm_add_epi64(_mm_loadu_si128(src.add(4).cast::<__m128i>()), vstride);
                let v3: __m128i =
                    _mm_add_epi64(_mm_loadu_si128(src.add(6).cast::<__m128i>()), vstride);
                _mm_storeu_si128(out.cast::<__m128i>(), v0);
                _mm_storeu_si128(out.add(2).cast::<__m128i>(), v1);
                _mm_storeu_si128(out.add(4).cast::<__m128i>(), v2);
                _mm_storeu_si128(out.add(6).cast::<__m128i>(), v3);
                written += 8;
            }
            while written + 2 <= count {
                let v: __m128i = _mm_add_epi64(
                    _mm_loadu_si128(dst.add(written - period).cast::<__m128i>()),
                    vstride,
                );
                _mm_storeu_si128(dst.add(written).cast::<__m128i>(), v);
                written += 2;
            }
        }
        unsafe {
            while written < count {
                let prev: i64 = *dst.add(written - period);
                dst.add(written).write(prev + stride_secs);
                written += 1;
            }
        }
    }

    /// Computes `(period, stride_secs)` with `period >= 8` for periodic SIMD streaming over `base_period`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Base repetition count (`>= 1`).
    /// - `i64` - Base signed timestamp stride in seconds.
    ///
    /// # Returns
    ///
    /// - `(usize, i64)` - `(effective_period, effective_stride_secs)` with `effective_period >= 8`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn periodic_simd_params(base_period: usize, base_stride: i64) -> (usize, i64) {
        if base_period >= 8 {
            return (base_period, base_stride);
        }
        let mult: usize = match base_period {
            2 | 3 => 4,
            _ => 2,
        };
        (base_period * mult, base_stride * (mult as i64))
    }

    /// Fills `dst[1..count]` for calendar-restricted (`day`/`month`) single-HMS schedules using incremental year-day stepping.
    ///
    /// # Arguments
    ///
    /// - `(i32, u8, i64, u64)` - Initial `(year, month, year_start_days, rem_days)` cursor state.
    /// - `(u64, u64, u64, bool, bool)` - `(months, days, weekdays, day_restricted, weekday_restricted)`.
    /// - `i64` - Constant intra-day offset (`sod`) for the sole daily firing time.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_single_hms_calendar(
        init: (i32, u8, i64, u64),
        rules: (u64, u64, u64, bool, bool),
        first_hms_secs: i64,
        count: usize,
        dst: *mut i64,
    ) {
        let (mut year, mut month, mut year_start_days, mut rem_days): (i32, u8, i64, u64) = init;
        let (months, days, weekdays, day_restricted, weekday_restricted): (
            u64,
            u64,
            u64,
            bool,
            bool,
        ) = rules;
        let first_month: u8 = months.trailing_zeros() as u8;
        let mut month_start_days: i64 =
            year_start_days + UtcDateTime::month_offset_in_year(year, month);
        let mut written: usize = 1;
        loop {
            if rem_days != 0 {
                let month_base_secs: i64 = (month_start_days - 1) * 86_400 + first_hms_secs;
                let lo: u32 = rem_days.trailing_zeros();
                let shifted: u64 = rem_days >> lo;
                if (shifted & (shifted + 1)) == 0 {
                    let run: usize = (shifted.trailing_ones() as usize).min(count - written);
                    if run >= 4 {
                        unsafe {
                            Self::fill_uniform_stride(
                                month_base_secs + i64::from(lo) * 86_400,
                                86_400,
                                run,
                                dst.add(written),
                            );
                        }
                        written += run;
                        rem_days = 0;
                    }
                }
                while rem_days != 0 && written < count {
                    let next_day: u32 = rem_days.trailing_zeros();
                    rem_days &= rem_days - 1;
                    unsafe {
                        dst.add(written)
                            .write(month_base_secs + i64::from(next_day) * 86_400);
                    }
                    written += 1;
                }
            }
            if written >= count {
                return;
            }
            loop {
                match next_set_bit(months, month + 1) {
                    Some(next_m) => month = next_m,
                    None => {
                        year_start_days += 365 + i64::from(UtcDateTime::is_leap_year(year));
                        year += 1;
                        month = first_month;
                    }
                }
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid: u64 = if weekday_restricted {
                    month_start_days =
                        year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                    month_day_mask_weekday(days, weekdays, day_restricted, first_dow, dim)
                } else {
                    days & (((1u64 << dim) - 1) << 1)
                };
                if valid != 0 {
                    if !weekday_restricted {
                        month_start_days =
                            year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    }
                    rem_days = valid;
                    break;
                }
            }
        }
    }

    /// Fills `dst[1..count]` for calendar-restricted multi-HMS schedules (`2..=144` triggers/day) via SIMD day streaming.
    ///
    /// # Arguments
    ///
    /// - `(i64, i64)` - `(day_base, first_sod)` of the already-written first occurrence.
    /// - `(i32, u8, i64, u64)` - Initial `(year, month, year_start_days, rem_days)` cursor state.
    /// - `(u64, u64, u64)` - `(hours, minutes, seconds)` bitmasks.
    /// - `(u64, u64, u64, bool, bool)` - `(months, days, weekdays, day_restricted, weekday_restricted)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_hms_calendar(
        first_day: (i64, i64),
        init: (i32, u8, i64, u64),
        hms: (u64, u64, u64),
        rules: (u64, u64, u64, bool, bool),
        count: usize,
        dst: *mut i64,
    ) {
        let (day_base, first_sod): (i64, i64) = first_day;
        let (mut year, mut month, mut year_start_days, mut rem_days): (i32, u8, i64, u64) = init;
        let (hours_mask, minutes_mask, seconds_mask): (u64, u64, u64) = hms;
        let (months, days, weekdays, day_restricted, weekday_restricted): (
            u64,
            u64,
            u64,
            bool,
            bool,
        ) = rules;
        let mut day_offsets: [MaybeUninit<i64>; 144] = [MaybeUninit::uninit(); 144];
        let mut per_day: usize = 0;
        let mut first_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = h_bits.trailing_zeros();
            h_bits &= h_bits - 1;
            let h_sec: i64 = i64::from(h) * 3600;
            let mut m_bits: u64 = minutes_mask;
            while m_bits != 0 {
                let m: u32 = m_bits.trailing_zeros();
                m_bits &= m_bits - 1;
                let hm_sec: i64 = h_sec + i64::from(m) * 60;
                let mut s_bits: u64 = seconds_mask;
                while s_bits != 0 {
                    let s: u32 = s_bits.trailing_zeros();
                    s_bits &= s_bits - 1;
                    let off: i64 = hm_sec + i64::from(s);
                    if off == first_sod {
                        first_idx = per_day;
                    }
                    day_offsets[per_day].write(off);
                    per_day += 1;
                }
            }
        }
        let off_ptr: *const i64 = day_offsets.as_ptr().cast::<i64>();
        let mut written: usize = 1;
        let rem_first: usize = (per_day - (first_idx + 1)).min(count - 1);
        if rem_first > 0 {
            unsafe {
                Self::add_day_offsets_simd(
                    day_base,
                    off_ptr.add(first_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
            if written >= count {
                return;
            }
        }
        let first_month: u8 = months.trailing_zeros() as u8;
        let mut month_start_days: i64 =
            year_start_days + UtcDateTime::month_offset_in_year(year, month);
        let (run_period, run_stride): (usize, i64) = Self::periodic_simd_params(per_day, 86_400);
        let seed_days: usize = run_period / per_day;
        loop {
            if rem_days != 0 {
                let month_base_secs: i64 = (month_start_days - 1) * 86_400;
                let lo: u32 = rem_days.trailing_zeros();
                let shifted: u64 = rem_days >> lo;
                if (shifted & (shifted + 1)) == 0 {
                    let total_days: usize = shifted.trailing_ones() as usize;
                    let run_entries: usize = (total_days * per_day).min(count - written);
                    if run_entries > run_period {
                        let run_dst: *mut i64 = unsafe { dst.add(written) };
                        let mut sd: usize = 0;
                        let mut seeded: usize = 0;
                        let mut cur_day_base: i64 = month_base_secs + i64::from(lo) * 86_400;
                        while sd < seed_days {
                            unsafe {
                                Self::add_day_offsets_simd(
                                    cur_day_base,
                                    off_ptr,
                                    per_day,
                                    run_dst.add(seeded),
                                );
                            }
                            seeded += per_day;
                            cur_day_base += 86_400;
                            sd += 1;
                        }
                        unsafe {
                            Self::stream_periodic_general_simd(
                                run_dst,
                                run_period,
                                run_stride,
                                run_entries,
                            );
                        }
                        written += run_entries;
                        rem_days = 0;
                    }
                }
                while rem_days != 0 && written < count {
                    let next_day: u32 = rem_days.trailing_zeros();
                    rem_days &= rem_days - 1;
                    let cur_day_base: i64 = month_base_secs + i64::from(next_day) * 86_400;
                    let take: usize = per_day.min(count - written);
                    unsafe {
                        Self::add_day_offsets_simd(cur_day_base, off_ptr, take, dst.add(written));
                    }
                    written += take;
                }
            }
            if written >= count {
                return;
            }
            loop {
                match next_set_bit(months, month + 1) {
                    Some(next_m) => month = next_m,
                    None => {
                        year_start_days += 365 + i64::from(UtcDateTime::is_leap_year(year));
                        year += 1;
                        month = first_month;
                    }
                }
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid: u64 = if weekday_restricted {
                    month_start_days =
                        year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                    month_day_mask_weekday(days, weekdays, day_restricted, first_dow, dim)
                } else {
                    days & (((1u64 << dim) - 1) << 1)
                };
                if valid != 0 {
                    if !weekday_restricted {
                        month_start_days =
                            year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    }
                    rem_days = valid;
                    break;
                }
            }
        }
    }

    /// Fills `dst[1..count]` for high-frequency calendar-restricted schedules (`<= 144` triggers/hour) via intra-hour SIMD streaming.
    ///
    /// Precomputes intra-hour `minute * 60 + second` offsets once on the stack and streams each
    /// matching hour on matching calendar days across 8 lanes per SIMD iteration.
    ///
    /// # Arguments
    ///
    /// - `(i64, u8, i64)` - `(day_base, first_hour, first_soh)` of the already-written first occurrence.
    /// - `(i32, u8, i64, u64)` - Initial `(year, month, year_start_days, rem_days)` cursor state.
    /// - `(u64, u64, u64)` - `(hours_mask, minutes_mask, seconds_mask)` bitmasks.
    /// - `(u64, u64, u64, bool, bool)` - `(months, days, weekdays, day_restricted, weekday_restricted)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_ms_hourly_calendar(
        first_day: (i64, u8, i64),
        init: (i32, u8, i64, u64),
        hms: (u64, u64, u64),
        rules: (u64, u64, u64, bool, bool),
        count: usize,
        dst: *mut i64,
    ) {
        let (mut day_base, first_hour, first_soh): (i64, u8, i64) = first_day;
        let (mut year, mut month, mut year_start_days, mut rem_days): (i32, u8, i64, u64) = init;
        let (hours_mask, minutes_mask, seconds_mask): (u64, u64, u64) = hms;
        let (months, days, weekdays, day_restricted, weekday_restricted): (
            u64,
            u64,
            u64,
            bool,
            bool,
        ) = rules;
        let mut hr_offsets: [MaybeUninit<i64>; 360] = [MaybeUninit::uninit(); 360];
        let mut per_hour: usize = 0;
        let mut first_idx: usize = 0;
        let mut m_bits: u64 = minutes_mask;
        while m_bits != 0 {
            let m: u32 = m_bits.trailing_zeros();
            m_bits &= m_bits - 1;
            let m_sec: i64 = i64::from(m) * 60;
            let mut s_bits: u64 = seconds_mask;
            while s_bits != 0 {
                let s: u32 = s_bits.trailing_zeros();
                s_bits &= s_bits - 1;
                let off: i64 = m_sec + i64::from(s);
                if off == first_soh {
                    first_idx = per_hour;
                }
                hr_offsets[per_hour].write(off);
                per_hour += 1;
            }
        }
        let mut day_hours: [i64; 24] = [0i64; 24];
        let mut hr_count: usize = 0;
        let mut first_h_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = h_bits.trailing_zeros();
            h_bits &= h_bits - 1;
            if h == u32::from(first_hour) {
                first_h_idx = hr_count;
            }
            day_hours[hr_count] = i64::from(h) * 3600;
            hr_count += 1;
        }
        let off_ptr: *const i64 = hr_offsets.as_ptr().cast::<i64>();
        let mut written: usize = 1;
        let rem_first: usize = (per_hour - (first_idx + 1)).min(count - 1);
        if rem_first > 0 {
            let hr_base: i64 = day_base + day_hours[first_h_idx];
            unsafe {
                Self::add_day_offsets_simd(
                    hr_base,
                    off_ptr.add(first_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
            if written >= count {
                return;
            }
        }
        let mut hi: usize = first_h_idx + 1;
        while hi < hr_count && written < count {
            let hr_base: i64 = day_base + unsafe { *day_hours.get_unchecked(hi) };
            let take: usize = per_hour.min(count - written);
            unsafe {
                Self::add_day_offsets_simd(hr_base, off_ptr, take, dst.add(written));
            }
            written += take;
            hi += 1;
        }
        if written >= count {
            return;
        }
        let first_month: u8 = months.trailing_zeros() as u8;
        let mut month_start_days: i64 =
            year_start_days + UtcDateTime::month_offset_in_year(year, month);
        let per_day: usize = hr_count * per_hour;
        loop {
            if rem_days != 0 {
                let lo: u32 = rem_days.trailing_zeros();
                let shifted: u64 = rem_days >> lo;
                if (shifted & (shifted + 1)) == 0 {
                    let total_days: usize = shifted.trailing_ones() as usize;
                    let run_entries: usize = (total_days * per_day).min(count - written);
                    if run_entries > per_day {
                        let run_dst: *mut i64 = unsafe { dst.add(written) };
                        let first_day_base: i64 = (month_start_days + i64::from(lo - 1)) * 86_400;
                        let mut seeded: usize = 0;
                        let mut h_idx: usize = 0;
                        while h_idx < hr_count {
                            let hr_base: i64 =
                                first_day_base + unsafe { *day_hours.get_unchecked(h_idx) };
                            unsafe {
                                Self::add_day_offsets_simd(
                                    hr_base,
                                    off_ptr,
                                    per_hour,
                                    run_dst.add(seeded),
                                );
                            }
                            seeded += per_hour;
                            h_idx += 1;
                        }
                        unsafe {
                            Self::stream_periodic_general_simd(
                                run_dst,
                                per_day,
                                86_400,
                                run_entries,
                            );
                        }
                        written += run_entries;
                        rem_days = 0;
                    }
                }
            }
            while rem_days != 0 && written < count {
                let next_day: u32 = rem_days.trailing_zeros();
                rem_days &= rem_days - 1;
                day_base = (month_start_days + i64::from(next_day - 1)) * 86_400;
                let mut h_idx: usize = 0;
                while h_idx < hr_count && written < count {
                    let hr_base: i64 = day_base + unsafe { *day_hours.get_unchecked(h_idx) };
                    let take: usize = per_hour.min(count - written);
                    unsafe {
                        Self::add_day_offsets_simd(hr_base, off_ptr, take, dst.add(written));
                    }
                    written += take;
                    h_idx += 1;
                }
            }
            if written >= count {
                return;
            }
            loop {
                match next_set_bit(months, month + 1) {
                    Some(next_m) => month = next_m,
                    None => {
                        year_start_days += 365 + i64::from(UtcDateTime::is_leap_year(year));
                        year += 1;
                        month = first_month;
                    }
                }
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid: u64 = if weekday_restricted {
                    month_start_days =
                        year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                    month_day_mask_weekday(days, weekdays, day_restricted, first_dow, dim)
                } else {
                    days & (((1u64 << dim) - 1) << 1)
                };
                if valid != 0 {
                    if !weekday_restricted {
                        month_start_days =
                            year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    }
                    rem_days = valid;
                    break;
                }
            }
        }
    }

    /// Fills `dst[1..count]` backwards for high-frequency calendar-restricted schedules (`<= 144` triggers/hour) via SIMD streaming.
    ///
    /// # Arguments
    ///
    /// - `(i64, u8, i64)` - `(day_base, first_hour, first_soh)` of the already-written first occurrence.
    /// - `(i32, u8, i64, u64)` - Initial `(year, month, year_start_days, rem_days)` cursor state.
    /// - `(u64, u64, u64)` - `(hours_mask, minutes_mask, seconds_mask)` bitmasks.
    /// - `(u64, u64, u64, bool, bool)` - `(months, days, weekdays, day_restricted, weekday_restricted)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_ms_hourly_calendar_prev(
        first_day: (i64, u8, i64),
        init: (i32, u8, i64, u64),
        hms: (u64, u64, u64),
        rules: (u64, u64, u64, bool, bool),
        count: usize,
        dst: *mut i64,
    ) {
        let (mut day_base, first_hour, first_soh): (i64, u8, i64) = first_day;
        let (mut year, mut month, mut year_start_days, mut rem_days): (i32, u8, i64, u64) = init;
        let (hours_mask, minutes_mask, seconds_mask): (u64, u64, u64) = hms;
        let (months, days, weekdays, day_restricted, weekday_restricted): (
            u64,
            u64,
            u64,
            bool,
            bool,
        ) = rules;
        let mut hr_offsets: [MaybeUninit<i64>; 360] = [MaybeUninit::uninit(); 360];
        let mut per_hour: usize = 0;
        let mut first_idx: usize = 0;
        let mut m_bits: u64 = minutes_mask;
        while m_bits != 0 {
            let m: u32 = 63 - m_bits.leading_zeros();
            m_bits ^= 1u64 << m;
            let m_sec: i64 = i64::from(m) * 60;
            let mut s_bits: u64 = seconds_mask;
            while s_bits != 0 {
                let s: u32 = 63 - s_bits.leading_zeros();
                s_bits ^= 1u64 << s;
                let off: i64 = m_sec + i64::from(s);
                if off == first_soh {
                    first_idx = per_hour;
                }
                hr_offsets[per_hour].write(off);
                per_hour += 1;
            }
        }
        let mut day_hours: [i64; 24] = [0i64; 24];
        let mut hr_count: usize = 0;
        let mut first_h_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = 63 - h_bits.leading_zeros();
            h_bits ^= 1u64 << h;
            if h == u32::from(first_hour) {
                first_h_idx = hr_count;
            }
            day_hours[hr_count] = i64::from(h) * 3600;
            hr_count += 1;
        }
        let off_ptr: *const i64 = hr_offsets.as_ptr().cast::<i64>();
        let mut written: usize = 1;
        let rem_first: usize = (per_hour - (first_idx + 1)).min(count - 1);
        if rem_first > 0 {
            let hr_base: i64 = day_base + day_hours[first_h_idx];
            unsafe {
                Self::add_day_offsets_simd(
                    hr_base,
                    off_ptr.add(first_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
            if written >= count {
                return;
            }
        }
        let mut hi: usize = first_h_idx + 1;
        while hi < hr_count && written < count {
            let hr_base: i64 = day_base + unsafe { *day_hours.get_unchecked(hi) };
            let take: usize = per_hour.min(count - written);
            unsafe {
                Self::add_day_offsets_simd(hr_base, off_ptr, take, dst.add(written));
            }
            written += take;
            hi += 1;
        }
        if written >= count {
            return;
        }
        let last_month: u8 = 63 - months.leading_zeros() as u8;
        let mut month_start_days: i64 =
            year_start_days + UtcDateTime::month_offset_in_year(year, month);
        let per_day: usize = hr_count * per_hour;
        loop {
            if rem_days != 0 {
                let lo: u32 = rem_days.trailing_zeros();
                let shifted: u64 = rem_days >> lo;
                if (shifted & (shifted + 1)) == 0 {
                    let total_bits: u32 = shifted.trailing_ones();
                    let run_entries: usize = ((total_bits as usize) * per_day).min(count - written);
                    if run_entries > per_day {
                        let hi: u32 = lo + total_bits - 1;
                        let run_dst: *mut i64 = unsafe { dst.add(written) };
                        let first_day_base: i64 = (month_start_days + i64::from(hi - 1)) * 86_400;
                        let mut seeded: usize = 0;
                        let mut h_idx: usize = 0;
                        while h_idx < hr_count {
                            let hr_base: i64 =
                                first_day_base + unsafe { *day_hours.get_unchecked(h_idx) };
                            unsafe {
                                Self::add_day_offsets_simd(
                                    hr_base,
                                    off_ptr,
                                    per_hour,
                                    run_dst.add(seeded),
                                );
                            }
                            seeded += per_hour;
                            h_idx += 1;
                        }
                        unsafe {
                            Self::stream_periodic_general_simd(
                                run_dst,
                                per_day,
                                -86_400,
                                run_entries,
                            );
                        }
                        written += run_entries;
                        rem_days = 0;
                    }
                }
            }
            while rem_days != 0 && written < count {
                let prev_day: u32 = 63 - rem_days.leading_zeros();
                rem_days ^= 1u64 << prev_day;
                day_base = (month_start_days + i64::from(prev_day - 1)) * 86_400;
                let mut h_idx: usize = 0;
                while h_idx < hr_count && written < count {
                    let hr_base: i64 = day_base + unsafe { *day_hours.get_unchecked(h_idx) };
                    let take: usize = per_hour.min(count - written);
                    unsafe {
                        Self::add_day_offsets_simd(hr_base, off_ptr, take, dst.add(written));
                    }
                    written += take;
                    h_idx += 1;
                }
            }
            if written >= count {
                return;
            }
            loop {
                match prev_set_bit(months, month - 1) {
                    Some(prev_m) => month = prev_m,
                    None => {
                        year -= 1;
                        year_start_days -= 365 + i64::from(UtcDateTime::is_leap_year(year));
                        month = last_month;
                    }
                }
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid: u64 = if weekday_restricted {
                    month_start_days =
                        year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                    month_day_mask_weekday(days, weekdays, day_restricted, first_dow, dim)
                } else {
                    days & (((1u64 << dim) - 1) << 1)
                };
                if valid != 0 {
                    if !weekday_restricted {
                        month_start_days =
                            year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    }
                    rem_days = valid;
                    break;
                }
            }
        }
    }

    /// Fills `dst[1..count]` backwards for calendar-restricted single-HMS schedules using incremental year-day stepping.
    ///
    /// # Arguments
    ///
    /// - `(i32, u8, i64, u64)` - Initial `(year, month, year_start_days, rem_days)` cursor state.
    /// - `(u64, u64, u64, bool, bool)` - `(months, days, weekdays, day_restricted, weekday_restricted)`.
    /// - `i64` - Constant intra-day offset (`sod`) for the sole daily firing time.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_single_hms_calendar_prev(
        init: (i32, u8, i64, u64),
        rules: (u64, u64, u64, bool, bool),
        first_hms_secs: i64,
        count: usize,
        dst: *mut i64,
    ) {
        let (mut year, mut month, mut year_start_days, mut rem_days): (i32, u8, i64, u64) = init;
        let (months, days, weekdays, day_restricted, weekday_restricted): (
            u64,
            u64,
            u64,
            bool,
            bool,
        ) = rules;
        let last_month: u8 = 63 - months.leading_zeros() as u8;
        let mut month_start_days: i64 =
            year_start_days + UtcDateTime::month_offset_in_year(year, month);
        let mut written: usize = 1;
        loop {
            if rem_days != 0 {
                let month_base_secs: i64 = (month_start_days - 1) * 86_400 + first_hms_secs;
                let lo: u32 = rem_days.trailing_zeros();
                let shifted: u64 = rem_days >> lo;
                if (shifted & (shifted + 1)) == 0 {
                    let total_bits: u32 = shifted.trailing_ones();
                    let run: usize = (total_bits as usize).min(count - written);
                    if run >= 4 {
                        let hi: u32 = lo + total_bits - 1;
                        unsafe {
                            Self::fill_uniform_stride(
                                month_base_secs + i64::from(hi) * 86_400,
                                -86_400,
                                run,
                                dst.add(written),
                            );
                        }
                        written += run;
                        rem_days = 0;
                    }
                }
                while rem_days != 0 && written < count {
                    let prev_day: u32 = 63 - rem_days.leading_zeros();
                    rem_days ^= 1u64 << prev_day;
                    unsafe {
                        dst.add(written)
                            .write(month_base_secs + i64::from(prev_day) * 86_400);
                    }
                    written += 1;
                }
            }
            if written >= count {
                return;
            }
            loop {
                match prev_set_bit(months, month - 1) {
                    Some(prev_m) => month = prev_m,
                    None => {
                        year -= 1;
                        year_start_days -= 365 + i64::from(UtcDateTime::is_leap_year(year));
                        month = last_month;
                    }
                }
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid: u64 = if weekday_restricted {
                    month_start_days =
                        year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                    month_day_mask_weekday(days, weekdays, day_restricted, first_dow, dim)
                } else {
                    days & (((1u64 << dim) - 1) << 1)
                };
                if valid != 0 {
                    if !weekday_restricted {
                        month_start_days =
                            year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    }
                    rem_days = valid;
                    break;
                }
            }
        }
    }

    /// Fills `dst[1..count]` backwards for calendar-restricted multi-HMS schedules (`2..=144` triggers/day) via SIMD day streaming.
    ///
    /// # Arguments
    ///
    /// - `(i64, i64)` - `(day_base, first_sod)` of the already-written first occurrence.
    /// - `(i32, u8, i64, u64)` - Initial `(year, month, year_start_days, rem_days)` cursor state.
    /// - `(u64, u64, u64)` - `(hours, minutes, seconds)` bitmasks.
    /// - `(u64, u64, u64, bool, bool)` - `(months, days, weekdays, day_restricted, weekday_restricted)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_hms_calendar_prev(
        first_day: (i64, i64),
        init: (i32, u8, i64, u64),
        hms: (u64, u64, u64),
        rules: (u64, u64, u64, bool, bool),
        count: usize,
        dst: *mut i64,
    ) {
        let (day_base, first_sod): (i64, i64) = first_day;
        let (mut year, mut month, mut year_start_days, mut rem_days): (i32, u8, i64, u64) = init;
        let (hours_mask, minutes_mask, seconds_mask): (u64, u64, u64) = hms;
        let (months, days, weekdays, day_restricted, weekday_restricted): (
            u64,
            u64,
            u64,
            bool,
            bool,
        ) = rules;
        let mut day_offsets: [MaybeUninit<i64>; 144] = [MaybeUninit::uninit(); 144];
        let mut per_day: usize = 0;
        let mut first_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = 63 - h_bits.leading_zeros();
            h_bits ^= 1u64 << h;
            let h_sec: i64 = i64::from(h) * 3600;
            let mut m_bits: u64 = minutes_mask;
            while m_bits != 0 {
                let m: u32 = 63 - m_bits.leading_zeros();
                m_bits ^= 1u64 << m;
                let hm_sec: i64 = h_sec + i64::from(m) * 60;
                let mut s_bits: u64 = seconds_mask;
                while s_bits != 0 {
                    let s: u32 = 63 - s_bits.leading_zeros();
                    s_bits ^= 1u64 << s;
                    let off: i64 = hm_sec + i64::from(s);
                    if off == first_sod {
                        first_idx = per_day;
                    }
                    day_offsets[per_day].write(off);
                    per_day += 1;
                }
            }
        }
        let off_ptr: *const i64 = day_offsets.as_ptr().cast::<i64>();
        let mut written: usize = 1;
        let rem_first: usize = (per_day - (first_idx + 1)).min(count - 1);
        if rem_first > 0 {
            unsafe {
                Self::add_day_offsets_simd(
                    day_base,
                    off_ptr.add(first_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
            if written >= count {
                return;
            }
        }
        let last_month: u8 = 63 - months.leading_zeros() as u8;
        let mut month_start_days: i64 =
            year_start_days + UtcDateTime::month_offset_in_year(year, month);
        let (run_period, run_stride): (usize, i64) = Self::periodic_simd_params(per_day, -86_400);
        let seed_days: usize = run_period / per_day;
        loop {
            if rem_days != 0 {
                let month_base_secs: i64 = (month_start_days - 1) * 86_400;
                let lo: u32 = rem_days.trailing_zeros();
                let shifted: u64 = rem_days >> lo;
                if (shifted & (shifted + 1)) == 0 {
                    let total_bits: u32 = shifted.trailing_ones();
                    let run_entries: usize = ((total_bits as usize) * per_day).min(count - written);
                    if run_entries > run_period {
                        let hi: u32 = lo + total_bits - 1;
                        let run_dst: *mut i64 = unsafe { dst.add(written) };
                        let mut sd: usize = 0;
                        let mut seeded: usize = 0;
                        let mut cur_day_base: i64 = month_base_secs + i64::from(hi) * 86_400;
                        while sd < seed_days {
                            unsafe {
                                Self::add_day_offsets_simd(
                                    cur_day_base,
                                    off_ptr,
                                    per_day,
                                    run_dst.add(seeded),
                                );
                            }
                            seeded += per_day;
                            cur_day_base -= 86_400;
                            sd += 1;
                        }
                        unsafe {
                            Self::stream_periodic_general_simd(
                                run_dst,
                                run_period,
                                run_stride,
                                run_entries,
                            );
                        }
                        written += run_entries;
                        rem_days = 0;
                    }
                }
                while rem_days != 0 && written < count {
                    let prev_day: u32 = 63 - rem_days.leading_zeros();
                    rem_days ^= 1u64 << prev_day;
                    let cur_day_base: i64 = month_base_secs + i64::from(prev_day) * 86_400;
                    let take: usize = per_day.min(count - written);
                    unsafe {
                        Self::add_day_offsets_simd(cur_day_base, off_ptr, take, dst.add(written));
                    }
                    written += take;
                }
            }
            if written >= count {
                return;
            }
            loop {
                match prev_set_bit(months, month - 1) {
                    Some(prev_m) => month = prev_m,
                    None => {
                        year -= 1;
                        year_start_days -= 365 + i64::from(UtcDateTime::is_leap_year(year));
                        month = last_month;
                    }
                }
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid: u64 = if weekday_restricted {
                    month_start_days =
                        year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                    month_day_mask_weekday(days, weekdays, day_restricted, first_dow, dim)
                } else {
                    days & (((1u64 << dim) - 1) << 1)
                };
                if valid != 0 {
                    if !weekday_restricted {
                        month_start_days =
                            year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    }
                    rem_days = valid;
                    break;
                }
            }
        }
    }

    /// Fills `dst[1..count]` for multi-trigger weekday schedules (`<= 144` triggers/day, 5- or 6-field) via SIMD offset streaming.
    ///
    /// Precomputes intra-day `hour * 3600 + minute * 60 + second` offsets once on the stack and adds
    /// each matching day's midnight base across 8 lanes per SIMD iteration.
    ///
    /// # Arguments
    ///
    /// - `i64` - Midnight base timestamp of `first_ts`'s day.
    /// - `i64` - Intra-day offset (`sod`) of `first_ts`.
    /// - `(u64, u64, u64, u8, u64)` - `(hours_mask, minutes_mask, seconds_mask, start_dow, w14)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_hms_weekdays(
        mut day_base: i64,
        first_sod: i64,
        masks: (u64, u64, u64, u8, u64),
        count: usize,
        dst: *mut i64,
    ) {
        let (hours_mask, minutes_mask, seconds_mask, start_dow, w14): (u64, u64, u64, u8, u64) =
            masks;
        let mut day_offsets: [MaybeUninit<i64>; 144] = [MaybeUninit::uninit(); 144];
        let mut per_day: usize = 0;
        let mut first_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = h_bits.trailing_zeros();
            h_bits &= h_bits - 1;
            let h_sec: i64 = i64::from(h) * 3600;
            let mut m_bits: u64 = minutes_mask;
            while m_bits != 0 {
                let m: u32 = m_bits.trailing_zeros();
                m_bits &= m_bits - 1;
                let hm_sec: i64 = h_sec + i64::from(m) * 60;
                let mut s_bits: u64 = seconds_mask;
                while s_bits != 0 {
                    let s: u32 = s_bits.trailing_zeros();
                    s_bits &= s_bits - 1;
                    let off: i64 = hm_sec + i64::from(s);
                    if off == first_sod {
                        first_idx = per_day;
                    }
                    day_offsets[per_day].write(off);
                    per_day += 1;
                }
            }
        }
        let mut step_secs: [i64; 7] = [0i64; 7];
        let mut next_dows: [u8; 7] = [0u8; 7];
        let mut d_idx: usize = 0;
        while d_idx < 7 {
            let delta: u32 = (w14 >> (d_idx + 1)).trailing_zeros() + 1;
            step_secs[d_idx] = i64::from(delta) * 86_400;
            let nd: usize = d_idx + (delta as usize);
            next_dows[d_idx] = (if nd >= 7 { nd - 7 } else { nd }) as u8;
            d_idx += 1;
        }
        let k: usize = (w14 & ALL_WEEKDAYS_MASK).count_ones() as usize;
        let (base_p, base_stride): (usize, i64) = if k == 7 {
            (per_day, 86_400)
        } else {
            (k * per_day, 604_800)
        };
        let (period, stride): (usize, i64) = Self::periodic_simd_params(base_p, base_stride);
        let seed_target: usize = if (per_day < 16 || period <= 64) && count > period {
            period
        } else {
            count
        };
        let mut written: usize = 1;
        let rem_first: usize = (per_day - (first_idx + 1)).min(seed_target - 1);
        if rem_first > 0 {
            unsafe {
                Self::add_day_offsets_simd(
                    day_base,
                    day_offsets.as_ptr().cast::<i64>().add(first_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
        }
        let mut d: usize = start_dow as usize;
        let off_ptr: *const i64 = day_offsets.as_ptr().cast::<i64>();
        unsafe {
            while written < seed_target {
                day_base += *step_secs.get_unchecked(d);
                d = *next_dows.get_unchecked(d) as usize;
                let take: usize = per_day.min(seed_target - written);
                Self::add_day_offsets_simd(day_base, off_ptr, take, dst.add(written));
                written += take;
            }
            if written < count {
                Self::stream_periodic_general_simd(dst, period, stride, count);
            }
        }
    }

    /// Returns whether all set bits in `mask` form one contiguous bit run.
    ///
    /// # Arguments
    ///
    /// - `u64` - Non-zero bitmask.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff `mask` has a single contiguous run of set bits.
    #[inline(always)]
    fn is_contiguous_mask(mask: u64) -> bool {
        let shifted: u64 = mask >> mask.trailing_zeros();
        (shifted & (shifted + 1)) == 0
    }

    /// Fills `take` timestamps for one hour using periodic minute SIMD streaming when `min_contig` holds.
    ///
    /// # Arguments
    ///
    /// - `i64` - Hour base timestamp (`day_base + hour * 3600`).
    /// - `(*const i64, usize, bool, i64)` - `(min_ptr, min_count, min_contig, min_step)`.
    /// - `(*const i64, usize)` - `(sec_ptr, per_min)`.
    /// - `usize` - Number of timestamps to write (`<= min_count * per_min`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= take`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn fill_minutely_hour_simd(
        hr_base: i64,
        mins: (*const i64, usize, bool, i64),
        secs: (*const i64, usize),
        take: usize,
        dst: *mut i64,
    ) {
        let (min_ptr, min_count, min_contig, min_step): (*const i64, usize, bool, i64) = mins;
        let (sec_ptr, per_min): (*const i64, usize) = secs;
        if min_contig && min_count >= 2 {
            let (run_period, run_stride): (usize, i64) =
                Self::periodic_simd_params(per_min, min_step);
            if take > run_period {
                let seed_mins: usize = run_period / per_min;
                let mut sm: usize = 0;
                let mut seeded: usize = 0;
                while sm < seed_mins {
                    let min_base: i64 = hr_base + unsafe { *min_ptr.add(sm) };
                    unsafe {
                        Self::add_day_offsets_simd(min_base, sec_ptr, per_min, dst.add(seeded));
                    }
                    seeded += per_min;
                    sm += 1;
                }
                unsafe {
                    Self::stream_periodic_general_simd(dst, run_period, run_stride, take);
                }
                return;
            }
        }
        let mut out_i: usize = 0;
        let mut m_idx: usize = 0;
        while m_idx < min_count && out_i < take {
            let min_base: i64 = hr_base + unsafe { *min_ptr.add(m_idx) };
            let chunk: usize = per_min.min(take - out_i);
            unsafe {
                Self::add_day_offsets_simd(min_base, sec_ptr, chunk, dst.add(out_i));
            }
            out_i += chunk;
            m_idx += 1;
        }
    }

    /// Fills `take` timestamps across `hr_count` hours of one day using periodic hour SIMD streaming when `hr_contig` holds.
    ///
    /// # Arguments
    ///
    /// - `i64` - Midnight base timestamp of the day.
    /// - `(*const i64, usize, bool, i64)` - `(hr_ptr, hr_count, hr_contig, hr_step)`.
    /// - `(*const i64, usize, bool, i64)` - `(min_ptr, min_count, min_contig, min_step)`.
    /// - `(*const i64, usize)` - `(sec_ptr, per_min)`.
    /// - `usize` - Number of timestamps to write (`<= hr_count * min_count * per_min`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= take`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn fill_minutely_day_simd(
        day_base: i64,
        hrs: (*const i64, usize, bool, i64),
        mins: (*const i64, usize, bool, i64),
        secs: (*const i64, usize),
        take: usize,
        dst: *mut i64,
    ) {
        let (hr_ptr, hr_count, hr_contig, hr_step): (*const i64, usize, bool, i64) = hrs;
        let per_hour: usize = mins.1 * secs.1;
        if hr_contig && take > per_hour {
            let first_hr_base: i64 = day_base + unsafe { *hr_ptr };
            unsafe {
                Self::fill_minutely_hour_simd(first_hr_base, mins, secs, per_hour, dst);
                Self::stream_periodic_general_simd(dst, per_hour, hr_step, take);
            }
            return;
        }
        let mut out_i: usize = 0;
        let mut h_idx: usize = 0;
        while h_idx < hr_count && out_i < take {
            let hr_base: i64 = day_base + unsafe { *hr_ptr.add(h_idx) };
            let chunk: usize = per_hour.min(take - out_i);
            unsafe {
                Self::fill_minutely_hour_simd(hr_base, mins, secs, chunk, dst.add(out_i));
            }
            out_i += chunk;
            h_idx += 1;
        }
    }

    /// Fills `dst[1..count]` for high-frequency weekday schedules (`per_hour > 360`) via hierarchical SIMD per-minute streaming.
    ///
    /// # Arguments
    ///
    /// - `i64` - Midnight base timestamp of `first_ts`'s day.
    /// - `(u8, u8, u8)` - `(first_hour, first_minute, first_second)` of `first_ts`.
    /// - `(u64, u64, u64, u8, u64)` - `(hours_mask, minutes_mask, seconds_mask, start_dow, w14)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_s_minutely(
        mut day_base: i64,
        first_hms: (u8, u8, u8),
        sched: (u64, u64, u64, u8, u64),
        count: usize,
        dst: *mut i64,
    ) {
        let (first_hour, first_min, first_sec): (u8, u8, u8) = first_hms;
        let (hours_mask, minutes_mask, seconds_mask, mut dow, w14): (u64, u64, u64, u8, u64) =
            sched;
        let mut sec_offsets: [MaybeUninit<i64>; 60] = [MaybeUninit::uninit(); 60];
        let mut per_min: usize = 0;
        let mut first_s_idx: usize = 0;
        let mut s_bits: u64 = seconds_mask;
        while s_bits != 0 {
            let s: u32 = s_bits.trailing_zeros();
            s_bits &= s_bits - 1;
            if s == u32::from(first_sec) {
                first_s_idx = per_min;
            }
            sec_offsets[per_min].write(i64::from(s));
            per_min += 1;
        }
        let mut hour_mins: [MaybeUninit<i64>; 60] = [MaybeUninit::uninit(); 60];
        let mut min_count: usize = 0;
        let mut first_m_idx: usize = 0;
        let mut m_bits: u64 = minutes_mask;
        while m_bits != 0 {
            let m: u32 = m_bits.trailing_zeros();
            m_bits &= m_bits - 1;
            if m == u32::from(first_min) {
                first_m_idx = min_count;
            }
            hour_mins[min_count].write(i64::from(m) * 60);
            min_count += 1;
        }
        let mut day_hours: [MaybeUninit<i64>; 24] = [MaybeUninit::uninit(); 24];
        let mut hr_count: usize = 0;
        let mut first_h_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = h_bits.trailing_zeros();
            h_bits &= h_bits - 1;
            if h == u32::from(first_hour) {
                first_h_idx = hr_count;
            }
            day_hours[hr_count].write(i64::from(h) * 3600);
            hr_count += 1;
        }
        let sec_ptr: *const i64 = sec_offsets.as_ptr().cast::<i64>();
        let min_ptr: *const i64 = hour_mins.as_ptr().cast::<i64>();
        let hr_ptr: *const i64 = day_hours.as_ptr().cast::<i64>();
        let min_contig: bool = Self::is_contiguous_mask(minutes_mask);
        let hr_contig: bool = Self::is_contiguous_mask(hours_mask);
        let mins_cfg: (*const i64, usize, bool, i64) = (min_ptr, min_count, min_contig, 60);
        let hrs_cfg: (*const i64, usize, bool, i64) = (hr_ptr, hr_count, hr_contig, 3_600);
        let secs_cfg: (*const i64, usize) = (sec_ptr, per_min);
        let per_hour: usize = min_count * per_min;
        let per_day: usize = hr_count * per_hour;
        let mut written: usize = 1;
        let rem_first: usize = (per_min - (first_s_idx + 1)).min(count - 1);
        if rem_first > 0 {
            let min_base: i64 = day_base
                + unsafe { *hr_ptr.add(first_h_idx) }
                + unsafe { *min_ptr.add(first_m_idx) };
            unsafe {
                Self::add_day_offsets_simd(
                    min_base,
                    sec_ptr.add(first_s_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
            if written >= count {
                return;
            }
        }
        let rem_m: usize = min_count - (first_m_idx + 1);
        if rem_m > 0 {
            let first_hr_base: i64 = day_base + unsafe { *hr_ptr.add(first_h_idx) };
            let take: usize = (rem_m * per_min).min(count - written);
            unsafe {
                Self::fill_minutely_hour_simd(
                    first_hr_base,
                    (min_ptr.add(first_m_idx + 1), rem_m, min_contig, 60),
                    secs_cfg,
                    take,
                    dst.add(written),
                );
            }
            written += take;
            if written >= count {
                return;
            }
        }
        let rem_h: usize = hr_count - (first_h_idx + 1);
        if rem_h > 0 {
            let take: usize = (rem_h * per_hour).min(count - written);
            unsafe {
                Self::fill_minutely_day_simd(
                    day_base,
                    (hr_ptr.add(first_h_idx + 1), rem_h, hr_contig, 3_600),
                    mins_cfg,
                    secs_cfg,
                    take,
                    dst.add(written),
                );
            }
            written += take;
        }
        let all_weekdays: bool = (w14 & ALL_WEEKDAYS_MASK) == ALL_WEEKDAYS_MASK;
        while written < count {
            let delta: u32 = (w14 >> (dow + 1)).trailing_zeros() + 1;
            day_base += i64::from(delta) * 86_400;
            let next_dow: u8 = dow + (delta as u8);
            dow = if next_dow >= 7 {
                next_dow - 7
            } else {
                next_dow
            };
            let rem_entries: usize = count - written;
            let run_entries: usize = if all_weekdays {
                rem_entries
            } else {
                let run_days: usize = (w14 >> dow).trailing_ones() as usize;
                (run_days * per_day).min(rem_entries)
            };
            if run_entries > per_day {
                let run_dst: *mut i64 = unsafe { dst.add(written) };
                unsafe {
                    Self::fill_minutely_day_simd(
                        day_base, hrs_cfg, mins_cfg, secs_cfg, per_day, run_dst,
                    );
                    Self::stream_periodic_general_simd(run_dst, per_day, 86_400, run_entries);
                }
                written += run_entries;
                if written >= count {
                    return;
                }
                let advance_days: usize = (run_entries / per_day) - 1;
                day_base += (advance_days as i64) * 86_400;
                dow = (dow + (advance_days as u8)) % 7;
            } else {
                unsafe {
                    Self::fill_minutely_day_simd(
                        day_base,
                        hrs_cfg,
                        mins_cfg,
                        secs_cfg,
                        run_entries,
                        dst.add(written),
                    );
                }
                written += run_entries;
            }
        }
    }

    /// Fills `dst[1..count]` backwards for high-frequency weekday schedules (`per_hour > 144`) via SIMD per-minute streaming.
    ///
    /// # Arguments
    ///
    /// - `i64` - Midnight base timestamp of `first_ts`'s day.
    /// - `(u8, u8, u8)` - `(first_hour, first_minute, first_second)` of `first_ts`.
    /// - `(u64, u64, u64, u8, u64)` - `(hours_mask, minutes_mask, seconds_mask, start_dow, w14)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_s_minutely_prev(
        mut day_base: i64,
        first_hms: (u8, u8, u8),
        sched: (u64, u64, u64, u8, u64),
        count: usize,
        dst: *mut i64,
    ) {
        let (first_hour, first_min, first_sec): (u8, u8, u8) = first_hms;
        let (hours_mask, minutes_mask, seconds_mask, mut dow, w14): (u64, u64, u64, u8, u64) =
            sched;
        let mut sec_offsets: [MaybeUninit<i64>; 60] = [MaybeUninit::uninit(); 60];
        let mut per_min: usize = 0;
        let mut first_s_idx: usize = 0;
        let mut s_bits: u64 = seconds_mask;
        while s_bits != 0 {
            let s: u32 = 63 - s_bits.leading_zeros();
            s_bits ^= 1u64 << s;
            if s == u32::from(first_sec) {
                first_s_idx = per_min;
            }
            sec_offsets[per_min].write(i64::from(s));
            per_min += 1;
        }
        let mut hour_mins: [MaybeUninit<i64>; 60] = [MaybeUninit::uninit(); 60];
        let mut min_count: usize = 0;
        let mut first_m_idx: usize = 0;
        let mut m_bits: u64 = minutes_mask;
        while m_bits != 0 {
            let m: u32 = 63 - m_bits.leading_zeros();
            m_bits ^= 1u64 << m;
            if m == u32::from(first_min) {
                first_m_idx = min_count;
            }
            hour_mins[min_count].write(i64::from(m) * 60);
            min_count += 1;
        }
        let mut day_hours: [MaybeUninit<i64>; 24] = [MaybeUninit::uninit(); 24];
        let mut hr_count: usize = 0;
        let mut first_h_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = 63 - h_bits.leading_zeros();
            h_bits ^= 1u64 << h;
            if h == u32::from(first_hour) {
                first_h_idx = hr_count;
            }
            day_hours[hr_count].write(i64::from(h) * 3600);
            hr_count += 1;
        }
        let sec_ptr: *const i64 = sec_offsets.as_ptr().cast::<i64>();
        let min_ptr: *const i64 = hour_mins.as_ptr().cast::<i64>();
        let hr_ptr: *const i64 = day_hours.as_ptr().cast::<i64>();
        let min_contig: bool = Self::is_contiguous_mask(minutes_mask);
        let hr_contig: bool = Self::is_contiguous_mask(hours_mask);
        let mins_cfg: (*const i64, usize, bool, i64) = (min_ptr, min_count, min_contig, -60);
        let hrs_cfg: (*const i64, usize, bool, i64) = (hr_ptr, hr_count, hr_contig, -3_600);
        let secs_cfg: (*const i64, usize) = (sec_ptr, per_min);
        let per_hour: usize = min_count * per_min;
        let per_day: usize = hr_count * per_hour;
        let mut written: usize = 1;
        let rem_first: usize = (per_min - (first_s_idx + 1)).min(count - 1);
        if rem_first > 0 {
            let min_base: i64 = day_base
                + unsafe { *hr_ptr.add(first_h_idx) }
                + unsafe { *min_ptr.add(first_m_idx) };
            unsafe {
                Self::add_day_offsets_simd(
                    min_base,
                    sec_ptr.add(first_s_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
            if written >= count {
                return;
            }
        }
        let rem_m: usize = min_count - (first_m_idx + 1);
        if rem_m > 0 {
            let first_hr_base: i64 = day_base + unsafe { *hr_ptr.add(first_h_idx) };
            let take: usize = (rem_m * per_min).min(count - written);
            unsafe {
                Self::fill_minutely_hour_simd(
                    first_hr_base,
                    (min_ptr.add(first_m_idx + 1), rem_m, min_contig, -60),
                    secs_cfg,
                    take,
                    dst.add(written),
                );
            }
            written += take;
            if written >= count {
                return;
            }
        }
        let rem_h: usize = hr_count - (first_h_idx + 1);
        if rem_h > 0 {
            let take: usize = (rem_h * per_hour).min(count - written);
            unsafe {
                Self::fill_minutely_day_simd(
                    day_base,
                    (hr_ptr.add(first_h_idx + 1), rem_h, hr_contig, -3_600),
                    mins_cfg,
                    secs_cfg,
                    take,
                    dst.add(written),
                );
            }
            written += take;
        }
        let all_weekdays: bool = (w14 & ALL_WEEKDAYS_MASK) == ALL_WEEKDAYS_MASK;
        while written < count {
            let prev_w: u64 = w14 & ((1u64 << (dow + 7)) - 1);
            let hi_bit: u32 = 63 - prev_w.leading_zeros();
            let delta: u32 = u32::from(dow + 7) - hi_bit;
            day_base -= i64::from(delta) * 86_400;
            dow = if dow >= delta as u8 {
                dow - (delta as u8)
            } else {
                dow + 7 - (delta as u8)
            };
            let rem_entries: usize = count - written;
            let run_entries: usize = if all_weekdays {
                rem_entries
            } else {
                let run_days: usize =
                    (!w14 << (63 - (u32::from(dow) + 7))).leading_zeros() as usize;
                (run_days * per_day).min(rem_entries)
            };
            if run_entries > per_day {
                let run_dst: *mut i64 = unsafe { dst.add(written) };
                unsafe {
                    Self::fill_minutely_day_simd(
                        day_base, hrs_cfg, mins_cfg, secs_cfg, per_day, run_dst,
                    );
                    Self::stream_periodic_general_simd(run_dst, per_day, -86_400, run_entries);
                }
                written += run_entries;
                if written >= count {
                    return;
                }
                let advance_days: usize = (run_entries / per_day) - 1;
                day_base -= (advance_days as i64) * 86_400;
                dow = (dow + 7 - (advance_days as u8)) % 7;
            } else {
                unsafe {
                    Self::fill_minutely_day_simd(
                        day_base,
                        hrs_cfg,
                        mins_cfg,
                        secs_cfg,
                        run_entries,
                        dst.add(written),
                    );
                }
                written += run_entries;
            }
        }
    }

    /// Fills `dst[1..count]` for high-frequency calendar-restricted schedules (`per_hour > 144`) via SIMD per-minute streaming.
    ///
    /// # Arguments
    ///
    /// - `(i64, u8, u8, u8)` - `(day_base, first_hour, first_min, first_sec)` of the already-written first occurrence.
    /// - `(i32, u8, i64, u64)` - Initial `(year, month, year_start_days, rem_days)` cursor state.
    /// - `(u64, u64, u64)` - `(hours_mask, minutes_mask, seconds_mask)` bitmasks.
    /// - `(u64, u64, u64, bool, bool)` - `(months, days, weekdays, day_restricted, weekday_restricted)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_s_minutely_calendar(
        first_day: (i64, u8, u8, u8),
        init: (i32, u8, i64, u64),
        hms: (u64, u64, u64),
        rules: (u64, u64, u64, bool, bool),
        count: usize,
        dst: *mut i64,
    ) {
        let (mut day_base, first_hour, first_min, first_sec): (i64, u8, u8, u8) = first_day;
        let (mut year, mut month, mut year_start_days, mut rem_days): (i32, u8, i64, u64) = init;
        let (hours_mask, minutes_mask, seconds_mask): (u64, u64, u64) = hms;
        let (months, days, weekdays, day_restricted, weekday_restricted): (
            u64,
            u64,
            u64,
            bool,
            bool,
        ) = rules;
        let mut sec_offsets: [MaybeUninit<i64>; 60] = [MaybeUninit::uninit(); 60];
        let mut per_min: usize = 0;
        let mut first_s_idx: usize = 0;
        let mut s_bits: u64 = seconds_mask;
        while s_bits != 0 {
            let s: u32 = s_bits.trailing_zeros();
            s_bits &= s_bits - 1;
            if s == u32::from(first_sec) {
                first_s_idx = per_min;
            }
            sec_offsets[per_min].write(i64::from(s));
            per_min += 1;
        }
        let mut hour_mins: [MaybeUninit<i64>; 60] = [MaybeUninit::uninit(); 60];
        let mut min_count: usize = 0;
        let mut first_m_idx: usize = 0;
        let mut m_bits: u64 = minutes_mask;
        while m_bits != 0 {
            let m: u32 = m_bits.trailing_zeros();
            m_bits &= m_bits - 1;
            if m == u32::from(first_min) {
                first_m_idx = min_count;
            }
            hour_mins[min_count].write(i64::from(m) * 60);
            min_count += 1;
        }
        let mut day_hours: [MaybeUninit<i64>; 24] = [MaybeUninit::uninit(); 24];
        let mut hr_count: usize = 0;
        let mut first_h_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = h_bits.trailing_zeros();
            h_bits &= h_bits - 1;
            if h == u32::from(first_hour) {
                first_h_idx = hr_count;
            }
            day_hours[hr_count].write(i64::from(h) * 3600);
            hr_count += 1;
        }
        let sec_ptr: *const i64 = sec_offsets.as_ptr().cast::<i64>();
        let min_ptr: *const i64 = hour_mins.as_ptr().cast::<i64>();
        let hr_ptr: *const i64 = day_hours.as_ptr().cast::<i64>();
        let min_contig: bool = Self::is_contiguous_mask(minutes_mask);
        let hr_contig: bool = Self::is_contiguous_mask(hours_mask);
        let mins_cfg: (*const i64, usize, bool, i64) = (min_ptr, min_count, min_contig, 60);
        let hrs_cfg: (*const i64, usize, bool, i64) = (hr_ptr, hr_count, hr_contig, 3_600);
        let secs_cfg: (*const i64, usize) = (sec_ptr, per_min);
        let per_hour: usize = min_count * per_min;
        let per_day: usize = hr_count * per_hour;
        let mut written: usize = 1;
        let rem_first: usize = (per_min - (first_s_idx + 1)).min(count - 1);
        if rem_first > 0 {
            let min_base: i64 = day_base
                + unsafe { *hr_ptr.add(first_h_idx) }
                + unsafe { *min_ptr.add(first_m_idx) };
            unsafe {
                Self::add_day_offsets_simd(
                    min_base,
                    sec_ptr.add(first_s_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
            if written >= count {
                return;
            }
        }
        let rem_m: usize = min_count - (first_m_idx + 1);
        if rem_m > 0 {
            let first_hr_base: i64 = day_base + unsafe { *hr_ptr.add(first_h_idx) };
            let take: usize = (rem_m * per_min).min(count - written);
            unsafe {
                Self::fill_minutely_hour_simd(
                    first_hr_base,
                    (min_ptr.add(first_m_idx + 1), rem_m, min_contig, 60),
                    secs_cfg,
                    take,
                    dst.add(written),
                );
            }
            written += take;
            if written >= count {
                return;
            }
        }
        let rem_h: usize = hr_count - (first_h_idx + 1);
        if rem_h > 0 {
            let take: usize = (rem_h * per_hour).min(count - written);
            unsafe {
                Self::fill_minutely_day_simd(
                    day_base,
                    (hr_ptr.add(first_h_idx + 1), rem_h, hr_contig, 3_600),
                    mins_cfg,
                    secs_cfg,
                    take,
                    dst.add(written),
                );
            }
            written += take;
        }
        if written >= count {
            return;
        }
        let first_month: u8 = months.trailing_zeros() as u8;
        let mut month_start_days: i64 =
            year_start_days + UtcDateTime::month_offset_in_year(year, month);
        loop {
            if rem_days != 0 {
                let lo: u32 = rem_days.trailing_zeros();
                let shifted: u64 = rem_days >> lo;
                if (shifted & (shifted + 1)) == 0 {
                    let total_days: usize = shifted.trailing_ones() as usize;
                    let run_entries: usize = (total_days * per_day).min(count - written);
                    if run_entries > per_day {
                        let run_dst: *mut i64 = unsafe { dst.add(written) };
                        let first_day_base: i64 = (month_start_days + i64::from(lo - 1)) * 86_400;
                        unsafe {
                            Self::fill_minutely_day_simd(
                                first_day_base,
                                hrs_cfg,
                                mins_cfg,
                                secs_cfg,
                                per_day,
                                run_dst,
                            );
                            Self::stream_periodic_general_simd(
                                run_dst,
                                per_day,
                                86_400,
                                run_entries,
                            );
                        }
                        written += run_entries;
                        rem_days = 0;
                    }
                }
            }
            while rem_days != 0 && written < count {
                let next_day: u32 = rem_days.trailing_zeros();
                rem_days &= rem_days - 1;
                day_base = (month_start_days + i64::from(next_day - 1)) * 86_400;
                let take: usize = per_day.min(count - written);
                unsafe {
                    Self::fill_minutely_day_simd(
                        day_base,
                        hrs_cfg,
                        mins_cfg,
                        secs_cfg,
                        take,
                        dst.add(written),
                    );
                }
                written += take;
            }
            if written >= count {
                return;
            }
            loop {
                match next_set_bit(months, month + 1) {
                    Some(next_m) => month = next_m,
                    None => {
                        year_start_days += 365 + i64::from(UtcDateTime::is_leap_year(year));
                        year += 1;
                        month = first_month;
                    }
                }
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid: u64 = if weekday_restricted {
                    month_start_days =
                        year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                    month_day_mask_weekday(days, weekdays, day_restricted, first_dow, dim)
                } else {
                    days & (((1u64 << dim) - 1) << 1)
                };
                if valid != 0 {
                    if !weekday_restricted {
                        month_start_days =
                            year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    }
                    rem_days = valid;
                    break;
                }
            }
        }
    }

    /// Fills `dst[1..count]` backwards for high-frequency calendar-restricted schedules (`per_hour > 144`) via SIMD per-minute streaming.
    ///
    /// # Arguments
    ///
    /// - `(i64, u8, u8, u8)` - `(day_base, first_hour, first_min, first_sec)` of the already-written first occurrence.
    /// - `(i32, u8, i64, u64)` - Initial `(year, month, year_start_days, rem_days)` cursor state.
    /// - `(u64, u64, u64)` - `(hours_mask, minutes_mask, seconds_mask)` bitmasks.
    /// - `(u64, u64, u64, bool, bool)` - `(months, days, weekdays, day_restricted, weekday_restricted)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_s_minutely_calendar_prev(
        first_day: (i64, u8, u8, u8),
        init: (i32, u8, i64, u64),
        hms: (u64, u64, u64),
        rules: (u64, u64, u64, bool, bool),
        count: usize,
        dst: *mut i64,
    ) {
        let (mut day_base, first_hour, first_min, first_sec): (i64, u8, u8, u8) = first_day;
        let (mut year, mut month, mut year_start_days, mut rem_days): (i32, u8, i64, u64) = init;
        let (hours_mask, minutes_mask, seconds_mask): (u64, u64, u64) = hms;
        let (months, days, weekdays, day_restricted, weekday_restricted): (
            u64,
            u64,
            u64,
            bool,
            bool,
        ) = rules;
        let mut sec_offsets: [MaybeUninit<i64>; 60] = [MaybeUninit::uninit(); 60];
        let mut per_min: usize = 0;
        let mut first_s_idx: usize = 0;
        let mut s_bits: u64 = seconds_mask;
        while s_bits != 0 {
            let s: u32 = 63 - s_bits.leading_zeros();
            s_bits ^= 1u64 << s;
            if s == u32::from(first_sec) {
                first_s_idx = per_min;
            }
            sec_offsets[per_min].write(i64::from(s));
            per_min += 1;
        }
        let mut hour_mins: [MaybeUninit<i64>; 60] = [MaybeUninit::uninit(); 60];
        let mut min_count: usize = 0;
        let mut first_m_idx: usize = 0;
        let mut m_bits: u64 = minutes_mask;
        while m_bits != 0 {
            let m: u32 = 63 - m_bits.leading_zeros();
            m_bits ^= 1u64 << m;
            if m == u32::from(first_min) {
                first_m_idx = min_count;
            }
            hour_mins[min_count].write(i64::from(m) * 60);
            min_count += 1;
        }
        let mut day_hours: [MaybeUninit<i64>; 24] = [MaybeUninit::uninit(); 24];
        let mut hr_count: usize = 0;
        let mut first_h_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = 63 - h_bits.leading_zeros();
            h_bits ^= 1u64 << h;
            if h == u32::from(first_hour) {
                first_h_idx = hr_count;
            }
            day_hours[hr_count].write(i64::from(h) * 3600);
            hr_count += 1;
        }
        let sec_ptr: *const i64 = sec_offsets.as_ptr().cast::<i64>();
        let min_ptr: *const i64 = hour_mins.as_ptr().cast::<i64>();
        let hr_ptr: *const i64 = day_hours.as_ptr().cast::<i64>();
        let min_contig: bool = Self::is_contiguous_mask(minutes_mask);
        let hr_contig: bool = Self::is_contiguous_mask(hours_mask);
        let mins_cfg: (*const i64, usize, bool, i64) = (min_ptr, min_count, min_contig, -60);
        let hrs_cfg: (*const i64, usize, bool, i64) = (hr_ptr, hr_count, hr_contig, -3_600);
        let secs_cfg: (*const i64, usize) = (sec_ptr, per_min);
        let per_hour: usize = min_count * per_min;
        let per_day: usize = hr_count * per_hour;
        let mut written: usize = 1;
        let rem_first: usize = (per_min - (first_s_idx + 1)).min(count - 1);
        if rem_first > 0 {
            let min_base: i64 = day_base
                + unsafe { *hr_ptr.add(first_h_idx) }
                + unsafe { *min_ptr.add(first_m_idx) };
            unsafe {
                Self::add_day_offsets_simd(
                    min_base,
                    sec_ptr.add(first_s_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
            if written >= count {
                return;
            }
        }
        let rem_m: usize = min_count - (first_m_idx + 1);
        if rem_m > 0 {
            let first_hr_base: i64 = day_base + unsafe { *hr_ptr.add(first_h_idx) };
            let take: usize = (rem_m * per_min).min(count - written);
            unsafe {
                Self::fill_minutely_hour_simd(
                    first_hr_base,
                    (min_ptr.add(first_m_idx + 1), rem_m, min_contig, -60),
                    secs_cfg,
                    take,
                    dst.add(written),
                );
            }
            written += take;
            if written >= count {
                return;
            }
        }
        let rem_h: usize = hr_count - (first_h_idx + 1);
        if rem_h > 0 {
            let take: usize = (rem_h * per_hour).min(count - written);
            unsafe {
                Self::fill_minutely_day_simd(
                    day_base,
                    (hr_ptr.add(first_h_idx + 1), rem_h, hr_contig, -3_600),
                    mins_cfg,
                    secs_cfg,
                    take,
                    dst.add(written),
                );
            }
            written += take;
        }
        if written >= count {
            return;
        }
        let last_month: u8 = 63 - months.leading_zeros() as u8;
        let mut month_start_days: i64 =
            year_start_days + UtcDateTime::month_offset_in_year(year, month);
        loop {
            if rem_days != 0 {
                let lo: u32 = rem_days.trailing_zeros();
                let shifted: u64 = rem_days >> lo;
                if (shifted & (shifted + 1)) == 0 {
                    let total_days: usize = shifted.trailing_ones() as usize;
                    let run_entries: usize = (total_days * per_day).min(count - written);
                    if run_entries > per_day {
                        let run_dst: *mut i64 = unsafe { dst.add(written) };
                        let hi_day: u32 = lo + (total_days as u32) - 1;
                        let first_day_base: i64 =
                            (month_start_days + i64::from(hi_day - 1)) * 86_400;
                        unsafe {
                            Self::fill_minutely_day_simd(
                                first_day_base,
                                hrs_cfg,
                                mins_cfg,
                                secs_cfg,
                                per_day,
                                run_dst,
                            );
                            Self::stream_periodic_general_simd(
                                run_dst,
                                per_day,
                                -86_400,
                                run_entries,
                            );
                        }
                        written += run_entries;
                        rem_days = 0;
                    }
                }
            }
            while rem_days != 0 && written < count {
                let prev_day: u32 = 63 - rem_days.leading_zeros();
                rem_days ^= 1u64 << prev_day;
                day_base = (month_start_days + i64::from(prev_day - 1)) * 86_400;
                let take: usize = per_day.min(count - written);
                unsafe {
                    Self::fill_minutely_day_simd(
                        day_base,
                        hrs_cfg,
                        mins_cfg,
                        secs_cfg,
                        take,
                        dst.add(written),
                    );
                }
                written += take;
            }
            if written >= count {
                return;
            }
            loop {
                match prev_set_bit(months, month - 1) {
                    Some(prev_m) => month = prev_m,
                    None => {
                        year -= 1;
                        year_start_days -= 365 + i64::from(UtcDateTime::is_leap_year(year));
                        month = last_month;
                    }
                }
                let dim: u8 = UtcDateTime::days_in_month(year, month);
                let valid: u64 = if weekday_restricted {
                    month_start_days =
                        year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                    month_day_mask_weekday(days, weekdays, day_restricted, first_dow, dim)
                } else {
                    days & (((1u64 << dim) - 1) << 1)
                };
                if valid != 0 {
                    if !weekday_restricted {
                        month_start_days =
                            year_start_days + UtcDateTime::month_offset_in_year(year, month);
                    }
                    rem_days = valid;
                    break;
                }
            }
        }
    }

    /// Fills `dst[1..count]` for high-frequency weekday schedules (`<= 144` triggers/hour) via intra-hour SIMD offset streaming.
    ///
    /// Precomputes intra-hour `minute * 60 + second` offsets once on the stack and streams each
    /// matching hour's triggers across 8 lanes per SIMD iteration.
    ///
    /// # Arguments
    ///
    /// - `i64` - Midnight base timestamp of `first_ts`'s day.
    /// - `(u8, i64)` - `(first_hour, first_soh)` where `first_soh = minute * 60 + second`.
    /// - `(u64, u64, u64, u8, u64)` - `(hours_mask, minutes_mask, seconds_mask, start_dow, w14)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_ms_hourly(
        mut day_base: i64,
        first_hm: (u8, i64),
        masks: (u64, u64, u64, u8, u64),
        count: usize,
        dst: *mut i64,
    ) {
        let (first_hour, first_soh): (u8, i64) = first_hm;
        let (hours_mask, minutes_mask, seconds_mask, start_dow, w14): (u64, u64, u64, u8, u64) =
            masks;
        let mut hr_offsets: [MaybeUninit<i64>; 360] = [MaybeUninit::uninit(); 360];
        let mut per_hour: usize = 0;
        let mut first_idx: usize = 0;
        let mut m_bits: u64 = minutes_mask;
        while m_bits != 0 {
            let m: u32 = m_bits.trailing_zeros();
            m_bits &= m_bits - 1;
            let m_sec: i64 = i64::from(m) * 60;
            let mut s_bits: u64 = seconds_mask;
            while s_bits != 0 {
                let s: u32 = s_bits.trailing_zeros();
                s_bits &= s_bits - 1;
                let off: i64 = m_sec + i64::from(s);
                if off == first_soh {
                    first_idx = per_hour;
                }
                hr_offsets[per_hour].write(off);
                per_hour += 1;
            }
        }
        let mut day_hours: [i64; 24] = [0i64; 24];
        let mut hr_count: usize = 0;
        let mut first_h_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = h_bits.trailing_zeros();
            h_bits &= h_bits - 1;
            if h == u32::from(first_hour) {
                first_h_idx = hr_count;
            }
            day_hours[hr_count] = i64::from(h) * 3600;
            hr_count += 1;
        }
        let mut step_secs: [i64; 7] = [0i64; 7];
        let mut next_dows: [u8; 7] = [0u8; 7];
        let mut d_idx: usize = 0;
        while d_idx < 7 {
            let delta: u32 = (w14 >> (d_idx + 1)).trailing_zeros() + 1;
            step_secs[d_idx] = i64::from(delta) * 86_400;
            let nd: usize = d_idx + (delta as usize);
            next_dows[d_idx] = (if nd >= 7 { nd - 7 } else { nd }) as u8;
            d_idx += 1;
        }
        let k: usize = (w14 & ALL_WEEKDAYS_MASK).count_ones() as usize;
        let (period, stride): (usize, i64) = if k == 7 && hr_count == 24 && per_hour <= 128 {
            Self::periodic_simd_params(per_hour, 3600)
        } else {
            (0, 0)
        };
        let seed_target: usize = if period != 0 && count >= period * 3 {
            period
        } else {
            count
        };
        let off_ptr: *const i64 = hr_offsets.as_ptr().cast::<i64>();
        let mut written: usize = 1;
        let rem_first: usize = (per_hour - (first_idx + 1)).min(seed_target - 1);
        if rem_first > 0 {
            let hr_base: i64 = day_base + day_hours[first_h_idx];
            unsafe {
                Self::add_day_offsets_simd(
                    hr_base,
                    off_ptr.add(first_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
        }
        let mut hi: usize = first_h_idx + 1;
        let mut d: usize = start_dow as usize;
        unsafe {
            while written < seed_target {
                if hi >= hr_count {
                    day_base += *step_secs.get_unchecked(d);
                    d = *next_dows.get_unchecked(d) as usize;
                    hi = 0;
                }
                let hr_base: i64 = day_base + *day_hours.get_unchecked(hi);
                let take: usize = per_hour.min(seed_target - written);
                Self::add_day_offsets_simd(hr_base, off_ptr, take, dst.add(written));
                written += take;
                hi += 1;
            }
            if written < count {
                Self::stream_periodic_general_simd(dst, period, stride, count);
            }
        }
    }

    /// Fills `dst[1..count]` for single-HMS schedules restricted only by weekday mask via periodic SIMD streaming.
    ///
    /// Exploits the exact `604_800`-second weekly repetition period: computes the first `8..=12` occurrences
    /// via a 7-entry step LUT and streams all remaining timestamps using 4..=6 parallel SIMD lanes.
    ///
    /// # Arguments
    ///
    /// - `i64` - First already-written matching timestamp at `dst[0]`.
    /// - `u8` - Weekday index (`0..=6`) of `first_ts`.
    /// - `u64` - Doubled 14-bit weekday mask `weekdays | (weekdays << 7)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_single_hms_weekdays(
        mut cur_ts: i64,
        dow: u8,
        w14: u64,
        count: usize,
        dst: *mut i64,
    ) {
        let mut step_secs: [i64; 7] = [0i64; 7];
        let mut next_dows: [u8; 7] = [0u8; 7];
        let mut d_idx: usize = 0;
        while d_idx < 7 {
            let delta: u32 = (w14 >> (d_idx + 1)).trailing_zeros() + 1;
            step_secs[d_idx] = i64::from(delta) * 86_400;
            let nd: usize = d_idx + (delta as usize);
            next_dows[d_idx] = (if nd >= 7 { nd - 7 } else { nd }) as u8;
            d_idx += 1;
        }
        let k: usize = (w14 & ALL_WEEKDAYS_MASK).count_ones() as usize;
        if k == 7 {
            unsafe {
                Self::fill_uniform_stride(cur_ts, 86_400, count, dst);
            }
            return;
        }
        let (period, weeks): (usize, i64) = match k {
            1 => (8, 8),
            2 => (8, 4),
            3 => (12, 4),
            4 => (8, 2),
            5 => (10, 2),
            _ => (12, 2),
        };
        let mut d: usize = dow as usize;
        let mut written: usize = 1;
        let seed_end: usize = period.min(count);
        unsafe {
            while written < seed_end {
                cur_ts += *step_secs.get_unchecked(d);
                d = *next_dows.get_unchecked(d) as usize;
                dst.add(written).write(cur_ts);
                written += 1;
            }
            if written < count {
                let _: usize = Self::stream_periodic_simd(dst, period, weeks * 604_800, count);
            }
        }
    }

    /// Collects up to `count` subsequent matching Unix timestamps strictly greater than `after_unix_secs` into reusable `out`.
    ///
    /// Uses a zero-allocation stateful incremental `(year, month, day, hour, minute, second)` bitset-jump cursor
    /// with 4-way unrolled weekday fast-skip to avoid repeated `civil_from_days` decompositions and heap allocations.
    ///
    /// # Arguments
    ///
    /// - `i64` - Exclusive lower bound Unix timestamp in seconds.
    /// - `usize` - Maximum number of occurrences to collect.
    /// - `&mut Vec<i64>` - Reusable output buffer cleared and populated in ascending chronological order.
    #[inline]
    pub fn next_n_after_into(&self, after_unix_secs: i64, count: usize, out: &mut Vec<i64>) {
        out.clear();
        if count == 0 {
            return;
        }
        let Some(first_ts) = self.next_after(after_unix_secs) else {
            return;
        };
        out.reserve(count);
        let dst: *mut i64 = out.as_mut_ptr();
        unsafe {
            dst.write(first_ts);
        }
        let mut written: usize = 1;
        if count == 1 {
            unsafe {
                out.set_len(1);
            }
            return;
        }
        let Self {
            seconds,
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_restricted,
            weekday_restricted,
            uniform_step_secs,
            ..
        } = self;
        if *uniform_step_secs != 0 {
            unsafe {
                Self::fill_uniform_stride(first_ts, i64::from(*uniform_step_secs), count, dst);
                out.set_len(count);
            }
            return;
        }
        let (mut cur_days, sod): (i64, u32) = if first_ts >= 0 {
            let u: u64 = first_ts as u64;
            let d: u64 = u / 86_400;
            (d as i64, (u - d * 86_400) as u32)
        } else {
            (
                first_ts.div_euclid(86_400),
                first_ts.rem_euclid(86_400) as u32,
            )
        };
        let hour: u8 = (sod / 3600) as u8;
        let rem: u32 = sod - (hour as u32) * 3600;
        let minute: u8 = (rem / 60) as u8;
        let second: u8 = (rem - (minute as u32) * 60) as u8;
        let mut day_base: i64 = cur_days * 86_400;
        let mut hr_base: i64 = day_base + i64::from(hour) * 3600;
        let mut min_base: i64 = hr_base + i64::from(minute) * 60;
        let mut sec_rem: u64 = if second < 59 {
            *seconds & (!0u64 << (second + 1))
        } else {
            0
        };
        let mut min_rem: u64 = if minute < 59 {
            *minutes & (!0u64 << (minute + 1))
        } else {
            0
        };
        let mut hr_rem: u64 = if hour < 23 {
            *hours & (!0u64 << (hour + 1))
        } else {
            0
        };
        let single_zero_sec: bool = *seconds == 1;
        let simple_weekdays: bool = *months == ALL_MONTHS_MASK && !*day_restricted;
        if count < 16 && single_zero_sec && simple_weekdays {
            let mut m_rem: u64 = min_rem;
            let mut h_rem: u64 = hr_rem;
            let mut cur_hr_base: i64 = hr_base;
            loop {
                while m_rem != 0 && written < count {
                    let m: u32 = m_rem.trailing_zeros();
                    m_rem &= m_rem - 1;
                    unsafe {
                        dst.add(written).write(cur_hr_base + i64::from(m) * 60);
                    }
                    written += 1;
                }
                if written >= count {
                    unsafe {
                        out.set_len(written);
                    }
                    return;
                }
                if h_rem == 0 {
                    break;
                }
                let h: u32 = h_rem.trailing_zeros();
                h_rem &= h_rem - 1;
                cur_hr_base = day_base + i64::from(h) * 3600;
                m_rem = *minutes;
            }
            min_rem = m_rem;
            hr_rem = h_rem;
            hr_base = cur_hr_base;
        }
        let first_month: u8 = months.trailing_zeros() as u8;
        let w14: u64 = *weekdays | (*weekdays << 7);
        let mut dow: u8 = UtcDateTime::weekday_from_days(cur_days);
        let (mut year, mut month, mut month_start_days, mut rem_days): (i32, u8, i64, u64) =
            if simple_weekdays {
                (0, 1, 0, 0)
            } else {
                let (y, m, d): (i32, u8, u8) = UtcDateTime::civil_from_days(cur_days);
                let ms: i64 = cur_days - i64::from(d - 1);
                let dim: u8 = UtcDateTime::days_in_month(y, m);
                let valid: u64 = if *weekday_restricted {
                    let first_dow: u8 = UtcDateTime::weekday_from_days(ms);
                    month_day_mask_weekday(*days, *weekdays, *day_restricted, first_dow, dim)
                } else {
                    *days & (((1u64 << dim) - 1) << 1)
                };
                (y, m, ms, valid & (!0u64 << (d + 1)))
            };
        if simple_weekdays {
            let per_hour: usize = (minutes.count_ones() as usize) * (seconds.count_ones() as usize);
            let per_day: usize = (hours.count_ones() as usize) * per_hour;
            if per_day == 1 {
                unsafe {
                    Self::fill_single_hms_weekdays(first_ts, dow, w14, count, dst);
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 && per_day <= 144 {
                unsafe {
                    Self::fill_multi_hms_weekdays(
                        day_base,
                        i64::from(sod),
                        (*hours, *minutes, *seconds, dow, w14),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 && per_hour <= 360 {
                unsafe {
                    Self::fill_multi_ms_hourly(
                        day_base,
                        (hour, i64::from(rem)),
                        (*hours, *minutes, *seconds, dow, w14),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 {
                unsafe {
                    Self::fill_multi_s_minutely(
                        day_base,
                        (hour, minute, second),
                        (*hours, *minutes, *seconds, dow, w14),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
        } else {
            let per_hour: usize = (minutes.count_ones() as usize) * (seconds.count_ones() as usize);
            let per_day: usize = (hours.count_ones() as usize) * per_hour;
            let year_start_days: i64 =
                month_start_days - UtcDateTime::month_offset_in_year(year, month);
            if per_day == 1 {
                unsafe {
                    Self::fill_single_hms_calendar(
                        (year, month, year_start_days, rem_days),
                        (
                            *months,
                            *days,
                            *weekdays,
                            *day_restricted,
                            *weekday_restricted,
                        ),
                        i64::from(sod),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 && per_day <= 144 {
                unsafe {
                    Self::fill_multi_hms_calendar(
                        (day_base, i64::from(sod)),
                        (year, month, year_start_days, rem_days),
                        (*hours, *minutes, *seconds),
                        (
                            *months,
                            *days,
                            *weekdays,
                            *day_restricted,
                            *weekday_restricted,
                        ),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 && per_hour <= 360 {
                unsafe {
                    Self::fill_multi_ms_hourly_calendar(
                        (day_base, hour, i64::from(rem)),
                        (year, month, year_start_days, rem_days),
                        (*hours, *minutes, *seconds),
                        (
                            *months,
                            *days,
                            *weekdays,
                            *day_restricted,
                            *weekday_restricted,
                        ),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 {
                unsafe {
                    Self::fill_multi_s_minutely_calendar(
                        (day_base, hour, minute, second),
                        (year, month, year_start_days, rem_days),
                        (*hours, *minutes, *seconds),
                        (
                            *months,
                            *days,
                            *weekdays,
                            *day_restricted,
                            *weekday_restricted,
                        ),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
        }
        loop {
            if !single_zero_sec {
                while sec_rem != 0 && written < count {
                    let s: u32 = sec_rem.trailing_zeros();
                    sec_rem &= sec_rem - 1;
                    unsafe {
                        dst.add(written).write(min_base + i64::from(s));
                    }
                    written += 1;
                }
                if written >= count {
                    break;
                }
                if min_rem != 0 {
                    let m: u32 = min_rem.trailing_zeros();
                    min_rem &= min_rem - 1;
                    min_base = hr_base + i64::from(m) * 60;
                    sec_rem = *seconds;
                    continue;
                }
            } else {
                while min_rem != 0 && written < count {
                    let m: u32 = min_rem.trailing_zeros();
                    min_rem &= min_rem - 1;
                    unsafe {
                        dst.add(written).write(hr_base + i64::from(m) * 60);
                    }
                    written += 1;
                }
                if written >= count {
                    break;
                }
            }
            if hr_rem != 0 {
                let h: u32 = hr_rem.trailing_zeros();
                hr_rem &= hr_rem - 1;
                hr_base = day_base + i64::from(h) * 3600;
                min_rem = *minutes;
                if !single_zero_sec {
                    let m: u32 = min_rem.trailing_zeros();
                    min_rem &= min_rem - 1;
                    min_base = hr_base + i64::from(m) * 60;
                    sec_rem = *seconds;
                }
                continue;
            }
            if simple_weekdays {
                let delta: u32 = (w14 >> (dow + 1)).trailing_zeros() + 1;
                cur_days += i64::from(delta);
                let next_dow: u8 = dow + (delta as u8);
                dow = if next_dow >= 7 {
                    next_dow - 7
                } else {
                    next_dow
                };
                day_base = cur_days * 86_400;
            } else {
                if rem_days == 0 {
                    loop {
                        match next_set_bit(*months, month + 1) {
                            Some(next_m) => month = next_m,
                            None => {
                                year += 1;
                                month = first_month;
                            }
                        }
                        let dim: u8 = UtcDateTime::days_in_month(year, month);
                        let valid: u64 = if *weekday_restricted {
                            month_start_days = UtcDateTime::days_from_civil(year, month, 1);
                            let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                            month_day_mask_weekday(
                                *days,
                                *weekdays,
                                *day_restricted,
                                first_dow,
                                dim,
                            )
                        } else {
                            *days & (((1u64 << dim) - 1) << 1)
                        };
                        if valid != 0 {
                            if !*weekday_restricted {
                                month_start_days = UtcDateTime::days_from_civil(year, month, 1);
                            }
                            rem_days = valid;
                            break;
                        }
                    }
                }
                let next_day: u32 = rem_days.trailing_zeros();
                rem_days &= rem_days - 1;
                day_base = (month_start_days + i64::from(next_day - 1)) * 86_400;
            }
            hr_rem = *hours;
            let h: u32 = hr_rem.trailing_zeros();
            hr_rem &= hr_rem - 1;
            hr_base = day_base + i64::from(h) * 3600;
            min_rem = *minutes;
            if !single_zero_sec {
                let m: u32 = min_rem.trailing_zeros();
                min_rem &= min_rem - 1;
                min_base = hr_base + i64::from(m) * 60;
                sec_rem = *seconds;
            }
        }
        unsafe {
            out.set_len(written);
        }
    }

    /// Batched schedule generator writing up to `count` subsequent matching Unix timestamps after `after_unix_secs` into reusable `out`.
    ///
    /// Accelerates uniform-stride and multi-trigger weekday schedules via 8-way SIMD vector streaming.
    ///
    /// # Arguments
    ///
    /// - `i64` - Exclusive lower bound Unix timestamp in seconds.
    /// - `usize` - Maximum number of occurrences to generate.
    /// - `&mut Vec<i64>` - Reusable output vector cleared and populated in ascending chronological order.
    #[inline(always)]
    pub fn next_n_into(&self, after_unix_secs: i64, count: usize, out: &mut Vec<i64>) {
        self.next_n_after_into(after_unix_secs, count, out);
    }

    /// Computes up to `count` subsequent matching Unix timestamps strictly greater than `after_unix_secs`.
    ///
    /// Uses a stateful incremental `(year, month, day, hour, minute, second)` bitset-jump cursor
    /// to avoid repeated `civil_from_days` decompositions across consecutive occurrences.
    ///
    /// # Arguments
    ///
    /// - `i64` - Exclusive lower bound Unix timestamp in seconds.
    /// - `usize` - Maximum number of occurrences to collect.
    ///
    /// # Returns
    ///
    /// - `Vec<i64>` - Chronologically ordered matching timestamps.
    #[inline]
    pub fn next_n_after(&self, after_unix_secs: i64, count: usize) -> Vec<i64> {
        let mut out: Vec<i64> = Vec::with_capacity(count);
        self.next_n_after_into(after_unix_secs, count, &mut out);
        out
    }

    /// Computes the number of seconds from `now_unix_secs` until the next scheduled occurrence.
    ///
    /// # Arguments
    ///
    /// - `i64` - Reference Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Seconds until the next trigger, or `None` if unreachable.
    #[inline]
    pub fn time_until_next(&self, now_unix_secs: i64) -> Option<u64> {
        let next: i64 = self.next_after(now_unix_secs)?;
        Some(next.abs_diff(now_unix_secs))
    }

    /// Computes the previous Unix timestamp strictly less than `before_unix_secs` matching this schedule.
    ///
    /// Uses direct bitmask field jumps rather than second-by-second backward stepping.
    ///
    /// # Arguments
    ///
    /// - `i64` - Exclusive upper bound Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<i64>` - Previous matching Unix timestamp in seconds, or `None` if unreachable within 100 years.
    #[inline]
    pub fn prev_before(&self, before_unix_secs: i64) -> Option<i64> {
        let start_secs: i64 = before_unix_secs.checked_sub(1)?;
        let Self {
            seconds,
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_restricted,
            weekday_restricted,
            uniform_step_secs,
            uniform_offset_units,
        } = self;
        if *uniform_step_secs != 0 && start_secs >= 0 {
            let step: u64 = u64::from(*uniform_step_secs);
            let off: u64 = if *seconds == 1 {
                u64::from(*uniform_offset_units) * 60
            } else {
                u64::from(*uniform_offset_units)
            };
            let u: u64 = start_secs as u64;
            if u >= off {
                let rem: u64 = (u - off) % step;
                return Some((u - rem) as i64);
            }
            return Some((off as i64) - (step as i64));
        }
        if *seconds == 1 && *months == ALL_MONTHS_MASK && !*day_restricted && start_secs >= 0 {
            let u_start: u64 = start_secs as u64;
            let start_days: u64 = u_start / 86_400;
            let sod: u32 = (u_start - start_days * 86_400) as u32;
            let w7: u64 = *weekdays;
            let hour: u32 = sod / 3_600;
            let minute: u32 = (sod - hour * 3_600) / 60;
            if w7 == ALL_WEEKDAYS_MASK {
                let m_rem: u64 = *minutes & (u64::MAX >> (63 - minute));
                let h_cur: u64 = *hours & (u64::MAX >> (63 - hour));
                let h_prv: u64 = ((*hours << 1) & (u64::MAX >> (63 - hour))) >> 1;
                let h_rem: u64 = if m_rem != 0 { h_cur } else { h_prv };
                if h_rem != 0 {
                    let h: u32 = 63 - h_rem.leading_zeros();
                    let m_mask: u64 = if h == hour { m_rem } else { *minutes };
                    let m: u32 = 63 - m_mask.leading_zeros();
                    return Some(
                        (start_days as i64) * 86_400 + i64::from(h) * 3_600 + i64::from(m) * 60,
                    );
                }
                let last_hm_secs: i64 = i64::from(63 - hours.leading_zeros()) * 3_600
                    + i64::from(63 - minutes.leading_zeros()) * 60;
                return Some(((start_days as i64) - 1) * 86_400 + last_hm_secs);
            }
            let dow: u8 = ((start_days + 4) % 7) as u8;
            if (w7 & (1u64 << dow)) != 0 {
                let m_rem: u64 = *minutes & (u64::MAX >> (63 - minute));
                let h_cur: u64 = *hours & (u64::MAX >> (63 - hour));
                let h_prv: u64 = ((*hours << 1) & (u64::MAX >> (63 - hour))) >> 1;
                let h_rem: u64 = if m_rem != 0 { h_cur } else { h_prv };
                if h_rem != 0 {
                    let h: u32 = 63 - h_rem.leading_zeros();
                    let m_mask: u64 = if h == hour { m_rem } else { *minutes };
                    let m: u32 = 63 - m_mask.leading_zeros();
                    return Some(
                        (start_days as i64) * 86_400 + i64::from(h) * 3_600 + i64::from(m) * 60,
                    );
                }
            }
            let last_hm_secs: i64 = i64::from(63 - hours.leading_zeros()) * 3_600
                + i64::from(63 - minutes.leading_zeros()) * 60;
            let w14: u64 = w7 | (w7 << 7);
            let prev_w: u64 = w14 & ((1u64 << (dow + 7)) - 1);
            let hi_bit: u32 = 63 - prev_w.leading_zeros();
            let delta_days: i64 = i64::from(dow + 7) - i64::from(hi_bit);
            return Some(((start_days as i64) - delta_days) * 86_400 + last_hm_secs);
        }
        let (start_days, sod): (i64, u32) = if start_secs >= 0 {
            let u: u64 = start_secs as u64;
            ((u / 86_400) as i64, (u % 86_400) as u32)
        } else {
            (
                start_secs.div_euclid(86_400),
                start_secs.rem_euclid(86_400) as u32,
            )
        };
        let last_sec: u8 = 63 - seconds.leading_zeros() as u8;
        let last_min: u8 = 63 - minutes.leading_zeros() as u8;
        let last_hr: u8 = 63 - hours.leading_zeros() as u8;
        if *months == ALL_MONTHS_MASK && !*day_restricted {
            let w7: u64 = *weekdays;
            let dow: u8 = UtcDateTime::weekday_from_days(start_days);
            if (w7 & (1u64 << dow)) != 0 {
                let hour: u8 = (sod / 3600) as u8;
                let rem: u32 = sod - (hour as u32) * 3600;
                let minute: u8 = (rem / 60) as u8;
                let second: u8 = (rem - (minute as u32) * 60) as u8;
                if let Some((h, m, s)) = prev_hms_same_day(self, hour, minute, second) {
                    return Some(
                        start_days * 86_400
                            + i64::from(h) * 3600
                            + i64::from(m) * 60
                            + i64::from(s),
                    );
                }
            }
            let last_hms_secs: i64 =
                i64::from(last_hr) * 3600 + i64::from(last_min) * 60 + i64::from(last_sec);
            let w14: u64 = w7 | (w7 << 7);
            let prev_w: u64 = w14 & ((1u64 << (dow + 7)) - 1);
            let hi_bit: u32 = 63 - prev_w.leading_zeros();
            let delta_days: i64 = i64::from(dow + 7) - i64::from(hi_bit);
            return Some((start_days - delta_days) * 86_400 + last_hms_secs);
        }
        let last_hms_secs: i64 =
            i64::from(last_hr) * 3600 + i64::from(last_min) * 60 + i64::from(last_sec);
        let last_month: u8 = 63 - months.leading_zeros() as u8;
        let (mut year, mut month, day): (i32, u8, u8) = UtcDateTime::civil_from_days(start_days);
        let min_year: i32 = year.saturating_sub(MAX_SEARCH_YEARS);
        if (*months & (1u64 << month)) != 0 {
            let dim: u8 = UtcDateTime::days_in_month(year, month);
            let valid_days: u64 = if *weekday_restricted {
                let month_start_days: i64 = start_days - i64::from(day - 1);
                let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                month_day_mask_weekday(*days, *weekdays, *day_restricted, first_dow, dim)
            } else {
                *days & (((1u64 << dim) - 1) << 1)
            };
            if let Some(matched_day) = prev_set_bit(valid_days, day) {
                if matched_day == day {
                    let hour: u8 = (sod / 3600) as u8;
                    let rem: u32 = sod - (hour as u32) * 3600;
                    let minute: u8 = (rem / 60) as u8;
                    let second: u8 = (rem - (minute as u32) * 60) as u8;
                    if let Some((h, m, s)) = prev_hms_same_day(self, hour, minute, second) {
                        return Some(
                            start_days * 86_400
                                + i64::from(h) * 3600
                                + i64::from(m) * 60
                                + i64::from(s),
                        );
                    }
                    if day > 1
                        && let Some(prev_day) = prev_set_bit(valid_days, day - 1)
                    {
                        return Some(
                            (start_days - i64::from(day - prev_day)) * 86_400 + last_hms_secs,
                        );
                    }
                } else {
                    return Some(
                        (start_days - i64::from(day - matched_day)) * 86_400 + last_hms_secs,
                    );
                }
            }
        }
        match prev_set_bit(*months, month - 1) {
            Some(prev_m) => month = prev_m,
            None => {
                year -= 1;
                month = last_month;
            }
        }
        while year >= min_year {
            let dim: u8 = UtcDateTime::days_in_month(year, month);
            if *weekday_restricted {
                let month_start_days: i64 = UtcDateTime::days_from_civil(year, month, 1);
                let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                let valid_days: u64 =
                    month_day_mask_weekday(*days, *weekdays, *day_restricted, first_dow, dim);
                let matched_day: u8 = 63 - valid_days.leading_zeros() as u8;
                return Some(
                    (month_start_days + i64::from(matched_day - 1)) * 86_400 + last_hms_secs,
                );
            } else {
                let valid_days: u64 = *days & (((1u64 << dim) - 1) << 1);
                if valid_days != 0 {
                    let matched_day: u8 = 63 - valid_days.leading_zeros() as u8;
                    return Some(
                        UtcDateTime::days_from_civil(year, month, matched_day) * 86_400
                            + last_hms_secs,
                    );
                }
            }
            match prev_set_bit(*months, month - 1) {
                Some(prev_m) => month = prev_m,
                None => {
                    year -= 1;
                    month = last_month;
                }
            }
        }
        None
    }
    /// Fills `dst[1..count]` backwards for multi-trigger weekday schedules (`<= 144` triggers/day, 5- or 6-field) via SIMD offset streaming.
    ///
    /// Precomputes descending intra-day offsets once on the stack and streams each preceding day's
    /// triggers across 8 lanes per SIMD iteration.
    ///
    /// # Arguments
    ///
    /// - `i64` - Midnight base timestamp of `first_ts`'s day.
    /// - `i64` - Intra-day offset (`sod`) of `first_ts`.
    /// - `(u64, u64, u64, u8, u64)` - `(hours_mask, minutes_mask, seconds_mask, start_dow, w14)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_hms_weekdays_prev(
        mut day_base: i64,
        first_sod: i64,
        masks: (u64, u64, u64, u8, u64),
        count: usize,
        dst: *mut i64,
    ) {
        let (hours_mask, minutes_mask, seconds_mask, start_dow, w14): (u64, u64, u64, u8, u64) =
            masks;
        let mut day_offsets: [MaybeUninit<i64>; 144] = [MaybeUninit::uninit(); 144];
        let mut per_day: usize = 0;
        let mut first_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = 63 - h_bits.leading_zeros();
            h_bits ^= 1u64 << h;
            let h_sec: i64 = i64::from(h) * 3600;
            let mut m_bits: u64 = minutes_mask;
            while m_bits != 0 {
                let m: u32 = 63 - m_bits.leading_zeros();
                m_bits ^= 1u64 << m;
                let hm_sec: i64 = h_sec + i64::from(m) * 60;
                let mut s_bits: u64 = seconds_mask;
                while s_bits != 0 {
                    let s: u32 = 63 - s_bits.leading_zeros();
                    s_bits ^= 1u64 << s;
                    let off: i64 = hm_sec + i64::from(s);
                    if off == first_sod {
                        first_idx = per_day;
                    }
                    day_offsets[per_day].write(off);
                    per_day += 1;
                }
            }
        }
        let mut step_secs: [i64; 7] = [0i64; 7];
        let mut prev_dows: [u8; 7] = [0u8; 7];
        let mut d_idx: usize = 0;
        while d_idx < 7 {
            let masked: u64 = w14 & ((1u64 << (d_idx + 7)) - 1);
            let prev_bit: u32 = 63 - masked.leading_zeros();
            let delta: u32 = (d_idx as u32 + 7) - prev_bit;
            step_secs[d_idx] = i64::from(delta) * 86_400;
            prev_dows[d_idx] = (if prev_bit >= 7 {
                prev_bit - 7
            } else {
                prev_bit
            }) as u8;
            d_idx += 1;
        }
        let k: usize = (w14 & ALL_WEEKDAYS_MASK).count_ones() as usize;
        let (base_p, base_stride): (usize, i64) = if k == 7 {
            (per_day, -86_400)
        } else {
            (k * per_day, -604_800)
        };
        let (period, stride): (usize, i64) = Self::periodic_simd_params(base_p, base_stride);
        let seed_target: usize = if (per_day < 16 || period <= 64) && count > period {
            period
        } else {
            count
        };
        let mut written: usize = 1;
        let rem_first: usize = (per_day - (first_idx + 1)).min(seed_target - 1);
        if rem_first > 0 {
            unsafe {
                Self::add_day_offsets_simd(
                    day_base,
                    day_offsets.as_ptr().cast::<i64>().add(first_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
        }
        let mut d: usize = start_dow as usize;
        let off_ptr: *const i64 = day_offsets.as_ptr().cast::<i64>();
        unsafe {
            while written < seed_target {
                day_base -= *step_secs.get_unchecked(d);
                d = *prev_dows.get_unchecked(d) as usize;
                let take: usize = per_day.min(seed_target - written);
                Self::add_day_offsets_simd(day_base, off_ptr, take, dst.add(written));
                written += take;
            }
            if written < count {
                Self::stream_periodic_general_simd(dst, period, stride, count);
            }
        }
    }

    /// Fills `dst[1..count]` backwards for high-frequency weekday schedules (`<= 144` triggers/hour) via intra-hour SIMD streaming.
    ///
    /// Precomputes descending intra-hour `minute * 60 + second` offsets once on the stack and
    /// streams each preceding matching hour across 8 lanes per SIMD iteration.
    ///
    /// # Arguments
    ///
    /// - `i64` - Midnight base timestamp of `first_ts`'s day.
    /// - `(u8, i64)` - `(first_hour, first_soh)` where `first_soh = minute * 60 + second`.
    /// - `(u64, u64, u64, u8, u64)` - `(hours_mask, minutes_mask, seconds_mask, start_dow, w14)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_multi_ms_hourly_prev(
        mut day_base: i64,
        first_hm: (u8, i64),
        masks: (u64, u64, u64, u8, u64),
        count: usize,
        dst: *mut i64,
    ) {
        let (first_hour, first_soh): (u8, i64) = first_hm;
        let (hours_mask, minutes_mask, seconds_mask, start_dow, w14): (u64, u64, u64, u8, u64) =
            masks;
        let mut hr_offsets: [MaybeUninit<i64>; 360] = [MaybeUninit::uninit(); 360];
        let mut per_hour: usize = 0;
        let mut first_idx: usize = 0;
        let mut m_bits: u64 = minutes_mask;
        while m_bits != 0 {
            let m: u32 = 63 - m_bits.leading_zeros();
            m_bits ^= 1u64 << m;
            let m_sec: i64 = i64::from(m) * 60;
            let mut s_bits: u64 = seconds_mask;
            while s_bits != 0 {
                let s: u32 = 63 - s_bits.leading_zeros();
                s_bits ^= 1u64 << s;
                let off: i64 = m_sec + i64::from(s);
                if off == first_soh {
                    first_idx = per_hour;
                }
                hr_offsets[per_hour].write(off);
                per_hour += 1;
            }
        }
        let mut day_hours: [i64; 24] = [0i64; 24];
        let mut hr_count: usize = 0;
        let mut first_h_idx: usize = 0;
        let mut h_bits: u64 = hours_mask;
        while h_bits != 0 {
            let h: u32 = 63 - h_bits.leading_zeros();
            h_bits ^= 1u64 << h;
            if h == u32::from(first_hour) {
                first_h_idx = hr_count;
            }
            day_hours[hr_count] = i64::from(h) * 3600;
            hr_count += 1;
        }
        let mut step_secs: [i64; 7] = [0i64; 7];
        let mut prev_dows: [u8; 7] = [0u8; 7];
        let mut d_idx: usize = 0;
        while d_idx < 7 {
            let masked: u64 = w14 & ((1u64 << (d_idx + 7)) - 1);
            let prev_bit: u32 = 63 - masked.leading_zeros();
            let delta: u32 = (d_idx as u32 + 7) - prev_bit;
            step_secs[d_idx] = i64::from(delta) * 86_400;
            prev_dows[d_idx] = (if prev_bit >= 7 {
                prev_bit - 7
            } else {
                prev_bit
            }) as u8;
            d_idx += 1;
        }
        let k: usize = (w14 & ALL_WEEKDAYS_MASK).count_ones() as usize;
        let (period, stride): (usize, i64) = if k == 7 && hr_count == 24 && per_hour <= 128 {
            Self::periodic_simd_params(per_hour, -3600)
        } else {
            (0, 0)
        };
        let seed_target: usize = if period != 0 && count >= period * 3 {
            period
        } else {
            count
        };
        let off_ptr: *const i64 = hr_offsets.as_ptr().cast::<i64>();
        let mut written: usize = 1;
        let rem_first: usize = (per_hour - (first_idx + 1)).min(seed_target - 1);
        if rem_first > 0 {
            let hr_base: i64 = day_base + day_hours[first_h_idx];
            unsafe {
                Self::add_day_offsets_simd(
                    hr_base,
                    off_ptr.add(first_idx + 1),
                    rem_first,
                    dst.add(1),
                );
            }
            written += rem_first;
        }
        let mut hi: usize = first_h_idx + 1;
        let mut d: usize = start_dow as usize;
        unsafe {
            while written < seed_target {
                if hi >= hr_count {
                    day_base -= *step_secs.get_unchecked(d);
                    d = *prev_dows.get_unchecked(d) as usize;
                    hi = 0;
                }
                let hr_base: i64 = day_base + *day_hours.get_unchecked(hi);
                let take: usize = per_hour.min(seed_target - written);
                Self::add_day_offsets_simd(hr_base, off_ptr, take, dst.add(written));
                written += take;
                hi += 1;
            }
            if written < count {
                Self::stream_periodic_general_simd(dst, period, stride, count);
            }
        }
    }

    /// Fills `dst[1..count]` backwards for single-HMS schedules restricted only by weekday mask via periodic SIMD streaming.
    ///
    /// Exploits the exact `-604_800`-second weekly repetition period: computes the first `8..=12` occurrences
    /// via a 7-entry step LUT and streams all remaining timestamps using 4..=6 parallel SIMD lanes.
    ///
    /// # Arguments
    ///
    /// - `i64` - First already-written matching timestamp at `dst[0]`.
    /// - `u8` - Weekday index (`0..=6`) of `first_ts`.
    /// - `u64` - Doubled 14-bit weekday mask `weekdays | (weekdays << 7)`.
    /// - `usize` - Total number of entries to produce (`>= 2`).
    /// - `*mut i64` - Writable destination pointer with capacity `>= count`.
    #[inline(never)]
    unsafe fn fill_single_hms_weekdays_prev(
        mut cur_ts: i64,
        dow: u8,
        w14: u64,
        count: usize,
        dst: *mut i64,
    ) {
        let mut step_secs: [i64; 7] = [0i64; 7];
        let mut prev_dows: [u8; 7] = [0u8; 7];
        let mut d_idx: usize = 0;
        while d_idx < 7 {
            let masked: u64 = w14 & ((1u64 << (d_idx + 7)) - 1);
            let prev_bit: u32 = 63 - masked.leading_zeros();
            let delta: u32 = (d_idx as u32 + 7) - prev_bit;
            step_secs[d_idx] = i64::from(delta) * 86_400;
            prev_dows[d_idx] = (if prev_bit >= 7 {
                prev_bit - 7
            } else {
                prev_bit
            }) as u8;
            d_idx += 1;
        }
        let k: usize = (w14 & ALL_WEEKDAYS_MASK).count_ones() as usize;
        if k == 7 {
            unsafe {
                Self::fill_uniform_stride(cur_ts, -86_400, count, dst);
            }
            return;
        }
        let (period, weeks): (usize, i64) = match k {
            1 => (8, 8),
            2 => (8, 4),
            3 => (12, 4),
            4 => (8, 2),
            5 => (10, 2),
            _ => (12, 2),
        };
        let mut d: usize = dow as usize;
        let mut written: usize = 1;
        let seed_end: usize = period.min(count);
        unsafe {
            while written < seed_end {
                cur_ts -= *step_secs.get_unchecked(d);
                d = *prev_dows.get_unchecked(d) as usize;
                dst.add(written).write(cur_ts);
                written += 1;
            }
            if written < count {
                let _: usize = Self::stream_periodic_simd(dst, period, -(weeks * 604_800), count);
            }
        }
    }

    /// Collects up to `count` prior matching Unix timestamps strictly less than `before_unix_secs` into reusable `out`.
    ///
    /// Emits timestamps in descending chronological order (most recent first), using a zero-allocation
    /// stateful backward incremental bitset-jump cursor with 4-way unrolled stride and weekday LUT fast paths.
    ///
    /// # Arguments
    ///
    /// - `i64` - Exclusive upper bound Unix timestamp in seconds.
    /// - `usize` - Maximum number of prior occurrences to collect.
    /// - `&mut Vec<i64>` - Reusable output buffer cleared and populated in descending chronological order.
    #[inline]
    pub fn prev_n_before_into(&self, before_unix_secs: i64, count: usize, out: &mut Vec<i64>) {
        out.clear();
        if count == 0 {
            return;
        }
        let Some(first_ts) = self.prev_before(before_unix_secs) else {
            return;
        };
        out.reserve(count);
        let dst: *mut i64 = out.as_mut_ptr();
        unsafe {
            dst.write(first_ts);
        }
        let mut written: usize = 1;
        if count == 1 {
            unsafe {
                out.set_len(1);
            }
            return;
        }
        let Self {
            seconds,
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_restricted,
            weekday_restricted,
            uniform_step_secs,
            ..
        } = self;
        if *uniform_step_secs != 0 {
            unsafe {
                Self::fill_uniform_stride(first_ts, -i64::from(*uniform_step_secs), count, dst);
                out.set_len(count);
            }
            return;
        }
        let (mut cur_days, sod): (i64, u32) = if first_ts >= 0 {
            let u: u64 = first_ts as u64;
            let d: u64 = u / 86_400;
            (d as i64, (u - d * 86_400) as u32)
        } else {
            (
                first_ts.div_euclid(86_400),
                first_ts.rem_euclid(86_400) as u32,
            )
        };
        let hour: u8 = (sod / 3600) as u8;
        let rem: u32 = sod - (hour as u32) * 3600;
        let minute: u8 = (rem / 60) as u8;
        let second: u8 = (rem - (minute as u32) * 60) as u8;
        let mut day_base: i64 = cur_days * 86_400;
        let mut hr_base: i64 = day_base + i64::from(hour) * 3600;
        let mut min_base: i64 = hr_base + i64::from(minute) * 60;
        let mut sec_rem: u64 = *seconds & ((1u64 << second) - 1);
        let mut min_rem: u64 = *minutes & ((1u64 << minute) - 1);
        let mut hr_rem: u64 = *hours & ((1u64 << hour) - 1);
        let single_zero_sec: bool = *seconds == 1;
        let simple_weekdays: bool = *months == ALL_MONTHS_MASK && !*day_restricted;
        if count < 16 && single_zero_sec && simple_weekdays {
            let mut m_rem: u64 = min_rem;
            let mut h_rem: u64 = hr_rem;
            let mut cur_hr_base: i64 = hr_base;
            loop {
                while m_rem != 0 && written < count {
                    let m: u32 = 63 - m_rem.leading_zeros();
                    m_rem ^= 1u64 << m;
                    unsafe {
                        dst.add(written).write(cur_hr_base + i64::from(m) * 60);
                    }
                    written += 1;
                }
                if written >= count {
                    unsafe {
                        out.set_len(written);
                    }
                    return;
                }
                if h_rem == 0 {
                    break;
                }
                let h: u32 = 63 - h_rem.leading_zeros();
                h_rem ^= 1u64 << h;
                cur_hr_base = day_base + i64::from(h) * 3600;
                m_rem = *minutes;
            }
            min_rem = m_rem;
            hr_rem = h_rem;
            hr_base = cur_hr_base;
        }
        let last_month: u8 = 63 - months.leading_zeros() as u8;
        let w14: u64 = *weekdays | (*weekdays << 7);
        let mut dow: u8 = UtcDateTime::weekday_from_days(cur_days);
        let (mut year, mut month, mut month_start_days, mut rem_days): (i32, u8, i64, u64) =
            if simple_weekdays {
                (0, 1, 0, 0)
            } else {
                let (y, m, d): (i32, u8, u8) = UtcDateTime::civil_from_days(cur_days);
                let ms: i64 = cur_days - i64::from(d - 1);
                let dim: u8 = UtcDateTime::days_in_month(y, m);
                let valid: u64 = if *weekday_restricted {
                    let first_dow: u8 = UtcDateTime::weekday_from_days(ms);
                    month_day_mask_weekday(*days, *weekdays, *day_restricted, first_dow, dim)
                } else {
                    *days & (((1u64 << dim) - 1) << 1)
                };
                (y, m, ms, valid & ((1u64 << d) - 1))
            };
        if simple_weekdays {
            let per_hour: usize = (minutes.count_ones() as usize) * (seconds.count_ones() as usize);
            let per_day: usize = (hours.count_ones() as usize) * per_hour;
            if per_day == 1 {
                unsafe {
                    Self::fill_single_hms_weekdays_prev(first_ts, dow, w14, count, dst);
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 && per_day <= 144 {
                unsafe {
                    Self::fill_multi_hms_weekdays_prev(
                        day_base,
                        i64::from(sod),
                        (*hours, *minutes, *seconds, dow, w14),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 && per_hour <= 360 {
                unsafe {
                    Self::fill_multi_ms_hourly_prev(
                        day_base,
                        (hour, i64::from(rem)),
                        (*hours, *minutes, *seconds, dow, w14),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 {
                unsafe {
                    Self::fill_multi_s_minutely_prev(
                        day_base,
                        (hour, minute, second),
                        (*hours, *minutes, *seconds, dow, w14),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
        } else {
            let per_hour: usize = (minutes.count_ones() as usize) * (seconds.count_ones() as usize);
            let per_day: usize = (hours.count_ones() as usize) * per_hour;
            let year_start_days: i64 =
                month_start_days - UtcDateTime::month_offset_in_year(year, month);
            if per_day == 1 {
                unsafe {
                    Self::fill_single_hms_calendar_prev(
                        (year, month, year_start_days, rem_days),
                        (
                            *months,
                            *days,
                            *weekdays,
                            *day_restricted,
                            *weekday_restricted,
                        ),
                        i64::from(sod),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 && per_day <= 144 {
                unsafe {
                    Self::fill_multi_hms_calendar_prev(
                        (day_base, i64::from(sod)),
                        (year, month, year_start_days, rem_days),
                        (*hours, *minutes, *seconds),
                        (
                            *months,
                            *days,
                            *weekdays,
                            *day_restricted,
                            *weekday_restricted,
                        ),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 && per_hour <= 360 {
                unsafe {
                    Self::fill_multi_ms_hourly_calendar_prev(
                        (day_base, hour, i64::from(rem)),
                        (year, month, year_start_days, rem_days),
                        (*hours, *minutes, *seconds),
                        (
                            *months,
                            *days,
                            *weekdays,
                            *day_restricted,
                            *weekday_restricted,
                        ),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
            if count >= 16 {
                unsafe {
                    Self::fill_multi_s_minutely_calendar_prev(
                        (day_base, hour, minute, second),
                        (year, month, year_start_days, rem_days),
                        (*hours, *minutes, *seconds),
                        (
                            *months,
                            *days,
                            *weekdays,
                            *day_restricted,
                            *weekday_restricted,
                        ),
                        count,
                        dst,
                    );
                    out.set_len(count);
                }
                return;
            }
        }
        loop {
            if !single_zero_sec {
                while sec_rem != 0 && written < count {
                    let s: u32 = 63 - sec_rem.leading_zeros();
                    sec_rem ^= 1u64 << s;
                    unsafe {
                        dst.add(written).write(min_base + i64::from(s));
                    }
                    written += 1;
                }
                if written >= count {
                    break;
                }
                if min_rem != 0 {
                    let m: u32 = 63 - min_rem.leading_zeros();
                    min_rem ^= 1u64 << m;
                    min_base = hr_base + i64::from(m) * 60;
                    sec_rem = *seconds;
                    continue;
                }
            } else {
                while min_rem != 0 && written < count {
                    let m: u32 = 63 - min_rem.leading_zeros();
                    min_rem ^= 1u64 << m;
                    unsafe {
                        dst.add(written).write(hr_base + i64::from(m) * 60);
                    }
                    written += 1;
                }
                if written >= count {
                    break;
                }
            }
            if hr_rem != 0 {
                let h: u32 = 63 - hr_rem.leading_zeros();
                hr_rem ^= 1u64 << h;
                hr_base = day_base + i64::from(h) * 3600;
                min_rem = *minutes;
                if !single_zero_sec {
                    let m: u32 = 63 - min_rem.leading_zeros();
                    min_rem ^= 1u64 << m;
                    min_base = hr_base + i64::from(m) * 60;
                    sec_rem = *seconds;
                }
                continue;
            }
            if simple_weekdays {
                let masked: u64 = w14 & ((1u64 << (dow + 7)) - 1);
                let prev_bit: u32 = 63 - masked.leading_zeros();
                let delta: u32 = (u32::from(dow) + 7) - prev_bit;
                cur_days -= i64::from(delta);
                dow = (if prev_bit >= 7 {
                    prev_bit - 7
                } else {
                    prev_bit
                }) as u8;
                day_base = cur_days * 86_400;
            } else {
                if rem_days == 0 {
                    loop {
                        match prev_set_bit(*months, month - 1) {
                            Some(prev_m) => month = prev_m,
                            None => {
                                year -= 1;
                                month = last_month;
                            }
                        }
                        let dim: u8 = UtcDateTime::days_in_month(year, month);
                        let valid: u64 = if *weekday_restricted {
                            month_start_days = UtcDateTime::days_from_civil(year, month, 1);
                            let first_dow: u8 = UtcDateTime::weekday_from_days(month_start_days);
                            month_day_mask_weekday(
                                *days,
                                *weekdays,
                                *day_restricted,
                                first_dow,
                                dim,
                            )
                        } else {
                            *days & (((1u64 << dim) - 1) << 1)
                        };
                        if valid != 0 {
                            if !*weekday_restricted {
                                month_start_days = UtcDateTime::days_from_civil(year, month, 1);
                            }
                            rem_days = valid;
                            break;
                        }
                    }
                }
                let prev_day: u32 = 63 - rem_days.leading_zeros();
                rem_days ^= 1u64 << prev_day;
                day_base = (month_start_days + i64::from(prev_day - 1)) * 86_400;
            }
            hr_rem = *hours;
            let h: u32 = 63 - hr_rem.leading_zeros();
            hr_rem ^= 1u64 << h;
            hr_base = day_base + i64::from(h) * 3600;
            min_rem = *minutes;
            if !single_zero_sec {
                let m: u32 = 63 - min_rem.leading_zeros();
                min_rem ^= 1u64 << m;
                min_base = hr_base + i64::from(m) * 60;
                sec_rem = *seconds;
            }
        }
        unsafe {
            out.set_len(written);
        }
    }

    /// Computes up to `count` prior matching Unix timestamps strictly less than `before_unix_secs`.
    ///
    /// # Arguments
    ///
    /// - `i64` - Exclusive upper bound Unix timestamp in seconds.
    /// - `usize` - Maximum number of prior occurrences to collect.
    ///
    /// # Returns
    ///
    /// - `Vec<i64>` - Descending chronologically ordered matching timestamps.
    #[inline]
    pub fn prev_n_before(&self, before_unix_secs: i64, count: usize) -> Vec<i64> {
        let mut out: Vec<i64> = Vec::with_capacity(count);
        self.prev_n_before_into(before_unix_secs, count, &mut out);
        out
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
