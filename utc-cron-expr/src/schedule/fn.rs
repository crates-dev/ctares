use super::*;

/// Parses a 1-to-3-digit unsigned ASCII integer whose first digit `d0` (`0..=9`) is already decoded at `*pos`.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice.
/// - `&mut usize` - Cursor initially at the first digit, advanced past the parsed digits.
/// - `u8` - Pre-decoded first decimal digit (`0..=9`).
///
/// # Returns
///
/// - `Option<u8>` - Parsed `u8` value or `None` if `> 3` digits or `> 255`.
#[inline(always)]
fn parse_u8_from_first(bytes: &[u8], pos: &mut usize, d0: u8) -> Option<u8> {
    let len: usize = bytes.len();
    let p: usize = *pos;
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
    let p: usize = *pos;
    if p >= bytes.len() {
        return None;
    }
    let d0: u8 = unsafe { *bytes.get_unchecked(p) }.wrapping_sub(CRON_ZERO_BYTE);
    if d0 > 9 {
        return None;
    }
    parse_u8_from_first(bytes, pos, d0)
}

/// Parses a 3-letter month or weekday mnemonic at `*pos` via a perfect hash table and advances `*pos` by 3.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice.
/// - `&mut usize` - Cursor positioned at the start of the 3-letter name.
/// - `u8` - Field mode (`CRON_MODE_MONTHS` or `CRON_MODE_WEEKDAYS`).
///
/// # Returns
///
/// - `Option<u8>` - Numeric month (`1..=12`) or weekday (`0..=6`) value if matched.
#[inline(always)]
fn parse_name_cursor(bytes: &[u8], pos: &mut usize, mode: u8) -> Option<u8> {
    let p: usize = *pos;
    if p + 3 > bytes.len() {
        return None;
    }
    let b0: u32 = u32::from(unsafe { *bytes.get_unchecked(p) } | CRON_LOWER_MASK);
    let b1: u32 = u32::from(unsafe { *bytes.get_unchecked(p + 1) } | CRON_LOWER_MASK);
    let b2: u32 = u32::from(unsafe { *bytes.get_unchecked(p + 2) } | CRON_LOWER_MASK);
    let code: u32 = (b0 | (b1 << 8)) | (b2 << 16);
    if mode == CRON_MODE_MONTHS {
        let idx: usize = ((code.wrapping_mul(MONTH_HASH_MUL) >> MONTH_HASH_SHIFT) & 15) as usize;
        if unsafe { *MONTH_HASH_CODES.get_unchecked(idx) } != code {
            return None;
        }
        *pos = p + 3;
        return Some(unsafe { *MONTH_HASH_VALS.get_unchecked(idx) });
    }
    let idx: usize = ((code.wrapping_mul(WDAY_HASH_MUL) >> WDAY_HASH_SHIFT) & 7) as usize;
    if unsafe { *WDAY_HASH_CODES.get_unchecked(idx) } != code {
        return None;
    }
    *pos = p + 3;
    Some(unsafe { *WDAY_HASH_VALS.get_unchecked(idx) })
}

/// Parses one numeric or named field endpoint directly from bytes at `*pos`.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice.
/// - `&mut usize` - Cursor advanced past the endpoint token.
/// - `u8` - Inclusive minimum allowed value.
/// - `u8` - Inclusive maximum allowed value.
/// - `u8` - Parsing mode (`CRON_MODE_NUMERIC`, `CRON_MODE_MONTHS`, or `CRON_MODE_WEEKDAYS`).
/// - `bool` - Whether Sunday value `7` should remain `7` (for range upper bounds) rather than normalize to `0`.
///
/// # Returns
///
/// - `Result<u8, CronError>` - Validated endpoint value or error.
#[inline(always)]
fn parse_endpoint_cursor(
    bytes: &[u8],
    pos: &mut usize,
    min: u8,
    max: u8,
    mode: u8,
    keep7: bool,
) -> Result<u8, CronError> {
    let p: usize = *pos;
    if p >= bytes.len() {
        return Err(CronError::InvalidFieldSyntax);
    }
    let d0: u8 = unsafe { *bytes.get_unchecked(p) }.wrapping_sub(CRON_ZERO_BYTE);
    let val: u8 = if d0 <= 9 {
        parse_u8_from_first(bytes, pos, d0).ok_or(CronError::InvalidFieldSyntax)?
    } else if mode != CRON_MODE_NUMERIC {
        parse_name_cursor(bytes, pos, mode).ok_or(CronError::InvalidFieldSyntax)?
    } else {
        return Err(CronError::InvalidFieldSyntax);
    };
    if mode == CRON_MODE_WEEKDAYS && val == 7 {
        return Ok(if keep7 { 7 } else { 0 });
    }
    if val < min || val > max {
        return Err(CronError::ValueOutOfRange);
    }
    Ok(val)
}

