use super::*;

/// Inherent implementation of [`WebhookHmacCache`].
impl WebhookHmacCache {
    /// Creates an empty thread-local HMAC and timestamp cache.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty cache instance.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            secret_inline: [0u8; INLINE_SECRET_CAP],
            secret_len: 0,
            secret_heap: Vec::new(),
            inner_state: SHA256_IV,
            outer_state: SHA256_IV,
            has_key: false,
            last_ts: 0,
            has_ts: false,
            ts_buf: [0u8; TIMESTAMP_PREFIX_BUF_LEN],
            ts_start: TIMESTAMP_PREFIX_BUF_LEN,
        }
    }

    /// Recomputes and stores HMAC-SHA256 midstates on the cold cache-miss path.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Webhook signing secret bytes.
    #[cold]
    #[inline(never)]
    fn set_states_slow(&mut self, secret_bytes: &[u8]) {
        let Self {
            secret_inline,
            secret_len,
            secret_heap,
            inner_state,
            outer_state,
            has_key,
            ..
        } = self;
        let (inner, outer): ([u32; 8], [u32; 8]) = hmac_sha256_key_states(secret_bytes);
        let len: usize = secret_bytes.len();
        if len <= INLINE_SECRET_CAP {
            secret_inline[..len].copy_from_slice(secret_bytes);
            secret_heap.clear();
        } else {
            secret_heap.clear();
            secret_heap.extend_from_slice(secret_bytes);
        }
        *secret_len = len;
        *inner_state = inner;
        *outer_state = outer;
        *has_key = true;
    }

    /// Reformats and caches the `"{timestamp}."` prefix on the cold timestamp-miss path.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed Unix timestamp in seconds.
    #[cold]
    #[inline(never)]
    fn set_ts_prefix_slow(&mut self, timestamp: i64) {
        let Self {
            last_ts,
            has_ts,
            ts_buf,
            ts_start,
            ..
        } = self;
        let start: usize = WebhookEvent::format_timestamp_prefix(timestamp, ts_buf);
        *last_ts = timestamp;
        *ts_start = start;
        *has_ts = true;
    }

    /// Ensures cached HMAC midstates match `secret_bytes` and returns `(inner_state, outer_state)`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Webhook signing secret bytes.
    ///
    /// # Returns
    ///
    /// - `(&[u32; 8], &[u32; 8])` - Cached `(inner_state, outer_state)`.
    #[inline(always)]
    pub(crate) fn get_key_states(&mut self, secret_bytes: &[u8]) -> (&[u32; 8], &[u32; 8]) {
        let len: usize = secret_bytes.len();
        let key_hit: bool = if self.has_key && self.secret_len == len {
            if len <= INLINE_SECRET_CAP {
                bytes_eq_inline(&self.secret_inline[..len], secret_bytes)
            } else {
                self.secret_heap.as_slice() == secret_bytes
            }
        } else {
            false
        };
        if !key_hit {
            self.set_states_slow(secret_bytes);
        }
        (&self.inner_state, &self.outer_state)
    }

    /// Ensures cached midstates and timestamp prefix match `(secret_bytes, timestamp)` and returns references.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Webhook signing secret bytes.
    /// - `i64` - Signed Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `(&[u32; 8], &[u32; 8], &[u8])` - Cached `(inner_state, outer_state, ts_prefix)`.
    #[inline(always)]
    pub(crate) fn get_or_prepare(
        &mut self,
        secret_bytes: &[u8],
        timestamp: i64,
    ) -> (&[u32; 8], &[u32; 8], &[u8]) {
        let _: (&[u32; 8], &[u32; 8]) = self.get_key_states(secret_bytes);
        if !self.has_ts || self.last_ts != timestamp {
            self.set_ts_prefix_slow(timestamp);
        }
        (
            &self.inner_state,
            &self.outer_state,
            &self.ts_buf[self.ts_start..],
        )
    }
}

/// Inherent implementation of [`WebhookError`].
impl WebhookError {
    /// Return the reason as a stable diagnostic string.
    ///
    /// # Returns
    ///
    /// - `&'static str` - the message a log line should carry.
    #[inline(always)]
    pub const fn message(&self) -> &'static str {
        match self {
            WebhookError::MissingSignature => MESSAGE_NO_SIGNATURE,
            WebhookError::TimestampOutOfTolerance => MESSAGE_TIMESTAMP_OUT_OF_TOLERANCE,
            WebhookError::EmptySecret => MESSAGE_EMPTY_SECRET,
            WebhookError::SignatureMismatch => MESSAGE_SIGNATURE_MISMATCH,
        }
    }
}

/// Formatting / debug-printing for [`WebhookError`].
impl Display for WebhookError {
    /// Render the diagnostic.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - the formatter to write the value into.
    ///
    /// # Returns
    ///
    /// A `Formatter` carrying the diagnostic message.
    #[inline(always)]
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

/// Inherent implementation of [`WebhookEvent`].
impl WebhookEvent {
    /// Build a verification target from the three webhook inputs.
    ///
    /// The signature is the bare hex digest, not the whole
    /// `Stripe-Signature` header; `parse_signature_header` extracts it.
    ///
    /// # Arguments
    ///
    /// - `String` - the exact request body Stripe signed.
    /// - `i64` - the timestamp Stripe signed, in seconds.
    /// - `String` - the hex digest Stripe sent.
    ///
    /// # Returns
    ///
    /// - `Self` - the assembled verification target.
    #[inline(always)]
    pub fn new(payload: String, timestamp: i64, signature: String) -> Self {
        Self {
            payload,
            timestamp,
            signature,
        }
    }

    /// Formats `"{timestamp}."` into a stack buffer without heap allocation and returns start index.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed timestamp in seconds.
    /// - `&mut [u8; TIMESTAMP_PREFIX_BUF_LEN]` - Stack destination buffer.
    ///
    /// # Returns
    ///
    /// - `usize` - Starting index of the formatted slice inside `buf`.
    #[inline(always)]
    fn format_timestamp_prefix(timestamp: i64, buf: &mut [u8; TIMESTAMP_PREFIX_BUF_LEN]) -> usize {
        let mut pos: usize = TIMESTAMP_PREFIX_BUF_LEN - 1;
        buf[pos] = SIGNED_PAYLOAD_DOT;
        let negative: bool = timestamp < 0;
        let mut abs: u64 = timestamp.unsigned_abs();
        while abs >= 100 {
            let rem: usize = (abs % 100) as usize * 2;
            abs /= 100;
            pos -= 2;
            buf[pos] = DIGIT_PAIRS[rem];
            buf[pos + 1] = DIGIT_PAIRS[rem + 1];
        }
        if abs >= 10 {
            let rem: usize = (abs as usize) * 2;
            pos -= 2;
            buf[pos] = DIGIT_PAIRS[rem];
            buf[pos + 1] = DIGIT_PAIRS[rem + 1];
        } else {
            pos -= 1;
            buf[pos] = ASCII_ZERO + abs as u8;
        }
        if negative {
            pos -= 1;
            buf[pos] = ASCII_MINUS;
        }
        pos
    }

    /// Sign the payload the way Stripe does.
    ///
    /// Stripe signs the timestamp and the payload joined by a dot,
    /// then HMAC-SHA256 hex-encodes the digest, so this builds that
    /// exact signed text before hashing.
    ///
    /// # Arguments
    ///
    /// - `&str` - the endpoint's webhook signing secret.
    ///
    /// # Returns
    ///
    /// - `Result<String, WebhookError>` - the hex digest Stripe would
    ///   have sent, or an error when the secret is empty.
    #[inline]
    pub fn compute_signature(&self, secret: &str) -> Result<String, WebhookError> {
        if secret.is_empty() {
            return Err(WebhookError::EmptySecret);
        }
        let timestamp: i64 = self.get_timestamp();
        let payload: &str = self.get_payload();
        let sig: String = WEBHOOK_HMAC_CACHE.with(|cell: &UnsafeCell<WebhookHmacCache>| {
            // SAFETY: `WEBHOOK_HMAC_CACHE` is thread-local and never re-entrantly borrowed.
            let cache: &mut WebhookHmacCache = unsafe { &mut *cell.get() };
            let (inner, outer, ts_prefix): (&[u32; 8], &[u32; 8], &[u8]) =
                cache.get_or_prepare(secret.as_bytes(), timestamp);
            hmac_sha256_two_parts_hex_string(inner, outer, ts_prefix, payload.as_bytes())
        });
        Ok(sig)
    }

