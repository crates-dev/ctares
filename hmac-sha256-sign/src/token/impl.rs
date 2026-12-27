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

    /// Formats a `u64` into an ASCII decimal slice inside `buf` without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned integer to format.
    /// - `&mut [u8; 20]` - Scratch buffer receiving right-aligned decimal digits.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Slice of `buf` containing the formatted ASCII decimal digits.
    #[inline(always)]
    fn format_u64_stack(mut value: u64, buf: &mut [u8; 20]) -> &[u8] {
        let mut pos: usize = 20;
        while value >= 100 {
            let pair_idx: usize = ((value % 100) as usize) * 2;
            value /= 100;
            pos -= 2;
            buf[pos] = DIGIT_PAIRS[pair_idx];
            buf[pos + 1] = DIGIT_PAIRS[pair_idx + 1];
        }
        if value >= 10 {
            let pair_idx: usize = (value as usize) * 2;
            pos -= 2;
            buf[pos] = DIGIT_PAIRS[pair_idx];
            buf[pos + 1] = DIGIT_PAIRS[pair_idx + 1];
        } else {
            pos -= 1;
            buf[pos] = ASCII_ZERO_BYTE + (value as u8);
        }
        &buf[pos..]
    }

    /// Parses an ASCII decimal `u64` directly from raw bytes without generic parser overhead.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate ASCII digit slice.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Parsed value or `None` on empty, non-digit, or overflowing input.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_u64_bytes(bytes: &[u8]) -> Option<u64> {
        let len: usize = bytes.len();
        if len == 0 {
            return None;
        }
        if len == 10 {
            let ptr: *const u8 = bytes.as_ptr();
            let w: u64 = u64::from_le(unsafe { read_unaligned(ptr.cast::<u64>()) });
            let d8: u8 = unsafe { *ptr.add(8) }.wrapping_sub(ASCII_ZERO_BYTE);
            let d9: u8 = unsafe { *ptr.add(9) }.wrapping_sub(ASCII_ZERO_BYTE);
            let bad8: u64 = (w.wrapping_sub(0x3030_3030_3030_3030)
                | w.wrapping_add(0x4646_4646_4646_4646))
                & 0x8080_8080_8080_8080;
            let tail_bad: u64 = u64::from(d8 > 9) + u64::from(d9 > 9);
            if (bad8 + tail_bad) != 0 {
                return None;
            }
            let mut v: u64 = w.wrapping_sub(0x3030_3030_3030_3030);
            v = (v & 0x00FF_00FF_00FF_00FF)
                .wrapping_mul(10)
                .wrapping_add((v >> 8) & 0x00FF_00FF_00FF_00FF);
            v = (v & 0x0000_FFFF_0000_FFFF)
                .wrapping_mul(100)
                .wrapping_add((v >> 16) & 0x0000_FFFF_0000_FFFF);
            v = (v & 0x0000_0000_FFFF_FFFF)
                .wrapping_mul(10_000)
                .wrapping_add(v >> 32);
            return Some(v * 100 + u64::from(d8) * 10 + u64::from(d9));
        }
        if len <= 19 {
            let mut val: u64 = 0;
            for &b in bytes {
                let d: u8 = b.wrapping_sub(ASCII_ZERO_BYTE);
                if d > 9 {
                    return None;
                }
                val = val * 10 + u64::from(d);
            }
            return Some(val);
        }
        let mut val: u64 = 0;
        for &b in bytes {
            let d: u8 = b.wrapping_sub(ASCII_ZERO_BYTE);
            if d > 9 {
                return None;
            }
            val = val.checked_mul(10)?.checked_add(u64::from(d))?;
        }
        Some(val)
    }

    /// Writes `<base64url(payload)>.<exp>.<base64url(hmac)>` into an empty pre-reserved byte buffer.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Arbitrary payload bytes.
    /// - `&[u8]` - Formatted ASCII decimal expiration timestamp bytes.
    /// - `&mut Vec<u8>` - Empty destination buffer with sufficient capacity.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn write_signed_token(&self, payload: &[u8], exp_bytes: &[u8], out: &mut Vec<u8>) {
        let Self { key } = self;
        let payload_len: usize = base64url_encoded_len(payload.len());
        let exp_len: usize = exp_bytes.len();
        let base_ptr: *mut u8 = out.as_mut_ptr();
        unsafe {
            let _: usize = base64url_encode_raw(payload, base_ptr);
            *base_ptr.add(payload_len) = TOKEN_DOT_BYTE;
            copy_nonoverlapping(exp_bytes.as_ptr(), base_ptr.add(payload_len + 1), exp_len);
            let signed_len: usize = payload_len + 1 + exp_len;
            let signed_slice: &[u8] = slice::from_raw_parts(base_ptr.cast_const(), signed_len);
            *base_ptr.add(signed_len) = TOKEN_DOT_BYTE;
            key.sign_base64url_raw_64(signed_slice, base_ptr.add(signed_len + 1));
            out.set_len(signed_len + 1 + 43);
        }
    }

    /// Signs `payload` with an expiration Unix timestamp directly into a reusable `String` buffer.
    ///
    /// Clears `out` and reuses its heap capacity for zero-allocation token generation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Arbitrary payload bytes.
    /// - `u64` - Expiration Unix timestamp in seconds.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn sign_into(&self, payload: &[u8], expires_at_secs: u64, out_str: &mut String) {
        out_str.clear();
        let mut exp_buf: [u8; 20] = [0u8; 20];
        let exp_bytes: &[u8] = Self::format_u64_stack(expires_at_secs, &mut exp_buf);
        let payload_b64_len: usize = base64url_encoded_len(payload.len());
        let total_len: usize = payload_b64_len + 1 + exp_bytes.len() + 1 + 43;
        let need_cap: usize = total_len + 21;
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < need_cap {
            out.reserve_exact(need_cap);
        }
        self.write_signed_token(payload, exp_bytes, out);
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
    #[inline]
    pub fn sign(&self, payload: &[u8], expires_at_secs: u64) -> String {
        let mut exp_buf: [u8; 20] = [0u8; 20];
        let exp_bytes: &[u8] = Self::format_u64_stack(expires_at_secs, &mut exp_buf);
        let payload_b64_len: usize = base64url_encoded_len(payload.len());
        let total_len: usize = payload_b64_len + 1 + exp_bytes.len() + 1 + 43;
        let mut out: Vec<u8> = Vec::with_capacity(total_len + 21);
        self.write_signed_token(payload, exp_bytes, &mut out);
        // SAFETY: Base64url alphabet, ASCII decimal digits, and `.` are all valid UTF-8.
        unsafe { String::from_utf8_unchecked(out) }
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
        Self::verify_any(slice::from_ref(key), token, now_unix_secs)
    }

    /// Verifies `token` against any key in `keys` (supporting zero-downtime key rotation) at `now_unix_secs`.
    ///
    /// # Arguments
    ///
    /// - `&[HmacSha256Key]` - Candidate signing keys tried in order.
    /// - `&str` - Compact signed token.
    /// - `u64` - Current Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<Vec<u8>>` - Verified payload bytes if any key authenticates the unexpired token.
    pub fn verify_any(keys: &[HmacSha256Key], token: &str, now_unix_secs: u64) -> Option<Vec<u8>> {
        let bytes: &[u8] = token.as_bytes();
        let len: usize = bytes.len();
        let dot2: usize =
            if len >= 45 && unsafe { *bytes.get_unchecked(len - 44) } == TOKEN_DOT_BYTE {
                len - 44
            } else {
                let mut p: usize = len;
                loop {
                    if p == 0 {
                        return None;
                    }
                    p -= 1;
                    if unsafe { *bytes.get_unchecked(p) } == TOKEN_DOT_BYTE {
                        break p;
                    }
                }
            };
        let signed_bytes: &[u8] = unsafe { bytes.get_unchecked(..dot2) };
        let sig_b64: &[u8] = unsafe { bytes.get_unchecked(dot2 + 1..) };
        let sig_bytes: [u8; SHA256_DIGEST_LEN] = base64url_decode_32(sig_b64)?;
        let dot1: usize =
            if dot2 >= 11 && unsafe { *signed_bytes.get_unchecked(dot2 - 11) } == TOKEN_DOT_BYTE {
                dot2 - 11
            } else {
                let mut p: usize = dot2;
                loop {
                    if p == 0 {
                        return None;
                    }
                    p -= 1;
                    if unsafe { *signed_bytes.get_unchecked(p) } == TOKEN_DOT_BYTE {
                        break p;
                    }
                }
            };
        let exp_bytes: &[u8] = unsafe { signed_bytes.get_unchecked(dot1 + 1..) };
        let authenticated: bool = HmacSha256Key::verify_any_keys(keys, signed_bytes, &sig_bytes);
        if !authenticated {
            return None;
        }
        let exp_secs: u64 = Self::parse_u64_bytes(exp_bytes)?;
        if now_unix_secs > exp_secs {
            return None;
        }
        Base64Url::decode_bytes(unsafe { signed_bytes.get_unchecked(..dot1) })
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
        String::from_utf8(bytes).ok()
    }
}
