use super::*;

/// Computes a one-shot RFC 2104 / RFC 4231 HMAC-SHA256 tag.
///
/// # Arguments
///
/// - `&[u8]` - Secret key bytes.
/// - `&[u8]` - Message bytes.
///
/// # Returns
///
/// - `[u8; SHA256_DIGEST_LEN]` - 32-byte HMAC-SHA256 authentication tag.
#[inline]
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
    HmacSha256Key::new(key).sign(message)
}
