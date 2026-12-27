use super::*;

/// RFC 4226 HOTP and RFC 6238 TOTP methods for [`TotpSha256`].
impl TotpSha256 {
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
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            unsafe { hmac_hotp_single_aarch64(secret, counter, modulo) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                return unsafe { hmac_hotp_single_aarch64(secret, counter, modulo) };
            }
            let mac: [u8; SHA256_DIGEST_LEN] =
                HmacSha256Key::hmac_sha256(secret, &counter.to_be_bytes());
            hotp_truncate(&mac, modulo)
        }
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
        Self::hotp_sha256(secret, step, digits)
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
        let center: u64 = unix_secs / period_secs.max(1);
        let capped_skew: u64 = skew_steps.min(MAX_TOTP_SKEW_STEPS);
        let start: u64 = center.saturating_sub(capped_skew);
        let end: u64 = center.saturating_add(capped_skew);
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            unsafe { hmac_verify_totp_aarch64(secret, code, start, end, modulo) }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(not(debug_assertions))]
            if has_aarch64_sha2() {
                return unsafe { hmac_verify_totp_aarch64(secret, code, start, end, modulo) };
            }
            let key: HmacSha256Key = HmacSha256Key::new(secret);
            let mut matched: u32 = 0;
            let mut step: u64 = start;
            while end - step >= 3 {
                let b0: [u8; 8] = step.to_be_bytes();
                let b1: [u8; 8] = (step + 1).to_be_bytes();
                let b2: [u8; 8] = (step + 2).to_be_bytes();
                let b3: [u8; 8] = (step + 3).to_be_bytes();
                let tags: [[u8; SHA256_DIGEST_LEN]; 4] = key.sign_batch_4([&b0, &b1, &b2, &b3]);
                for tag in &tags {
                    if hotp_truncate(tag, modulo) == code {
                        matched |= 1;
                    }
                }
                if step + 3 == end {
                    return black_box(matched) != 0;
                }
                step += 4;
            }
            if end - step >= 1 {
                let b0: [u8; 8] = step.to_be_bytes();
                let b1: [u8; 8] = (step + 1).to_be_bytes();
                let tags: [[u8; SHA256_DIGEST_LEN]; 2] = key.sign_batch_2([&b0, &b1]);
                for tag in &tags {
                    if hotp_truncate(tag, modulo) == code {
                        matched |= 1;
                    }
                }
                if step + 1 == end {
                    return black_box(matched) != 0;
                }
                step += 2;
            }
            if hotp_sha256_with_key(&key, step, modulo) == code {
                matched |= 1;
            }
            black_box(matched) != 0
        }
    }
}
