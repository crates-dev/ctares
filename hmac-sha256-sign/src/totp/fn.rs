use super::*;

/// Computes an RFC 4226 HOTP-SHA256 code using a precomputed [`HmacSha256Key`].
///
/// # Arguments
///
/// - `&HmacSha256Key` - Precomputed HMAC-SHA256 key.
/// - `u64` - 64-bit moving counter value.
/// - `u32` - Modulo divisor (`10^digits`).
///
/// # Returns
///
/// - `u32` - Truncated one-time numeric passcode.
#[inline(always)]
fn hotp_sha256_with_key(key: &HmacSha256Key, counter: u64, modulo: u32) -> u32 {
    let mac: [u8; SHA256_DIGEST_LEN] = key.sign(&counter.to_be_bytes());
    let offset: usize = (mac[SHA256_DIGEST_LEN - 1] & 0x0f) as usize;
    let bin_code: u32 = (u32::from(mac[offset] & 0x7f) << 24)
        | (u32::from(mac[offset + 1]) << 16)
        | (u32::from(mac[offset + 2]) << 8)
        | u32::from(mac[offset + 3]);
    bin_code % modulo
}

/// Computes an RFC 4226 HOTP-SHA256 one-time code for `counter` with `digits` (`6..=9`).
///
/// # Arguments
///
/// - `&[u8]` - Shared secret bytes.
/// - `u64` - 64-bit moving counter value.
/// - `u32` - Number of decimal digits (clamped to `6..=9`).
///
/// # Returns
///
/// - `u32` - Truncated one-time numeric passcode.
pub fn hotp_sha256(secret: &[u8], counter: u64, digits: u32) -> u32 {
    let clamped_digits: u32 = digits.clamp(6, 9);
    let modulo: u32 = TOTP_MODULOS[(clamped_digits - 6) as usize];
    let key: HmacSha256Key = HmacSha256Key::new(secret);
    hotp_sha256_with_key(&key, counter, modulo)
}

/// Computes an RFC 6238 TOTP-SHA256 one-time code at `unix_secs` with `period_secs` and `digits`.
///
/// # Arguments
///
/// - `&[u8]` - Shared secret bytes.
/// - `u64` - Current Unix timestamp in seconds.
/// - `u64` - Time step period in seconds (typically `30`, clamped `>= 1`).
/// - `u32` - Number of decimal digits (`6..=9`).
///
/// # Returns
///
/// - `u32` - Time-based one-time numeric passcode.
pub fn totp_sha256(secret: &[u8], unix_secs: u64, period_secs: u64, digits: u32) -> u32 {
    let step: u64 = unix_secs / period_secs.max(1);
    hotp_sha256(secret, step, digits)
}

/// Verifies an RFC 6238 TOTP-SHA256 code allowing `skew_steps` time-step tolerance on each side.
///
/// # Arguments
///
/// - `&[u8]` - Shared secret bytes.
/// - `u32` - Candidate numeric code supplied by user.
/// - `u64` - Current Unix timestamp in seconds.
/// - `u64` - Time step period in seconds (`>= 1`).
/// - `u32` - Number of decimal digits (`6..=9`).
/// - `u64` - Allowed step drift (`1` accepts previous, current, and next period).
///
/// # Returns
///
/// - `bool` - `true` if `code` matches any step in `[step - skew, step + skew]`.
pub fn verify_totp_sha256(
    secret: &[u8],
    code: u32,
    unix_secs: u64,
    period_secs: u64,
    digits: u32,
    skew_steps: u64,
) -> bool {
    let clamped_digits: u32 = digits.clamp(6, 9);
    let modulo: u32 = TOTP_MODULOS[(clamped_digits - 6) as usize];
    let key: HmacSha256Key = HmacSha256Key::new(secret);
    let center: u64 = unix_secs / period_secs.max(1);
    let capped_skew: u64 = skew_steps.min(MAX_TOTP_SKEW_STEPS);
    let start: u64 = center.saturating_sub(capped_skew);
    let end: u64 = center.saturating_add(capped_skew);
    let mut matched: u32 = 0;
    for step in start..=end {
        let expected: u32 = hotp_sha256_with_key(&key, step, modulo);
        if expected == code {
            matched |= 1;
        }
    }
    black_box(matched) != 0
}