    /// Evaluates whether `timestamp` lies within `tolerance` seconds of `now`.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed timestamp in seconds.
    /// - `i64` - Current Unix timestamp in seconds.
    /// - `i64` - Accepted drift in seconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when within tolerance.
    #[inline(always)]
    fn is_timestamp_within_tolerance(timestamp: i64, now: i64, tolerance: i64) -> bool {
        tolerance >= 0 && now.abs_diff(timestamp) <= (tolerance as u64)
    }

    /// Return whether the timestamp sits within `tolerance` of `now`.
    ///
    /// Stripe recommends rejecting anything outside a five-minute
    /// window so a captured request cannot be replayed later.
    ///
    /// # Arguments
    ///
    /// - `i64` - the current time in seconds since the epoch.
    /// - `i64` - the accepted drift, in seconds.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the timestamp is inside the window.
    #[inline(always)]
    pub fn is_timestamp_fresh(&self, now: i64, tolerance: i64) -> bool {
        Self::is_timestamp_within_tolerance(self.get_timestamp(), now, tolerance)
    }

    /// Verifies a signature against `(timestamp, payload, secret)` with zero heap allocations.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed timestamp in seconds.
    /// - `&str` - Exact request payload.
    /// - `&str` - Caller-supplied hex digest.
    /// - `&str` - Webhook signing secret.
    ///
    /// # Returns
    ///
    /// - `Result<(), WebhookError>` - `Ok(())` when the digest matches.
    #[inline]
    fn verify_signature_parts(
        timestamp: i64,
        payload: &str,
        signature: &str,
        secret: &str,
    ) -> Result<(), WebhookError> {
        if secret.is_empty() {
            return Err(WebhookError::EmptySecret);
        }
        let sig_bytes: &[u8; DIGEST_HEX_CHARS] = match signature.as_bytes().try_into() {
            Ok(bytes) => bytes,
            Err(_) => return Err(WebhookError::SignatureMismatch),
        };
        let matched: bool = WEBHOOK_HMAC_CACHE.with(|cell: &UnsafeCell<WebhookHmacCache>| {
            // SAFETY: `WEBHOOK_HMAC_CACHE` is thread-local and never re-entrantly borrowed.
            let cache: &mut WebhookHmacCache = unsafe { &mut *cell.get() };
            let (inner, outer, ts_prefix): (&[u32; 8], &[u32; 8], &[u8]) =
                cache.get_or_prepare(secret.as_bytes(), timestamp);
            hmac_sha256_two_parts_verify(inner, outer, ts_prefix, payload.as_bytes(), sig_bytes)
        });
        if matched {
            return Ok(());
        }
        Err(WebhookError::SignatureMismatch)
    }

    /// Verify the digest against the secret.
    ///
    /// # Arguments
    ///
    /// - `&str` - the endpoint's webhook signing secret.
    ///
    /// # Returns
    ///
    /// - `Result<(), WebhookError>` - `Ok(())` when the digest matches.
    #[inline]
    pub fn verify_signature(&self, secret: &str) -> Result<(), WebhookError> {
        Self::verify_signature_parts(
            self.get_timestamp(),
            self.get_payload(),
            self.get_signature(),
            secret,
        )
    }

    /// Verify freshness and then the digest.
    ///
    /// # Arguments
    ///
    /// - `&str` - the endpoint's webhook signing secret.
    /// - `i64` - the current time in seconds since the epoch.
    /// - `i64` - the accepted drift, in seconds.
    ///
    /// # Returns
    ///
    /// - `Result<(), WebhookError>` - `Ok(())` when the event is genuine.
    #[inline]
    pub fn verify(&self, secret: &str, now: i64, tolerance: i64) -> Result<(), WebhookError> {
        if !self.is_timestamp_fresh(now, tolerance) {
            return Err(WebhookError::TimestampOutOfTolerance);
        }
        self.verify_signature(secret)
    }

    /// Parses 10 contiguous ASCII decimal digits at `ptr` into an `i64`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 10 readable bytes.
    ///
    /// # Returns
    ///
    /// - `Option<i64>` - Parsed 10-digit timestamp, or `None` if any byte is not `'0'..='9'`.
    #[inline(always)]
    unsafe fn parse_10_digits_fast(ptr: *const u8) -> Option<i64> {
        let chunk8: u64 = unsafe { parse_8_digits_swar(ptr) }?;
        let d8: u8 = unsafe { *ptr.add(8) }.wrapping_sub(ASCII_ZERO);
        let d9: u8 = unsafe { *ptr.add(9) }.wrapping_sub(ASCII_ZERO);
        if d8 <= 9 && d9 <= 9 {
            return Some((chunk8 * 100 + u64::from(d8) * 10 + u64::from(d9)) as i64);
        }
        None
    }

