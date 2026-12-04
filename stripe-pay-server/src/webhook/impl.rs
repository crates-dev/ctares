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
            secret: Vec::new(),
            inner_state: SHA256_IV,
            outer_state: SHA256_IV,
            has_key: false,
            last_ts: 0,
            has_ts: false,
            ts_buf: [0u8; TIMESTAMP_PREFIX_BUF_LEN],
            ts_start: TIMESTAMP_PREFIX_BUF_LEN,
        }
    }

    /// Returns precomputed `(inner_state, outer_state)` for `secret_bytes`, caching across calls.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Webhook signing secret bytes.
    ///
    /// # Returns
    ///
    /// - `([u32; 8], [u32; 8])` - Cached HMAC-SHA256 midstates.
    #[inline(always)]
    pub(crate) fn get_or_init_states(&mut self, secret_bytes: &[u8]) -> ([u32; 8], [u32; 8]) {
        if self.has_key && self.secret.as_slice() == secret_bytes {
            return (self.inner_state, self.outer_state);
        }
        let (inner, outer): ([u32; 8], [u32; 8]) = hmac_sha256_key_states(secret_bytes);
        self.secret.clear();
        self.secret.extend_from_slice(secret_bytes);
        self.inner_state = inner;
        self.outer_state = outer;
        self.has_key = true;
        (inner, outer)
    }

    /// Returns the cached `"{timestamp}."` ASCII prefix, reformatting only when `timestamp` changes.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Formatted `"{timestamp}."` ASCII bytes.
    #[inline(always)]
    pub(crate) fn get_or_format_timestamp_prefix(&mut self, timestamp: i64) -> &[u8] {
        if !self.has_ts || self.last_ts != timestamp {
            let start: usize = WebhookEvent::format_timestamp_prefix(timestamp, &mut self.ts_buf);
            self.last_ts = timestamp;
            self.ts_start = start;
            self.has_ts = true;
        }
        &self.ts_buf[self.ts_start..]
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
        let digest: [u8; DIGEST_RAW_BYTES] =
            WEBHOOK_HMAC_CACHE.with(|cell: &RefCell<WebhookHmacCache>| {
                let mut cache: RefMut<'_, WebhookHmacCache> = cell.borrow_mut();
                let (inner, outer): ([u32; 8], [u32; 8]) =
                    cache.get_or_init_states(secret.as_bytes());
                let ts_prefix: &[u8] = cache.get_or_format_timestamp_prefix(timestamp);
                hmac_sha256_two_parts(inner, outer, ts_prefix, payload.as_bytes())
            });
        Ok(encode_hex_32(&digest))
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
        out.extend_from_slice(&hex_buf);
        Ok(unsafe { String::from_utf8_unchecked(out) })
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
        let sig_bytes: &[u8] = signature.as_bytes();
        if sig_bytes.len() != DIGEST_HEX_CHARS {
            return Err(WebhookError::SignatureMismatch);
        }
        let expected: [u8; DIGEST_HEX_CHARS] =
            Self::compute_signature_hex_buf(timestamp, payload, secret)?;
        if Self::constant_time_eq(&expected, sig_bytes) {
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
    #[inline]
    fn parse_signature_header_ref<'a>(header: &'a str) -> Result<(i64, &'a str), WebhookError> {
        let mut timestamp: Option<i64> = None;
        let mut signature: Option<&'a str> = None;
        for entry in header.split(TIMESTAMP_SEPARATOR) {
            let Some((key, value)) = entry.split_once(KEY_VALUE_SEPARATOR) else {
                continue;
            };
            if key == TIMESTAMP_FIELD {
                timestamp = parse_i64_ascii(value.as_bytes());
            } else if key == SIGNATURE_SCHEME {
                signature = Some(value);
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

    /// Compare two byte slices without leaking their contents through
    /// timing.
    ///
    /// A webhook digest is attacker-supplied, so an early-exit
    /// comparison would leak how many leading bytes matched.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - the digest this crate computed.
    /// - `&[u8]` - the digest the caller supplied.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the two slices are equal.
    #[inline(always)]
    fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
        if left.len() != right.len() {
            return false;
        }
        let (l_chunks, l_rem): (&[[u8; 8]], &[u8]) = left.as_chunks::<8>();
        let (r_chunks, r_rem): (&[[u8; 8]], &[u8]) = right.as_chunks::<8>();
        let mut diff_word: u64 = 0;
        let mut idx: usize = 0;
        while idx < l_chunks.len() {
            diff_word |= u64::from_ne_bytes(l_chunks[idx]) ^ u64::from_ne_bytes(r_chunks[idx]);
            idx += 1;
        }
        let mut rem_diff: u8 = 0;
        let mut r_idx: usize = 0;
        while r_idx < l_rem.len() {
            rem_diff |= l_rem[r_idx] ^ r_rem[r_idx];
            r_idx += 1;
        }
        black_box(diff_word | u64::from(rem_diff)) == 0
    }
}