/// Parses a pure comma-separated list of 3-letter month or weekday names (`MON,WED,FRI`) into a bitmask.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice of length `4 * k - 1` (`>= 7`).
/// - `u8` - Field parsing mode (`CRON_MODE_MONTHS` or `CRON_MODE_WEEKDAYS`).
///
/// # Returns
///
/// - `Option<u64>` - Parsed bitmask on fast-path hit, or `None` to fall back.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn parse_name_list_fast(bytes: &[u8], mode: u8) -> Option<u64> {
    let len: usize = bytes.len();
    let mut pos: usize = 0;
    let mut mask: u64 = 0;
    loop {
        let mut cursor: usize = pos;
        let val: u8 = parse_name_cursor(bytes, &mut cursor, mode)?;
        mask |= 1u64 << val;
        if cursor == len {
            return Some(mask);
        }
        if unsafe { *bytes.get_unchecked(cursor) } != CRON_COMMA_BYTE {
            return None;
        }
        pos = cursor + 1;
    }
}

/// Parses a stepped numeric range `lo-hi/step` (`1..=2` ASCII digits per part) directly into a bitmask.
///
/// Returns `None` for non-matching syntax, weekday `7`, out-of-range bounds, or `step == 0`,
/// delegating to the general field parser for exact error reporting.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice of length `5..=8`.
/// - `u8` - Inclusive minimum allowed value.
/// - `u8` - Inclusive maximum allowed value.
///
/// # Returns
///
/// - `Option<u64>` - Parsed bitmask on fast-path hit, or `None` to fall back.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn parse_stepped_range_fast(bytes: &[u8], min: u8, max: u8) -> Option<u64> {
    let len: usize = bytes.len();
    let d0: u8 = unsafe { *bytes.get_unchecked(0) }.wrapping_sub(CRON_ZERO_BYTE);
    let mut pos: usize = 1;
    let mut lo: u8 = d0;
    let b1: u8 = unsafe { *bytes.get_unchecked(1) };
    if b1 != CRON_DASH_BYTE {
        let d1: u8 = b1.wrapping_sub(CRON_ZERO_BYTE);
        if d1 > 9 {
            return None;
        }
        lo = d0 * 10 + d1;
        pos = 2;
    }
    pos += 1;
    if pos + 2 >= len {
        return None;
    }
    let h0: u8 = unsafe { *bytes.get_unchecked(pos) }.wrapping_sub(CRON_ZERO_BYTE);
    if h0 > 9 {
        return None;
    }
    pos += 1;
    let mut hi: u8 = h0;
    let hb: u8 = unsafe { *bytes.get_unchecked(pos) };
    if hb != CRON_SLASH_BYTE {
        let h1: u8 = hb.wrapping_sub(CRON_ZERO_BYTE);
        if h1 > 9 || pos + 2 >= len || unsafe { *bytes.get_unchecked(pos + 1) } != CRON_SLASH_BYTE {
            return None;
        }
        hi = h0 * 10 + h1;
        pos += 1;
    }
    pos += 1;
    let rem_len: usize = len - pos;
    let step: u8 = if rem_len == 1 {
        let s0: u8 = unsafe { *bytes.get_unchecked(pos) }.wrapping_sub(CRON_ZERO_BYTE);
        if s0 > 9 {
            return None;
        }
        s0
    } else if rem_len == 2 {
        let s0: u8 = unsafe { *bytes.get_unchecked(pos) }.wrapping_sub(CRON_ZERO_BYTE);
        let s1: u8 = unsafe { *bytes.get_unchecked(pos + 1) }.wrapping_sub(CRON_ZERO_BYTE);
        if s0 > 9 || s1 > 9 {
            return None;
        }
        s0 * 10 + s1
    } else {
        return None;
    };
    if step == 0 {
        return None;
    }
    if lo < min || hi > max {
        return None;
    }
    if lo > hi {
        return None;
    }
    let span: u32 = u32::from(hi - lo) + 1;
    let range_mask: u64 = ((1u64 << span) - 1) << lo;
    let step_mask: u64 = if (step as usize) < 60 {
        unsafe { *STEP_MASKS_60.get_unchecked(step as usize) }
    } else {
        1u64
    };
    Some((step_mask << lo) & range_mask)
}