    /// Parses `(timestamp, v1_signature_slice)` from a `Stripe-Signature` header with zero allocations.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw `Stripe-Signature` header value.
    ///
    /// # Returns
    ///
    /// - `Result<(i64, &'a str), WebhookError>` - Parsed timestamp and borrowed signature slice.
    #[inline(always)]
    fn parse_signature_header_ref<'a>(header: &'a str) -> Result<(i64, &'a str), WebhookError> {
        let bytes: &[u8] = header.as_bytes();
        let len: usize = bytes.len();
        if (len == 80 || (len > 80 && suffix_has_no_t_or_v1(bytes)))
            && unsafe {
                let p: *const u8 = bytes.as_ptr();
                (read_unaligned(p.cast::<u16>()) == u16::from_ne_bytes(*b"t="))
                    & (read_unaligned(p.add(12).cast::<u32>()) == u32::from_ne_bytes(*b",v1="))
            }
            && unsafe { has_no_comma_64(bytes.as_ptr().add(16)) }
        {
            // SAFETY: `len >= 80` guarantees 8 readable bytes at `bytes.as_ptr().add(2)`.
            if let Some(chunk8) = unsafe { parse_8_digits_swar(bytes.as_ptr().add(2)) } {
                let d8: u8 = bytes[10].wrapping_sub(ASCII_ZERO);
                let d9: u8 = bytes[11].wrapping_sub(ASCII_ZERO);
                if d8 <= 9 && d9 <= 9 {
                    let ts: u64 = chunk8 * 100 + u64::from(d8) * 10 + u64::from(d9);
                    return Ok((ts as i64, &header[16..80]));
                }
            }
            return Err(WebhookError::MissingSignature);
        }
        if len == 80
            && unsafe {
                let p: *const u8 = bytes.as_ptr();
                (read_unaligned(p.cast::<u16>())
                    == u16::from_ne_bytes([SCHEME_KEY_V_BYTE, SCHEME_KEY_ONE_BYTE]))
                    & (*p.add(2) == KEY_VALUE_SEPARATOR_BYTE)
                    & (*p.add(67) == TIMESTAMP_SEPARATOR_BYTE)
                    & (read_unaligned(p.add(68).cast::<u16>())
                        == u16::from_ne_bytes([TIMESTAMP_KEY_BYTE, KEY_VALUE_SEPARATOR_BYTE]))
            }
            && unsafe { has_no_comma_64(bytes.as_ptr().add(3)) }
        {
            if let Some(ts) = unsafe { Self::parse_10_digits_fast(bytes.as_ptr().add(70)) } {
                return Ok((ts, &header[3..67]));
            }
            return Err(WebhookError::MissingSignature);
        }
        if len == 148
            && unsafe {
                let p: *const u8 = bytes.as_ptr();
                (read_unaligned(p.cast::<u16>())
                    == u16::from_ne_bytes([TIMESTAMP_KEY_BYTE, KEY_VALUE_SEPARATOR_BYTE]))
                    & (read_unaligned(p.add(12).cast::<u32>())
                        == u32::from_ne_bytes([
                            TIMESTAMP_SEPARATOR_BYTE,
                            SCHEME_KEY_V_BYTE,
                            ASCII_ZERO,
                            KEY_VALUE_SEPARATOR_BYTE,
                        ]))
                    & (read_unaligned(p.add(80).cast::<u32>())
                        == u32::from_ne_bytes([
                            TIMESTAMP_SEPARATOR_BYTE,
                            SCHEME_KEY_V_BYTE,
                            SCHEME_KEY_ONE_BYTE,
                            KEY_VALUE_SEPARATOR_BYTE,
                        ]))
            }
            && unsafe {
                has_no_comma_64(bytes.as_ptr().add(16)) && has_no_comma_64(bytes.as_ptr().add(84))
            }
        {
            if let Some(ts) = unsafe { Self::parse_10_digits_fast(bytes.as_ptr().add(2)) } {
                return Ok((ts, &header[84..148]));
            }
            return Err(WebhookError::MissingSignature);
        }
        let mut timestamp: Option<i64> = None;
        let mut signature: Option<&'a str> = None;
        let mut idx: usize = 0;
        while idx < len {
            let b0: u8 = bytes[idx];
            if b0 == TIMESTAMP_KEY_BYTE
                && idx + 1 < len
                && bytes[idx + 1] == KEY_VALUE_SEPARATOR_BYTE
            {
                let val_start: usize = idx + 2;
                let mut cur: usize = val_start;
                let mut acc: u64 = 0;
                let mut fast_ok: bool = true;
                if cur + 8 <= len {
                    // SAFETY: `cur + 8 <= len` guarantees 8 readable bytes at `bytes.as_ptr().add(cur)`.
                    if let Some(chunk8) = unsafe { parse_8_digits_swar(bytes.as_ptr().add(cur)) } {
                        acc = chunk8;
                        cur += 8;
                    }
                }
                while cur < len {
                    let b: u8 = bytes[cur];
                    if b == TIMESTAMP_SEPARATOR_BYTE {
                        break;
                    }
                    let d: u8 = b.wrapping_sub(ASCII_ZERO);
                    if d > 9 {
                        fast_ok = false;
                        cur = find_comma(bytes, cur + 1);
                        break;
                    }
                    acc = acc.wrapping_mul(10).wrapping_add(u64::from(d));
                    cur += 1;
                }
                let digits_len: usize = cur - val_start;
                if fast_ok && digits_len > 0 && digits_len <= 18 {
                    timestamp = Some(acc as i64);
                } else {
                    timestamp = parse_i64_ascii(&bytes[val_start..cur]);
                }
                idx = cur + 1;
            } else if b0 == SCHEME_KEY_V_BYTE
                && idx + 2 < len
                && bytes[idx + 1] == SCHEME_KEY_ONE_BYTE
                && bytes[idx + 2] == KEY_VALUE_SEPARATOR_BYTE
            {
                let val_start: usize = idx + 3;
                let end: usize = find_comma(bytes, val_start);
                signature = Some(&header[val_start..end]);
                idx = end + 1;
            } else {
                let end: usize = find_comma(bytes, idx);
                idx = end + 1;
            }
        }
        let resolved_timestamp: i64 = match timestamp {
            Some(value) => value,
            None => return Err(WebhookError::MissingSignature),
        };
        let resolved_signature: &'a str = match signature {
            Some(value) => value,
            None => return Err(WebhookError::MissingSignature),
        };
        Ok((resolved_timestamp, resolved_signature))
    }

    /// Split a `Stripe-Signature` header into its timestamp and digest.
    ///
    /// Stripe sends comma-separated entries such as
    /// `t=1614556800,v1=deadbeef,v0=ignored`. The `v0` entry is the
    /// legacy scheme and `v1` is the current one, so only `v1` is
    /// accepted; a header carrying no `v1` entry is rejected rather
    /// than downgraded.
    ///
    /// # Arguments
    ///
    /// - `&str` - the raw `Stripe-Signature` header value.
    /// - `&str` - the exact request body Stripe signed.
    ///
    /// # Returns
    ///
    /// - `Result<WebhookEvent, WebhookError>` - the verification
    ///   target, or `MissingSignature` when no timestamp or `v1` digest
    ///   was present.
    #[inline]
    pub fn parse_signature_header(
        header: &str,
        payload: &str,
    ) -> Result<WebhookEvent, WebhookError> {
        let (resolved_timestamp, resolved_signature): (i64, &str) =
            Self::parse_signature_header_ref(header)?;
        Ok(WebhookEvent::new(
            String::from(payload),
            resolved_timestamp,
            String::from(resolved_signature),
        ))
    }

    /// Read the webhook signing secret from the process environment.
    ///
    /// # Returns
    ///
    /// - `Result<String, WebhookError>` - the configured secret, or
    ///   `EmptySecret` when the variable is unset or blank.
    pub fn secret_from_env() -> Result<String, WebhookError> {
        match var(SECRET_KEY) {
            Ok(value) if !value.is_empty() => Ok(value),
            _ => Err(WebhookError::EmptySecret),
        }
    }

    /// Parses a canonical 80-byte `t=XXXXXXXXXX,v1=<64hex>` header without scanning the 64-byte digest for commas.
    ///
    /// A valid lowercase hex HMAC digest never contains `','`, so comma scanning is only needed when
    /// digest comparison fails (to preserve exact error precedence on malformed 80-byte headers).
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `Stripe-Signature` header value.
    ///
    /// # Returns
    ///
    /// - `Option<(i64, *const u8, &[u8; DIGEST_HEX_CHARS], usize)>` - `(timestamp, ts_digits_ptr, sig_hex, sig_offset)` when structured canonically.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_canonical_80_fast(
        header: &str,
    ) -> Option<(i64, *const u8, &[u8; DIGEST_HEX_CHARS], usize)> {
        let bytes: &[u8] = header.as_bytes();
        let len: usize = bytes.len();
        let ptr: *const u8 = bytes.as_ptr();
        if len == 80 || (len > 80 && suffix_has_no_t_or_v1(bytes)) {
            let head2: u16 = unsafe { read_unaligned(ptr.cast::<u16>()) };
            let sep4: u32 = unsafe { read_unaligned(ptr.add(12).cast::<u32>()) };
            let expect_head2: u16 =
                u16::from_ne_bytes([TIMESTAMP_KEY_BYTE, KEY_VALUE_SEPARATOR_BYTE]);
            let expect_sep4: u32 = u32::from_ne_bytes([
                TIMESTAMP_SEPARATOR_BYTE,
                SCHEME_KEY_V_BYTE,
                SCHEME_KEY_ONE_BYTE,
                KEY_VALUE_SEPARATOR_BYTE,
            ]);
            if ((head2 == expect_head2) & (sep4 == expect_sep4) & (bytes[2] != ASCII_ZERO))
                && let Some(timestamp) = unsafe { Self::parse_10_digits_fast(ptr.add(2)) }
            {
                let sig_bytes: &[u8; DIGEST_HEX_CHARS] =
                    unsafe { &*ptr.add(16).cast::<[u8; DIGEST_HEX_CHARS]>() };
                return Some((timestamp, unsafe { ptr.add(2) }, sig_bytes, 16));
            }
            if len == 80 {
                let expect_v1: u16 = u16::from_ne_bytes([SCHEME_KEY_V_BYTE, SCHEME_KEY_ONE_BYTE]);
                if ((head2 == expect_v1)
                    & (bytes[2] == KEY_VALUE_SEPARATOR_BYTE)
                    & (bytes[67] == TIMESTAMP_SEPARATOR_BYTE)
                    & (unsafe { read_unaligned(ptr.add(68).cast::<u16>()) } == expect_head2)
                    & (bytes[70] != ASCII_ZERO))
                    && let Some(timestamp) = unsafe { Self::parse_10_digits_fast(ptr.add(70)) }
                {
                    let sig_bytes: &[u8; DIGEST_HEX_CHARS] =
                        unsafe { &*ptr.add(3).cast::<[u8; DIGEST_HEX_CHARS]>() };
                    return Some((timestamp, unsafe { ptr.add(70) }, sig_bytes, 3));
                }
            }
        }
        if len == 148 {
            let head2: u16 = unsafe { read_unaligned(ptr.cast::<u16>()) };
            let sep_v0: u32 = unsafe { read_unaligned(ptr.add(12).cast::<u32>()) };
            let sep_v1: u32 = unsafe { read_unaligned(ptr.add(80).cast::<u32>()) };
            let expect_head2: u16 =
                u16::from_ne_bytes([TIMESTAMP_KEY_BYTE, KEY_VALUE_SEPARATOR_BYTE]);
            let expect_v0: u32 = u32::from_ne_bytes([
                TIMESTAMP_SEPARATOR_BYTE,
                SCHEME_KEY_V_BYTE,
                ASCII_ZERO,
                KEY_VALUE_SEPARATOR_BYTE,
            ]);
            let expect_v1: u32 = u32::from_ne_bytes([
                TIMESTAMP_SEPARATOR_BYTE,
                SCHEME_KEY_V_BYTE,
                SCHEME_KEY_ONE_BYTE,
                KEY_VALUE_SEPARATOR_BYTE,
            ]);
            if ((head2 == expect_head2)
                & (sep_v0 == expect_v0)
                & (sep_v1 == expect_v1)
                & (bytes[2] != ASCII_ZERO))
                && unsafe { has_no_comma_64(ptr.add(16)) }
                && let Some(timestamp) = unsafe { Self::parse_10_digits_fast(ptr.add(2)) }
            {
                let sig_bytes: &[u8; DIGEST_HEX_CHARS] =
                    unsafe { &*ptr.add(84).cast::<[u8; DIGEST_HEX_CHARS]>() };
                return Some((timestamp, unsafe { ptr.add(2) }, sig_bytes, 84));
            }
        }
        None
    }

    #[cfg(target_arch = "x86_64")]
    #[cfg(any(
        target_feature = "avx512f",
        target_feature = "avx2",
        not(debug_assertions)
    ))]
    /// Parses a canonical 80-byte or dual-scheme `t=XXXXXXXXXX,v1=<64hex>[,v0=...]` header without heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `Stripe-Signature` header value.
    ///
    /// # Returns
    ///
    /// - `Option<(i64, [u8; 11], &[u8; DIGEST_HEX_CHARS])>` - `(timestamp, ts_prefix, sig_hex)` when canonical.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn parse_canonical_80(header: &str) -> Option<(i64, [u8; 11], &[u8; DIGEST_HEX_CHARS])> {
        let bytes: &[u8] = header.as_bytes();
        let len: usize = bytes.len();
        if (len == 80 || (len > 80 && suffix_has_no_t_or_v1(bytes)))
            && ((bytes[0] == TIMESTAMP_KEY_BYTE)
                & (bytes[1] == KEY_VALUE_SEPARATOR_BYTE)
                & (bytes[2] != ASCII_ZERO)
                & (bytes[12] == TIMESTAMP_SEPARATOR_BYTE)
                & (bytes[13] == SCHEME_KEY_V_BYTE)
                & (bytes[14] == SCHEME_KEY_ONE_BYTE)
                & (bytes[15] == KEY_VALUE_SEPARATOR_BYTE))
            && unsafe { has_no_comma_64(bytes.as_ptr().add(16)) }
            && let Some(chunk8) = unsafe { parse_8_digits_swar(bytes.as_ptr().add(2)) }
        {
            let d8: u8 = bytes[10].wrapping_sub(ASCII_ZERO);
            let d9: u8 = bytes[11].wrapping_sub(ASCII_ZERO);
            if d8 <= 9 && d9 <= 9 {
                let timestamp: i64 = (chunk8 * 100 + u64::from(d8) * 10 + u64::from(d9)) as i64;
                let mut ts_prefix: [u8; 11] = [SIGNED_PAYLOAD_DOT; 11];
                ts_prefix[..10].copy_from_slice(&bytes[2..12]);
                let sig_bytes: &[u8; DIGEST_HEX_CHARS] =
                    unsafe { &*bytes.as_ptr().add(16).cast::<[u8; DIGEST_HEX_CHARS]>() };
                return Some((timestamp, ts_prefix, sig_bytes));
            }
        }
        None
    }

    /// Verifies one raw webhook request using precomputed HMAC midstates, returning `(timestamp, sig_slice)`.
    ///
    /// # Arguments
    ///
    /// - `&'a str` - Raw `Stripe-Signature` header value.
    /// - `&str` - Exact request body Stripe signed.
    /// - `&[u32; 8]` - Precomputed inner HMAC midstate.
    /// - `&[u32; 8]` - Precomputed outer HMAC midstate.
    /// - `i64` - Current Unix timestamp in seconds.
    /// - `i64` - Accepted drift in seconds.
    ///
    /// # Returns
    ///
    /// - `Result<(i64, &'a str), WebhookError>` - Verified `(timestamp, signature_str)` or rejection reason.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn verify_webhook_parts_with_states<'a>(
        header: &'a str,
        payload: &str,
        inner: &[u32; 8],
        outer: &[u32; 8],
        now: i64,
        tolerance: i64,
    ) -> Result<(i64, &'a str), WebhookError> {
        if let Some((timestamp, ts_ptr, sig_bytes, sig_off)) = Self::parse_canonical_80_fast(header)
        {
            if !Self::is_timestamp_within_tolerance(timestamp, now, tolerance) {
                if unsafe { has_no_comma_64(sig_bytes.as_ptr()) } {
                    return Err(WebhookError::TimestampOutOfTolerance);
                }
            } else {
                #[cfg(target_arch = "aarch64")]
                #[cfg(target_endian = "little")]
                #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                let matched: bool = unsafe {
                    hmac_sha256_canonical_verify_aarch64(
                        inner,
                        outer,
                        ts_ptr,
                        payload.as_bytes(),
                        sig_bytes,
                    )
                };
                #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                let matched: bool = {
                    let mut ts_prefix: [u8; 11] = [SIGNED_PAYLOAD_DOT; 11];
                    unsafe {
                        copy_nonoverlapping(ts_ptr, ts_prefix.as_mut_ptr(), 10);
                    }
                    hmac_sha256_two_parts_verify(
                        inner,
                        outer,
                        &ts_prefix,
                        payload.as_bytes(),
                        sig_bytes,
                    )
                };
                if matched {
                    return Ok((timestamp, &header[sig_off..sig_off + DIGEST_HEX_CHARS]));
                }
                if unsafe { has_no_comma_64(sig_bytes.as_ptr()) } {
                    return Err(WebhookError::SignatureMismatch);
                }
            }
        }
        let (timestamp, signature): (i64, &str) = Self::parse_signature_header_ref(header)?;
        if !Self::is_timestamp_within_tolerance(timestamp, now, tolerance) {
            return Err(WebhookError::TimestampOutOfTolerance);
        }
        let sig_bytes: &[u8; DIGEST_HEX_CHARS] = match signature.as_bytes().try_into() {
            Ok(bytes) => bytes,
            Err(_) => return Err(WebhookError::SignatureMismatch),
        };
        let mut ts_buf: [u8; TIMESTAMP_PREFIX_BUF_LEN] = [0u8; TIMESTAMP_PREFIX_BUF_LEN];
        let start: usize = Self::format_timestamp_prefix(timestamp, &mut ts_buf);
        if hmac_sha256_two_parts_verify(
            inner,
            outer,
            &ts_buf[start..],
            payload.as_bytes(),
            sig_bytes,
        ) {
            return Ok((timestamp, signature));
        }
        Err(WebhookError::SignatureMismatch)
    }

    /// Verifies one raw webhook request using precomputed HMAC midstates without touching TLS.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `Stripe-Signature` header value.
    /// - `&str` - Exact request body Stripe signed.
    /// - `&[u32; 8]` - Precomputed inner HMAC midstate.
    /// - `&[u32; 8]` - Precomputed outer HMAC midstate.
    /// - `i64` - Current Unix timestamp in seconds.
    /// - `i64` - Accepted drift in seconds.
    ///
    /// # Returns
    ///
    /// - `Result<i64, WebhookError>` - Verified timestamp or rejection reason.
    #[inline]
    fn verify_webhook_raw_with_states(
        header: &str,
        payload: &str,
        inner: &[u32; 8],
        outer: &[u32; 8],
        now: i64,
        tolerance: i64,
    ) -> Result<i64, WebhookError> {
        let (timestamp, _): (i64, &str) =
            Self::verify_webhook_parts_with_states(header, payload, inner, outer, now, tolerance)?;
        Ok(timestamp)
    }

    /// Refills one [`WebhookSha256Slot`] from `items[*next_idx..]`, resolving any non-canonical or stale items inline.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Input `(header, payload)` batch.
    /// - `(&[u32; 8], &[u32; 8])` - Precomputed `(inner, outer)` scalar midstates for fallback.
    /// - `(uint32x4_t, uint32x4_t)` - Hoisted NEON inner midstate.
    /// - `(i64, i64)` - `(now, tolerance)` window parameters.
    /// - `(*mut Result<i64, WebhookError>, &mut usize)` - Batch destination pointer and running cursor.
    /// - `&mut WebhookSha256Slot` - Slot populated with the next canonical fresh webhook.
    /// - `&mut (uint32x4_t, uint32x4_t)` - Slot SHA-256 state reset to `in_st` on refill.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if a new canonical fresh webhook was loaded into `slot`, `false` if exhausted.
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos", not(debug_assertions)))]
    #[inline(always)]
    unsafe fn refill_webhook_slot_aarch64(
        items: &[(&str, &str)],
        scalar_states: (&[u32; 8], &[u32; 8]),
        in_st: (uint32x4_t, uint32x4_t),
        window: (i64, i64),
        out_cursor: (*mut Result<i64, WebhookError>, &mut usize),
        slot: &mut WebhookSha256Slot,
        state: &mut (uint32x4_t, uint32x4_t),
    ) -> bool {
        let (inner, outer): (&[u32; 8], &[u32; 8]) = scalar_states;
        let (now, tolerance): (i64, i64) = window;
        let (dst, next_idx): (*mut Result<i64, WebhookError>, &mut usize) = out_cursor;
        let len: usize = items.len();
        while *next_idx < len {
            let idx: usize = *next_idx;
            *next_idx = idx + 1;
            let (h, p): (&str, &str) = unsafe { *items.get_unchecked(idx) };
            if let Some((ts, tp, sig, _)) = Self::parse_canonical_80_fast(h)
                && Self::is_timestamp_within_tolerance(ts, now, tolerance)
            {
                let pb: &[u8] = p.as_bytes();
                *slot = WebhookSha256Slot {
                    item_idx: idx,
                    ts,
                    ts_ptr: tp,
                    pay_ptr: pb.as_ptr(),
                    pay_len: pb.len(),
                    sig,
                    blk_idx: 0,
                    full_blocks: (11 + pb.len()) >> 6,
                    stage: 1,
                };
                *state = in_st;
                return true;
            }
            unsafe {
                dst.add(idx).write(Self::verify_webhook_raw_with_states(
                    h, p, inner, outer, now, tolerance,
                ));
            }
        }
        slot.stage = 0;
        false
    }

    /// Completes one finished [`WebhookSha256Slot`], writing its verified result to `dst`.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Input `(header, payload)` batch.
    /// - `(&[u32; 8], &[u32; 8])` - Precomputed `(inner, outer)` scalar midstates.
    /// - `(i64, i64)` - `(now, tolerance)` window parameters.
    /// - `(uint8x16_t, uint8x16_t)` - Hoisted `(hex_lut, mask_0f)` verification constants.
    /// - `&WebhookSha256Slot` - Completed slot (`stage == 4`).
    /// - `(uint32x4_t, uint32x4_t)` - Finalized outer HMAC state `(abcd, efgh)`.
    /// - `*mut Result<i64, WebhookError>` - Batch destination pointer.
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos", not(debug_assertions)))]
    #[inline(always)]
    unsafe fn finish_webhook_slot_aarch64(
        items: &[(&str, &str)],
        scalar_states: (&[u32; 8], &[u32; 8]),
        window: (i64, i64),
        verify_consts: (uint8x16_t, uint8x16_t),
        slot: &WebhookSha256Slot,
        final_st: (uint32x4_t, uint32x4_t),
        dst: *mut Result<i64, WebhookError>,
    ) {
        let WebhookSha256Slot {
            item_idx, ts, sig, ..
        } = *slot;
        let (lut, mask_0f): (uint8x16_t, uint8x16_t) = verify_consts;
        let matched: bool =
            unsafe { verify_regs_hex_eq_aarch64(final_st.0, final_st.1, &*sig, lut, mask_0f) };
        let res: Result<i64, WebhookError> = if matched {
            Ok(ts)
        } else if unsafe { has_no_comma_64((*sig).as_ptr()) } {
            Err(WebhookError::SignatureMismatch)
        } else {
            let (h, p): (&str, &str) = unsafe { *items.get_unchecked(item_idx) };
            let (inner, outer): (&[u32; 8], &[u32; 8]) = scalar_states;
            let (now, tolerance): (i64, i64) = window;
            Self::verify_webhook_raw_with_states(h, p, inner, outer, now, tolerance)
        };
        unsafe {
            dst.add(item_idx).write(res);
        }
    }

    /// Runs a 4-slot work-stealing multi-buffer ARMv8 SHA-2 scheduler over `items[*cursor..]`.
    ///
    /// Keeps all four SHA-2 lanes continuously fed across heterogeneous payload lengths and
    /// `rem >= 56` two-block tails, refilling each finished slot immediately from `items`.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Input `(header, payload)` pairs.
    /// - `(&[u32; 8], &[u32; 8])` - Precomputed `(inner, outer)` scalar midstates.
    /// - `((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t))` - Hoisted NEON `(in_st, out_st)`.
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Hoisted `(hex_lut, mask_0f, m0_idx, m0_dot)`.
    /// - `*const u32` - Hoisted pointer to `SHA256_K`.
    /// - `(i64, i64)` - `(now, tolerance)` window parameters.
    /// - `(*mut Result<i64, WebhookError>, &mut usize)` - Destination pointer and starting cursor.
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos", not(debug_assertions)))]
    #[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
    #[inline]
    unsafe fn verify_batch_scheduler_aarch64(
        items: &[(&str, &str)],
        scalar_states: (&[u32; 8], &[u32; 8]),
        neon_states: ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)),
        consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
        k_ptr: *const u32,
        window: (i64, i64),
        out_cursor: (*mut Result<i64, WebhookError>, &mut usize),
    ) {
        let (dst, cursor): (*mut Result<i64, WebhookError>, &mut usize) = out_cursor;
        let (in_st, out_st): ((uint32x4_t, uint32x4_t), (uint32x4_t, uint32x4_t)) = neon_states;
        let (lut, mask_0f, m0_idx, m0_dot): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) =
            consts;
        let empty_slot: WebhookSha256Slot = WebhookSha256Slot {
            item_idx: 0,
            ts: 0,
            ts_ptr: null(),
            pay_ptr: null(),
            pay_len: 0,
            sig: null(),
            blk_idx: 0,
            full_blocks: 0,
            stage: 0,
        };
        let mut slots: [WebhookSha256Slot; 4] = [empty_slot; 4];
        let mut states: [(uint32x4_t, uint32x4_t); 4] = [in_st; 4];
        let mut active: usize = 4;
        let mut next_idx: usize = *cursor;
        let mut lane: usize = 0;
        while lane < 4 {
            let _: bool = unsafe {
                Self::refill_webhook_slot_aarch64(
                    items,
                    scalar_states,
                    in_st,
                    window,
                    (dst, &mut next_idx),
                    &mut slots[lane],
                    &mut states[lane],
                )
            };
            lane += 1;
        }
        while active >= 2 {
            let words: [[uint32x4_t; 4]; 4] = unsafe {
                [
                    webhook_slot_next_words_aarch64(
                        &mut slots[0],
                        &mut states[0],
                        out_st,
                        (m0_idx, m0_dot),
                    ),
                    webhook_slot_next_words_aarch64(
                        &mut slots[1],
                        &mut states[1],
                        out_st,
                        (m0_idx, m0_dot),
                    ),
                    webhook_slot_next_words_aarch64(
                        &mut slots[2],
                        &mut states[2],
                        out_st,
                        (m0_idx, m0_dot),
                    ),
                    webhook_slot_next_words_aarch64(
                        &mut slots[3],
                        &mut states[3],
                        out_st,
                        (m0_idx, m0_dot),
                    ),
                ]
            };
            unsafe {
                sha256_step_quad_aarch64(&mut states, words, k_ptr);
            }
            let mut l: usize = 0;
            while l < 4 {
                if slots[l].stage == 4 {
                    unsafe {
                        Self::finish_webhook_slot_aarch64(
                            items,
                            scalar_states,
                            window,
                            (lut, mask_0f),
                            &slots[l],
                            states[l],
                            dst,
                        );
                        if !Self::refill_webhook_slot_aarch64(
                            items,
                            scalar_states,
                            in_st,
                            window,
                            (dst, &mut next_idx),
                            &mut slots[l],
                            &mut states[l],
                        ) {
                            active -= 1;
                        }
                    }
                }
                l += 1;
            }
        }
        if active == 1 {
            let mut rem_lane: usize = 0;
            while slots[rem_lane].stage == 0 {
                rem_lane += 1;
            }
            while slots[rem_lane].stage != 4 {
                let w: [uint32x4_t; 4] = unsafe {
                    webhook_slot_next_words_aarch64(
                        &mut slots[rem_lane],
                        &mut states[rem_lane],
                        out_st,
                        (m0_idx, m0_dot),
                    )
                };
                unsafe {
                    sha256_step_single_aarch64(&mut states[rem_lane], w, k_ptr);
                }
            }
            unsafe {
                Self::finish_webhook_slot_aarch64(
                    items,
                    scalar_states,
                    window,
                    (lut, mask_0f),
                    &slots[rem_lane],
                    states[rem_lane],
                    dst,
                );
            }
        }
        *cursor = next_idx;
    }

    /// Verifies 4-element canonical chunks on `aarch64` using hoisted 4-way ARMv8 SHA-2 into `dst`.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Input `(header, payload)` pairs.
    /// - `(&[u32; 8], &[u32; 8])` - Precomputed `(inner, outer)` HMAC midstates.
    /// - `(i64, i64)` - `(now, tolerance)` window parameters.
    /// - `*mut Result<i64, WebhookError>` - Writable destination pointer with capacity `>= items.len()`.
    /// - `&mut usize` - Starting cursor advanced past all processed 4-element chunks.
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos", not(debug_assertions)))]
    #[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
    #[inline]
    unsafe fn verify_batch_quads_aarch64(
        items: &[(&str, &str)],
        states: (&[u32; 8], &[u32; 8]),
        window: (i64, i64),
        dst: *mut Result<i64, WebhookError>,
        cursor: &mut usize,
    ) {
        let (inner, outer): (&[u32; 8], &[u32; 8]) = states;
        let (now, tolerance): (i64, i64) = window;
        let len: usize = items.len();
        let mut i: usize = *cursor;
        if i + 4 > len {
            return;
        }
        let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
        let in_st: (uint32x4_t, uint32x4_t) =
            unsafe { (vld1q_u32(inner.as_ptr()), vld1q_u32(inner.as_ptr().add(4))) };
        let out_st: (uint32x4_t, uint32x4_t) =
            unsafe { (vld1q_u32(outer.as_ptr()), vld1q_u32(outer.as_ptr().add(4))) };
        let consts: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) = unsafe {
            (
                vld1q_u8(HEX_LOWER_LUT.as_ptr()),
                vdupq_n_u8(0x0f),
                vld1q_u8(BLK0_M0_BE_IDX.as_ptr()),
                vld1q_u8(BLK0_DOT_BE.as_ptr()),
            )
        };
        while i + 4 <= len {
            let (h0, p0): (&str, &str) = unsafe { *items.get_unchecked(i) };
            let (h1, p1): (&str, &str) = unsafe { *items.get_unchecked(i + 1) };
            let (h2, p2): (&str, &str) = unsafe { *items.get_unchecked(i + 2) };
            let (h3, p3): (&str, &str) = unsafe { *items.get_unchecked(i + 3) };
            if let (
                Some((ts0, tp0, s0, _)),
                Some((ts1, tp1, s1, _)),
                Some((ts2, tp2, s2, _)),
                Some((ts3, tp3, s3, _)),
            ) = (
                Self::parse_canonical_80_fast(h0),
                Self::parse_canonical_80_fast(h1),
                Self::parse_canonical_80_fast(h2),
                Self::parse_canonical_80_fast(h3),
            ) && (Self::is_timestamp_within_tolerance(ts0, now, tolerance)
                & Self::is_timestamp_within_tolerance(ts1, now, tolerance)
                & Self::is_timestamp_within_tolerance(ts2, now, tolerance)
                & Self::is_timestamp_within_tolerance(ts3, now, tolerance))
            {
                let t0: usize = 11 + p0.len();
                let t1: usize = 11 + p1.len();
                let t2: usize = 11 + p2.len();
                let t3: usize = 11 + p3.len();
                let b0: usize = t0 >> 6;
                let same_blk: bool = (b0 == (t1 >> 6)) & (b0 == (t2 >> 6)) & (b0 == (t3 >> 6));
                let r0: usize = t0 & 63;
                let r1: usize = t1 & 63;
                let r2: usize = t2 & 63;
                let r3: usize = t3 & 63;
                let min_rem: usize = r0.min(r1).min(r2.min(r3));
                let max_rem: usize = r0.max(r1).max(r2.max(r3));
                if !same_blk || (min_rem < 56 && max_rem >= 56) {
                    unsafe {
                        Self::verify_batch_scheduler_aarch64(
                            items,
                            states,
                            (in_st, out_st),
                            consts,
                            k_ptr,
                            window,
                            (dst, &mut i),
                        );
                    }
                    *cursor = i;
                    return;
                }
                let ok: [bool; 4] = unsafe {
                    hmac_sha256_two_parts_verify_4_aarch64_hoisted(
                        in_st,
                        out_st,
                        consts,
                        k_ptr,
                        [tp0, tp1, tp2, tp3],
                        [p0.as_bytes(), p1.as_bytes(), p2.as_bytes(), p3.as_bytes()],
                        [s0, s1, s2, s3],
                    )
                };
                if (ok[0] & ok[1]) & (ok[2] & ok[3]) {
                    unsafe {
                        dst.add(i).write(Ok(ts0));
                        dst.add(i + 1).write(Ok(ts1));
                        dst.add(i + 2).write(Ok(ts2));
                        dst.add(i + 3).write(Ok(ts3));
                    }
                } else {
                    let ts_arr: [i64; 4] = [ts0, ts1, ts2, ts3];
                    let hdrs: [&str; 4] = [h0, h1, h2, h3];
                    let pays: [&str; 4] = [p0, p1, p2, p3];
                    let sigs: [&[u8; DIGEST_HEX_CHARS]; 4] = [s0, s1, s2, s3];
                    let mut lane: usize = 0;
                    while lane < 4 {
                        let res: Result<i64, WebhookError> = if ok[lane] {
                            Ok(ts_arr[lane])
                        } else if unsafe { has_no_comma_64(sigs[lane].as_ptr()) } {
                            Err(WebhookError::SignatureMismatch)
                        } else {
                            Self::verify_webhook_raw_with_states(
                                hdrs[lane], pays[lane], inner, outer, now, tolerance,
                            )
                        };
                        unsafe {
                            dst.add(i + lane).write(res);
                        }
                        lane += 1;
                    }
                }
            } else {
                unsafe {
                    dst.add(i).write(Self::verify_webhook_raw_with_states(
                        h0, p0, inner, outer, now, tolerance,
                    ));
                    dst.add(i + 1).write(Self::verify_webhook_raw_with_states(
                        h1, p1, inner, outer, now, tolerance,
                    ));
                    dst.add(i + 2).write(Self::verify_webhook_raw_with_states(
                        h2, p2, inner, outer, now, tolerance,
                    ));
                    dst.add(i + 3).write(Self::verify_webhook_raw_with_states(
                        h3, p3, inner, outer, now, tolerance,
                    ));
                }
            }
            i += 4;
        }
        *cursor = i;
    }

    /// Verifies a burst of `(header, payload)` webhook requests using precomputed HMAC midstates into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Slice of `(Stripe-Signature header, raw payload)` pairs.
    /// - `(&[u32; 8], &[u32; 8])` - Precomputed `(inner, outer)` HMAC midstates.
    /// - `(i64, i64)` - `(now, tolerance)` window parameters.
    /// - `&mut Vec<Result<i64, WebhookError>>` - Reusable destination buffer cleared and populated in input order.
    #[inline]
    pub(crate) fn verify_batch_with_states_into(
        items: &[(&str, &str)],
        states: (&[u32; 8], &[u32; 8]),
        window: (i64, i64),
        out: &mut Vec<Result<i64, WebhookError>>,
    ) {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let (inner, outer): (&[u32; 8], &[u32; 8]) = states;
        let (now, tolerance): (i64, i64) = window;
        let dst: *mut Result<i64, WebhookError> = out.as_mut_ptr();
        let mut i: usize = 0;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        unsafe {
            Self::verify_batch_quads_aarch64(items, (inner, outer), (now, tolerance), dst, &mut i);
        }
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(not(any(target_feature = "sha2", target_os = "macos")))]
        #[cfg(not(debug_assertions))]
        if has_aarch64_sha2() {
            unsafe {
                Self::verify_batch_quads_aarch64(
                    items,
                    (inner, outer),
                    (now, tolerance),
                    dst,
                    &mut i,
                );
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "avx512f", not(debug_assertions)))]
        if len >= 16 {
            let use_avx512: bool = {
                #[cfg(target_feature = "avx512f")]
                {
                    true
                }
                #[cfg(not(target_feature = "avx512f"))]
                {
                    has_x86_avx512f()
                }
            };
            if use_avx512 {
                while i + 16 <= len {
                    let mut all_canon: bool = true;
                    let mut ts: [i64; 16] = [0i64; 16];
                    let mut prefixes: [[u8; 11]; 16] = [[0u8; 11]; 16];
                    let empty_sig: [u8; DIGEST_HEX_CHARS] = [0u8; DIGEST_HEX_CHARS];
                    let mut sigs: [&[u8; DIGEST_HEX_CHARS]; 16] = [&empty_sig; 16];
                    let mut k: usize = 0;
                    while k < 16 {
                        if let Some((t_k, px_k, s_k)) = Self::parse_canonical_80(items[i + k].0)
                            && Self::is_timestamp_within_tolerance(t_k, now, tolerance)
                        {
                            ts[k] = t_k;
                            prefixes[k] = px_k;
                            sigs[k] = s_k;
                        } else {
                            all_canon = false;
                            break;
                        }
                        k += 1;
                    }
                    if all_canon {
                        let ok: [bool; 16] = unsafe {
                            hmac_sha256_two_parts_verify_16_avx512(
                                inner,
                                outer,
                                &prefixes,
                                [
                                    items[i].1.as_bytes(),
                                    items[i + 1].1.as_bytes(),
                                    items[i + 2].1.as_bytes(),
                                    items[i + 3].1.as_bytes(),
                                    items[i + 4].1.as_bytes(),
                                    items[i + 5].1.as_bytes(),
                                    items[i + 6].1.as_bytes(),
                                    items[i + 7].1.as_bytes(),
                                    items[i + 8].1.as_bytes(),
                                    items[i + 9].1.as_bytes(),
                                    items[i + 10].1.as_bytes(),
                                    items[i + 11].1.as_bytes(),
                                    items[i + 12].1.as_bytes(),
                                    items[i + 13].1.as_bytes(),
                                    items[i + 14].1.as_bytes(),
                                    items[i + 15].1.as_bytes(),
                                ],
                                sigs,
                            )
                        };
                        let mut l: usize = 0;
                        while l < 16 {
                            unsafe {
                                dst.add(i + l).write(if ok[l] {
                                    Ok(ts[l])
                                } else {
                                    Err(WebhookError::SignatureMismatch)
                                });
                            }
                            l += 1;
                        }
                    } else {
                        let mut l: usize = 0;
                        while l < 16 {
                            let (hl, pl): (&str, &str) = items[i + l];
                            unsafe {
                                dst.add(i + l).write(Self::verify_webhook_raw_with_states(
                                    hl, pl, inner, outer, now, tolerance,
                                ));
                            }
                            l += 1;
                        }
                    }
                    i += 16;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "avx2", not(debug_assertions)))]
        if len - i >= 8 {
            let use_avx2: bool = {
                #[cfg(target_feature = "avx2")]
                {
                    true
                }
                #[cfg(not(target_feature = "avx2"))]
                {
                    has_x86_avx2()
                }
            };
            if use_avx2 {
                while i + 8 <= len {
                    let mut all_canon: bool = true;
                    let mut ts: [i64; 8] = [0i64; 8];
                    let mut prefixes: [[u8; 11]; 8] = [[0u8; 11]; 8];
                    let empty_sig: [u8; DIGEST_HEX_CHARS] = [0u8; DIGEST_HEX_CHARS];
                    let mut sigs: [&[u8; DIGEST_HEX_CHARS]; 8] = [&empty_sig; 8];
                    let mut k: usize = 0;
                    while k < 8 {
                        if let Some((t_k, px_k, s_k)) = Self::parse_canonical_80(items[i + k].0)
                            && Self::is_timestamp_within_tolerance(t_k, now, tolerance)
                        {
                            ts[k] = t_k;
                            prefixes[k] = px_k;
                            sigs[k] = s_k;
                        } else {
                            all_canon = false;
                            break;
                        }
                        k += 1;
                    }
                    if all_canon {
                        let ok: [bool; 8] = unsafe {
                            hmac_sha256_two_parts_verify_8_avx2(
                                inner,
                                outer,
                                &prefixes,
                                [
                                    items[i].1.as_bytes(),
                                    items[i + 1].1.as_bytes(),
                                    items[i + 2].1.as_bytes(),
                                    items[i + 3].1.as_bytes(),
                                    items[i + 4].1.as_bytes(),
                                    items[i + 5].1.as_bytes(),
                                    items[i + 6].1.as_bytes(),
                                    items[i + 7].1.as_bytes(),
                                ],
                                sigs,
                            )
                        };
                        let mut l: usize = 0;
                        while l < 8 {
                            unsafe {
                                dst.add(i + l).write(if ok[l] {
                                    Ok(ts[l])
                                } else {
                                    Err(WebhookError::SignatureMismatch)
                                });
                            }
                            l += 1;
                        }
                    } else {
                        let mut l: usize = 0;
                        while l < 8 {
                            let (hl, pl): (&str, &str) = items[i + l];
                            unsafe {
                                dst.add(i + l).write(Self::verify_webhook_raw_with_states(
                                    hl, pl, inner, outer, now, tolerance,
                                ));
                            }
                            l += 1;
                        }
                    }
                    i += 8;
                }
            }
        }
        while i < len {
            let (h, p): (&str, &str) = unsafe { *items.get_unchecked(i) };
            unsafe {
                dst.add(i).write(Self::verify_webhook_raw_with_states(
                    h, p, inner, outer, now, tolerance,
                ));
            }
            i += 1;
        }
        unsafe {
            out.set_len(len);
        }
    }

    /// Verifies a burst of `(header, payload)` webhook requests into reusable `out` using multi-buffer SIMD HMAC-SHA256.
    ///
    /// Resolves the endpoint's HMAC midstate once per batch and interleaves 4-way ARMv8 SHA-2
    /// (on `aarch64`), 16-way AVX-512F, or 8-way AVX2 SHA-256 (on `x86_64`) across canonical fresh requests.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Slice of `(Stripe-Signature header, raw payload)` pairs.
    /// - `&str` - Endpoint webhook signing secret.
    /// - `i64` - Current Unix timestamp in seconds.
    /// - `i64` - Accepted drift in seconds.
    /// - `&mut Vec<Result<i64, WebhookError>>` - Reusable output vector cleared and populated in input order.
    #[inline]
    pub fn verify_batch_into(
        items: &[(&str, &str)],
        secret: &str,
        now: i64,
        tolerance: i64,
        out: &mut Vec<Result<i64, WebhookError>>,
    ) {
        out.clear();
        let len: usize = items.len();
        if len == 0 {
            return;
        }
        if secret.is_empty() {
            out.resize(len, Err(WebhookError::EmptySecret));
            return;
        }
        let (inner, outer): ([u32; 8], [u32; 8]) =
            WEBHOOK_HMAC_CACHE.with(|cell: &UnsafeCell<WebhookHmacCache>| {
                // SAFETY: `WEBHOOK_HMAC_CACHE` is thread-local and never re-entrantly borrowed.
                let cache: &mut WebhookHmacCache = unsafe { &mut *cell.get() };
                let (in_ref, out_ref): (&[u32; 8], &[u32; 8]) =
                    cache.get_key_states(secret.as_bytes());
                (*in_ref, *out_ref)
            });
        Self::verify_batch_with_states_into(items, (&inner, &outer), (now, tolerance), out);
    }

    /// Verify a raw webhook request end to end with zero heap allocations.
    ///
    /// Parses the `Stripe-Signature` header, enforces timestamp tolerance,
    /// and validates the HMAC-SHA256 digest in constant time without allocating
    /// owned `String` copies of the payload or signature.
    ///
    /// # Arguments
    ///
    /// - `&str` - the raw `Stripe-Signature` header value.
    /// - `&str` - the exact request body Stripe signed.
    /// - `&str` - the endpoint's webhook signing secret.
    /// - `i64` - the current time in seconds since the epoch.
    /// - `i64` - the accepted drift, in seconds.
    ///
    /// # Returns
    ///
    /// - `Result<i64, WebhookError>` - the verified Unix timestamp in seconds.
    #[inline]
    pub fn verify_webhook_raw(
        header: &str,
        payload: &str,
        secret: &str,
        now: i64,
        tolerance: i64,
    ) -> Result<i64, WebhookError> {
        if secret.is_empty() {
            let (timestamp, _): (i64, &str) = Self::parse_signature_header_ref(header)?;
            if !Self::is_timestamp_within_tolerance(timestamp, now, tolerance) {
                return Err(WebhookError::TimestampOutOfTolerance);
            }
            return Err(WebhookError::EmptySecret);
        }
        let (timestamp, _): (i64, &str) =
            WEBHOOK_HMAC_CACHE.with(|cell: &UnsafeCell<WebhookHmacCache>| {
                // SAFETY: `WEBHOOK_HMAC_CACHE` is thread-local and never re-entrantly borrowed.
                let cache: &mut WebhookHmacCache = unsafe { &mut *cell.get() };
                let (inner, outer): (&[u32; 8], &[u32; 8]) =
                    cache.get_key_states(secret.as_bytes());
                Self::verify_webhook_parts_with_states(
                    header, payload, inner, outer, now, tolerance,
                )
            })?;
        Ok(timestamp)
    }

    /// Verify a raw webhook request end to end.
    ///
    /// This is the entry point a hyperlane handler calls: it parses the
    /// header, then checks freshness and the digest.
    ///
    /// # Arguments
    ///
    /// - `&str` - the raw `Stripe-Signature` header value.
    /// - `&str` - the exact request body Stripe signed.
    /// - `&str` - the endpoint's webhook signing secret.
    /// - `i64` - the current time in seconds since the epoch.
    /// - `i64` - the accepted drift, in seconds.
    ///
    /// # Returns
    ///
    /// - `Result<WebhookEvent, WebhookError>` - the verified event.
    #[inline]
    pub fn verify_webhook(
        header: &str,
        payload: &str,
        secret: &str,
        now: i64,
        tolerance: i64,
    ) -> Result<WebhookEvent, WebhookError> {
        if secret.is_empty() {
            let (timestamp, _): (i64, &str) = Self::parse_signature_header_ref(header)?;
            if !Self::is_timestamp_within_tolerance(timestamp, now, tolerance) {
                return Err(WebhookError::TimestampOutOfTolerance);
            }
            return Err(WebhookError::EmptySecret);
        }
        let (timestamp, signature): (i64, &str) =
            WEBHOOK_HMAC_CACHE.with(|cell: &UnsafeCell<WebhookHmacCache>| {
                // SAFETY: `WEBHOOK_HMAC_CACHE` is thread-local and never re-entrantly borrowed.
                let cache: &mut WebhookHmacCache = unsafe { &mut *cell.get() };
                let (inner, outer): (&[u32; 8], &[u32; 8]) =
                    cache.get_key_states(secret.as_bytes());
                Self::verify_webhook_parts_with_states(
                    header, payload, inner, outer, now, tolerance,
                )
            })?;
        Ok(WebhookEvent::new(
            String::from(payload),
            timestamp,
            String::from(signature),
        ))
    }
}

