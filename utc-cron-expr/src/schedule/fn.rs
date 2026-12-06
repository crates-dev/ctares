use super::*;

/// Parses a 1-to-3-digit unsigned ASCII integer starting at `*pos` and advances `*pos`.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice.
/// - `&mut usize` - Cursor advanced past the parsed digits.
///
/// # Returns
///
/// - `Option<u8>` - Parsed `u8` value or `None` if empty, non-digit, `> 3` digits, or `> 255`.
#[inline(always)]
fn parse_u8_cursor(bytes: &[u8], pos: &mut usize) -> Option<u8> {
    let len: usize = bytes.len();
    let p: usize = *pos;
    if p >= len {
        return None;
    }
    let d0: u8 = unsafe { *bytes.get_unchecked(p) }.wrapping_sub(CRON_ZERO_BYTE);
    if d0 > 9 {
        return None;
    }
    let p1: usize = p + 1;
    if p1 >= len {
        *pos = p1;
        return Some(d0);
    }
    let d1: u8 = unsafe { *bytes.get_unchecked(p1) }.wrapping_sub(CRON_ZERO_BYTE);
    if d1 > 9 {
        *pos = p1;
        return Some(d0);
    }
    let p2: usize = p + 2;
    if p2 >= len {
        *pos = p2;
        return Some(d0 * 10 + d1);
    }
    let d2: u8 = unsafe { *bytes.get_unchecked(p2) }.wrapping_sub(CRON_ZERO_BYTE);
    if d2 > 9 {
        *pos = p2;
        return Some(d0 * 10 + d1);
    }
    let p3: usize = p + 3;
    if p3 < len && unsafe { *bytes.get_unchecked(p3) }.wrapping_sub(CRON_ZERO_BYTE) <= 9 {
        return None;
    }
    let val: u16 = u16::from(d0) * 100 + u16::from(d1) * 10 + u16::from(d2);
    if val > 255 {
        return None;
    }
    *pos = p3;
    Some(val as u8)
}

/// Parses a 3-letter month or weekday mnemonic at `*pos` and advances `*pos` by 3 on match.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice.
/// - `&mut usize` - Cursor positioned at the start of the 3-letter name.
///
/// # Returns
///
/// - `Option<u8>` - Numeric month (`1..=12`) or weekday (`0..=6`) value if matched.
#[inline(always)]
fn parse_name_cursor<const ALLOW_MONTHS: bool, const ALLOW_WEEKDAYS: bool>(
    bytes: &[u8],
    pos: &mut usize,
) -> Option<u8> {
    let p: usize = *pos;
    if p + 3 > bytes.len() {
        return None;
    }
    let b0: u8 = unsafe { *bytes.get_unchecked(p) } | CRON_LOWER_MASK;
    let b1: u8 = unsafe { *bytes.get_unchecked(p + 1) } | CRON_LOWER_MASK;
    let b2: u8 = unsafe { *bytes.get_unchecked(p + 2) } | CRON_LOWER_MASK;
    let lo_code: u32 = u32::from(b0) | (u32::from(b1) << 8);
    let code: u32 = lo_code | (u32::from(b2) << 16);
    if ALLOW_MONTHS {
        let m: u8 = match code {
            MONTH_JAN => 1,
            MONTH_FEB => 2,
            MONTH_MAR => 3,
            MONTH_APR => 4,
            MONTH_MAY => 5,
            MONTH_JUN => 6,
            MONTH_JUL => 7,
            MONTH_AUG => 8,
            MONTH_SEP => 9,
            MONTH_OCT => 10,
            MONTH_NOV => 11,
            MONTH_DEC => 12,
            _ => return None,
        };
        *pos = p + 3;
        return Some(m);
    }
    let d: u8 = match code {
        WDAY_SUN => 0,
        WDAY_MON => 1,
        WDAY_TUE => 2,
        WDAY_WED => 3,
        WDAY_THU => 4,
        WDAY_FRI => 5,
        WDAY_SAT => 6,
        _ => return None,
    };
    *pos = p + 3;
    Some(d)
}

