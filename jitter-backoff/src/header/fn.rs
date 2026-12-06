use super::*;

/// Trims leading and trailing Unicode whitespace with an O(1) fast path for trimmed ASCII inputs.
///
/// # Arguments
///
/// - `&str` - Input string slice.
///
/// # Returns
///
/// - `&[u8]` - Trimmed UTF-8 byte slice.
#[inline(always)]
fn trim_fast(value: &str) -> &[u8] {
    let bytes: &[u8] = value.as_bytes();
    let len: usize = bytes.len();
    if len == 0 {
        return bytes;
    }
    let first: u8 = bytes[0];
    let last: u8 = bytes[len - 1];
    if first > b' ' && first < 0x80 && last > b' ' && last < 0x80 {
        return bytes;
    }
    value.trim().as_bytes()
}

/// Parses an unsigned ASCII decimal integer into `u64` without locale or generic overhead.
///
/// # Arguments
///
/// - `&[u8]` - Non-empty ASCII byte slice starting with an ASCII digit.
///
/// # Returns
///
/// - `Option<u64>` - Parsed value or `None` on non-digit or overflow.
#[inline(always)]
fn parse_u64_ascii(bytes: &[u8]) -> Option<u64> {
    let len: usize = bytes.len();
    if len <= 19 {
        let mut acc: u64 = 0;
        let mut idx: usize = 0;
        while idx < len {
            let d: u8 = bytes[idx].wrapping_sub(b'0');
            if d > 9 {
                return None;
            }
            acc = acc * 10 + u64::from(d);
            idx += 1;
        }
        return Some(acc);
    }
    parse_u64_ascii_slow(bytes)
}

/// Overflow-checked ASCII decimal parser for 20+ digit inputs.
///
/// # Arguments
///
/// - `&[u8]` - ASCII byte slice of length `>= 20`.
///
/// # Returns
///
/// - `Option<u64>` - Parsed `u64` value or `None` on invalid byte or overflow.
#[cold]
#[inline(never)]
fn parse_u64_ascii_slow(bytes: &[u8]) -> Option<u64> {
    let mut acc: u64 = 0;
    for &b in bytes {
        let d: u8 = b.wrapping_sub(b'0');
        if d > 9 {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u64::from(d))?;
    }
    Some(acc)
}

/// Parses a fixed-width small ASCII integer (`1..=4` digits).
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
///
/// # Returns
///
/// - `Option<u64>` - Parsed integer or `None` if invalid.
#[inline(always)]
fn parse_small_u64_ascii(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() || bytes.len() > 4 {
        return None;
    }
    let mut acc: u64 = 0;
    for &b in bytes {
        let d: u8 = b.wrapping_sub(b'0');
        if d > 9 {
            return None;
        }
        acc = acc * 10 + u64::from(d);
    }
    Some(acc)
}

/// Parses an RFC 9110 `Retry-After` header value (`delay-seconds` or IMF-fixdate HTTP-date).
///
/// # Arguments
///
/// - `&str` - Raw `Retry-After` header value.
/// - `u64` - Current Unix timestamp in seconds (used when value is an HTTP-date).
///
/// # Returns
///
/// - `Option<Duration>` - Parsed delay duration, or `None` if syntactically invalid.
#[inline(always)]
pub fn parse_retry_after_at(value: &str, now_unix_secs: u64) -> Option<Duration> {
    let bytes: &[u8] = trim_fast(value);
    if bytes.is_empty() {
        return None;
    }
    if bytes[0].wrapping_sub(b'0') <= 9 {
        let secs: u64 = parse_u64_ascii(bytes)?;
        return Some(Duration::from_secs(secs));
    }
    let target_secs: u64 = parse_imf_fixdate_bytes(bytes)?;
    Some(Duration::from_secs(
        target_secs.saturating_sub(now_unix_secs),
    ))
}

