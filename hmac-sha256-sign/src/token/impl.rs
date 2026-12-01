use super::*;

/// Token signing and constant-time expiration-checked verification for [`SignedTokenCodec`].
impl SignedTokenCodec {
    /// Constructs a [`SignedTokenCodec`] from a raw secret key.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Signing secret bytes.
    ///
    /// # Returns
    ///
    /// - `Self` - Ready token codec.
    pub fn new(secret: &[u8]) -> Self {
        Self {
            key: HmacSha256Key::new(secret),
        }
    }

    /// Signs `payload` with an expiration Unix timestamp in seconds (`expires_at_secs`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Arbitrary payload bytes.
    /// - `u64` - Expiration Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `String` - URL-safe compact signed token string.
    pub fn sign(&self, payload: &[u8], expires_at_secs: u64) -> String {
        let Self { key } = self;
        let payload_b64: String = base64url_encode(payload);
        let exp_str: String = expires_at_secs.to_string();
        let tag: [u8; SHA256_DIGEST_LEN] =
            key.sign_parts(&[payload_b64.as_bytes(), b".", exp_str.as_bytes()]);
        let sig_b64: String = base64url_encode(&tag);
        format!("{payload_b64}.{exp_str}.{sig_b64}")
    }

    /// Verifies signature and expiration at `now_unix_secs`, returning the decoded payload bytes.
    ///
    /// # Arguments
    ///
    /// - `&str` - Compact signed token.
    /// - `u64` - Current Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<Vec<u8>>` - Verified payload bytes, or `None` if malformed, tampered, or expired.
    pub fn verify(&self, token: &str, now_unix_secs: u64) -> Option<Vec<u8>> {
        let Self { key } = self;
        let (signed_part, sig_b64): (&str, &str) = token.rsplit_once('.')?;
        let (payload_b64, exp_str): (&str, &str) = signed_part.split_once('.')?;
        if exp_str.contains('.') {
            return None;
        }
        let sig_bytes: Vec<u8> = base64url_decode(sig_b64)?;
        if !key.verify(signed_part.as_bytes(), &sig_bytes) {
            return None;
        }
        let exp_secs: u64 = exp_str.parse::<u64>().ok()?;
        if now_unix_secs > exp_secs {
            return None;
        }
        base64url_decode(payload_b64)
    }

    /// Verifies a signed UTF-8 string payload at `now_unix_secs`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Compact signed token.
    /// - `u64` - Current Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Verified UTF-8 string or `None`.
    pub fn verify_utf8(&self, token: &str, now_unix_secs: u64) -> Option<String> {
        let bytes: Vec<u8> = self.verify(token, now_unix_secs)?;
        from_utf8(&bytes).ok().map(str::to_owned)
    }
}