/// Parses a pure comma-separated list of 1-to-2-digit ASCII numbers (`0,15,30,45`) into a bitmask.
///
/// Returns `None` if any item uses ranges, steps, 3-digit numbers, names, or invalid syntax,
/// delegating to the general parser for exact error reporting.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice of length `>= 3`.
/// - `u8` - Inclusive minimum allowed value.
/// - `u8` - Inclusive maximum allowed value.
/// - `u8` - Field parsing mode (`CRON_MODE_NUMERIC`, `CRON_MODE_MONTHS`, or `CRON_MODE_WEEKDAYS`).
///
/// # Returns
///
/// - `Option<u64>` - Parsed bitmask on fast-path hit, or `None` to fall back.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
fn parse_numeric_list_fast(bytes: &[u8], min: u8, max: u8, mode: u8) -> Option<u64> {
    let len: usize = bytes.len();
    let mut pos: usize = 0;
    let mut mask: u64 = 0;
    loop {
        if pos >= len {
            return None;
        }
        let d0: u8 = unsafe { *bytes.get_unchecked(pos) }.wrapping_sub(CRON_ZERO_BYTE);
        if d0 > 9 {
            return None;
        }
        pos += 1;
        let mut val: u8 = d0;
        if pos < len {
            let next: u8 = unsafe { *bytes.get_unchecked(pos) };
            let d1: u8 = next.wrapping_sub(CRON_ZERO_BYTE);
            if d1 <= 9 {
                val = d0 * 10 + d1;
                pos += 1;
            }
        }
        if mode == CRON_MODE_WEEKDAYS && val == 7 {
            val = 0;
        } else if val < min || val > max {
            return None;
        }
        mask |= 1u64 << val;
        if pos == len {
            return Some(mask);
        }
        if unsafe { *bytes.get_unchecked(pos) } != CRON_COMMA_BYTE {
            return None;
        }
        pos += 1;
    }
}