/// Parses an RFC 9110 `Retry-After` header value relative to the current system clock.
///
/// # Arguments
///
/// - `&str` - Raw `Retry-After` header value.
///
/// # Returns
///
/// - `Option<Duration>` - Parsed delay duration, or `None` if invalid.
#[inline(always)]
pub fn parse_retry_after(value: &str) -> Option<Duration> {
    let bytes: &[u8] = trim_fast(value);
    if bytes.is_empty() {
        return None;
    }
    if bytes[0].wrapping_sub(b'0') <= 9 {
        let secs: u64 = parse_u64_ascii(bytes)?;
        return Some(Duration::from_secs(secs));
    }
    let target_secs: u64 = parse_imf_fixdate_bytes(bytes)?;
    let now_secs: u64 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    Some(Duration::from_secs(target_secs.saturating_sub(now_secs)))
}

/// Parses a trimmed IMF-fixdate byte slice using a branchless 29-byte fast path with slow fallback.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed UTF-8 HTTP-date byte slice.
///
/// # Returns
///
/// - `Option<u64>` - Unix epoch seconds or `None` on malformed input.
#[inline(always)]
fn parse_imf_fixdate_bytes(bytes: &[u8]) -> Option<u64> {
    if let Ok(b) = <&[u8; 29]>::try_from(bytes) {
        let sep_err: u8 = (b[3] ^ b',')
            | (b[4] ^ b' ')
            | (b[7] ^ b' ')
            | (b[16] ^ b' ')
            | (b[19] ^ b':')
            | (b[22] ^ b':')
            | (b[25] ^ b' ')
            | ((b[26] & !0x20) ^ b'G')
            | ((b[27] & !0x20) ^ b'M')
            | ((b[28] & !0x20) ^ b'T');
        if sep_err == 0 && b[0] != b',' && b[1] != b',' && b[2] != b',' {
            let key: u32 = u32::from_le_bytes([b[8], b[9], b[10], b[11]]);
            let idx: usize = (b[9].wrapping_add(b[10]) & 31) as usize;
            let meta: u64 = MONTH_TABLE[idx];
            if (meta as u32) != key {
                return None;
            }
            let d0: u8 = b[5].wrapping_sub(b'0');
            let d1: u8 = b[6].wrapping_sub(b'0');
            let y0: u8 = b[12].wrapping_sub(b'0');
            let y1: u8 = b[13].wrapping_sub(b'0');
            let y2: u8 = b[14].wrapping_sub(b'0');
            let y3: u8 = b[15].wrapping_sub(b'0');
            let h0: u8 = b[17].wrapping_sub(b'0');
            let h1: u8 = b[18].wrapping_sub(b'0');
            let m0: u8 = b[20].wrapping_sub(b'0');
            let m1: u8 = b[21].wrapping_sub(b'0');
            let s0: u8 = b[23].wrapping_sub(b'0');
            let s1: u8 = b[24].wrapping_sub(b'0');
            let mut bad: u8 = d0 | d0.wrapping_add(6);
            bad |= d1 | d1.wrapping_add(6);
            bad |= y0 | y0.wrapping_add(6);
            bad |= y1 | y1.wrapping_add(6);
            bad |= y2 | y2.wrapping_add(6);
            bad |= y3 | y3.wrapping_add(6);
            bad |= h0 | h0.wrapping_add(6);
            bad |= h1 | h1.wrapping_add(6);
            bad |= m0 | m0.wrapping_add(6);
            bad |= m1 | m1.wrapping_add(6);
            bad |= s0 | s0.wrapping_add(6);
            bad |= s1 | s1.wrapping_add(6);
            if (bad & 0xF0) != 0 {
                return None;
            }
            let day: u32 = u32::from(d0) * 10 + u32::from(d1);
            let year: u32 =
                u32::from(y0) * 1000 + u32::from(y1) * 100 + u32::from(y2) * 10 + u32::from(y3);
            let hour: u32 = u32::from(h0) * 10 + u32::from(h1);
            let minute: u32 = u32::from(m0) * 10 + u32::from(m1);
            let second: u32 = u32::from(s0) * 10 + u32::from(s1);
            let mut out_of_range: bool = day.wrapping_sub(1) >= 31;
            out_of_range |= year < 1970;
            out_of_range |= hour > 23;
            out_of_range |= minute > 59;
            out_of_range |= second > 60;
            if out_of_range {
                return None;
            }
            let y: u32 = year - ((meta >> 32) as u32 & 1);
            let doy: u32 = ((meta >> 33) as u32) + day - 1;
            let c: u32 = y / 100;
            let days: u64 = u64::from(y * 365 + (y >> 2) - c + (c >> 2) + doy - 719_468);
            return Some(
                days * 86_400 + u64::from(hour) * 3600 + u64::from(minute) * 60 + u64::from(second),
            );
        }
    }
    parse_imf_fixdate_slow(bytes)
}

