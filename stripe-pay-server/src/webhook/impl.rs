use super::*;

/// Inherent implementation of [`WebhookHmacCache`].
impl WebhookHmacCache {
    /// Creates an empty thread-local HMAC cache.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty cache instance.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            secret: Vec::new(),
            mac: None,
        }
    }

    /// Returns a reference to the cached secret bytes.
    ///
    /// # Returns
    ///
    /// - `&Vec<u8>` - Cached secret bytes.
    #[inline(always)]
    fn get_secret(&self) -> &Vec<u8> {
        &self.secret
    }

    /// Returns a mutable reference to the cached secret bytes.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<u8>` - Mutable secret bytes.
    #[inline(always)]
    fn get_mut_secret(&mut self) -> &mut Vec<u8> {
        &mut self.secret
    }

    /// Returns a reference to the cached HMAC state.
    ///
    /// # Returns
    ///
    /// - `&Option<Hmac<Sha256>>` - Cached HMAC state.
    #[inline(always)]
    fn get_mac(&self) -> &Option<Hmac<Sha256>> {
        &self.mac
    }

    /// Replaces the cached HMAC state.
    ///
    /// # Arguments
    ///
    /// - `Option<Hmac<Sha256>>` - Precomputed HMAC state.
    #[inline(always)]
    fn set_mac(&mut self, mac: Option<Hmac<Sha256>>) {
        self.mac = mac;
    }

    /// Returns a cloned precomputed `Hmac<Sha256>` initialized for `secret_bytes`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Webhook signing secret bytes.
    ///
    /// # Returns
    ///
    /// - `Result<Hmac<Sha256>, WebhookError>` - Initialized HMAC state or `EmptySecret`.
    #[inline(always)]
    pub(crate) fn clone_mac(&mut self, secret_bytes: &[u8]) -> Result<Hmac<Sha256>, WebhookError> {
        if let (Some(mac), true) = (self.get_mac(), self.get_secret().as_slice() == secret_bytes) {
            return Ok(mac.clone());
        }
        let created: Hmac<Sha256> = match Hmac::<Sha256>::new_from_slice(secret_bytes) {
            Ok(mac) => mac,
            Err(_invalid_length) => return Err(WebhookError::EmptySecret),
        };
        let slot: &mut Vec<u8> = self.get_mut_secret();
        slot.clear();
        slot.extend_from_slice(secret_bytes);
        let cloned: Hmac<Sha256> = created.clone();
        self.set_mac(Some(created));
        Ok(cloned)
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

    /// Formats `"{timestamp}."` into a stack buffer without heap allocation.
    ///
    /// # Arguments
    ///
    /// - `i64` - Signed timestamp in seconds.
    /// - `&mut [u8; TIMESTAMP_PREFIX_BUF_LEN]` - Stack destination buffer.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Formatted ASCII slice ending with `.`.
    #[inline(always)]
    fn format_timestamp_prefix(timestamp: i64, buf: &mut [u8; TIMESTAMP_PREFIX_BUF_LEN]) -> &[u8] {
        let mut pos: usize = TIMESTAMP_PREFIX_BUF_LEN - 1;
        buf[pos] = SIGNED_PAYLOAD_DOT;
        let negative: bool = timestamp < 0;
        let mut abs: u64 = timestamp.unsigned_abs();
        loop {
            pos -= 1;
            buf[pos] = ASCII_ZERO + (abs % 10) as u8;
            abs /= 10;
            if abs == 0 {
                break;
            }
        }
        if negative {
            pos -= 1;
            buf[pos] = ASCII_MINUS;
        }
        &buf[pos..]
    }

    /// Streams `"{timestamp}.{payload}"` through cached `Hmac<Sha256>` into a stack hex buffer.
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
        let mut mac: Hmac<Sha256> =
            WEBHOOK_HMAC_CACHE.with(|cell: &RefCell<WebhookHmacCache>| {
                let mut cache: RefMut<'_, WebhookHmacCache> = cell.borrow_mut();
                cache.clone_mac(secret.as_bytes())
            })?;
        let mut ts_buf: [u8; TIMESTAMP_PREFIX_BUF_LEN] = [0u8; TIMESTAMP_PREFIX_BUF_LEN];
        let ts_prefix: &[u8] = Self::format_timestamp_prefix(timestamp, &mut ts_buf);
        mac.update(ts_prefix);
        mac.update(payload.as_bytes());
        let raw_digest: [u8; DIGEST_RAW_BYTES] = mac.finalize().into_bytes().into();
        let mut hex_buf: [u8; DIGEST_HEX_CHARS] = [0u8; DIGEST_HEX_CHARS];
        let _: Result<(), FromHexError> = encode_to_slice(raw_digest, &mut hex_buf);
        Ok(hex_buf)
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
        let expected: [u8; DIGEST_HEX_CHARS] =
            Self::compute_signature_hex_buf(timestamp, payload, secret)?;
        if Self::constant_time_eq(&expected, signature.as_bytes()) {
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
                timestamp = value.parse::<i64>().ok();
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
        if left.len() == DIGEST_HEX_CHARS {
            let mut diff_word: u64 = 0;
            let mut word_idx: usize = 0;
            while word_idx < DIGEST_HEX_WORDS {
                let offset: usize = word_idx << 3;
                let a: u64 = u64::from_ne_bytes([
                    left[offset],
                    left[offset + 1],
                    left[offset + 2],
                    left[offset + 3],
                    left[offset + 4],
                    left[offset + 5],
                    left[offset + 6],
                    left[offset + 7],
                ]);
                let b: u64 = u64::from_ne_bytes([
                    right[offset],
                    right[offset + 1],
                    right[offset + 2],
                    right[offset + 3],
                    right[offset + 4],
                    right[offset + 5],
                    right[offset + 6],
                    right[offset + 7],
                ]);
                diff_word |= a ^ b;
                word_idx += 1;
            }
            return black_box(diff_word) == 0;
        }
        let mut difference: u8 = 0;
        let mut index: usize = 0;
        while index < left.len() {
            difference |= left[index] ^ right[index];
            index += 1;
        }
        black_box(difference) == 0
    }
}