/// Parses one cron field (`*`, `*/n`, `a-b/n`, `a,b,c`) directly from ASCII bytes into a 64-bit bitmask.
///
/// # Arguments
///
/// - `&[u8]` - Field byte slice.
/// - `u8` - Inclusive minimum allowed value.
/// - `u8` - Inclusive maximum allowed value.
/// - `u8` - Parsing mode (`CRON_MODE_NUMERIC`, `CRON_MODE_MONTHS`, or `CRON_MODE_WEEKDAYS`).
///
/// # Returns
///
/// - `Result<(u64, bool), CronError>` - `(bitmask, is_wildcard_unrestricted)` or parse error.
#[inline(always)]
pub(crate) fn parse_cron_field_bytes(
    bytes: &[u8],
    min: u8,
    max: u8,
    mode: u8,
) -> Result<(u64, bool), CronError> {
    let len: usize = bytes.len();
    let b0: u8 = unsafe { *bytes.get_unchecked(0) };
    if len == 1 {
        if b0 == CRON_STAR_BYTE || b0 == CRON_QUESTION_BYTE {
            let span: u32 = u32::from(max - min) + 1;
            let full_mask: u64 = ((1u64 << span) - 1) << min;
            return Ok((full_mask, true));
        }
        let d0: u8 = b0.wrapping_sub(CRON_ZERO_BYTE);
        if d0 <= 9 {
            if mode == CRON_MODE_WEEKDAYS && d0 == 7 {
                return Ok((1u64, false));
            }
            if d0 < min || d0 > max {
                return Err(CronError::ValueOutOfRange);
            }
            return Ok((1u64 << d0, false));
        }
        return Err(CronError::InvalidFieldSyntax);
    }
    if len == 2 {
        let d0: u8 = b0.wrapping_sub(CRON_ZERO_BYTE);
        let d1: u8 = unsafe { *bytes.get_unchecked(1) }.wrapping_sub(CRON_ZERO_BYTE);
        if d0 <= 9 && d1 <= 9 {
            let val: u8 = d0 * 10 + d1;
            if val < min || val > max {
                return Err(CronError::ValueOutOfRange);
            }
            return Ok((1u64 << val, false));
        }
    }
    if len == 3 {
        let b1: u8 = unsafe { *bytes.get_unchecked(1) };
        let b2: u8 = unsafe { *bytes.get_unchecked(2) };
        if b0 == CRON_STAR_BYTE && b1 == CRON_SLASH_BYTE {
            let step: u8 = b2.wrapping_sub(CRON_ZERO_BYTE);
            if (1..=9).contains(&step) {
                let span: u32 = u32::from(max - min) + 1;
                let full_mask: u64 = ((1u64 << span) - 1) << min;
                let raw: u64 = unsafe { *STEP_MASKS_60.get_unchecked(step as usize) };
                return Ok(((raw << min) & full_mask, false));
            }
        } else if b1 == CRON_DASH_BYTE {
            let lo: u8 = b0.wrapping_sub(CRON_ZERO_BYTE);
            let hi: u8 = b2.wrapping_sub(CRON_ZERO_BYTE);
            if lo <= 9 && hi <= 9 && lo >= min && hi <= max && lo <= hi {
                let span: u32 = u32::from(hi - lo) + 1;
                return Ok((((1u64 << span) - 1) << lo, false));
            }
        } else if mode != CRON_MODE_NUMERIC {
            let mut p: usize = 0;
            if let Some(val) = parse_name_cursor(bytes, &mut p, mode) {
                return Ok((1u64 << val, false));
            }
        }
    } else if len == 4 {
        let b1: u8 = unsafe { *bytes.get_unchecked(1) };
        let b2: u8 = unsafe { *bytes.get_unchecked(2) };
        let b3: u8 = unsafe { *bytes.get_unchecked(3) };
        if b0 == CRON_STAR_BYTE && b1 == CRON_SLASH_BYTE {
            let d0: u8 = b2.wrapping_sub(CRON_ZERO_BYTE);
            let d1: u8 = b3.wrapping_sub(CRON_ZERO_BYTE);
            if d0 <= 9 && d1 <= 9 {
                let step: u8 = d0 * 10 + d1;
                if step >= 1 {
                    let span: u32 = u32::from(max - min) + 1;
                    let full_mask: u64 = ((1u64 << span) - 1) << min;
                    let raw: u64 = if (step as usize) < 60 {
                        unsafe { *STEP_MASKS_60.get_unchecked(step as usize) }
                    } else {
                        1u64
                    };
                    return Ok(((raw << min) & full_mask, false));
                }
            }
        } else if b1 == CRON_DASH_BYTE {
            let lo: u8 = b0.wrapping_sub(CRON_ZERO_BYTE);
            let h0: u8 = b2.wrapping_sub(CRON_ZERO_BYTE);
            let h1: u8 = b3.wrapping_sub(CRON_ZERO_BYTE);
            if lo <= 9 && h0 <= 9 && h1 <= 9 {
                let hi: u8 = h0 * 10 + h1;
                if lo >= min && hi <= max && lo <= hi {
                    let span: u32 = u32::from(hi - lo) + 1;
                    return Ok((((1u64 << span) - 1) << lo, false));
                }
            }
        }
    } else if len == 5 && unsafe { *bytes.get_unchecked(2) } == CRON_DASH_BYTE {
        let l0: u8 = b0.wrapping_sub(CRON_ZERO_BYTE);
        let l1: u8 = unsafe { *bytes.get_unchecked(1) }.wrapping_sub(CRON_ZERO_BYTE);
        let h0: u8 = unsafe { *bytes.get_unchecked(3) }.wrapping_sub(CRON_ZERO_BYTE);
        let h1: u8 = unsafe { *bytes.get_unchecked(4) }.wrapping_sub(CRON_ZERO_BYTE);
        if ((l0 <= 9) & (l1 <= 9)) & ((h0 <= 9) & (h1 <= 9)) {
            let lo: u8 = l0 * 10 + l1;
            let hi: u8 = h0 * 10 + h1;
            if lo >= min && hi <= max && lo <= hi {
                let span: u32 = u32::from(hi - lo) + 1;
                return Ok((((1u64 << span) - 1) << lo, false));
            }
        }
    } else if len == 7
        && mode != CRON_MODE_NUMERIC
        && unsafe { *bytes.get_unchecked(3) } == CRON_DASH_BYTE
    {
        let mut p0: usize = 0;
        let mut p1: usize = 4;
        if let (Some(lo), Some(hi)) = (
            parse_name_cursor(bytes, &mut p0, mode),
            parse_name_cursor(bytes, &mut p1, mode),
        ) && lo <= hi
        {
            let span: u32 = u32::from(hi - lo) + 1;
            return Ok((((1u64 << span) - 1) << lo, false));
        }
    }
    if len >= 7
        && mode != CRON_MODE_NUMERIC
        && ((len + 1) & 3) == 0
        && unsafe { *bytes.get_unchecked(3) } == CRON_COMMA_BYTE
        && let Some(name_mask) = parse_name_list_fast(bytes, mode)
    {
        return Ok((name_mask, false));
    }
    if (5..=8).contains(&len)
        && b0.wrapping_sub(CRON_ZERO_BYTE) <= 9
        && (unsafe { *bytes.get_unchecked(1) } == CRON_DASH_BYTE
            || unsafe { *bytes.get_unchecked(2) } == CRON_DASH_BYTE)
        && let Some(step_mask) = parse_stepped_range_fast(bytes, min, max)
    {
        return Ok((step_mask, false));
    }
    if len >= 3
        && b0.wrapping_sub(CRON_ZERO_BYTE) <= 9
        && (unsafe { *bytes.get_unchecked(1) } == CRON_COMMA_BYTE
            || unsafe { *bytes.get_unchecked(2) } == CRON_COMMA_BYTE)
        && let Some(list_mask) = parse_numeric_list_fast(bytes, min, max, mode)
    {
        return Ok((list_mask, false));
    }
    let mut mask: u64 = 0;
    let mut pos: usize = 0;
    loop {
        let cur_b: u8 = unsafe { *bytes.get_unchecked(pos) };
        let (start, mut end, is_wild, had_dash): (u8, u8, bool, bool) =
            if cur_b == CRON_STAR_BYTE || cur_b == CRON_QUESTION_BYTE {
                pos += 1;
                (min, max, true, false)
            } else {
                let lo: u8 = parse_endpoint_cursor(bytes, &mut pos, min, max, mode, false)?;
                if pos < len && unsafe { *bytes.get_unchecked(pos) } == CRON_DASH_BYTE {
                    pos += 1;
                    let hi: u8 = parse_endpoint_cursor(bytes, &mut pos, min, max, mode, true)?;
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
                end = max;
            }
            s
        } else {
            if pos < len && unsafe { *bytes.get_unchecked(pos) } != CRON_COMMA_BYTE {
                return Err(CronError::InvalidFieldSyntax);
            }
            1
        };
        if step == 1 && (mode != CRON_MODE_WEEKDAYS || end < 7) {
            let span: u32 = u32::from(end - start) + 1;
            mask |= ((1u64 << span) - 1) << start;
        } else if mode != CRON_MODE_WEEKDAYS || end < 7 {
            let span: u32 = u32::from(end - start) + 1;
            let range_mask: u64 = ((1u64 << span) - 1) << start;
            let step_mask: u64 = if (step as usize) < 60 {
                unsafe { *STEP_MASKS_60.get_unchecked(step as usize) }
            } else {
                1u64
            };
            mask |= (step_mask << start) & range_mask;
        } else {
            let mut cur: u16 = u16::from(start);
            let limit: u16 = u16::from(end);
            let step_u16: u16 = u16::from(step);
            while cur <= limit {
                let bit: u8 = if cur == 7 { 0 } else { cur as u8 };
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

/// Detects whether a compiled schedule fires at a constant UTC interval dividing 86,400 seconds.
///
/// Returns `(step_secs, offset_units)` where `step_secs == 0` indicates a non-uniform schedule.
/// When `seconds == 1`, `offset_units` stores minutes (`offset_secs = offset_units * 60`);
/// otherwise `offset_units` stores raw seconds (`< 60`).
///
/// # Arguments
///
/// - `u64` - Seconds bitmask (`0..=59`).
/// - `u64` - Minutes bitmask (`0..=59`).
/// - `u64` - Hours bitmask (`0..=23`).
/// - `u64` - Months bitmask (`1..=12`).
/// - `u64` - Weekdays bitmask (`0..=6`).
/// - `bool` - Whether day-of-month is restricted.
///
/// # Returns
///
/// - `(u32, u16)` - `(uniform_step_secs, uniform_offset_units)` or `(0, 0)` when non-uniform.
#[inline(always)]
pub(crate) fn detect_uniform_stride(
    seconds: u64,
    minutes: u64,
    hours: u64,
    months: u64,
    weekdays: u64,
    day_restricted: bool,
) -> (u32, u16) {
    if day_restricted || months != ALL_MONTHS_MASK || weekdays != ALL_WEEKDAYS_MASK {
        return (0, 0);
    }
    if seconds == 1 {
        if hours == ALL_HOURS_MASK {
            let m0: u32 = minutes.trailing_zeros();
            if minutes == (1u64 << m0) {
                return (3_600, m0 as u16);
            }
            let step_m: u32 = (minutes >> (m0 + 1)).trailing_zeros() + 1;
            if 60u32.is_multiple_of(step_m)
                && m0 < step_m
                && minutes == (unsafe { *STEP_MASKS_60.get_unchecked(step_m as usize) } << m0)
            {
                return (step_m * 60, m0 as u16);
            }
            return (0, 0);
        }
        if (minutes & (minutes - 1)) == 0 {
            let m0: u32 = minutes.trailing_zeros();
            let h0: u32 = hours.trailing_zeros();
            if hours == (1u64 << h0) {
                return (86_400, (h0 * 60 + m0) as u16);
            }
            let step_h: u32 = (hours >> (h0 + 1)).trailing_zeros() + 1;
            if 24u32.is_multiple_of(step_h)
                && h0 < step_h
                && hours == (unsafe { *STEP_MASKS_24.get_unchecked(step_h as usize) } << h0)
            {
                return (step_h * 3_600, (h0 * 60 + m0) as u16);
            }
        }
        return (0, 0);
    }
    if minutes == ALL_MINUTES_MASK && hours == ALL_HOURS_MASK {
        let s0: u32 = seconds.trailing_zeros();
        if seconds == (1u64 << s0) {
            return (60, s0 as u16);
        }
        let step_s: u32 = (seconds >> (s0 + 1)).trailing_zeros() + 1;
        if 60u32.is_multiple_of(step_s)
            && s0 < step_s
            && seconds == (unsafe { *STEP_MASKS_60.get_unchecked(step_s as usize) } << s0)
        {
            return (step_s, s0 as u16);
        }
    }
    (0, 0)
}

/// Computes the exact bitmask of valid matching day numbers (`1..=dim`) for a month in O(1).
///
/// # Arguments
///
/// - `u64` - Day-of-month bitmask (`1..=31`).
/// - `u64` - Day-of-week bitmask (`0..=6`).
/// - `bool` - Whether day-of-month is explicitly restricted.
/// - `u8` - Weekday of day `1` of the month (`0..=6`).
/// - `u8` - Number of days in the month (`28..=31`).
///
/// # Returns
///
/// - `u64` - Bitmask with bit `d` set iff day `d` in `1..=dim` matches POSIX day rules when weekday is restricted.
#[inline(always)]
pub(crate) fn month_day_mask_weekday(
    days: u64,
    weekdays: u64,
    day_restricted: bool,
    first_weekday: u8,
    dim: u8,
) -> u64 {
    let valid_days: u64 = ((1u64 << dim) - 1) << 1;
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

/// Computes the next valid `(hour, minute, second)` on the same day using parallel 64-bit bitmask shifts.
///
/// # Arguments
///
/// - `&CronSchedule` - Compiled schedule bitmasks.
/// - `u8` - Current hour (`0..=23`).
/// - `u8` - Current minute (`0..=59`).
/// - `u8` - Current second (`0..=59`).
///
/// # Returns
///
/// - `Option<(u8, u8, u8)>` - Matching `(hour, minute, second)` on the current day, or `None` on day overflow.
#[inline(always)]
pub(crate) fn next_hms_same_day(
    schedule: &CronSchedule,
    hour: u8,
    minute: u8,
    second: u8,
) -> Option<(u8, u8, u8)> {
    let s_rem: u64 = schedule.seconds & (!0u64 << second);
    let m_cur: u64 = schedule.minutes & (!0u64 << minute);
    let m_nxt: u64 = schedule.minutes & (!0u64 << (minute + 1));
    let m_rem: u64 = if s_rem != 0 { m_cur } else { m_nxt };
    let h_cur: u64 = schedule.hours & (!0u64 << hour);
    let h_nxt: u64 = schedule.hours & (!0u64 << (hour + 1));
    let h_rem: u64 = if m_rem != 0 { h_cur } else { h_nxt };
    if h_rem == 0 {
        return None;
    }
    let h: u8 = h_rem.trailing_zeros() as u8;
    let same_h: bool = h == hour;
    let m_mask: u64 = if same_h { m_rem } else { schedule.minutes };
    let m: u8 = m_mask.trailing_zeros() as u8;
    let s_mask: u64 = if same_h && m == minute {
        s_rem
    } else {
        schedule.seconds
    };
    let s: u8 = s_mask.trailing_zeros() as u8;
    Some((h, m, s))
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

/// Finds the largest set bit `<= max_val` inside `mask`, or `None` if none exists.
///
/// # Arguments
///
/// - `u64` - Bitmask of permitted values.
/// - `u8` - Inclusive maximum bit index (`0..=63`).
///
/// # Returns
///
/// - `Option<u8>` - Largest matching value `<= max_val`.
#[inline(always)]
pub(crate) fn prev_set_bit(mask: u64, max_val: u8) -> Option<u8> {
    let clamped: u64 = mask & (u64::MAX >> (63 - max_val));
    if clamped == 0 {
        return None;
    }
    Some(63 - clamped.leading_zeros() as u8)
}

/// Computes the previous valid `(hour, minute, second)` on the same day using parallel 64-bit bitmask shifts.
///
/// # Arguments
///
/// - `&CronSchedule` - Compiled schedule bitmasks.
/// - `u8` - Current hour (`0..=23`).
/// - `u8` - Current minute (`0..=59`).
/// - `u8` - Current second (`0..=59`).
///
/// # Returns
///
/// - `Option<(u8, u8, u8)>` - Matching `(hour, minute, second)` on the current day, or `None` on day underflow.
#[inline(always)]
pub(crate) fn prev_hms_same_day(
    schedule: &CronSchedule,
    hour: u8,
    minute: u8,
    second: u8,
) -> Option<(u8, u8, u8)> {
    let s_rem: u64 = schedule.seconds & (u64::MAX >> (63 - second));
    let m_cur: u64 = schedule.minutes & (u64::MAX >> (63 - minute));
    let m_prv: u64 = ((schedule.minutes << 1) & (u64::MAX >> (63 - minute))) >> 1;
    let m_rem: u64 = if s_rem != 0 { m_cur } else { m_prv };
    let h_cur: u64 = schedule.hours & (u64::MAX >> (63 - hour));
    let h_prv: u64 = ((schedule.hours << 1) & (u64::MAX >> (63 - hour))) >> 1;
    let h_rem: u64 = if m_rem != 0 { h_cur } else { h_prv };
    if h_rem == 0 {
        return None;
    }
    let h: u8 = 63 - h_rem.leading_zeros() as u8;
    let same_h: bool = h == hour;
    let m_mask: u64 = if same_h { m_rem } else { schedule.minutes };
    let m: u8 = 63 - m_mask.leading_zeros() as u8;
    let s_mask: u64 = if same_h && m == minute {
        s_rem
    } else {
        schedule.seconds
    };
    let s: u8 = 63 - s_mask.leading_zeros() as u8;
    Some((h, m, s))
}

/// Computes a 16-bit space-position bitmask for an ASCII-only byte slice of length `8..=15` using 8-byte SWAR.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed byte slice of length `8..=15`.
///
/// # Returns
///
/// - `Option<u32>` - Bitmask with bit `i` set iff `bytes[i] == b' '`, or `None` if any byte is `< 0x20` or `>= 0x80`.
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn space_mask_swar_8_15(bytes: &[u8]) -> Option<u32> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let w0: u64 = u64::from_le(unsafe { read_unaligned(ptr.cast::<u64>()) });
    let w1: u64 = u64::from_le(unsafe { read_unaligned(ptr.add(len - 8).cast::<u64>()) });
    let bad0: u64 = (w0 | w0.wrapping_sub(SWAR_SPACE)) & SWAR_HI;
    let bad1: u64 = (w1 | w1.wrapping_sub(SWAR_SPACE)) & SWAR_HI;
    if (bad0 | bad1) != 0 {
        return None;
    }
    let x0: u64 = w0 ^ SWAR_SPACE;
    let sp0: u64 = x0.wrapping_sub(SWAR_LO) & !x0 & SWAR_HI;
    let m0: u32 = (((sp0 >> 7).wrapping_mul(SWAR_PACK_BITS)) >> 56) as u32;
    let x1: u64 = w1 ^ SWAR_SPACE;
    let sp1: u64 = x1.wrapping_sub(SWAR_LO) & !x1 & SWAR_HI;
    let m1: u32 = (((sp1 >> 7).wrapping_mul(SWAR_PACK_BITS)) >> 56) as u32;
    Some(m0 | (m1 << (len - 8)))
}

/// Computes a 32-bit space-position bitmask for an ASCII-only byte slice of length `16..=32` using SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed byte slice of length `16..=32`.
///
/// # Returns
///
/// - `Option<u32>` - Bitmask with bit `i` set iff `bytes[i] == b' '`, or `None` if any byte is `< 0x20` or `>= 0x80`.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(crate) fn space_mask_simd_16_32(bytes: &[u8]) -> Option<u32> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let v0: uint8x16_t = vld1q_u8(ptr);
        let v1: uint8x16_t = vld1q_u8(ptr.add(len - 16));
        let sp: uint8x16_t = vdupq_n_u8(CRON_SPACE_BYTE);
        let shifted0: uint8x16_t = vsubq_u8(v0, sp);
        let shifted1: uint8x16_t = vsubq_u8(v1, sp);
        if vmaxvq_u8(vmaxq_u8(shifted0, shifted1)) >= 0x60 {
            return None;
        }
        let weights: uint8x16_t = vld1q_u8(NEON_BIT_WEIGHTS.as_ptr());
        let m0: uint8x16_t = vandq_u8(vceqzq_u8(shifted0), weights);
        let m1: uint8x16_t = vandq_u8(vceqzq_u8(shifted1), weights);
        let p0: uint8x16_t = vpaddq_u8(m0, m1);
        let p1: uint8x16_t = vpaddq_u8(p0, p0);
        let p2: uint8x16_t = vpaddq_u8(p1, p1);
        let packed: u32 = vgetq_lane_u32(vreinterpretq_u32_u8(p2), 0);
        let lo: u32 = packed & 0xFFFF;
        let hi: u32 = (packed >> 16) >> (32 - len);
        Some(lo | (hi << 16))
    }
}

/// Computes a 32-bit space-position bitmask for an ASCII-only byte slice of length `16..=32` using baseline SSE2.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed byte slice of length `16..=32`.
///
/// # Returns
///
/// - `Option<u32>` - Bitmask with bit `i` set iff `bytes[i] == b' '`, or `None` if any byte is `< 0x20` or `>= 0x80`.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub(crate) fn space_mask_simd_16_32(bytes: &[u8]) -> Option<u32> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let v0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let v1: __m128i = _mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>());
        let min_ascii: __m128i = _mm_set1_epi8(0x1F);
        let ok0: __m128i = _mm_cmpgt_epi8(v0, min_ascii);
        let ok1: __m128i = _mm_cmpgt_epi8(v1, min_ascii);
        if _mm_movemask_epi8(_mm_and_si128(ok0, ok1)) != 0xFFFF {
            return None;
        }
        let sp: __m128i = _mm_set1_epi8(CRON_SPACE_BYTE as i8);
        let lo: u32 = (_mm_movemask_epi8(_mm_cmpeq_epi8(v0, sp)) as u32) & 0xFFFF;
        let hi: u32 = ((_mm_movemask_epi8(_mm_cmpeq_epi8(v1, sp)) as u32) & 0xFFFF) >> (32 - len);
        Some(lo | (hi << 16))
    }
}

/// Computes a 64-bit space-position bitmask for an ASCII-only byte slice of length `33..=64` using NEON.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed byte slice of length `33..=64`.
///
/// # Returns
///
/// - `Option<u64>` - Bitmask with bit `i` set iff `bytes[i] == b' '`, or `None` if any byte is `< 0x20` or `>= 0x80`.
#[cfg(target_arch = "aarch64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn space_mask_simd_33_64(bytes: &[u8]) -> Option<u64> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let v0: uint8x16_t = vld1q_u8(ptr);
        let v1: uint8x16_t = vld1q_u8(ptr.add(16));
        let v2: uint8x16_t = vld1q_u8(ptr.add(len - 32));
        let v3: uint8x16_t = vld1q_u8(ptr.add(len - 16));
        let sp: uint8x16_t = vdupq_n_u8(CRON_SPACE_BYTE);
        let s0: uint8x16_t = vsubq_u8(v0, sp);
        let s1: uint8x16_t = vsubq_u8(v1, sp);
        let s2: uint8x16_t = vsubq_u8(v2, sp);
        let s3: uint8x16_t = vsubq_u8(v3, sp);
        if vmaxvq_u8(vmaxq_u8(vmaxq_u8(s0, s1), vmaxq_u8(s2, s3))) >= 0x60 {
            return None;
        }
        let weights: uint8x16_t = vld1q_u8(NEON_BIT_WEIGHTS.as_ptr());
        let m0: uint8x16_t = vandq_u8(vceqzq_u8(s0), weights);
        let m1: uint8x16_t = vandq_u8(vceqzq_u8(s1), weights);
        let m2: uint8x16_t = vandq_u8(vceqzq_u8(s2), weights);
        let m3: uint8x16_t = vandq_u8(vceqzq_u8(s3), weights);
        let p0: uint8x16_t = vpaddq_u8(m0, m1);
        let p1: uint8x16_t = vpaddq_u8(m2, m3);
        let p2: uint8x16_t = vpaddq_u8(p0, p1);
        let p3: uint8x16_t = vpaddq_u8(p2, p2);
        let packed: u64 = vgetq_lane_u64(vreinterpretq_u64_u8(p3), 0);
        let lo32: u64 = packed & 0xFFFF_FFFF;
        let hi32: u64 = (packed >> 32) >> (64 - len);
        Some(lo32 | (hi32 << 32))
    }
}

