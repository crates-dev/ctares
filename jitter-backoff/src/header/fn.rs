use super::*;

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
pub fn parse_retry_after_at(value: &str, now_unix_secs: u64) -> Option<Duration> {
    let trimmed: &str = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.bytes().all(|b: u8| b.is_ascii_digit()) {
        let secs: u64 = trimmed.parse::<u64>().ok()?;
        return Some(Duration::from_secs(secs));
    }
    let target_secs: u64 = parse_imf_fixdate(trimmed)?;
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
pub fn parse_retry_after(value: &str) -> Option<Duration> {
    let now_secs: u64 = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs(),
        Err(_) => 0,
    };
    parse_retry_after_at(value, now_secs)
}

/// Parses an IMF-fixdate (`Sun, 06 Nov 1994 08:49:37 GMT`) into Unix epoch seconds.
///
/// # Arguments
///
/// - `&str` - Trimmed HTTP-date string.
///
/// # Returns
///
/// - `Option<u64>` - Unix epoch seconds or `None` on malformed input.
fn parse_imf_fixdate(input: &str) -> Option<u64> {
    let (_, rest): (&str, &str) = input.split_once(',')?;
    let mut parts: SplitAsciiWhitespace<'_> = rest.split_ascii_whitespace();
    let day: u32 = parts.next()?.parse::<u32>().ok()?;
    let mon_str: &str = parts.next()?;
    let year: i64 = parts.next()?.parse::<i64>().ok()?;
    let time_str: &str = parts.next()?;
    let tz: &str = parts.next()?;
    if parts.next().is_some() || !tz.eq_ignore_ascii_case("GMT") {
        return None;
    }
    let month: u32 = match mon_str {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let mut tparts: Split<'_, char> = time_str.split(':');
    let hour: u64 = tparts.next()?.parse::<u64>().ok()?;
    let minute: u64 = tparts.next()?.parse::<u64>().ok()?;
    let second: u64 = tparts.next()?.parse::<u64>().ok()?;
    if tparts.next().is_some()
        || !(1..=31).contains(&day)
        || year < 1970
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days: i64 = days_from_civil(year, month, day);
    if days < 0 {
        return None;
    }
    Some((days as u64) * 86_400 + hour * 3600 + minute * 60 + second)
}

/// Converts a proleptic Gregorian `(year, month, day)` to days since `1970-01-01` (Howard Hinnant).
///
/// # Arguments
///
/// - `i64` - Full year (e.g. `2026`).
/// - `u32` - Month `1..=12`.
/// - `u32` - Day of month `1..=31`.
///
/// # Returns
///
/// - `i64` - Signed days since Unix epoch.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y: i64 = if month <= 2 { year - 1 } else { year };
    let era: i64 = if y >= 0 { y } else { y - 399 } / 400;
    let yoe: u64 = (y - era * 400) as u64;
    let m_adj: u64 = u64::from(if month > 2 { month - 3 } else { month + 9 });
    let doy: u64 = (153 * m_adj + 2) / 5 + u64::from(day) - 1;
    let doe: u64 = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}
