use super::*;

/// Stateless `Retry-After` parsing methods for [`RetryAfterHeader`].
impl RetryAfterHeader {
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
}