/// Computes a 64-bit space-position bitmask for an ASCII-only byte slice of length `33..=64` using baseline SSE2.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed byte slice of length `33..=64`.
///
/// # Returns
///
/// - `Option<u64>` - Bitmask with bit `i` set iff `bytes[i] == b' '`, or `None` if any byte is `< 0x20` or `>= 0x80`.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(debug_assertions), inline(always))]
#[cfg_attr(debug_assertions, inline)]
pub(crate) fn space_mask_simd_33_64(bytes: &[u8]) -> Option<u64> {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    unsafe {
        let v0: __m128i = _mm_loadu_si128(ptr.cast::<__m128i>());
        let v1: __m128i = _mm_loadu_si128(ptr.add(16).cast::<__m128i>());
        let v2: __m128i = _mm_loadu_si128(ptr.add(len - 32).cast::<__m128i>());
        let v3: __m128i = _mm_loadu_si128(ptr.add(len - 16).cast::<__m128i>());
        let min_ascii: __m128i = _mm_set1_epi8(0x1F);
        let ok01: __m128i =
            _mm_and_si128(_mm_cmpgt_epi8(v0, min_ascii), _mm_cmpgt_epi8(v1, min_ascii));
        let ok23: __m128i =
            _mm_and_si128(_mm_cmpgt_epi8(v2, min_ascii), _mm_cmpgt_epi8(v3, min_ascii));
        if _mm_movemask_epi8(_mm_and_si128(ok01, ok23)) != 0xFFFF {
            return None;
        }
        let sp: __m128i = _mm_set1_epi8(CRON_SPACE_BYTE as i8);
        let m0: u64 = ((_mm_movemask_epi8(_mm_cmpeq_epi8(v0, sp)) as u32) & 0xFFFF) as u64;
        let m1: u64 = ((_mm_movemask_epi8(_mm_cmpeq_epi8(v1, sp)) as u32) & 0xFFFF) as u64;
        let m2: u64 = ((_mm_movemask_epi8(_mm_cmpeq_epi8(v2, sp)) as u32) & 0xFFFF) as u64;
        let m3: u64 = ((_mm_movemask_epi8(_mm_cmpeq_epi8(v3, sp)) as u32) & 0xFFFF) as u64;
        let lo32: u64 = m0 | (m1 << 16);
        let hi32: u64 = (m2 | (m3 << 16)) >> (64 - len);
        Some(lo32 | (hi32 << 32))
    }
}