/// Parses one numeric or named field endpoint directly from bytes at `*pos`.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice.
/// - `&mut usize` - Cursor advanced past the endpoint token.
///
/// # Returns
///
/// - `Result<u8, CronError>` - Validated endpoint value or error.
#[inline(always)]
fn parse_endpoint_cursor<const MIN: u8, const MAX: u8, const MODE: u8, const KEEP7: bool>(
    bytes: &[u8],
    pos: &mut usize,
) -> Result<u8, CronError> {
    let p: usize = *pos;
    if p >= bytes.len() {
        return Err(CronError::InvalidFieldSyntax);
    }
    let first: u8 = unsafe { *bytes.get_unchecked(p) };
    let val: u8 = if first.wrapping_sub(CRON_ZERO_BYTE) <= 9 {
        parse_u8_cursor(bytes, pos).ok_or(CronError::InvalidFieldSyntax)?
    } else if MODE == CRON_MODE_MONTHS {
        parse_name_cursor::<true, false>(bytes, pos).ok_or(CronError::InvalidFieldSyntax)?
    } else if MODE == CRON_MODE_WEEKDAYS {
        parse_name_cursor::<false, true>(bytes, pos).ok_or(CronError::InvalidFieldSyntax)?
    } else {
        return Err(CronError::InvalidFieldSyntax);
    };
    if MODE == CRON_MODE_WEEKDAYS && val == 7 {
        return Ok(if KEEP7 { 7 } else { 0 });
    }
    if val < MIN || val > MAX {
        return Err(CronError::ValueOutOfRange);
    }
    Ok(val)
}

/// Parses one cron field (`*`, `*/n`, `a-b/n`, `a,b,c`) directly from ASCII bytes into a 64-bit bitmask.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice.
///
/// # Returns
///
/// - `Result<(u64, bool), CronError>` - `(bitmask, is_wildcard_unrestricted)` or parse error.
#[inline(always)]
pub(crate) fn parse_cron_field_bytes<const MIN: u8, const MAX: u8, const MODE: u8>(
    bytes: &[u8],
) -> Result<(u64, bool), CronError> {
    let len: usize = bytes.len();
    let b0: u8 = unsafe { *bytes.get_unchecked(0) };
    if len == 1 && (b0 == CRON_STAR_BYTE || b0 == CRON_QUESTION_BYTE) {
        let span: u32 = u32::from(MAX - MIN) + 1;
        let full_mask: u64 = ((1u64 << span) - 1) << MIN;
        return Ok((full_mask, true));
    }
    let mut mask: u64 = 0;
    let mut pos: usize = 0;
    loop {
        let cur_b: u8 = unsafe { *bytes.get_unchecked(pos) };
        let (start, mut end, is_wild, had_dash): (u8, u8, bool, bool) =
            if cur_b == CRON_STAR_BYTE || cur_b == CRON_QUESTION_BYTE {
                pos += 1;
                (MIN, MAX, true, false)
            } else {
                let lo: u8 = parse_endpoint_cursor::<MIN, MAX, MODE, false>(bytes, &mut pos)?;
                if pos < len && unsafe { *bytes.get_unchecked(pos) } == CRON_DASH_BYTE {
                    pos += 1;
                    let hi: u8 = parse_endpoint_cursor::<MIN, MAX, MODE, true>(bytes, &mut pos)?;
                    if lo > hi {
                        return Err(CronError::ValueOutOfRange);
                    }
                    (lo, hi, false, true)
                } else {
                    (lo, lo, false, false)
                }
            };
        let step: u8 = if pos < len && unsafe { *bytes.get_unchecked(pos) } == CRON_SLASH_BYTE {
            pos += 1;
            let s: u8 = parse_u8_cursor(bytes, &mut pos).ok_or(CronError::InvalidStep)?;
            if s == 0 {
                return Err(CronError::InvalidStep);
            }
            if pos < len && unsafe { *bytes.get_unchecked(pos) } != CRON_COMMA_BYTE {
                return Err(CronError::InvalidStep);
            }
            if !is_wild && !had_dash {
                end = MAX;
            }
            s
        } else {
            1
        };
        if pos < len && unsafe { *bytes.get_unchecked(pos) } != CRON_COMMA_BYTE {
            return Err(CronError::InvalidFieldSyntax);
        }
        if step == 1 && (MODE != CRON_MODE_WEEKDAYS || end < 7) {
            let span: u32 = u32::from(end - start) + 1;
            mask |= ((1u64 << span) - 1) << start;
        } else if MIN == 0 && MAX == 59 && start == 0 && end == 59 {
            mask |= if (step as usize) < 60 {
                unsafe { *STEP_MASKS_60.get_unchecked(step as usize) }
            } else {
                1u64
            };
        } else if MIN == 0 && MAX == 23 && start == 0 && end == 23 {
            mask |= if (step as usize) < 24 {
                unsafe { *STEP_MASKS_24.get_unchecked(step as usize) }
            } else {
                1u64
            };
        } else {
            let mut cur: u16 = u16::from(start);
            let limit: u16 = u16::from(end);
            let step_u16: u16 = u16::from(step);
            while cur <= limit {
                let bit: u8 = if MODE == CRON_MODE_WEEKDAYS && cur == 7 {
                    0
                } else {
                    cur as u8
                };
                mask |= 1u64 << bit;
                cur += step_u16;
            }
        }
        if pos == len {
            break;
        }
        pos += 1;
        if pos == len {
            return Err(CronError::InvalidFieldSyntax);
        }
    }
    Ok((mask, false))
}