/// Precomputed-key webhook signing and verification methods for [`WebhookVerifier`].
impl WebhookVerifier {
    /// Precomputes the inner and outer HMAC-SHA256 midstates for `secret`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Endpoint webhook signing secret.
    ///
    /// # Returns
    ///
    /// - `Result<Self, WebhookError>` - Reusable verifier, or `EmptySecret` when `secret` is empty.
    #[inline]
    pub fn new(secret: &str) -> Result<Self, WebhookError> {
        if secret.is_empty() {
            return Err(WebhookError::EmptySecret);
        }
        let (inner_state, outer_state): ([u32; 8], [u32; 8]) =
            hmac_sha256_key_states(secret.as_bytes());
        Ok(Self {
            inner_state,
            outer_state,
        })
    }

    /// Computes the lowercase hex Stripe webhook signature for `(timestamp, payload)` without TLS lookups.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed Unix timestamp in seconds.
    /// - `&str` - Exact raw payload body.
    ///
    /// # Returns
    ///
    /// - `String` - 64-character lowercase hexadecimal HMAC-SHA256 digest.
    #[inline]
    pub fn compute_signature(&self, timestamp: i64, payload: &str) -> String {
        let Self {
            inner_state,
            outer_state,
        } = self;
        let mut ts_buf: [u8; TIMESTAMP_PREFIX_BUF_LEN] = [0u8; TIMESTAMP_PREFIX_BUF_LEN];
        let start: usize = WebhookEvent::format_timestamp_prefix(timestamp, &mut ts_buf);
        hmac_sha256_two_parts_hex_string(
            inner_state,
            outer_state,
            &ts_buf[start..],
            payload.as_bytes(),
        )
    }

