use super::*;

/// Applies RFC 4226 dynamic truncation to a 32-byte HMAC-SHA256 digest.
///
/// # Arguments
///
/// - `&[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 tag.
/// - `u32` - Modulo divisor (`10^digits`).
///
/// # Returns
///
/// - `u32` - Truncated one-time numeric passcode.
#[inline(always)]
pub(crate) fn hotp_truncate(mac: &[u8; SHA256_DIGEST_LEN], modulo: u32) -> u32 {
    let offset: usize = (mac[SHA256_DIGEST_LEN - 1] & 0x0f) as usize;
    let bin_code: u32 = (u32::from(mac[offset] & 0x7f) << 24)
        | (u32::from(mac[offset + 1]) << 16)
        | (u32::from(mac[offset + 2]) << 8)
        | u32::from(mac[offset + 3]);
    bin_code % modulo
}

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
pub(crate) fn hotp_sha256_with_key(key: &HmacSha256Key, counter: u64, modulo: u32) -> u32 {
    let mac: [u8; SHA256_DIGEST_LEN] = key.sign(&counter.to_be_bytes());
    hotp_truncate(&mac, modulo)
}
