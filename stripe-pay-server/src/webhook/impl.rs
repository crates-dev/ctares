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

    /// Computes the 64-byte lowercase hex HMAC-SHA256 digest of `"{timestamp}.{payload}"`.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed timestamp in seconds.
    /// - `&str` - Exact request body bytes.
    /// - `&str` - Webhook signing secret.
    ///
    /// # Returns
    ///
    /// - `Result<[u8; DIGEST_HEX_CHARS], WebhookError>` - Lowercase ASCII hex digest bytes.
    #[inline]
    fn compute_signature_hex_buf(
        timestamp: i64,
        payload: &str,
        secret: &str,
    ) -> Result<[u8; DIGEST_HEX_CHARS], WebhookError> {
        if secret.is_empty() {
            return Err(WebhookError::EmptySecret);
        }
        let hex: [u8; DIGEST_HEX_CHARS] =
            WEBHOOK_HMAC_CACHE.with(|cell: &UnsafeCell<WebhookHmacCache>| {
                // SAFETY: `WEBHOOK_HMAC_CACHE` is thread-local and never re-entrantly borrowed.
                let cache: &mut WebhookHmacCache = unsafe { &mut *cell.get() };
                let (inner, outer, ts_prefix): (&[u32; 8], &[u32; 8], &[u8]) =
                    cache.get_or_prepare(secret.as_bytes(), timestamp);
                hmac_sha256_two_parts_hex(inner, outer, ts_prefix, payload.as_bytes())
            });
        Ok(hex)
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
        let hex_buf: [u8; DIGEST_HEX_CHARS] =
            Self::compute_signature_hex_buf(self.get_timestamp(), self.get_payload(), secret)?;
        let mut out: Vec<u8> = Vec::with_capacity(DIGEST_HEX_CHARS);
        unsafe {
            copy_nonoverlapping(hex_buf.as_ptr(), out.as_mut_ptr(), DIGEST_HEX_CHARS);
            out.set_len(DIGEST_HEX_CHARS);
            Ok(String::from_utf8_unchecked(out))
        }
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

    /// Verifies a signature using a pre-formatted `"{timestamp}."` stack prefix with zero allocations.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Canonical `"{timestamp}."` ASCII prefix bytes.
    /// - `&str` - Exact request payload.
    /// - `&[u8; DIGEST_HEX_CHARS]` - Caller-supplied 64-byte hex digest.
    /// - `&str` - Webhook signing secret.
    ///
    /// # Returns
    ///
    /// - `Result<(), WebhookError>` - `Ok(())` when the digest matches.
    #[inline(always)]
    fn verify_signature_with_ts_prefix(
        ts_prefix: &[u8],
        payload: &str,
        sig_bytes: &[u8; DIGEST_HEX_CHARS],
        secret: &str,
    ) -> Result<(), WebhookError> {
        if secret.is_empty() {
            return Err(WebhookError::EmptySecret);
        }
        let matched: bool = WEBHOOK_HMAC_CACHE.with(|cell: &UnsafeCell<WebhookHmacCache>| {
            // SAFETY: `WEBHOOK_HMAC_CACHE` is thread-local and never re-entrantly borrowed.
            let cache: &mut WebhookHmacCache = unsafe { &mut *cell.get() };
            let (inner, outer): (&[u32; 8], &[u32; 8]) = cache.get_key_states(secret.as_bytes());
            hmac_sha256_two_parts_verify(inner, outer, ts_prefix, payload.as_bytes(), sig_bytes)
        });
        if matched {
            return Ok(());
        }
        Err(WebhookError::SignatureMismatch)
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
        if len == 80
            && ((bytes[0] == TIMESTAMP_KEY_BYTE)
                & (bytes[1] == KEY_VALUE_SEPARATOR_BYTE)
                & (bytes[12] == TIMESTAMP_SEPARATOR_BYTE)
                & (bytes[13] == SCHEME_KEY_V_BYTE)
                & (bytes[14] == SCHEME_KEY_ONE_BYTE)
                & (bytes[15] == KEY_VALUE_SEPARATOR_BYTE))
            && unsafe { has_no_comma_64(bytes.as_ptr().add(16)) }
        {
            // SAFETY: `len == 80` guarantees 8 readable bytes at `bytes.as_ptr().add(2)`.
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
        let bytes: &[u8] = header.as_bytes();
        if bytes.len() == 80
            && ((bytes[0] == TIMESTAMP_KEY_BYTE)
                & (bytes[1] == KEY_VALUE_SEPARATOR_BYTE)
                & (bytes[2] != ASCII_ZERO)
                & (bytes[12] == TIMESTAMP_SEPARATOR_BYTE)
                & (bytes[13] == SCHEME_KEY_V_BYTE)
                & (bytes[14] == SCHEME_KEY_ONE_BYTE)
                & (bytes[15] == KEY_VALUE_SEPARATOR_BYTE))
            && unsafe { has_no_comma_64(bytes.as_ptr().add(16)) }
        {
            if let Some(chunk8) = unsafe { parse_8_digits_swar(bytes.as_ptr().add(2)) } {
                let d8: u8 = bytes[10].wrapping_sub(ASCII_ZERO);
                let d9: u8 = bytes[11].wrapping_sub(ASCII_ZERO);
                if d8 <= 9 && d9 <= 9 {
                    let timestamp: i64 = (chunk8 * 100 + u64::from(d8) * 10 + u64::from(d9)) as i64;
                    if !Self::is_timestamp_within_tolerance(timestamp, now, tolerance) {
                        return Err(WebhookError::TimestampOutOfTolerance);
                    }
                    let mut ts_prefix: [u8; 11] = [SIGNED_PAYLOAD_DOT; 11];
                    ts_prefix[..10].copy_from_slice(&bytes[2..12]);
                    let sig_bytes: &[u8; DIGEST_HEX_CHARS] =
                        unsafe { &*bytes.as_ptr().add(16).cast::<[u8; DIGEST_HEX_CHARS]>() };
                    Self::verify_signature_with_ts_prefix(&ts_prefix, payload, sig_bytes, secret)?;
                    return Ok(timestamp);
                }
            }
            return Err(WebhookError::MissingSignature);
        }
        let (timestamp, signature): (i64, &str) = Self::parse_signature_header_ref(header)?;
        if !Self::is_timestamp_within_tolerance(timestamp, now, tolerance) {
            return Err(WebhookError::TimestampOutOfTolerance);
        }
        Self::verify_signature_parts(timestamp, payload, signature, secret)?;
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
        let (timestamp, signature): (i64, &str) = Self::parse_signature_header_ref(header)?;
        if !Self::is_timestamp_within_tolerance(timestamp, now, tolerance) {
            return Err(WebhookError::TimestampOutOfTolerance);
        }
        Self::verify_signature_parts(timestamp, payload, signature, secret)?;
        Ok(WebhookEvent::new(
            String::from(payload),
            timestamp,
            String::from(signature),
        ))
    }
}