/// Computes the exact bitmask of valid matching day numbers (`1..=dim`) for a month in O(1).
///
/// # Arguments
///
/// - `u64` - Day-of-month bitmask (`1..=31`).
/// - `u64` - Day-of-week bitmask (`0..=6`).
/// - `bool` - Whether day-of-month is explicitly restricted.
/// - `bool` - Whether day-of-week is explicitly restricted.
/// - `u8` - Weekday of day `1` of the month (`0..=6`).
/// - `u8` - Number of days in the month (`28..=31`).
///
/// # Returns
///
/// - `u64` - Bitmask with bit `d` set iff day `d` in `1..=dim` matches POSIX day rules.
#[inline(always)]
pub(crate) fn month_day_mask(
    days: u64,
    weekdays: u64,
    day_restricted: bool,
    weekday_restricted: bool,
    first_weekday: u8,
    dim: u8,
) -> u64 {
    let valid_days: u64 = ((1u64 << dim) - 1) << 1;
    if !weekday_restricted {
        return days & valid_days;
    }
    let w7: u64 = weekdays & 0x7F;
    let r14: u64 = w7 | (w7 << 7);
    let r28: u64 = r14 | (r14 << 14);
    let r42: u64 = r28 | (r14 << 28);
    let dow_days: u64 = ((r42 >> first_weekday) << 1) & valid_days;
    if day_restricted {
        (days & valid_days) | dow_days
    } else {
        dow_days
    }
}

/// Computes the next valid `(hour, minute, second)` on the same day, or `None` on day overflow.
///
/// # Arguments
///
/// - `&CronSchedule` - Compiled schedule bitmasks.
/// - `u8` - Minimum allowed minute.
/// - `u8` - Minimum allowed second.
/// - `u8` - Current hour.
/// - `u8` - Current minute.
/// - `u8` - Current second.
///
/// # Returns
///
/// - `Option<(u8, u8, u8)>` - Matching `(hour, minute, second)` on the current day.
#[inline(always)]
pub(crate) fn next_hms_same_day(
    schedule: &CronSchedule,
    first_min: u8,
    first_sec: u8,
    hour: u8,
    minute: u8,
    second: u8,
) -> Option<(u8, u8, u8)> {
    let next_h: u8 = next_set_bit(schedule.hours, hour)?;
    if next_h > hour {
        return Some((next_h, first_min, first_sec));
    }
    if let Some(next_m) = next_set_bit(schedule.minutes, minute) {
        if next_m > minute {
            return Some((next_h, next_m, first_sec));
        }
        if let Some(next_s) = next_set_bit(schedule.seconds, second) {
            return Some((next_h, next_m, next_s));
        }
        if let Some(carry_m) = next_set_bit(schedule.minutes, minute + 1) {
            return Some((next_h, carry_m, first_sec));
        }
    }
    let carry_h: u8 = next_set_bit(schedule.hours, hour + 1)?;
    Some((carry_h, first_min, first_sec))
}

/// Finds the smallest set bit `>= min_val` inside `mask`, or `None` if none exists.
///
/// # Arguments
///
/// - `u64` - Bitmask of permitted values.
/// - `u8` - Inclusive minimum bit index.
///
/// # Returns
///
/// - `Option<u8>` - Smallest matching value `>= min_val`.
#[inline(always)]
pub(crate) fn next_set_bit(mask: u64, min_val: u8) -> Option<u8> {
    let shifted: u64 = mask >> min_val;
    if shifted == 0 {
        return None;
    }
    Some(min_val + shifted.trailing_zeros() as u8)
}