/// General fallback IMF-fixdate parser handling non-canonical whitespace or single-digit fields.
///
/// # Arguments
///
/// - `&[u8]` - Trimmed UTF-8 HTTP-date byte slice.
///
/// # Returns
///
/// - `Option<u64>` - Unix epoch seconds or `None` on malformed input.
#[cold]
#[inline(never)]
fn parse_imf_fixdate_slow(bytes: &[u8]) -> Option<u64> {
    let input: &str = from_utf8(bytes).ok()?;
    let (_, rest): (&str, &str) = input.split_once(',')?;
    let mut parts: SplitAsciiWhitespace<'_> = rest.split_ascii_whitespace();
    let day: u32 = parse_small_u64_ascii(parts.next()?.as_bytes())? as u32;
    let mon_str: &str = parts.next()?;
    let year: u64 = parse_small_u64_ascii(parts.next()?.as_bytes())?;
    let time_str: &str = parts.next()?;
    let tz: &str = parts.next()?;
    if parts.next().is_some() || !tz.eq_ignore_ascii_case("GMT") {
        return None;
    }
    let month: u32 = match mon_str.as_bytes() {
        b"Jan" => 1,
        b"Feb" => 2,
        b"Mar" => 3,
        b"Apr" => 4,
        b"May" => 5,
        b"Jun" => 6,
        b"Jul" => 7,
        b"Aug" => 8,
        b"Sep" => 9,
        b"Oct" => 10,
        b"Nov" => 11,
        b"Dec" => 12,
        _ => return None,
    };
    let mut tparts: Split<'_, char> = time_str.split(':');
    let hour: u64 = parse_small_u64_ascii(tparts.next()?.as_bytes())?;
    let minute: u64 = parse_small_u64_ascii(tparts.next()?.as_bytes())?;
    let second: u64 = parse_small_u64_ascii(tparts.next()?.as_bytes())?;
    if tparts.next().is_some()
        || !(1..=31).contains(&day)
        || year < 1970
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days: u64 = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// Converts a proleptic Gregorian `(year, month, day)` (`year >= 1970`) to days since `1970-01-01` (Howard Hinnant).
///
/// # Arguments
///
/// - `u64` - Full year (`>= 1970`, e.g. `2026`).
/// - `u32` - Month `1..=12`.
/// - `u32` - Day of month `1..=31`.
///
/// # Returns
///
/// - `u64` - Unsigned days since Unix epoch.
#[inline(always)]
fn days_from_civil(year: u64, month: u32, day: u32) -> u64 {
    let y: u64 = if month <= 2 { year - 1 } else { year };
    let era: u64 = y / 400;
    let yoe: u32 = (y - era * 400) as u32;
    let m_adj: u32 = if month > 2 { month - 3 } else { month + 9 };
    let doy: u32 = (153 * m_adj + 2) / 5 + day - 1;
    let doe: u32 = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + u64::from(doe) - 719_468
}