    /// Verifies a raw webhook request using precomputed HMAC midstates with zero heap allocations and zero TLS lookups.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `Stripe-Signature` header value.
    /// - `&str` - Exact request body Stripe signed.
    /// - `i64` - Current Unix timestamp in seconds.
    /// - `i64` - Accepted drift in seconds.
    ///
    /// # Returns
    ///
    /// - `Result<i64, WebhookError>` - Verified Unix timestamp or rejection error.
    #[inline]
    pub fn verify_webhook_raw(
        &self,
        header: &str,
        payload: &str,
        now: i64,
        tolerance: i64,
    ) -> Result<i64, WebhookError> {
        let Self {
            inner_state,
            outer_state,
        } = self;
        WebhookEvent::verify_webhook_raw_with_states(
            header,
            payload,
            inner_state,
            outer_state,
            now,
            tolerance,
        )
    }

    /// Verifies a raw webhook request and materializes an owned [`WebhookEvent`] without TLS lookups.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw `Stripe-Signature` header value.
    /// - `&str` - Exact request body Stripe signed.
    /// - `i64` - Current Unix timestamp in seconds.
    /// - `i64` - Accepted drift in seconds.
    ///
    /// # Returns
    ///
    /// - `Result<WebhookEvent, WebhookError>` - Verified webhook event or rejection error.
    #[inline]
    pub fn verify_webhook(
        &self,
        header: &str,
        payload: &str,
        now: i64,
        tolerance: i64,
    ) -> Result<WebhookEvent, WebhookError> {
        let Self {
            inner_state,
            outer_state,
        } = self;
        let (timestamp, signature): (i64, &str) = WebhookEvent::verify_webhook_parts_with_states(
            header,
            payload,
            inner_state,
            outer_state,
            now,
            tolerance,
        )?;
        Ok(WebhookEvent::new(
            String::from(payload),
            timestamp,
            String::from(signature),
        ))
    }

    /// Verifies a batch of `(header, payload)` webhook requests into reusable `out` with zero TLS lookups.
    ///
    /// Uses precomputed midstates stored directly on `self` and interleaves 4-way ARMv8 SHA-2
    /// (on `aarch64`), 16-way AVX-512F, or 8-way AVX2 SHA-256 (on `x86_64`) across canonical fresh requests.
    ///
    /// # Arguments
    ///
    /// - `&[(&str, &str)]` - Slice of `(Stripe-Signature header, raw payload)` pairs.
    /// - `i64` - Current Unix timestamp in seconds.
    /// - `i64` - Accepted drift in seconds.
    /// - `&mut Vec<Result<i64, WebhookError>>` - Reusable output vector cleared and populated in input order.
    #[inline]
    pub fn verify_batch_into(
        &self,
        items: &[(&str, &str)],
        now: i64,
        tolerance: i64,
        out: &mut Vec<Result<i64, WebhookError>>,
    ) {
        let Self {
            inner_state,
            outer_state,
        } = self;
        WebhookEvent::verify_batch_with_states_into(
            items,
            (inner_state, outer_state),
            (now, tolerance),
            out,
        );
    }
}
