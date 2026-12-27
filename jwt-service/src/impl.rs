use super::*;

/// Inherent implementation of [`JwtConfig`].
impl JwtConfig {
    /// Creates a new JwtConfig instance.
    ///
    /// # Arguments
    ///
    /// - `S` - The secret key for signing tokens.
    /// - `u64` - Token validity duration in seconds.
    /// - `S` - The issuer identifier for the token.
    ///
    /// # Returns
    ///
    /// - `JwtConfig` - The configured JwtConfig instance.
    #[inline(always)]
    pub fn new<S>(secret: S, expiration_seconds: u64, issuer: S) -> Self
    where
        S: AsRef<str>,
    {
        Self {
            secret: secret.as_ref().to_string(),
            expiration_seconds,
            issuer: issuer.as_ref().to_string(),
        }
    }
}

/// Inherent implementation of [`JwtExtraJwtClaims`].
impl JwtExtraJwtClaims {
    /// Creates a new JwtExtraJwtClaims instance.
    ///
    /// # Arguments
    ///
    /// - `S` - The subject (user identifier).
    /// - `S` - The issuer.
    /// - `usize` - Expiration time as a Unix timestamp.
    /// - `usize` - Issued at time as a Unix timestamp.
    /// - `usize` - Not before time as a Unix timestamp.
    ///
    /// # Returns
    ///
    /// - `JwtExtraJwtClaims` - The created claims instance.
    #[inline(always)]
    pub fn new<S>(sub: S, iss: S, exp: usize, iat: usize, nbf: usize) -> Self
    where
        S: AsRef<str>,
    {
        Self {
            sub: sub.as_ref().to_string(),
            iss: iss.as_ref().to_string(),
            exp,
            iat,
            nbf,
        }
    }
}

/// Inherent implementation of [`JwtService`].
impl JwtService {
    /// Creates a new JwtService instance.
    ///
    /// # Arguments
    ///
    /// - `JwtConfig` - The JWT configuration.
    /// - `EncodingKey` - The encoding key for signing tokens.
    /// - `DecodingKey` - The decoding key for verifying tokens.
    /// - `Validation` - The validation settings for token verification.
    ///
    /// # Returns
    ///
    /// - `JwtService` - The created service instance.
    #[inline(always)]
    pub fn new(
        config: JwtConfig,
        encoding_key: EncodingKey,
        decoding_key: DecodingKey,
        validation: Validation,
    ) -> Self {
        Self {
            config,
            encoding_key,
            decoding_key,
            validation,
        }
    }
}

/// Inherent implementation of [`ExtraJwtClaims`].
impl ExtraJwtClaims {
    /// Creates a new ExtraJwtClaims instance.
    ///
    /// # Arguments
    ///
    /// - `S` - The subject (user identifier).
    /// - `S` - The issuer.
    /// - `usize` - Expiration time as a Unix timestamp.
    ///
    /// # Returns
    ///
    /// - `ExtraJwtClaims` - The created claims instance.
    #[inline(always)]
    pub fn new<S>(sub: S, iss: S, exp: usize) -> Self
    where
        S: AsRef<str>,
    {
        let now: usize = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as usize;
        Self {
            sub: sub.as_ref().to_string(),
            iss: iss.as_ref().to_string(),
            exp,
            iat: now,
            extra: HashMap::new(),
        }
    }
}

/// Display implementation for JwtValidationError.
impl Display for JwtValidationError {
    /// Formats the validation error for display.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Formatter for the output.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Result of the formatting operation.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expired => write!(f, "Token has expired"),
            Self::InvalidSignature => write!(f, "Invalid token signature"),
            Self::InvalidIssuer => write!(f, "Invalid token issuer"),
            Self::InvalidSubject => write!(f, "Invalid token subject"),
            Self::NotYetValid => write!(f, "Token is not yet valid"),
            Self::Malformed => write!(f, "Malformed token"),
            Self::Other(msg) => write!(f, "{msg}"),
        }
    }
}

/// Error trait implementation for JwtValidationError.
impl Error for JwtValidationError {}

/// Conversion from jsonwebtoken errors to JwtValidationError.
///
/// # Arguments
///
/// - `errors::Error` - The jsonwebtoken error to convert.
///
/// # Returns
///
/// - `JwtValidationError` - The corresponding validation error.
impl From<errors::Error> for JwtValidationError {
    /// Converts a jsonwebtoken error into a validation error.
    ///
    /// # Arguments
    ///
    /// - `errors::Error` - The jsonwebtoken error to convert.
    ///
    /// # Returns
    ///
    /// - `Self` - The corresponding validation error.
    fn from(error: errors::Error) -> Self {
        match error.kind() {
            errors::ErrorKind::ExpiredSignature => Self::Expired,
            errors::ErrorKind::InvalidSignature => Self::InvalidSignature,
            errors::ErrorKind::InvalidIssuer => Self::InvalidIssuer,
            errors::ErrorKind::InvalidSubject => Self::InvalidSubject,
            errors::ErrorKind::ImmatureSignature => Self::NotYetValid,
            _ => Self::Other(error.to_string()),
        }
    }
}

/// Implementation block for JwtConfig.
impl JwtConfig {
    /// Creates a new JwtConfig instance with the specified settings.
    ///
    /// # Arguments
    ///
    /// - `String` - The secret key for signing tokens.
    /// - `u64` - Token validity duration in seconds.
    /// - `String` - The issuer identifier for the token.
    ///
    /// # Returns
    ///
    /// - `JwtConfig` - The configured JwtConfig instance.
    #[inline(always)]
    pub fn with_settings(secret: String, expiration_seconds: u64, issuer: String) -> Self {
        Self {
            secret,
            expiration_seconds,
            issuer,
        }
    }
}

/// Conversion from JwtConfig to JwtService.
///
/// # Arguments
///
/// - `JwtConfig` - The JWT configuration to convert.
///
/// # Returns
///
/// - `JwtService` - The initialized JWT service.
impl From<JwtConfig> for JwtService {
    /// Builds a JWT service from its configuration.
    ///
    /// # Arguments
    ///
    /// - `JwtConfig` - The JWT configuration to convert.
    ///
    /// # Returns
    ///
    /// - `Self` - The initialized JWT service.
    fn from(config: JwtConfig) -> Self {
        let encoding_key: EncodingKey = EncodingKey::from_secret(config.get_secret().as_bytes())
            .unwrap_or_else(|_: errors::Error| EncodingKey::from_ed_der(&[]));
        let decoding_key: DecodingKey = DecodingKey::from_secret(config.get_secret().as_bytes())
            .unwrap_or_else(|_: errors::Error| DecodingKey::from_ed_der(&[]));
        let mut validation: Validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[config.get_issuer()]);
        Self::new(config, encoding_key, decoding_key, validation)
    }
}

/// Zero-copy `Visitor` implementation for `BorrowedStrVisitor`.
impl<'de> Visitor<'de> for BorrowedStrVisitor {
    type Value = BorrowedStr<'de>;

    /// Describes the expected string value.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting result.
    fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(EXPECTING_STRING)
    }

    /// Borrows an unescaped string slice directly from the JSON input without allocating.
    ///
    /// # Arguments
    ///
    /// - `&'de str` - Borrowed string slice.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, E>` - Borrowed string wrapper.
    #[inline(always)]
    fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(BorrowedStr(Cow::Borrowed(v)))
    }

    /// Clones an escaped string slice when zero-copy borrowing is not possible.
    ///
    /// # Arguments
    ///
    /// - `&str` - Temporary unescaped string slice.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, E>` - Owned string wrapper.
    #[inline(always)]
    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(BorrowedStr(Cow::Owned(String::from(v))))
    }
}

/// Zero-copy `Deserialize` implementation for `BorrowedStr`.
impl<'de> Deserialize<'de> for BorrowedStr<'de> {
    /// Deserializes a string borrowing directly from input whenever unescaped.
    ///
    /// # Arguments
    ///
    /// - `D` - Input deserializer.
    ///
    /// # Returns
    ///
    /// - `Result<Self, D::Error>` - Borrowed or owned string wrapper.
    #[inline(always)]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_str(BorrowedStrVisitor)
    }
}

/// Accessors for `SingleFieldSeed`.
impl<'a> SingleFieldSeed<'a> {
    /// Returns the target extra claim key slice.
    ///
    /// # Returns
    ///
    /// - `&'a str` - Target key name.
    #[inline(always)]
    fn get_target_key(&self) -> &'a str {
        self.target_key
    }
}

/// Accessors for `SingleFieldVisitor`.
impl<'a> SingleFieldVisitor<'a> {
    /// Returns the target extra claim key slice.
    ///
    /// # Returns
    ///
    /// - `&'a str` - Target key name.
    #[inline(always)]
    fn get_target_key(&self) -> &'a str {
        self.target_key
    }
}

/// Implementation of single-pass target extra claim deserialization seed.
impl<'de> DeserializeSeed<'de> for SingleFieldSeed<'_> {
    type Value = SingleFieldCapture<'de>;

    /// Deserializes a JSON claims object capturing only the target extra field.
    ///
    /// # Arguments
    ///
    /// - `D` - The serde deserializer over the decoded JSON payload.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, D::Error>` - Extracted validation fields and target value.
    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(SingleFieldVisitor {
            target_key: self.get_target_key(),
        })
    }
}

/// Visitor implementation for `SingleFieldVisitor`.
impl<'de> Visitor<'de> for SingleFieldVisitor<'_> {
    type Value = SingleFieldCapture<'de>;

    /// Describes the expected JSON object type.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting result.
    fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(EXPECTING_JWT_CLAIMS)
    }

    /// Scans the JSON claims map once, skipping all non-matching extra fields without allocation.
    ///
    /// # Arguments
    ///
    /// - `A` - Map access iterator.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, A::Error>` - Captured standard fields and optional target value.
    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut sub: Option<Cow<'de, str>> = None;
        let mut iss: Option<Cow<'de, str>> = None;
        let mut exp: usize = 0;
        let mut has_exp: bool = false;
        let mut has_iat: bool = false;
        let mut saw_aud: bool = false;
        let mut target_value: Option<Value> = None;
        let target_key: &str = self.get_target_key();
        while let Some(key) = map.next_key::<BorrowedStr<'de>>()? {
            let key_str: &str = key.0.as_ref();
            if key_str == CLAIM_SUB {
                if sub.is_some() {
                    return Err(de::Error::duplicate_field(CLAIM_SUB));
                }
                sub = Some(map.next_value::<BorrowedStr<'de>>()?.0);
            } else if key_str == CLAIM_ISS {
                if iss.is_some() {
                    return Err(de::Error::duplicate_field(CLAIM_ISS));
                }
                iss = Some(map.next_value::<BorrowedStr<'de>>()?.0);
            } else if key_str == CLAIM_EXP {
                if has_exp {
                    return Err(de::Error::duplicate_field(CLAIM_EXP));
                }
                exp = map.next_value::<usize>()?;
                has_exp = true;
            } else if key_str == CLAIM_IAT {
                if has_iat {
                    return Err(de::Error::duplicate_field(CLAIM_IAT));
                }
                let _: usize = map.next_value::<usize>()?;
                has_iat = true;
            } else if key_str == CLAIM_AUD {
                saw_aud = true;
                if key_str == target_key {
                    target_value = Some(map.next_value::<Value>()?);
                } else {
                    let _: IgnoredAny = map.next_value::<IgnoredAny>()?;
                }
            } else if key_str == target_key {
                target_value = Some(map.next_value::<Value>()?);
            } else {
                let _: IgnoredAny = map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(SingleFieldCapture {
            sub,
            iss,
            exp,
            has_exp,
            has_iat,
            saw_aud,
            target_value,
        })
    }
}

/// In-place buffer reuse helpers for batched [`JwtToken`] generation.
impl JwtToken {
    /// Prepares this token's internal string buffer to receive `len` ASCII bytes without reallocating when capacity suffices.
    ///
    /// # Arguments
    ///
    /// - `usize` - Exact byte length to be written into the token buffer.
    /// - `u64` - Updated expiration duration in seconds.
    ///
    /// # Returns
    ///
    /// - `*mut u8` - Mutable pointer to at least `len` writable bytes.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) fn prepare_reuse_ptr(&mut self, len: usize, expires_in: u64) -> *mut u8 {
        self.set_expires_in(expires_in);
        let tt_bytes: &[u8] = self.get_token_type().as_bytes();
        let is_bearer: bool = tt_bytes.len() == BEARER.len()
            && unsafe {
                let p: *const u8 = tt_bytes.as_ptr();
                u32::from_le(read_unaligned(p.cast::<u32>())) == BEARER_LO4
                    && u32::from_le(read_unaligned(p.add(2).cast::<u32>())) == BEARER_HI4
            };
        if !is_bearer {
            let tt: &mut String = self.get_mut_token_type();
            tt.clear();
            tt.push_str(BEARER);
        }
        let tok: &mut String = self.get_mut_token();
        if tok.capacity() < len {
            tok.clear();
            tok.reserve(len);
        }
        // SAFETY: Caller writes `len` valid ASCII UTF-8 bytes before calling `finish_reuse_len`.
        unsafe { tok.as_mut_vec().as_mut_ptr() }
    }

    /// Commits `len` valid ASCII UTF-8 bytes written via [`Self::prepare_reuse_ptr`].
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of initialized ASCII bytes written to the buffer.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    pub(crate) unsafe fn finish_reuse_len(&mut self, len: usize) {
        // SAFETY: Caller guarantees the first `len` bytes are valid ASCII UTF-8 within capacity.
        unsafe {
            self.get_mut_token().as_mut_vec().set_len(len);
        }
    }
}

/// Implementation block for [`StackJsonWriter`].
impl StackJsonWriter {
    /// Creates an empty stack-first JSON byte writer.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized writer with zero heap allocation.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            stack: [MaybeUninit::uninit(); STACK_JSON_BUF_LEN],
            len: 0,
            heap: Vec::new(),
        }
    }

    /// Appends `bytes` into the inline stack buffer, spilling to `heap` if capacity is exceeded.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Byte slice to append.
    #[inline(always)]
    pub(crate) fn push_bytes(&mut self, bytes: &[u8]) {
        let Self { stack, len, heap } = self;
        if heap.is_empty() && *len + bytes.len() <= STACK_JSON_BUF_LEN {
            // SAFETY: `*len + bytes.len() <= STACK_JSON_BUF_LEN`, so the destination range is in bounds.
            unsafe {
                copy_nonoverlapping(
                    bytes.as_ptr(),
                    stack.as_mut_ptr().cast::<u8>().add(*len),
                    bytes.len(),
                );
            }
            *len += bytes.len();
            return;
        }
        if heap.is_empty() {
            heap.reserve((*len + bytes.len()).max(STACK_JSON_BUF_LEN * 2));
            // SAFETY: `stack[..*len]` was initialized by previous inline writes.
            let prefix: &[u8] = unsafe { slice::from_raw_parts(stack.as_ptr().cast::<u8>(), *len) };
            heap.extend_from_slice(prefix);
        }
        heap.extend_from_slice(bytes);
    }

    /// Returns the currently written bytes as a contiguous slice.
    ///
    /// # Returns
    ///
    /// - `&[u8]` - Written JSON bytes.
    #[inline(always)]
    pub(crate) fn as_slice(&self) -> &[u8] {
        let Self { stack, len, heap } = self;
        if heap.is_empty() {
            // SAFETY: `stack[..*len]` was initialized by prior writes.
            unsafe { slice::from_raw_parts(stack.as_ptr().cast::<u8>(), *len) }
        } else {
            heap.as_slice()
        }
    }

    /// Removes the last written byte when non-empty.
    #[inline(always)]
    pub(crate) fn pop_last(&mut self) {
        let Self { len, heap, .. } = self;
        if heap.is_empty() {
            *len -= 1;
        } else {
            let _: Option<u8> = heap.pop();
        }
    }

    /// Appends a JSON-escaped string body into `self`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw UTF-8 string bytes.
    #[inline(always)]
    pub(crate) fn push_json_str_body(&mut self, bytes: &[u8]) {
        if JwtTlsScratch::needs_json_escape(bytes) {
            let mut esc: Vec<u8> = Vec::with_capacity(bytes.len() + 8);
            JwtTlsScratch::push_json_escaped(&mut esc, bytes);
            self.push_bytes(&esc);
        } else {
            self.push_bytes(bytes);
        }
    }

    /// Appends an ASCII decimal `usize` into `self`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Non-negative integer to format.
    #[inline(always)]
    pub(crate) fn push_usize(&mut self, value: usize) {
        let mut digits: [u8; 20] = [0u8; 20];
        let written: usize = JwtTlsScratch::write_usize_ascii_buf(&mut digits, value);
        self.push_bytes(&digits[..written]);
    }
}

/// `io::Write` implementation for [`StackJsonWriter`].
impl Write for StackJsonWriter {
    /// Appends `buf` to the stack-first buffer and reports all bytes written.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice.
    ///
    /// # Returns
    ///
    /// - `io::Result<usize>` - Number of bytes written (`buf.len()`).
    #[inline(always)]
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.push_bytes(buf);
        Ok(buf.len())
    }

    /// No-op flush for in-memory buffer.
    ///
    /// # Returns
    ///
    /// - `io::Result<()>` - Always `Ok(())`.
    #[inline(always)]
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reusable thread-local HS256 signing, verification, and base64url helper implementation.
impl JwtTlsScratch {
    /// Creates an empty thread-local scratch instance with pre-sized buffers.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized scratch instance.
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(target_arch = "aarch64")]
            anchor_ticks: 0,
            #[cfg(target_arch = "aarch64")]
            resync_ticks: 0,
            #[cfg(target_arch = "aarch64")]
            anchor_sec: 0,
            hmac_key_inline: [0u8; INLINE_HMAC_KEY_CAP],
            hmac_key_len: 0,
            hmac_key_heap: Vec::new(),
            hmac_ready: false,
            inner_state: [0u32; 8],
            outer_state: [0u32; 8],
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            // SAFETY: Zero-initializing NEON `uint32x4_t` registers is always valid on aarch64.
            hdr_w01_pre: unsafe {
                let z: uint32x4_t = vdupq_n_u32(0);
                (z, z, z, z)
            },
            last_exp: 0,
            last_now: 0,
            ts_tail_ready: false,
            ts_tail_buf: [0u8; JSON_TS_TAIL_BUF_LEN],
            ts_tail_len: 0,
            batch_prefix_kind: 0,
            batch_iss_buf: [0u8; INLINE_HMAC_KEY_CAP],
            batch_iss_len: 0,
            batch_exp: 0,
            batch_now: 0,
            batch_b64_prefix: [0u8; BATCH_B64_PREFIX_BUF_LEN],
            batch_b64_prefix_len: 0,
            batch_rem_raw: [0u8; 2],
            batch_rem_raw_len: 0,
            batch_prefix_byte_off: 0,
            batch_prefix_inner_state: [0u32; 8],
            batch_max_sub_len: 0,
            verify_prefix_bytes: [0u8; 160],
            verify_blk0_state: [0u32; 8],
            verify_blk1_state: [0u32; 8],
            verify_blk2_state: [0u32; 8],
            verify_prefix_blocks: 0,
            json_buf: Vec::with_capacity(INITIAL_SCRATCH_CAPACITY),
            payload_buf: Vec::with_capacity(INITIAL_SCRATCH_CAPACITY),
            fallback_hmac_slots: [FallbackHmacSlot {
                key_inline: [0u8; INLINE_HMAC_KEY_CAP],
                key_len: 0,
                ready: false,
                inner_state: [0u32; 8],
                outer_state: [0u32; 8],
                #[cfg(target_arch = "aarch64")]
                #[cfg(target_endian = "little")]
                #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                // SAFETY: Zero-initializing NEON `uint32x4_t` registers is always valid on aarch64.
                hdr_w01_pre: unsafe {
                    let z: uint32x4_t = vdupq_n_u32(0);
                    (z, z, z, z)
                },
            }; FALLBACK_HMAC_CACHE_SLOTS],
            fallback_hmac_next: 0,
        }
    }

    /// Re-anchors the per-thread monotonic hardware counter against `SystemTime::now()`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Observed hardware counter ticks.
    ///
    /// # Returns
    ///
    /// - `u64` - Whole Unix seconds since `UNIX_EPOCH`.
    #[cfg(target_arch = "aarch64")]
    #[cold]
    #[inline(never)]
    fn reanchor_clock_slow(&mut self, ticks: u64) -> u64 {
        let freq: u64 = read_hw_freq();
        let base_ns: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let sec: u64 = base_ns / NANOS_PER_SEC;
        let subsec_ns: u64 = base_ns - sec * NANOS_PER_SEC;
        let max_resync: u64 = (freq / 1_000).max(1);
        let rem_ns_to_sec: u64 = NANOS_PER_SEC - subsec_ns;
        let ticks_to_sec: u64 =
            (((rem_ns_to_sec as u128) * (freq as u128)) / (NANOS_PER_SEC as u128)) as u64;
        let Self {
            anchor_ticks,
            resync_ticks,
            anchor_sec,
            ..
        } = self;
        *anchor_ticks = ticks;
        *resync_ticks = max_resync.min(ticks_to_sec);
        *anchor_sec = sec;
        sec
    }

    /// Returns whole Unix seconds since `UNIX_EPOCH` using a 1ms-calibrated monotonic clock on `aarch64`.
    ///
    /// # Returns
    ///
    /// - `u64` - Whole Unix seconds since `UNIX_EPOCH`.
    #[inline(always)]
    pub(crate) fn cached_unix_sec(&mut self) -> u64 {
        #[cfg(target_arch = "aarch64")]
        {
            let ticks: u64 = read_hw_counter();
            let Self {
                anchor_ticks,
                resync_ticks,
                anchor_sec,
                ..
            } = self;
            if ticks.wrapping_sub(*anchor_ticks) < *resync_ticks {
                return *anchor_sec;
            }
            self.reanchor_clock_slow(ticks)
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        }
    }

    /// Returns a mutable reference to the reusable JSON buffer.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<u8>` - Mutable JSON buffer.
    #[inline(always)]
    fn get_mut_json_buf(&mut self) -> &mut Vec<u8> {
        &mut self.json_buf
    }

    /// Returns a reference to the reusable JSON buffer.
    ///
    /// # Returns
    ///
    /// - `&Vec<u8>` - JSON buffer reference.
    #[inline(always)]
    fn get_json_buf(&self) -> &Vec<u8> {
        &self.json_buf
    }

    /// Returns a mutable reference to the reusable decoded payload buffer.
    ///
    /// # Returns
    ///
    /// - `&mut Vec<u8>` - Mutable payload buffer.
    #[inline(always)]
    fn get_mut_payload_buf(&mut self) -> &mut Vec<u8> {
        &mut self.payload_buf
    }

    /// Returns a reference to the reusable decoded payload buffer.
    ///
    /// # Returns
    ///
    /// - `&Vec<u8>` - Payload buffer reference.
    #[inline(always)]
    fn get_payload_buf(&self) -> &Vec<u8> {
        &self.payload_buf
    }

    /// Recomputes and caches HS256 midstates on the cold cache-miss path.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes.
    #[cold]
    #[inline(never)]
    fn set_hmac_key_slow(&mut self, key_bytes: &[u8]) {
        let Self {
            hmac_key_inline,
            hmac_key_len,
            hmac_key_heap,
            hmac_ready,
            inner_state,
            outer_state,
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            hdr_w01_pre,
            batch_prefix_kind,
            verify_prefix_blocks,
            ..
        } = self;
        let (inner, outer): ([u32; 8], [u32; 8]) = hmac_sha256_midstate(key_bytes);
        let len: usize = key_bytes.len();
        if len <= INLINE_HMAC_KEY_CAP {
            hmac_key_inline[..len].copy_from_slice(key_bytes);
            hmac_key_heap.clear();
        } else {
            hmac_key_heap.clear();
            hmac_key_heap.extend_from_slice(key_bytes);
        }
        *hmac_key_len = len;
        *inner_state = inner;
        *outer_state = outer;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        // SAFETY: ARMv8 `sha2` is guaranteed on this target and `HS256_HEADER_PREFIX` has 37 >= 32 bytes.
        unsafe {
            let in_abcd: uint32x4_t = vld1q_u32(inner_state.as_ptr());
            let in_efgh: uint32x4_t = vld1q_u32(inner_state.as_ptr().add(4));
            *hdr_w01_pre = sha256_precompute_w01_aarch64(
                (in_abcd, in_efgh),
                HS256_HEADER_PREFIX.as_ptr(),
                black_box(SHA256_K.as_ptr()),
            );
        }
        *hmac_ready = true;
        *batch_prefix_kind = 0;
        *verify_prefix_blocks = 0;
    }

    /// Formats a `usize` as ASCII decimal digits directly into a stack slice and returns bytes written.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8]` - Destination slice with at least 20 writable bytes.
    /// - `usize` - Non-negative integer to format.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII digit bytes written.
    #[inline(always)]
    fn write_usize_ascii_buf(dst: &mut [u8], mut value: usize) -> usize {
        let mut digits: [u8; 20] = [0u8; 20];
        let mut pos: usize = 20;
        while value >= 100 {
            let pair_idx: usize = (value % 100) * 2;
            value /= 100;
            pos -= 2;
            digits[pos] = DIGIT_PAIRS[pair_idx];
            digits[pos + 1] = DIGIT_PAIRS[pair_idx + 1];
        }
        if value >= 10 {
            let pair_idx: usize = value * 2;
            pos -= 2;
            digits[pos] = DIGIT_PAIRS[pair_idx];
            digits[pos + 1] = DIGIT_PAIRS[pair_idx + 1];
        } else {
            pos -= 1;
            digits[pos] = ASCII_DIGIT_ZERO + (value as u8);
        }
        let len: usize = 20 - pos;
        dst[..len].copy_from_slice(&digits[pos..]);
        len
    }

    /// Reformats the cached `","exp":<exp>,"iat":<now>,"nbf":<now>}` JSON tail on the cold path.
    ///
    /// # Arguments
    ///
    /// - `usize` - Expiration Unix timestamp.
    /// - `usize` - Issued-at and not-before Unix timestamp.
    #[cold]
    #[inline(never)]
    fn set_ts_tail_slow(&mut self, exp: usize, now: usize) {
        let Self {
            last_exp,
            last_now,
            ts_tail_ready,
            ts_tail_buf,
            ts_tail_len,
            ..
        } = self;
        let mut off: usize = 0;
        ts_tail_buf[off..off + JSON_EXP_PREFIX.len()].copy_from_slice(JSON_EXP_PREFIX);
        off += JSON_EXP_PREFIX.len();
        off += Self::write_usize_ascii_buf(&mut ts_tail_buf[off..], exp);
        ts_tail_buf[off..off + JSON_IAT_PREFIX.len()].copy_from_slice(JSON_IAT_PREFIX);
        off += JSON_IAT_PREFIX.len();
        let now_start: usize = off;
        let now_len: usize = Self::write_usize_ascii_buf(&mut ts_tail_buf[off..], now);
        off += now_len;
        ts_tail_buf[off..off + JSON_NBF_PREFIX.len()].copy_from_slice(JSON_NBF_PREFIX);
        off += JSON_NBF_PREFIX.len();
        ts_tail_buf.copy_within(now_start..now_start + now_len, off);
        off += now_len;
        ts_tail_buf[off] = JSON_CLOSE_BRACE;
        off += 1;
        *last_exp = exp;
        *last_now = now;
        *ts_tail_len = off;
        *ts_tail_ready = true;
    }

    /// Ensures the cached HS256 midstates match `key_bytes` and returns `(inner_state, outer_state)`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes.
    ///
    /// # Returns
    ///
    /// - `(&[u32; 8], &[u32; 8])` - Cached inner and outer midstates.
    #[inline(always)]
    fn get_or_init_hmac_states(&mut self, key_bytes: &[u8]) -> (&[u32; 8], &[u32; 8]) {
        let len: usize = key_bytes.len();
        let hit: bool = {
            let Self {
                hmac_key_inline,
                hmac_key_len,
                hmac_key_heap,
                hmac_ready,
                ..
            } = self;
            if *hmac_ready && *hmac_key_len == len {
                if len <= INLINE_HMAC_KEY_CAP {
                    bytes_eq_inline(&hmac_key_inline[..len], key_bytes)
                } else {
                    hmac_key_heap.as_slice() == key_bytes
                }
            } else {
                false
            }
        };
        if !hit {
            self.set_hmac_key_slow(key_bytes);
        }
        let Self {
            inner_state,
            outer_state,
            ..
        } = self;
        (inner_state, outer_state)
    }

    /// Computes the canonical 43-byte Base64URL HS256 signature for `message` directly into `out_ptr`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes.
    /// - `&[u8]` - Signing input (`header_b64.payload_b64`).
    /// - `*mut u8` - Destination pointer with at least 43 writable bytes.
    #[inline(always)]
    unsafe fn sign_hs256_b64_into(&mut self, key_bytes: &[u8], message: &[u8], out_ptr: *mut u8) {
        let _: (&[u32; 8], &[u32; 8]) = self.get_or_init_hmac_states(key_bytes);
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let Self {
                inner_state,
                outer_state,
                hdr_w01_pre,
                ..
            } = self;
            // SAFETY: Caller guarantees 43 writable bytes at `out_ptr` and `message` starts with `HS256_HEADER_PREFIX`.
            unsafe {
                hmac_sha256_b64_into_hdr_aarch64(
                    inner_state,
                    hdr_w01_pre,
                    outer_state,
                    message,
                    out_ptr,
                );
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        {
            let Self {
                inner_state,
                outer_state,
                ..
            } = self;
            // SAFETY: Caller guarantees 43 writable bytes at `out_ptr`.
            unsafe {
                hmac_sha256_b64_into(inner_state, outer_state, message, out_ptr);
            }
        }
    }

    /// Verifies `message` against candidate 43-byte Base64URL `sig_b64` using cached HS256 midstates.
    ///
    /// Returns `Ok(true)` when verified, `Ok(false)` when `sig_b64` is malformed Base64URL or `payload_b64`
    /// contains an unexpected `.` delimiter so caller falls back to `jsonwebtoken::decode`, or
    /// `Err(InvalidSignature)` on valid Base64URL mismatch.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes.
    /// - `&[u8]` - Signed input (`header_b64.payload_b64`).
    /// - `&[u8]` - Payload segment (`payload_b64`) checked lazily on signature mismatch.
    /// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature bytes.
    ///
    /// # Returns
    ///
    /// - `Result<bool, JwtValidationError>` - Verification result.
    #[inline(always)]
    fn verify_hs256_b64(
        &mut self,
        key_bytes: &[u8],
        message: &[u8],
        payload_b64: &[u8],
        sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
    ) -> Result<bool, JwtValidationError> {
        let _: (&[u32; 8], &[u32; 8]) = self.get_or_init_hmac_states(key_bytes);
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        // SAFETY: ARMv8 `sha2` is guaranteed on this target and `message` starts with `HS256_HEADER_PREFIX`.
        let verified: bool =
            unsafe { hmac_sha256_verify_b64_cached_aarch64(self, message, sig_b64) };
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        let verified: bool = hmac_sha256_verify_b64_cached_portable(self, message, sig_b64);
        if verified {
            return Ok(true);
        }
        if !is_valid_b64url_sig_43(sig_b64) || contains_byte_fast(payload_b64, JWT_DOT_BYTE) {
            return Ok(false);
        }
        Err(JwtValidationError::InvalidSignature)
    }

    /// Verifies `message` against `sig_b64` using a dedicated 4-slot fallback HMAC midstate cache without evicting the primary key cache.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Fallback secret key bytes.
    /// - `&[u8]` - Signing input (`header_b64.payload_b64`).
    /// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` iff the fallback key verifies the signature in constant time.
    #[inline]
    fn verify_hs256_fallback_key(
        &mut self,
        key_bytes: &[u8],
        message: &[u8],
        sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
    ) -> bool {
        let len: usize = key_bytes.len();
        if len <= INLINE_HMAC_KEY_CAP {
            let Self {
                fallback_hmac_slots,
                fallback_hmac_next,
                ..
            } = self;
            let mut slot_idx: usize = FALLBACK_HMAC_CACHE_SLOTS;
            let mut i: usize = 0;
            while i < FALLBACK_HMAC_CACHE_SLOTS {
                let slot: &FallbackHmacSlot = &fallback_hmac_slots[i];
                if slot.ready
                    && slot.key_len == len
                    && bytes_eq_inline(&slot.key_inline[..len], key_bytes)
                {
                    slot_idx = i;
                    break;
                }
                i += 1;
            }
            if slot_idx == FALLBACK_HMAC_CACHE_SLOTS {
                slot_idx = *fallback_hmac_next;
                *fallback_hmac_next = (slot_idx + 1) % FALLBACK_HMAC_CACHE_SLOTS;
                let (inner, outer): ([u32; 8], [u32; 8]) = hmac_sha256_midstate(key_bytes);
                let slot: &mut FallbackHmacSlot = &mut fallback_hmac_slots[slot_idx];
                slot.key_inline[..len].copy_from_slice(key_bytes);
                slot.key_len = len;
                slot.inner_state = inner;
                slot.outer_state = outer;
                #[cfg(target_arch = "aarch64")]
                #[cfg(target_endian = "little")]
                #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                // SAFETY: ARMv8 `sha2` is guaranteed on this target and `HS256_HEADER_PREFIX` has 37 >= 32 bytes.
                unsafe {
                    let in_abcd: uint32x4_t = vld1q_u32(slot.inner_state.as_ptr());
                    let in_efgh: uint32x4_t = vld1q_u32(slot.inner_state.as_ptr().add(4));
                    slot.hdr_w01_pre = sha256_precompute_w01_aarch64(
                        (in_abcd, in_efgh),
                        HS256_HEADER_PREFIX.as_ptr(),
                        black_box(SHA256_K.as_ptr()),
                    );
                }
                slot.ready = true;
            }
            let slot: &FallbackHmacSlot = &fallback_hmac_slots[slot_idx];
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            // SAFETY: ARMv8 `sha2` is guaranteed on this target and `message` starts with `HS256_HEADER_PREFIX`.
            return unsafe {
                hmac_sha256_verify_b64_hdr_aarch64(
                    &slot.inner_state,
                    &slot.hdr_w01_pre,
                    &slot.outer_state,
                    message,
                    sig_b64,
                )
            };
            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
            #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
            return hmac_sha256_verify_b64(&slot.inner_state, &slot.outer_state, message, sig_b64);
        }
        let (inner, outer): ([u32; 8], [u32; 8]) = hmac_sha256_midstate(key_bytes);
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        // SAFETY: ARMv8 `sha2` is guaranteed on this target.
        return unsafe { hmac_sha256_verify_b64_raw_aarch64(&inner, &outer, message, sig_b64) };
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        hmac_sha256_verify_b64(&inner, &outer, message, sig_b64)
    }

    /// Encodes raw JSON `payload_json` into a signed HS256 JWT string.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Serialized JSON claims bytes.
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `String` - Complete `header.payload.signature` JWT string.
    #[inline(always)]
    fn finalize_hs256_slice(&mut self, payload_json: &[u8], key: &EncodingKey) -> String {
        let payload_b64_len: usize = Self::b64url_encoded_len(payload_json.len());
        let signed_len: usize = HS256_HEADER_PREFIX.len() + payload_b64_len;
        let total_len: usize = signed_len + 1 + HS256_SIGNATURE_B64_LEN;
        let mut out: Vec<u8> = Vec::with_capacity(total_len);
        let dst: *mut u8 = out.as_mut_ptr();
        // SAFETY: `out` has capacity `total_len`; all writes stay strictly within `0..total_len`.
        unsafe {
            copy_nonoverlapping(HS256_HEADER_PREFIX.as_ptr(), dst, HS256_HEADER_PREFIX.len());
            b64url_encode_raw(payload_json, dst.add(HS256_HEADER_PREFIX.len()));
            out.set_len(signed_len);
            *dst.add(signed_len) = JWT_DOT_BYTE;
            self.sign_hs256_b64_into(key.as_bytes(), &out, dst.add(signed_len + 1));
            out.set_len(total_len);
            String::from_utf8_unchecked(out)
        }
    }

    /// Encodes the serialized JSON currently in `json_buf` into a signed HS256 JWT string.
    ///
    /// # Arguments
    ///
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `String` - Complete `header.payload.signature` JWT string.
    #[inline(always)]
    fn finalize_hs256_token(&mut self, key: &EncodingKey) -> String {
        let json_len: usize = self.get_json_buf().len();
        let payload_b64_len: usize = Self::b64url_encoded_len(json_len);
        let signed_len: usize = HS256_HEADER_PREFIX.len() + payload_b64_len;
        let total_len: usize = signed_len + 1 + HS256_SIGNATURE_B64_LEN;
        let mut out: Vec<u8> = Vec::with_capacity(total_len);
        let dst: *mut u8 = out.as_mut_ptr();
        // SAFETY: `out` has capacity `total_len`; all writes stay strictly within `0..total_len`.
        unsafe {
            copy_nonoverlapping(HS256_HEADER_PREFIX.as_ptr(), dst, HS256_HEADER_PREFIX.len());
            b64url_encode_raw(self.get_json_buf(), dst.add(HS256_HEADER_PREFIX.len()));
            out.set_len(signed_len);
            *dst.add(signed_len) = JWT_DOT_BYTE;
            self.sign_hs256_b64_into(key.as_bytes(), &out, dst.add(signed_len + 1));
            out.set_len(total_len);
        }
        if self.get_json_buf().capacity() > MAX_RETAINED_SCRATCH_CAPACITY {
            let buf: &mut Vec<u8> = self.get_mut_json_buf();
            buf.clear();
            buf.shrink_to(INITIAL_SCRATCH_CAPACITY);
        }
        // SAFETY: Header prefix, Base64URL payload, dot, and Base64URL signature are pure ASCII.
        unsafe { String::from_utf8_unchecked(out) }
    }

    /// Appends `bytes` as JSON-escaped string contents into `out`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination JSON byte buffer.
    /// - `&[u8]` - Raw UTF-8 string bytes.
    fn push_json_escaped(out: &mut Vec<u8>, bytes: &[u8]) {
        let mut chunk_start: usize = 0;
        let mut idx: usize = 0;
        let len: usize = bytes.len();
        while idx < len {
            let b: u8 = bytes[idx];
            if b == JSON_QUOTE || b == JSON_BACKSLASH {
                out.extend_from_slice(&bytes[chunk_start..idx]);
                out.push(JSON_BACKSLASH);
                out.push(b);
                chunk_start = idx + 1;
            } else if b < JSON_CONTROL_LIMIT {
                out.extend_from_slice(&bytes[chunk_start..idx]);
                out.extend_from_slice(JSON_UNICODE_ESCAPE_PREFIX);
                out.push(HEX_LOWER[(b >> 4) as usize]);
                out.push(HEX_LOWER[(b & 0x0f) as usize]);
                chunk_start = idx + 1;
            }
            idx += 1;
        }
        out.extend_from_slice(&bytes[chunk_start..len]);
    }

    /// Encodes standard claims on the cold fallback path (long payloads or strings needing JSON escaping).
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject claim.
    /// - `&str` - Issuer claim.
    /// - `usize` - Expiration timestamp.
    /// - `usize` - Issued-at and not-before timestamp.
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `String` - Encoded JWT string.
    #[cold]
    #[inline(never)]
    fn encode_standard_hs256_slow(
        &mut self,
        sub: &str,
        iss: &str,
        exp: usize,
        now: usize,
        key: &EncodingKey,
    ) -> String {
        let sub_bytes: &[u8] = sub.as_bytes();
        let iss_bytes: &[u8] = iss.as_bytes();
        let buf: &mut Vec<u8> = self.get_mut_json_buf();
        buf.clear();
        buf.reserve(sub_bytes.len() + iss_bytes.len() + 96);
        buf.extend_from_slice(JSON_SUB_PREFIX);
        Self::push_json_escaped(buf, sub_bytes);
        buf.extend_from_slice(JSON_ISS_PREFIX);
        Self::push_json_escaped(buf, iss_bytes);
        buf.extend_from_slice(JSON_EXP_PREFIX);
        Self::push_usize_ascii(buf, exp);
        buf.extend_from_slice(JSON_IAT_PREFIX);
        Self::push_usize_ascii(buf, now);
        buf.extend_from_slice(JSON_NBF_PREFIX);
        Self::push_usize_ascii(buf, now);
        buf.push(JSON_CLOSE_BRACE);
        self.finalize_hs256_token(key)
    }

    /// Encodes standard claims without intermediate String allocations and signs with HS256.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject claim.
    /// - `&str` - Issuer claim.
    /// - `usize` - Expiration timestamp.
    /// - `usize` - Issued-at and not-before timestamp.
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `String` - Encoded JWT string.
    #[inline(always)]
    pub(crate) fn encode_standard_hs256(
        &mut self,
        sub: &str,
        iss: &str,
        exp: usize,
        now: usize,
        key: &EncodingKey,
    ) -> String {
        let sub_bytes: &[u8] = sub.as_bytes();
        let iss_bytes: &[u8] = iss.as_bytes();
        let cached_iss_ok: bool = {
            let Self {
                batch_prefix_kind,
                batch_iss_buf,
                batch_iss_len,
                ..
            } = self;
            *batch_prefix_kind == 1
                && *batch_iss_len == iss_bytes.len()
                && bytes_eq_inline(&batch_iss_buf[..iss_bytes.len()], iss_bytes)
        };
        if JSON_ISS_FIRST_PREFIX.len()
            + iss_bytes.len()
            + JSON_TS_TAIL_BUF_LEN
            + JSON_SUB_LAST_PREFIX.len()
            + sub_bytes.len()
            + JSON_SUB_LAST_SUFFIX.len()
            <= STACK_JSON_BUF_LEN
            && !Self::needs_json_escape(sub_bytes)
            && (cached_iss_ok || !Self::needs_json_escape(iss_bytes))
        {
            let (
                prefix_inner_state,
                outer_state,
                prefix_byte_off,
                b64_prefix_len,
                rem_raw_len,
                _,
            ): ([u32; 8], [u32; 8], usize, usize, usize, usize) =
                self.prepare_batch_prefix_template(iss_bytes, exp, now, key);
            let tail_raw_len: usize = rem_raw_len + sub_bytes.len() + JSON_SUB_LAST_SUFFIX.len();
            let tail_b64_len: usize = Self::b64url_encoded_len(tail_raw_len);
            let signed_len: usize = b64_prefix_len + tail_b64_len;
            let total_len: usize = signed_len + 1 + HS256_SIGNATURE_B64_LEN;
            let mut tail_raw: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
            let mut out: Vec<u8> = Vec::with_capacity(total_len);
            let dst: *mut u8 = out.as_mut_ptr();
            let Self {
                batch_b64_prefix,
                batch_rem_raw,
                ..
            } = self;
            // SAFETY: `b64_prefix_len >= 37`, `tail_raw_len <= STACK_JSON_BUF_LEN`, and `out` has capacity `total_len`.
            unsafe {
                copy_prefix_bytes_inline(batch_b64_prefix.as_ptr(), dst, b64_prefix_len);
                let tp: *mut u8 = tail_raw.as_mut_ptr().cast::<u8>();
                let mut r: usize = 0;
                while r < rem_raw_len {
                    *tp.add(r) = *batch_rem_raw.get_unchecked(r);
                    r += 1;
                }
                copy_short_bytes(sub_bytes.as_ptr(), tp.add(rem_raw_len), sub_bytes.len());
                copy_nonoverlapping(
                    JSON_SUB_LAST_SUFFIX.as_ptr(),
                    tp.add(rem_raw_len + sub_bytes.len()),
                    JSON_SUB_LAST_SUFFIX.len(),
                );
                let tail_slice: &[u8] = slice::from_raw_parts(tp, tail_raw_len);
                b64url_encode_raw(tail_slice, dst.add(b64_prefix_len));
                out.set_len(signed_len);
                *dst.add(signed_len) = JWT_DOT_BYTE;
                #[cfg(target_arch = "aarch64")]
                #[cfg(target_endian = "little")]
                #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                hmac_sha256_b64_into_prefixed_aarch64(
                    &prefix_inner_state,
                    &outer_state,
                    &out,
                    prefix_byte_off,
                    dst.add(signed_len + 1),
                );
                #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                hmac_sha256_b64_into_prefixed_portable(
                    &prefix_inner_state,
                    &outer_state,
                    &out,
                    prefix_byte_off,
                    dst.add(signed_len + 1),
                );
                out.set_len(total_len);
                return String::from_utf8_unchecked(out);
            }
        }
        self.encode_standard_hs256_slow(sub, iss, exp, now, key)
    }

    /// Prepares or reuses the Base64URL header+payload prefix and pre-absorbed inner SHA-256 midstate in `batch_b64_prefix`.
    ///
    /// Places constant claims (`iss`, `exp`, `iat`, `nbf`) ahead of `sub` (`{"iss":"...","exp":...,"iat":...,"nbf":...,"sub":"`)
    /// so the leading 64/128-byte SHA-256 blocks are identical across all subjects and compressed once per batch.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Unescaped issuer byte slice.
    /// - `usize` - Expiration Unix timestamp.
    /// - `usize` - Shared issued-at and not-before timestamp.
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `([u32; 8], [u32; 8], usize, usize, usize, usize)` - `(prefix_inner_state, outer_state, prefix_byte_off, b64_prefix_len, rem_raw_len, max_sub_len)`.
    #[inline]
    fn prepare_batch_prefix_template(
        &mut self,
        iss_bytes: &[u8],
        exp: usize,
        now: usize,
        key: &EncodingKey,
    ) -> ([u32; 8], [u32; 8], usize, usize, usize, usize) {
        let (inner_state, outer_state): ([u32; 8], [u32; 8]) = {
            let (inner, outer): (&[u32; 8], &[u32; 8]) =
                self.get_or_init_hmac_states(key.as_bytes());
            (*inner, *outer)
        };
        let iss_len: usize = iss_bytes.len();
        if iss_len <= INLINE_HMAC_KEY_CAP {
            let Self {
                batch_prefix_kind,
                batch_iss_buf,
                batch_iss_len,
                batch_exp,
                batch_now,
                batch_b64_prefix_len,
                batch_rem_raw_len,
                batch_prefix_byte_off,
                batch_prefix_inner_state,
                batch_max_sub_len,
                ..
            } = self;
            if *batch_prefix_kind == 1
                && *batch_iss_len == iss_len
                && ((*batch_exp ^ exp) | (*batch_now ^ now)) == 0
                && bytes_eq_inline(&batch_iss_buf[..iss_len], iss_bytes)
            {
                return (
                    *batch_prefix_inner_state,
                    outer_state,
                    *batch_prefix_byte_off,
                    *batch_b64_prefix_len,
                    *batch_rem_raw_len,
                    *batch_max_sub_len,
                );
            }
        }
        let tail_hit: bool = {
            let Self {
                last_exp,
                last_now,
                ts_tail_ready,
                ..
            } = self;
            *ts_tail_ready && ((*last_exp ^ exp) | (*last_now ^ now)) == 0
        };
        if !tail_hit {
            self.set_ts_tail_slow(exp, now);
        }
        let mut raw_prefix: [u8; STACK_JSON_BUF_LEN] = [0u8; STACK_JSON_BUF_LEN];
        let raw_prefix_len: usize = {
            let Self {
                ts_tail_buf,
                ts_tail_len,
                ..
            } = self;
            let ts_no_brace_len: usize = *ts_tail_len - 1;
            let mut off: usize = 0;
            // SAFETY: Caller verified `raw_prefix_len + JSON_SUB_LAST_SUFFIX.len() <= STACK_JSON_BUF_LEN`.
            unsafe {
                let dst: *mut u8 = raw_prefix.as_mut_ptr();
                copy_nonoverlapping(
                    JSON_ISS_FIRST_PREFIX.as_ptr(),
                    dst,
                    JSON_ISS_FIRST_PREFIX.len(),
                );
                off += JSON_ISS_FIRST_PREFIX.len();
                copy_short_bytes(iss_bytes.as_ptr(), dst.add(off), iss_bytes.len());
                off += iss_bytes.len();
                copy_short_bytes(ts_tail_buf.as_ptr(), dst.add(off), ts_no_brace_len);
                off += ts_no_brace_len;
                copy_nonoverlapping(
                    JSON_SUB_LAST_PREFIX.as_ptr(),
                    dst.add(off),
                    JSON_SUB_LAST_PREFIX.len(),
                );
                off += JSON_SUB_LAST_PREFIX.len();
            }
            off
        };
        let aligned_raw_len: usize = (raw_prefix_len / 3) * 3;
        let rem_raw_len: usize = raw_prefix_len - aligned_raw_len;
        let mut rem_raw_local: [u8; 2] = [0u8; 2];
        let mut r: usize = 0;
        while r < rem_raw_len {
            rem_raw_local[r] = raw_prefix[aligned_raw_len + r];
            r += 1;
        }
        let aligned_b64_len: usize = (aligned_raw_len / 3) * 4;
        let b64_prefix_len: usize = HS256_HEADER_PREFIX.len() + aligned_b64_len;
        let Self {
            batch_prefix_kind,
            batch_iss_buf,
            batch_iss_len,
            batch_exp,
            batch_now,
            batch_b64_prefix,
            batch_b64_prefix_len,
            batch_rem_raw,
            batch_rem_raw_len,
            batch_prefix_byte_off,
            batch_prefix_inner_state,
            batch_max_sub_len,
            ..
        } = self;
        // SAFETY: `b64_prefix_len <= BATCH_B64_PREFIX_BUF_LEN` and `aligned_raw_len` is a multiple of 3.
        unsafe {
            copy_nonoverlapping(
                HS256_HEADER_PREFIX.as_ptr(),
                batch_b64_prefix.as_mut_ptr(),
                HS256_HEADER_PREFIX.len(),
            );
            b64url_encode_raw(
                &raw_prefix[..aligned_raw_len],
                batch_b64_prefix.as_mut_ptr().add(HS256_HEADER_PREFIX.len()),
            );
        }
        let (prefix_inner_state, prefix_byte_off): ([u32; 8], usize) =
            sha256_absorb_prefix_blocks(&inner_state, &batch_b64_prefix[..b64_prefix_len]);
        let max_sub_len: usize = STACK_JSON_BUF_LEN - raw_prefix_len - JSON_SUB_LAST_SUFFIX.len();
        *batch_b64_prefix_len = b64_prefix_len;
        *batch_rem_raw = rem_raw_local;
        *batch_rem_raw_len = rem_raw_len;
        *batch_prefix_byte_off = prefix_byte_off;
        *batch_prefix_inner_state = prefix_inner_state;
        *batch_max_sub_len = max_sub_len;
        if iss_len <= INLINE_HMAC_KEY_CAP {
            batch_iss_buf[..iss_len].copy_from_slice(iss_bytes);
            *batch_iss_len = iss_len;
            *batch_exp = exp;
            *batch_now = now;
            *batch_prefix_kind = 1;
        } else {
            *batch_prefix_kind = 0;
        }
        (
            prefix_inner_state,
            outer_state,
            prefix_byte_off,
            b64_prefix_len,
            rem_raw_len,
            max_sub_len,
        )
    }

    /// Encodes a batch of standard HS256 JWT tokens into `out` using pre-hashed constant prefix blocks and 4-way SHA-2.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of subject identifiers.
    /// - `&JwtConfig` - JWT configuration supplying issuer and expiration duration.
    /// - `usize` - Shared issued-at and not-before timestamp.
    /// - `&EncodingKey` - HMAC encoding key.
    /// - `&mut Vec<JwtToken>` - Destination vector cleared and populated in input order.
    #[inline]
    pub(crate) fn encode_standard_hs256_batch_into<S>(
        &mut self,
        subjects: &[S],
        config: &JwtConfig,
        now: usize,
        key: &EncodingKey,
        out: &mut Vec<JwtToken>,
    ) where
        S: AsRef<str>,
    {
        let expiration_seconds: u64 = config.get_expiration_seconds();
        let exp: usize = now + expiration_seconds as usize;
        let iss: &str = config.get_issuer().as_str();
        let len: usize = subjects.len();
        let iss_bytes: &[u8] = iss.as_bytes();
        let iss_fast: bool = !Self::needs_json_escape(iss_bytes)
            && JSON_ISS_FIRST_PREFIX.len()
                + iss_bytes.len()
                + JSON_TS_TAIL_BUF_LEN
                + JSON_SUB_LAST_PREFIX.len()
                + JSON_SUB_LAST_SUFFIX.len()
                <= STACK_JSON_BUF_LEN;
        if !iss_fast || len < 4 {
            out.clear();
            for subject in subjects {
                let token: String =
                    self.encode_standard_hs256(subject.as_ref(), iss, exp, now, key);
                out.push(JwtToken {
                    token,
                    token_type: clone_short_str(BEARER),
                    expires_in: expiration_seconds,
                });
            }
            return;
        }
        let (
            prefix_inner_state,
            outer_state,
            prefix_byte_off,
            b64_prefix_len,
            rem_raw_len,
            max_sub_len,
        ): ([u32; 8], [u32; 8], usize, usize, usize, usize) =
            self.prepare_batch_prefix_template(iss_bytes, exp, now, key);
        let mut i: usize = 0;
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        {
            let Self {
                batch_b64_prefix,
                batch_rem_raw,
                ..
            } = self;
            let prefix_rem: usize = b64_prefix_len - prefix_byte_off;
            if (16..32).contains(&prefix_rem) {
                let first_sub_len: usize = subjects[0].as_ref().len();
                let first_raw_l: usize = rem_raw_len + first_sub_len + JSON_SUB_LAST_SUFFIX.len();
                let first_enc_len: usize = Self::b64url_encoded_len(first_raw_l);
                if first_sub_len >= 16 && first_raw_l <= 24 && prefix_rem + first_enc_len < 56 {
                    // SAFETY: ARMv8 `sha2` is guaranteed on this target and all preconditions are verified above.
                    i = unsafe {
                        encode_sign_tokens_uniform_w0_short56_aarch64(
                            subjects,
                            (&prefix_inner_state, &outer_state),
                            (
                                batch_b64_prefix,
                                batch_rem_raw,
                                prefix_byte_off,
                                b64_prefix_len,
                                rem_raw_len,
                            ),
                            (first_sub_len, expiration_seconds),
                            out,
                        )
                    };
                    if i == len {
                        out.truncate(i);
                        return;
                    }
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        #[cfg(any(target_feature = "sha", not(debug_assertions)))]
        {
            let Self {
                batch_b64_prefix,
                batch_rem_raw,
                ..
            } = self;
            let prefix_rem: usize = b64_prefix_len - prefix_byte_off;
            if (16..32).contains(&prefix_rem) && x86_sha_available() {
                let first_sub_len: usize = subjects[0].as_ref().len();
                let first_raw_l: usize = rem_raw_len + first_sub_len + JSON_SUB_LAST_SUFFIX.len();
                let first_enc_len: usize = Self::b64url_encoded_len(first_raw_l);
                if first_sub_len > 0 && first_raw_l <= 30 && prefix_rem + first_enc_len < 56 {
                    // SAFETY: `x86_sha_available()` confirmed Intel SHA-NI + SSE4.1 and all length bounds are verified above.
                    i = unsafe {
                        encode_sign_tokens_uniform_w0_short56_x86_sha(
                            subjects,
                            (&prefix_inner_state, &outer_state),
                            (
                                batch_b64_prefix,
                                batch_rem_raw,
                                prefix_byte_off,
                                b64_prefix_len,
                                rem_raw_len,
                            ),
                            (first_sub_len, expiration_seconds),
                            out,
                        )
                    };
                    if i == len {
                        out.truncate(i);
                        return;
                    }
                }
            }
        }
        let mut b64_prefix: [u8; BATCH_B64_PREFIX_BUF_LEN] = [0u8; BATCH_B64_PREFIX_BUF_LEN];
        let rem_raw: [u8; 2] = {
            let Self {
                batch_b64_prefix,
                batch_rem_raw,
                ..
            } = self;
            // SAFETY: `b64_prefix_len >= 37 >= 32` and `<= BATCH_B64_PREFIX_BUF_LEN`.
            unsafe {
                copy_prefix_bytes_inline(
                    batch_b64_prefix.as_ptr(),
                    b64_prefix.as_mut_ptr(),
                    b64_prefix_len,
                );
            }
            *batch_rem_raw
        };
        let mut tail_chunk_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
            [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
        let tail_ptr: *mut u8 = tail_chunk_buf.as_mut_ptr().cast::<u8>();
        // SAFETY: `rem_raw_len <= 2 <= STACK_JSON_BUF_LEN`.
        unsafe {
            let mut r: usize = 0;
            while r < rem_raw_len {
                *tail_ptr.add(r) = rem_raw[r];
                r += 1;
            }
        }
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        let (w012_pre, w01_pre, b64_enc_luts): (
            Option<Sha256W012Pre>,
            Option<Sha256W01Pre>,
            NeonB64EncodeLuts,
        ) = unsafe {
            let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
            let in_abcd: uint32x4_t = vld1q_u32(prefix_inner_state.as_ptr());
            let in_efgh: uint32x4_t = vld1q_u32(prefix_inner_state.as_ptr().add(4));
            let w012: Option<Sha256W012Pre> = if b64_prefix_len >= prefix_byte_off + 48 {
                Some(sha256_precompute_w012_aarch64(
                    (in_abcd, in_efgh),
                    b64_prefix.as_ptr().add(prefix_byte_off),
                    k_ptr,
                ))
            } else {
                None
            };
            let w01: Option<Sha256W01Pre> =
                if w012.is_none() && b64_prefix_len >= prefix_byte_off + 32 {
                    Some(sha256_precompute_w01_aarch64(
                        (in_abcd, in_efgh),
                        b64_prefix.as_ptr().add(prefix_byte_off),
                        k_ptr,
                    ))
                } else {
                    None
                };
            (w012, w01, load_b64url_encode_luts_aarch64())
        };
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        let mut quad_bufs: [[MaybeUninit<u8>; 40]; 4] = [[MaybeUninit::uninit(); 40]; 4];
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        unsafe {
            let mut l: usize = 0;
            while l < 4 {
                let q_ptr: *mut u8 = quad_bufs[l].as_mut_ptr().cast::<u8>();
                let mut ri: usize = 0;
                while ri < rem_raw_len {
                    *q_ptr.add(ri) = rem_raw[ri];
                    ri += 1;
                }
                l += 1;
            }
        }
        while i + 4 <= len {
            let s0: &[u8] = subjects[i].as_ref().as_bytes();
            let s1: &[u8] = subjects[i + 1].as_ref().as_bytes();
            let s2: &[u8] = subjects[i + 2].as_ref().as_bytes();
            let s3: &[u8] = subjects[i + 3].as_ref().as_bytes();
            if s0.len() <= max_sub_len
                && s1.len() <= max_sub_len
                && s2.len() <= max_sub_len
                && s3.len() <= max_sub_len
                && !Self::needs_json_escape(s0)
                && !Self::needs_json_escape(s1)
                && !Self::needs_json_escape(s2)
                && !Self::needs_json_escape(s3)
            {
                let subs: [&[u8]; 4] = [s0, s1, s2, s3];
                let raw_lens: [usize; 4] = [
                    rem_raw_len + s0.len() + JSON_SUB_LAST_SUFFIX.len(),
                    rem_raw_len + s1.len() + JSON_SUB_LAST_SUFFIX.len(),
                    rem_raw_len + s2.len() + JSON_SUB_LAST_SUFFIX.len(),
                    rem_raw_len + s3.len() + JSON_SUB_LAST_SUFFIX.len(),
                ];
                let signed_lens: [usize; 4] = [
                    b64_prefix_len + Self::b64url_encoded_len(raw_lens[0]),
                    b64_prefix_len + Self::b64url_encoded_len(raw_lens[1]),
                    b64_prefix_len + Self::b64url_encoded_len(raw_lens[2]),
                    b64_prefix_len + Self::b64url_encoded_len(raw_lens[3]),
                ];
                let total_lens: [usize; 4] = [
                    signed_lens[0] + 1 + HS256_SIGNATURE_B64_LEN,
                    signed_lens[1] + 1 + HS256_SIGNATURE_B64_LEN,
                    signed_lens[2] + 1 + HS256_SIGNATURE_B64_LEN,
                    signed_lens[3] + 1 + HS256_SIGNATURE_B64_LEN,
                ];
                while out.len() < i + 4 {
                    let lane_idx: usize = out.len() - i;
                    out.push(JwtToken {
                        token: String::with_capacity(total_lens[lane_idx]),
                        token_type: clone_short_str(BEARER),
                        expires_in: expiration_seconds,
                    });
                }
                let out_quad: &mut [JwtToken] = &mut out[i..i + 4];
                let dsts: [*mut u8; 4] = [
                    out_quad[0].prepare_reuse_ptr(total_lens[0], expiration_seconds),
                    out_quad[1].prepare_reuse_ptr(total_lens[1], expiration_seconds),
                    out_quad[2].prepare_reuse_ptr(total_lens[2], expiration_seconds),
                    out_quad[3].prepare_reuse_ptr(total_lens[3], expiration_seconds),
                ];
                // SAFETY: Each `dsts[lane]` owns a distinct `String` allocation with capacity `>= total_lens[lane]`.
                unsafe {
                    #[cfg(target_arch = "aarch64")]
                    #[cfg(target_endian = "little")]
                    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                    {
                        if raw_lens[0]
                            .max(raw_lens[1])
                            .max(raw_lens[2])
                            .max(raw_lens[3])
                            <= 36
                        {
                            copy_prefix_bytes_4_aarch64(b64_prefix.as_ptr(), dsts, b64_prefix_len);
                            let mut w_lane: usize = 0;
                            while w_lane < 4 {
                                let sub_b: &[u8] = subs[w_lane];
                                let sub_len: usize = sub_b.len();
                                let q_ptr: *mut u8 = quad_bufs[w_lane].as_mut_ptr().cast::<u8>();
                                copy_short_bytes(sub_b.as_ptr(), q_ptr.add(rem_raw_len), sub_len);
                                *q_ptr.add(rem_raw_len + sub_len) = JSON_SUB_LAST_SUFFIX[0];
                                *q_ptr.add(rem_raw_len + sub_len + 1) = JSON_SUB_LAST_SUFFIX[1];
                                write_unaligned(q_ptr.add(raw_lens[w_lane]).cast::<u32>(), 0u32);
                                w_lane += 1;
                            }
                            b64url_encode_quad_short_aarch64(
                                [
                                    quad_bufs[0].as_ptr().cast::<u8>(),
                                    quad_bufs[1].as_ptr().cast::<u8>(),
                                    quad_bufs[2].as_ptr().cast::<u8>(),
                                    quad_bufs[3].as_ptr().cast::<u8>(),
                                ],
                                raw_lens,
                                [
                                    dsts[0].add(b64_prefix_len),
                                    dsts[1].add(b64_prefix_len),
                                    dsts[2].add(b64_prefix_len),
                                    dsts[3].add(b64_prefix_len),
                                ],
                                b64_enc_luts,
                            );
                            *dsts[0].add(signed_lens[0]) = JWT_DOT_BYTE;
                            *dsts[1].add(signed_lens[1]) = JWT_DOT_BYTE;
                            *dsts[2].add(signed_lens[2]) = JWT_DOT_BYTE;
                            *dsts[3].add(signed_lens[3]) = JWT_DOT_BYTE;
                        } else {
                            let mut w_lane: usize = 0;
                            while w_lane < 4 {
                                let sub_b: &[u8] = subs[w_lane];
                                let tail_raw_len: usize = raw_lens[w_lane];
                                copy_short_bytes(
                                    sub_b.as_ptr(),
                                    tail_ptr.add(rem_raw_len),
                                    sub_b.len(),
                                );
                                *tail_ptr.add(rem_raw_len + sub_b.len()) = JSON_SUB_LAST_SUFFIX[0];
                                *tail_ptr.add(rem_raw_len + sub_b.len() + 1) =
                                    JSON_SUB_LAST_SUFFIX[1];
                                let tail_raw_slice: &[u8] =
                                    slice::from_raw_parts(tail_ptr, tail_raw_len);
                                copy_prefix_bytes_inline(
                                    b64_prefix.as_ptr(),
                                    dsts[w_lane],
                                    b64_prefix_len,
                                );
                                b64url_encode_raw(tail_raw_slice, dsts[w_lane].add(b64_prefix_len));
                                *dsts[w_lane].add(signed_lens[w_lane]) = JWT_DOT_BYTE;
                                w_lane += 1;
                            }
                        }
                        let tail_msgs: [&[u8]; 4] = [
                            slice::from_raw_parts(
                                dsts[0].add(prefix_byte_off),
                                signed_lens[0] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                dsts[1].add(prefix_byte_off),
                                signed_lens[1] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                dsts[2].add(prefix_byte_off),
                                signed_lens[2] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                dsts[3].add(prefix_byte_off),
                                signed_lens[3] - prefix_byte_off,
                            ),
                        ];
                        let sig_ptrs: [*mut u8; 4] = [
                            dsts[0].add(signed_lens[0] + 1),
                            dsts[1].add(signed_lens[1] + 1),
                            dsts[2].add(signed_lens[2] + 1),
                            dsts[3].add(signed_lens[3] + 1),
                        ];
                        Self::sign_quad_flat_aarch64(
                            (&prefix_inner_state, &outer_state),
                            prefix_byte_off,
                            &w012_pre,
                            w01_pre,
                            tail_msgs,
                            sig_ptrs,
                            b64_enc_luts,
                        );
                    }
                    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                    #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                    {
                        let mut lane: usize = 0;
                        while lane < 4 {
                            let sub_b: &[u8] = subs[lane];
                            let tail_raw_len: usize = raw_lens[lane];
                            copy_short_bytes(
                                sub_b.as_ptr(),
                                tail_ptr.add(rem_raw_len),
                                sub_b.len(),
                            );
                            *tail_ptr.add(rem_raw_len + sub_b.len()) = JSON_SUB_LAST_SUFFIX[0];
                            *tail_ptr.add(rem_raw_len + sub_b.len() + 1) = JSON_SUB_LAST_SUFFIX[1];
                            let tail_raw_slice: &[u8] =
                                slice::from_raw_parts(tail_ptr, tail_raw_len);
                            copy_prefix_bytes_inline(
                                b64_prefix.as_ptr(),
                                dsts[lane],
                                b64_prefix_len,
                            );
                            b64url_encode_raw(tail_raw_slice, dsts[lane].add(b64_prefix_len));
                            *dsts[lane].add(signed_lens[lane]) = JWT_DOT_BYTE;
                            lane += 1;
                        }
                        let tail_msgs: [&[u8]; 4] = [
                            slice::from_raw_parts(
                                dsts[0].add(prefix_byte_off),
                                signed_lens[0] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                dsts[1].add(prefix_byte_off),
                                signed_lens[1] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                dsts[2].add(prefix_byte_off),
                                signed_lens[2] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                dsts[3].add(prefix_byte_off),
                                signed_lens[3] - prefix_byte_off,
                            ),
                        ];
                        let sig_ptrs: [*mut u8; 4] = [
                            dsts[0].add(signed_lens[0] + 1),
                            dsts[1].add(signed_lens[1] + 1),
                            dsts[2].add(signed_lens[2] + 1),
                            dsts[3].add(signed_lens[3] + 1),
                        ];
                        hmac_sha256_sign_b64_batch_4_prefixed(
                            &prefix_inner_state,
                            &outer_state,
                            prefix_byte_off,
                            tail_msgs,
                            sig_ptrs,
                        );
                    }
                    out_quad[0].finish_reuse_len(total_lens[0]);
                    out_quad[1].finish_reuse_len(total_lens[1]);
                    out_quad[2].finish_reuse_len(total_lens[2]);
                    out_quad[3].finish_reuse_len(total_lens[3]);
                }
            } else {
                let mut lane: usize = 0;
                while lane < 4 {
                    let token: String =
                        self.encode_standard_hs256(subjects[i + lane].as_ref(), iss, exp, now, key);
                    let slot: usize = i + lane;
                    let item: JwtToken = JwtToken {
                        token,
                        token_type: clone_short_str(BEARER),
                        expires_in: expiration_seconds,
                    };
                    if slot < out.len() {
                        out[slot] = item;
                    } else {
                        out.push(item);
                    }
                    lane += 1;
                }
            }
            i += 4;
        }
        while i < len {
            let token: String =
                self.encode_standard_hs256(subjects[i].as_ref(), iss, exp, now, key);
            let item: JwtToken = JwtToken {
                token,
                token_type: clone_short_str(BEARER),
                expires_in: expiration_seconds,
            };
            if i < out.len() {
                out[i] = item;
            } else {
                out.push(item);
            }
            i += 1;
        }
        out.truncate(len);
    }

    /// Dispatches four prepared flat HS256 signing tails to the optimal ARMv8 SHA-2 quad signer (`short56`, `w012`, `w01`, or generic prefixed).
    ///
    /// # Arguments
    ///
    /// - `(&[u32; 8], &[u32; 8])` - Precomputed `(prefix_inner_state, outer_state)` HMAC midstates.
    /// - `usize` - Shared prefix bytes already absorbed into `prefix_inner_state`.
    /// - `&Option<Sha256W012Pre>` - Optional 48-byte block-1 prefix precomputation.
    /// - `Option<Sha256W01Pre>` - Optional 32-byte block-1 prefix precomputation.
    /// - `[&[u8]; 4]` - Four signing input tails after `prefix_byte_off`.
    /// - `[*mut u8; 4]` - Four 43-byte Base64URL signature destinations.
    /// - `NeonB64EncodeLuts` - Preloaded NEON Base64URL encode register tables.
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
    #[inline]
    unsafe fn sign_quad_flat_aarch64(
        hmac_states: (&[u32; 8], &[u32; 8]),
        prefix_byte_off: usize,
        w012_pre: &Option<Sha256W012Pre>,
        w01_pre: Option<Sha256W01Pre>,
        tail_msgs: [&[u8]; 4],
        sig_ptrs: [*mut u8; 4],
        b64_enc_luts: NeonB64EncodeLuts,
    ) {
        let (prefix_inner_state, outer_state): (&[u32; 8], &[u32; 8]) = hmac_states;
        let max_tail: usize = tail_msgs[0]
            .len()
            .max(tail_msgs[1].len())
            .max(tail_msgs[2].len())
            .max(tail_msgs[3].len());
        let min_tail: usize = tail_msgs[0]
            .len()
            .min(tail_msgs[1].len())
            .min(tail_msgs[2].len())
            .min(tail_msgs[3].len());
        // SAFETY: Caller guarantees ARMv8 `sha2` support, valid tail slices, and 43 writable bytes per signature pointer.
        unsafe {
            if max_tail < 56 {
                hmac_sha256_sign_b64_batch_4_prefixed_short56_luts_aarch64(
                    prefix_inner_state,
                    outer_state,
                    prefix_byte_off,
                    tail_msgs,
                    sig_ptrs,
                    b64_enc_luts,
                );
            } else if let Some(pre12) = w012_pre
                && min_tail >= SHA256_BLOCK_LEN
            {
                hmac_sha256_sign_b64_batch_4_prefixed_w012_luts_aarch64(
                    prefix_inner_state,
                    pre12,
                    outer_state,
                    prefix_byte_off,
                    tail_msgs,
                    sig_ptrs,
                    b64_enc_luts,
                );
            } else if let Some(pre8) = w01_pre
                && min_tail >= SHA256_BLOCK_LEN
            {
                hmac_sha256_sign_b64_batch_4_prefixed_w01_luts_aarch64(
                    prefix_inner_state,
                    pre8,
                    outer_state,
                    prefix_byte_off,
                    tail_msgs,
                    sig_ptrs,
                    b64_enc_luts,
                );
            } else {
                hmac_sha256_sign_b64_batch_4_prefixed(
                    prefix_inner_state,
                    outer_state,
                    prefix_byte_off,
                    tail_msgs,
                    sig_ptrs,
                );
            }
        }
    }

    /// Executes the hot 4-way flat HS256 batch encoding loop inside a single ARMv8 `sha2` target-feature region, keeping midstates, `w012`/`w01` prefix state, `SHA256_K`, and NEON Base64URL LUTs live in registers across all quads.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Subject slice (`len >= 4`).
    /// - `(&str, usize, usize, &EncodingKey)` - `(iss, exp, now, key)` for rare escape fallbacks.
    /// - `(&[u32; 8], &[u32; 8], usize, usize, usize, usize)` - `(prefix_inner_state, outer_state, prefix_byte_off, b64_prefix_len, rem_raw_len, max_sub_len)`.
    /// - `(&[u8; BATCH_B64_PREFIX_BUF_LEN], &[u8; 2])` - Shared Base64URL prefix template and trailing raw alignment bytes.
    /// - `&mut Vec<u8>` - Flat token output buffer.
    /// - `&mut Vec<Range<usize>>` - Per-token byte ranges within `out_buf`.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of leading subjects encoded in groups of four.
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "sha2"), target_feature(enable = "sha2"))]
    #[inline]
    unsafe fn encode_standard_hs256_flat_batch_4_aarch64<S>(
        &mut self,
        subjects: &[S],
        fallback_ctx: (&str, usize, usize, &EncodingKey),
        tpl_ctx: (&[u32; 8], &[u32; 8], usize, usize, usize, usize),
        prefix_ctx: (&[u8; BATCH_B64_PREFIX_BUF_LEN], &[u8; 2]),
        out_buf: &mut Vec<u8>,
        out_ranges: &mut Vec<Range<usize>>,
    ) -> usize
    where
        S: AsRef<str>,
    {
        let (iss, exp, now, key): (&str, usize, usize, &EncodingKey) = fallback_ctx;
        let (
            prefix_inner_state,
            outer_state,
            prefix_byte_off,
            b64_prefix_len,
            rem_raw_len,
            max_sub_len,
        ): (&[u32; 8], &[u32; 8], usize, usize, usize, usize) = tpl_ctx;
        let (b64_prefix, rem_raw): (&[u8; BATCH_B64_PREFIX_BUF_LEN], &[u8; 2]) = prefix_ctx;
        let len: usize = subjects.len();
        // SAFETY: ARMv8 `sha2` is guaranteed on this target, `rem_raw_len <= 2 <= 40 <= STACK_JSON_BUF_LEN`.
        unsafe {
            let mut i: usize = 0;
            let k_ptr: *const u32 = black_box(SHA256_K.as_ptr());
            let in_abcd: uint32x4_t = vld1q_u32(prefix_inner_state.as_ptr());
            let in_efgh: uint32x4_t = vld1q_u32(prefix_inner_state.as_ptr().add(4));
            let w012_pre: Option<Sha256W012Pre> = if b64_prefix_len >= prefix_byte_off + 48 {
                Some(sha256_precompute_w012_aarch64(
                    (in_abcd, in_efgh),
                    b64_prefix.as_ptr().add(prefix_byte_off),
                    k_ptr,
                ))
            } else {
                None
            };
            let mut tail_chunk_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
            let tail_ptr: *mut u8 = tail_chunk_buf.as_mut_ptr().cast::<u8>();
            let mut quad_bufs: [[MaybeUninit<u8>; 40]; 4] = [[MaybeUninit::uninit(); 40]; 4];
            let mut r: usize = 0;
            while r < rem_raw_len {
                *tail_ptr.add(r) = rem_raw[r];
                r += 1;
            }
            let mut l: usize = 0;
            while l < 4 {
                let q_ptr: *mut u8 = quad_bufs[l].as_mut_ptr().cast::<u8>();
                let mut ri: usize = 0;
                while ri < rem_raw_len {
                    *q_ptr.add(ri) = rem_raw[ri];
                    ri += 1;
                }
                l += 1;
            }
            let b64_enc_luts: NeonB64EncodeLuts = load_b64url_encode_luts_aarch64();
            let w01_pre: Option<Sha256W01Pre> =
                if w012_pre.is_none() && b64_prefix_len >= prefix_byte_off + 32 {
                    Some(sha256_precompute_w01_aarch64(
                        (in_abcd, in_efgh),
                        b64_prefix.as_ptr().add(prefix_byte_off),
                        k_ptr,
                    ))
                } else {
                    None
                };
            let max_fast_sub: usize = max_sub_len.min(32);
            let mut chunk_offs: [usize; 16] = [0; 16];
            let mut chunk_signed: [usize; 16] = [0; 16];
            while i + 16 <= len {
                let mut all_ok: bool = true;
                let mut min_s: usize = usize::MAX;
                let mut max_s: usize = 0;
                let mut k: usize = 0;
                while k < 16 {
                    let sl: usize = subjects[i + k].as_ref().len();
                    min_s = min_s.min(sl);
                    max_s = max_s.max(sl);
                    k += 1;
                }
                if max_s > max_fast_sub {
                    all_ok = false;
                } else if min_s >= 16 {
                    let vq: uint8x16_t = vdupq_n_u8(JSON_QUOTE);
                    let vb: uint8x16_t = vdupq_n_u8(JSON_BACKSLASH);
                    let vc: uint8x16_t = vdupq_n_u8(JSON_CONTROL_LIMIT);
                    let mut h: uint8x16_t = vdupq_n_u8(0);
                    let mut ek: usize = 0;
                    while ek < 16 {
                        let sb: &[u8] = subjects[i + ek].as_ref().as_bytes();
                        let c0: uint8x16_t = vld1q_u8(sb.as_ptr());
                        let c1: uint8x16_t = vld1q_u8(sb.as_ptr().add(sb.len() - 16));
                        h = vorrq_u8(
                            h,
                            vorrq_u8(
                                vorrq_u8(vceqq_u8(c0, vq), vceqq_u8(c0, vb)),
                                vcltq_u8(c0, vc),
                            ),
                        );
                        h = vorrq_u8(
                            h,
                            vorrq_u8(
                                vorrq_u8(vceqq_u8(c1, vq), vceqq_u8(c1, vb)),
                                vcltq_u8(c1, vc),
                            ),
                        );
                        ek += 1;
                    }
                    all_ok = vmaxvq_u8(h) == 0;
                } else {
                    let mut ek: usize = 0;
                    while ek < 16 {
                        if Self::needs_json_escape(subjects[i + ek].as_ref().as_bytes()) {
                            all_ok = false;
                            break;
                        }
                        ek += 1;
                    }
                }
                if !all_ok {
                    break;
                }
                let base_off: usize = out_buf.len();
                let mut cur_off: usize = base_off;
                let mut raw_lens_16: [usize; 16] = [0; 16];
                let mut rk: usize = 0;
                while rk < 16 {
                    let raw_l: usize =
                        rem_raw_len + subjects[i + rk].as_ref().len() + JSON_SUB_LAST_SUFFIX.len();
                    let signed_l: usize = b64_prefix_len + Self::b64url_encoded_len(raw_l);
                    raw_lens_16[rk] = raw_l;
                    chunk_offs[rk] = cur_off;
                    chunk_signed[rk] = signed_l;
                    cur_off += signed_l + 1 + HS256_SIGNATURE_B64_LEN;
                    rk += 1;
                }
                let base_ptr: *mut u8 = out_buf.as_mut_ptr();
                let mut q: usize = 0;
                while q < 16 {
                    let p_dsts: [*mut u8; 4] = [
                        base_ptr.add(chunk_offs[q]),
                        base_ptr.add(chunk_offs[q + 1]),
                        base_ptr.add(chunk_offs[q + 2]),
                        base_ptr.add(chunk_offs[q + 3]),
                    ];
                    copy_prefix_bytes_4_aarch64(b64_prefix.as_ptr(), p_dsts, b64_prefix_len);
                    let mut w_lane: usize = 0;
                    while w_lane < 4 {
                        let sub_b: &[u8] = subjects[i + q + w_lane].as_ref().as_bytes();
                        let sub_len: usize = sub_b.len();
                        let q_ptr: *mut u8 = quad_bufs[w_lane].as_mut_ptr().cast::<u8>();
                        copy_short_bytes(sub_b.as_ptr(), q_ptr.add(rem_raw_len), sub_len);
                        *q_ptr.add(rem_raw_len + sub_len) = JSON_SUB_LAST_SUFFIX[0];
                        *q_ptr.add(rem_raw_len + sub_len + 1) = JSON_SUB_LAST_SUFFIX[1];
                        write_unaligned(q_ptr.add(raw_lens_16[q + w_lane]).cast::<u32>(), 0u32);
                        w_lane += 1;
                    }
                    b64url_encode_quad_short_aarch64(
                        [
                            quad_bufs[0].as_ptr().cast::<u8>(),
                            quad_bufs[1].as_ptr().cast::<u8>(),
                            quad_bufs[2].as_ptr().cast::<u8>(),
                            quad_bufs[3].as_ptr().cast::<u8>(),
                        ],
                        [
                            raw_lens_16[q],
                            raw_lens_16[q + 1],
                            raw_lens_16[q + 2],
                            raw_lens_16[q + 3],
                        ],
                        [
                            p_dsts[0].add(b64_prefix_len),
                            p_dsts[1].add(b64_prefix_len),
                            p_dsts[2].add(b64_prefix_len),
                            p_dsts[3].add(b64_prefix_len),
                        ],
                        b64_enc_luts,
                    );
                    *base_ptr.add(chunk_offs[q] + chunk_signed[q]) = JWT_DOT_BYTE;
                    *base_ptr.add(chunk_offs[q + 1] + chunk_signed[q + 1]) = JWT_DOT_BYTE;
                    *base_ptr.add(chunk_offs[q + 2] + chunk_signed[q + 2]) = JWT_DOT_BYTE;
                    *base_ptr.add(chunk_offs[q + 3] + chunk_signed[q + 3]) = JWT_DOT_BYTE;
                    q += 4;
                }
                let mut sq: usize = 0;
                while sq < 16 {
                    let o0: usize = chunk_offs[sq];
                    let o1: usize = chunk_offs[sq + 1];
                    let o2: usize = chunk_offs[sq + 2];
                    let o3: usize = chunk_offs[sq + 3];
                    let sl0: usize = chunk_signed[sq];
                    let sl1: usize = chunk_signed[sq + 1];
                    let sl2: usize = chunk_signed[sq + 2];
                    let sl3: usize = chunk_signed[sq + 3];
                    let tail_msgs: [&[u8]; 4] = [
                        slice::from_raw_parts(
                            base_ptr.add(o0 + prefix_byte_off),
                            sl0 - prefix_byte_off,
                        ),
                        slice::from_raw_parts(
                            base_ptr.add(o1 + prefix_byte_off),
                            sl1 - prefix_byte_off,
                        ),
                        slice::from_raw_parts(
                            base_ptr.add(o2 + prefix_byte_off),
                            sl2 - prefix_byte_off,
                        ),
                        slice::from_raw_parts(
                            base_ptr.add(o3 + prefix_byte_off),
                            sl3 - prefix_byte_off,
                        ),
                    ];
                    let sig_ptrs: [*mut u8; 4] = [
                        base_ptr.add(o0 + sl0 + 1),
                        base_ptr.add(o1 + sl1 + 1),
                        base_ptr.add(o2 + sl2 + 1),
                        base_ptr.add(o3 + sl3 + 1),
                    ];
                    Self::sign_quad_flat_aarch64(
                        (prefix_inner_state, outer_state),
                        prefix_byte_off,
                        &w012_pre,
                        w01_pre,
                        tail_msgs,
                        sig_ptrs,
                        b64_enc_luts,
                    );
                    sq += 4;
                }
                out_buf.set_len(cur_off);
                let r_len: usize = out_ranges.len();
                let r_ptr: *mut Range<usize> = out_ranges.as_mut_ptr().add(r_len);
                let mut wk: usize = 0;
                while wk < 15 {
                    r_ptr.add(wk).write(chunk_offs[wk]..chunk_offs[wk + 1]);
                    wk += 1;
                }
                r_ptr.add(15).write(chunk_offs[15]..cur_off);
                out_ranges.set_len(r_len + 16);
                i += 16;
            }
            while i + 4 <= len {
                let s0: &[u8] = subjects[i].as_ref().as_bytes();
                let s1: &[u8] = subjects[i + 1].as_ref().as_bytes();
                let s2: &[u8] = subjects[i + 2].as_ref().as_bytes();
                let s3: &[u8] = subjects[i + 3].as_ref().as_bytes();
                let lens_ok: bool =
                    s0.len().max(s1.len()).max(s2.len().max(s3.len())) <= max_sub_len;
                let no_esc: bool = if lens_ok {
                    let min_s: usize = s0.len().min(s1.len()).min(s2.len().min(s3.len()));
                    let max_s: usize = s0.len().max(s1.len()).max(s2.len().max(s3.len()));
                    if min_s >= 16 && max_s <= 32 {
                        let vq: uint8x16_t = vdupq_n_u8(JSON_QUOTE);
                        let vb: uint8x16_t = vdupq_n_u8(JSON_BACKSLASH);
                        let vc: uint8x16_t = vdupq_n_u8(JSON_CONTROL_LIMIT);
                        let mut h: uint8x16_t = vdupq_n_u8(0);
                        for sb in [s0, s1, s2, s3] {
                            let c0: uint8x16_t = vld1q_u8(sb.as_ptr());
                            let c1: uint8x16_t = vld1q_u8(sb.as_ptr().add(sb.len() - 16));
                            h = vorrq_u8(
                                h,
                                vorrq_u8(
                                    vorrq_u8(vceqq_u8(c0, vq), vceqq_u8(c0, vb)),
                                    vcltq_u8(c0, vc),
                                ),
                            );
                            h = vorrq_u8(
                                h,
                                vorrq_u8(
                                    vorrq_u8(vceqq_u8(c1, vq), vceqq_u8(c1, vb)),
                                    vcltq_u8(c1, vc),
                                ),
                            );
                        }
                        vmaxvq_u8(h) == 0
                    } else {
                        !Self::needs_json_escape(s0)
                            && !Self::needs_json_escape(s1)
                            && !Self::needs_json_escape(s2)
                            && !Self::needs_json_escape(s3)
                    }
                } else {
                    false
                };
                if no_esc {
                    let subs: [&[u8]; 4] = [s0, s1, s2, s3];
                    let raw_lens: [usize; 4] = [
                        rem_raw_len + s0.len() + JSON_SUB_LAST_SUFFIX.len(),
                        rem_raw_len + s1.len() + JSON_SUB_LAST_SUFFIX.len(),
                        rem_raw_len + s2.len() + JSON_SUB_LAST_SUFFIX.len(),
                        rem_raw_len + s3.len() + JSON_SUB_LAST_SUFFIX.len(),
                    ];
                    let signed_lens: [usize; 4] = [
                        b64_prefix_len + Self::b64url_encoded_len(raw_lens[0]),
                        b64_prefix_len + Self::b64url_encoded_len(raw_lens[1]),
                        b64_prefix_len + Self::b64url_encoded_len(raw_lens[2]),
                        b64_prefix_len + Self::b64url_encoded_len(raw_lens[3]),
                    ];
                    let total_lens: [usize; 4] = [
                        signed_lens[0] + 1 + HS256_SIGNATURE_B64_LEN,
                        signed_lens[1] + 1 + HS256_SIGNATURE_B64_LEN,
                        signed_lens[2] + 1 + HS256_SIGNATURE_B64_LEN,
                        signed_lens[3] + 1 + HS256_SIGNATURE_B64_LEN,
                    ];
                    let group_bytes: usize =
                        total_lens[0] + total_lens[1] + total_lens[2] + total_lens[3];
                    let base_off: usize = out_buf.len();
                    if out_buf.capacity() - base_off < group_bytes {
                        out_buf.reserve(group_bytes);
                    }
                    let base_ptr: *mut u8 = out_buf.as_mut_ptr();
                    let off0: usize = base_off;
                    let off1: usize = off0 + total_lens[0];
                    let off2: usize = off1 + total_lens[1];
                    let off3: usize = off2 + total_lens[2];
                    let offs: [usize; 4] = [off0, off1, off2, off3];
                    if raw_lens[0]
                        .max(raw_lens[1])
                        .max(raw_lens[2])
                        .max(raw_lens[3])
                        <= 36
                    {
                        let p_dsts: [*mut u8; 4] = [
                            base_ptr.add(off0),
                            base_ptr.add(off1),
                            base_ptr.add(off2),
                            base_ptr.add(off3),
                        ];
                        copy_prefix_bytes_4_aarch64(b64_prefix.as_ptr(), p_dsts, b64_prefix_len);
                        let mut w_lane: usize = 0;
                        while w_lane < 4 {
                            let sub_b: &[u8] = subs[w_lane];
                            let sub_len: usize = sub_b.len();
                            let q_ptr: *mut u8 = quad_bufs[w_lane].as_mut_ptr().cast::<u8>();
                            copy_short_bytes(sub_b.as_ptr(), q_ptr.add(rem_raw_len), sub_len);
                            *q_ptr.add(rem_raw_len + sub_len) = JSON_SUB_LAST_SUFFIX[0];
                            *q_ptr.add(rem_raw_len + sub_len + 1) = JSON_SUB_LAST_SUFFIX[1];
                            write_unaligned(q_ptr.add(raw_lens[w_lane]).cast::<u32>(), 0u32);
                            w_lane += 1;
                        }
                        b64url_encode_quad_short_aarch64(
                            [
                                quad_bufs[0].as_ptr().cast::<u8>(),
                                quad_bufs[1].as_ptr().cast::<u8>(),
                                quad_bufs[2].as_ptr().cast::<u8>(),
                                quad_bufs[3].as_ptr().cast::<u8>(),
                            ],
                            raw_lens,
                            [
                                p_dsts[0].add(b64_prefix_len),
                                p_dsts[1].add(b64_prefix_len),
                                p_dsts[2].add(b64_prefix_len),
                                p_dsts[3].add(b64_prefix_len),
                            ],
                            b64_enc_luts,
                        );
                        *base_ptr.add(off0 + signed_lens[0]) = JWT_DOT_BYTE;
                        *base_ptr.add(off1 + signed_lens[1]) = JWT_DOT_BYTE;
                        *base_ptr.add(off2 + signed_lens[2]) = JWT_DOT_BYTE;
                        *base_ptr.add(off3 + signed_lens[3]) = JWT_DOT_BYTE;
                    } else {
                        let mut w_lane: usize = 0;
                        while w_lane < 4 {
                            let sub_b: &[u8] = subs[w_lane];
                            let sub_len: usize = sub_b.len();
                            let tail_raw_len: usize = raw_lens[w_lane];
                            copy_short_bytes(sub_b.as_ptr(), tail_ptr.add(rem_raw_len), sub_len);
                            *tail_ptr.add(rem_raw_len + sub_len) = JSON_SUB_LAST_SUFFIX[0];
                            *tail_ptr.add(rem_raw_len + sub_len + 1) = JSON_SUB_LAST_SUFFIX[1];
                            let tail_raw_slice: &[u8] =
                                slice::from_raw_parts(tail_ptr, tail_raw_len);
                            let dst: *mut u8 = base_ptr.add(offs[w_lane]);
                            copy_prefix_bytes_inline(b64_prefix.as_ptr(), dst, b64_prefix_len);
                            b64url_encode_raw(tail_raw_slice, dst.add(b64_prefix_len));
                            *dst.add(signed_lens[w_lane]) = JWT_DOT_BYTE;
                            w_lane += 1;
                        }
                    }
                    let tail_msgs: [&[u8]; 4] = [
                        slice::from_raw_parts(
                            base_ptr.add(off0 + prefix_byte_off),
                            signed_lens[0] - prefix_byte_off,
                        ),
                        slice::from_raw_parts(
                            base_ptr.add(off1 + prefix_byte_off),
                            signed_lens[1] - prefix_byte_off,
                        ),
                        slice::from_raw_parts(
                            base_ptr.add(off2 + prefix_byte_off),
                            signed_lens[2] - prefix_byte_off,
                        ),
                        slice::from_raw_parts(
                            base_ptr.add(off3 + prefix_byte_off),
                            signed_lens[3] - prefix_byte_off,
                        ),
                    ];
                    let sig_ptrs: [*mut u8; 4] = [
                        base_ptr.add(off0 + signed_lens[0] + 1),
                        base_ptr.add(off1 + signed_lens[1] + 1),
                        base_ptr.add(off2 + signed_lens[2] + 1),
                        base_ptr.add(off3 + signed_lens[3] + 1),
                    ];
                    Self::sign_quad_flat_aarch64(
                        (prefix_inner_state, outer_state),
                        prefix_byte_off,
                        &w012_pre,
                        w01_pre,
                        tail_msgs,
                        sig_ptrs,
                        b64_enc_luts,
                    );
                    out_buf.set_len(base_off + group_bytes);
                    let r_len: usize = out_ranges.len();
                    let r_ptr: *mut Range<usize> = out_ranges.as_mut_ptr().add(r_len);
                    r_ptr.write(off0..off1);
                    r_ptr.add(1).write(off1..off2);
                    r_ptr.add(2).write(off2..off3);
                    r_ptr.add(3).write(off3..base_off + group_bytes);
                    out_ranges.set_len(r_len + 4);
                } else {
                    let mut lane: usize = 0;
                    while lane < 4 {
                        let token: String = self.encode_standard_hs256(
                            subjects[i + lane].as_ref(),
                            iss,
                            exp,
                            now,
                            key,
                        );
                        let start: usize = out_buf.len();
                        out_buf.extend_from_slice(token.as_bytes());
                        out_ranges.push(start..out_buf.len());
                        lane += 1;
                    }
                }
                i += 4;
            }
            i
        }
    }

    /// Encodes a batch of standard HS256 JWT token strings directly into a flat byte buffer `out_buf` and `out_ranges` with zero per-token heap allocations.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of subject identifiers.
    /// - `&JwtConfig` - JWT configuration supplying issuer and expiration duration.
    /// - `usize` - Shared issued-at and not-before timestamp.
    /// - `&EncodingKey` - HMAC encoding key.
    /// - `&mut Vec<u8>` - Reusable flat UTF-8 byte buffer populated contiguously with all generated tokens.
    /// - `&mut Vec<Range<usize>>` - Reusable range vector recording each token's slice within `out_buf`.
    #[inline]
    pub(crate) fn encode_standard_hs256_flat_batch_into<S>(
        &mut self,
        subjects: &[S],
        config: &JwtConfig,
        now: usize,
        key: &EncodingKey,
        out_buf: &mut Vec<u8>,
        out_ranges: &mut Vec<Range<usize>>,
    ) where
        S: AsRef<str>,
    {
        let expiration_seconds: u64 = config.get_expiration_seconds();
        let exp: usize = now + expiration_seconds as usize;
        let iss: &str = config.get_issuer().as_str();
        let len: usize = subjects.len();
        let iss_bytes: &[u8] = iss.as_bytes();
        let iss_fast: bool = !Self::needs_json_escape(iss_bytes)
            && JSON_ISS_FIRST_PREFIX.len()
                + iss_bytes.len()
                + JSON_TS_TAIL_BUF_LEN
                + JSON_SUB_LAST_PREFIX.len()
                + JSON_SUB_LAST_SUFFIX.len()
                <= STACK_JSON_BUF_LEN;
        if !iss_fast || len < 4 {
            for subject in subjects {
                let token: String =
                    self.encode_standard_hs256(subject.as_ref(), iss, exp, now, key);
                let start: usize = out_buf.len();
                out_buf.extend_from_slice(token.as_bytes());
                out_ranges.push(start..out_buf.len());
            }
            return;
        }
        let (
            prefix_inner_state,
            outer_state,
            prefix_byte_off,
            b64_prefix_len,
            rem_raw_len,
            max_sub_len,
        ): ([u32; 8], [u32; 8], usize, usize, usize, usize) =
            self.prepare_batch_prefix_template(iss_bytes, exp, now, key);
        let est_tok_len: usize = b64_prefix_len
            + Self::b64url_encoded_len(rem_raw_len + 32 + JSON_SUB_LAST_SUFFIX.len())
            + 1
            + HS256_SIGNATURE_B64_LEN;
        out_buf.reserve(len.saturating_mul(est_tok_len));
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
        let mut i: usize = {
            let prefix_rem: usize = b64_prefix_len - prefix_byte_off;
            let mut fast_done: usize = 0;
            {
                let Self {
                    batch_b64_prefix,
                    batch_rem_raw,
                    ..
                } = self;
                if (16..32).contains(&prefix_rem) {
                    let first_sub_len: usize = subjects[0].as_ref().len();
                    let first_raw_l: usize =
                        rem_raw_len + first_sub_len + JSON_SUB_LAST_SUFFIX.len();
                    let first_enc_len: usize = Self::b64url_encoded_len(first_raw_l);
                    if first_sub_len >= 16 && first_raw_l <= 24 && prefix_rem + first_enc_len < 56 {
                        // SAFETY: ARMv8 `sha2` is guaranteed on this target and all preconditions are verified above.
                        fast_done = unsafe {
                            encode_sign_flat_uniform_w0_short56_aarch64(
                                subjects,
                                (&prefix_inner_state, &outer_state),
                                (
                                    batch_b64_prefix,
                                    batch_rem_raw,
                                    prefix_byte_off,
                                    b64_prefix_len,
                                    rem_raw_len,
                                ),
                                first_sub_len,
                                out_buf,
                                out_ranges,
                            )
                        };
                        if fast_done == len {
                            return;
                        }
                    }
                } else if (32..48).contains(&prefix_rem) {
                    let first_sub_len: usize = subjects[0].as_ref().len();
                    let first_raw_l: usize =
                        rem_raw_len + first_sub_len + JSON_SUB_LAST_SUFFIX.len();
                    let first_enc_len: usize = Self::b64url_encoded_len(first_raw_l);
                    if first_sub_len > 0 && prefix_rem + first_enc_len < 56 {
                        // SAFETY: ARMv8 `sha2` is guaranteed on this target and all preconditions are verified above.
                        fast_done = unsafe {
                            encode_sign_flat_uniform_w01_short56_aarch64(
                                subjects,
                                (&prefix_inner_state, &outer_state),
                                (
                                    batch_b64_prefix,
                                    batch_rem_raw,
                                    prefix_byte_off,
                                    b64_prefix_len,
                                    rem_raw_len,
                                ),
                                first_sub_len,
                                out_buf,
                                out_ranges,
                            )
                        };
                        if fast_done == len {
                            return;
                        }
                    }
                }
            }
            if fast_done + 4 > len {
                fast_done
            } else {
                let mut b64_prefix: [u8; BATCH_B64_PREFIX_BUF_LEN] =
                    [0u8; BATCH_B64_PREFIX_BUF_LEN];
                let rem_raw: [u8; 2] = {
                    let Self {
                        batch_b64_prefix,
                        batch_rem_raw,
                        ..
                    } = self;
                    // SAFETY: `b64_prefix_len >= 37 >= 32` and `<= BATCH_B64_PREFIX_BUF_LEN`.
                    unsafe {
                        copy_prefix_bytes_inline(
                            batch_b64_prefix.as_ptr(),
                            b64_prefix.as_mut_ptr(),
                            b64_prefix_len,
                        );
                    }
                    *batch_rem_raw
                };
                // SAFETY: ARMv8 `sha2` is guaranteed on this target and prefix buffers are initialized.
                fast_done
                    + unsafe {
                        self.encode_standard_hs256_flat_batch_4_aarch64(
                            &subjects[fast_done..],
                            (iss, exp, now, key),
                            (
                                &prefix_inner_state,
                                &outer_state,
                                prefix_byte_off,
                                b64_prefix_len,
                                rem_raw_len,
                                max_sub_len,
                            ),
                            (&b64_prefix, &rem_raw),
                            out_buf,
                            out_ranges,
                        )
                    }
            }
        };
        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
        let mut i: usize = {
            let mut idx: usize = 0;
            #[cfg(target_arch = "x86_64")]
            #[cfg(any(target_feature = "sha", not(debug_assertions)))]
            {
                let Self {
                    batch_b64_prefix,
                    batch_rem_raw,
                    ..
                } = self;
                let prefix_rem: usize = b64_prefix_len - prefix_byte_off;
                if (16..32).contains(&prefix_rem) && x86_sha_available() {
                    let first_sub_len: usize = subjects[0].as_ref().len();
                    let first_raw_l: usize =
                        rem_raw_len + first_sub_len + JSON_SUB_LAST_SUFFIX.len();
                    let first_enc_len: usize = Self::b64url_encoded_len(first_raw_l);
                    if first_sub_len > 0 && first_raw_l <= 30 && prefix_rem + first_enc_len < 56 {
                        // SAFETY: `x86_sha_available()` confirmed Intel SHA-NI + SSE4.1 and all length bounds are verified above.
                        idx = unsafe {
                            encode_sign_flat_uniform_w0_short56_x86_sha(
                                subjects,
                                (&prefix_inner_state, &outer_state),
                                (
                                    batch_b64_prefix,
                                    batch_rem_raw,
                                    prefix_byte_off,
                                    b64_prefix_len,
                                    rem_raw_len,
                                ),
                                first_sub_len,
                                out_buf,
                                out_ranges,
                            )
                        };
                        if idx == len {
                            return;
                        }
                    }
                }
            }
            let mut b64_prefix: [u8; BATCH_B64_PREFIX_BUF_LEN] = [0u8; BATCH_B64_PREFIX_BUF_LEN];
            let rem_raw: [u8; 2] = {
                let Self {
                    batch_b64_prefix,
                    batch_rem_raw,
                    ..
                } = self;
                // SAFETY: `b64_prefix_len >= 37 >= 32` and `<= BATCH_B64_PREFIX_BUF_LEN`.
                unsafe {
                    copy_prefix_bytes_inline(
                        batch_b64_prefix.as_ptr(),
                        b64_prefix.as_mut_ptr(),
                        b64_prefix_len,
                    );
                }
                *batch_rem_raw
            };
            let mut tail_chunk_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
            let tail_ptr: *mut u8 = tail_chunk_buf.as_mut_ptr().cast::<u8>();
            // SAFETY: `rem_raw_len <= 2 <= STACK_JSON_BUF_LEN`.
            unsafe {
                let mut r: usize = 0;
                while r < rem_raw_len {
                    *tail_ptr.add(r) = rem_raw[r];
                    r += 1;
                }
            }
            while idx + 4 <= len {
                let s0: &[u8] = subjects[idx].as_ref().as_bytes();
                let s1: &[u8] = subjects[idx + 1].as_ref().as_bytes();
                let s2: &[u8] = subjects[idx + 2].as_ref().as_bytes();
                let s3: &[u8] = subjects[idx + 3].as_ref().as_bytes();
                if s0.len() <= max_sub_len
                    && s1.len() <= max_sub_len
                    && s2.len() <= max_sub_len
                    && s3.len() <= max_sub_len
                    && !Self::needs_json_escape(s0)
                    && !Self::needs_json_escape(s1)
                    && !Self::needs_json_escape(s2)
                    && !Self::needs_json_escape(s3)
                {
                    let subs: [&[u8]; 4] = [s0, s1, s2, s3];
                    let mut signed_lens: [usize; 4] = [0; 4];
                    let mut total_lens: [usize; 4] = [0; 4];
                    let mut group_bytes: usize = 0;
                    let mut lane: usize = 0;
                    while lane < 4 {
                        let tail_raw_len: usize =
                            rem_raw_len + subs[lane].len() + JSON_SUB_LAST_SUFFIX.len();
                        let signed_len: usize =
                            b64_prefix_len + Self::b64url_encoded_len(tail_raw_len);
                        let total_len: usize = signed_len + 1 + HS256_SIGNATURE_B64_LEN;
                        signed_lens[lane] = signed_len;
                        total_lens[lane] = total_len;
                        group_bytes += total_len;
                        lane += 1;
                    }
                    let base_off: usize = out_buf.len();
                    if out_buf.capacity() - base_off < group_bytes {
                        out_buf.reserve(group_bytes);
                    }
                    let base_ptr: *mut u8 = out_buf.as_mut_ptr();
                    let off0: usize = base_off;
                    let off1: usize = off0 + total_lens[0];
                    let off2: usize = off1 + total_lens[1];
                    let off3: usize = off2 + total_lens[2];
                    let offs: [usize; 4] = [off0, off1, off2, off3];
                    // SAFETY: `out_buf` has reserved `group_bytes` spare bytes past `base_off`, and `b64_prefix_len >= 89 >= 32`.
                    unsafe {
                        let mut w_lane: usize = 0;
                        while w_lane < 4 {
                            let sub_b: &[u8] = subs[w_lane];
                            let sub_len: usize = sub_b.len();
                            let tail_raw_len: usize =
                                rem_raw_len + sub_len + JSON_SUB_LAST_SUFFIX.len();
                            copy_short_bytes(sub_b.as_ptr(), tail_ptr.add(rem_raw_len), sub_len);
                            *tail_ptr.add(rem_raw_len + sub_len) = JSON_SUB_LAST_SUFFIX[0];
                            *tail_ptr.add(rem_raw_len + sub_len + 1) = JSON_SUB_LAST_SUFFIX[1];
                            let tail_raw_slice: &[u8] =
                                slice::from_raw_parts(tail_ptr, tail_raw_len);
                            let dst: *mut u8 = base_ptr.add(offs[w_lane]);
                            copy_prefix_bytes_inline(b64_prefix.as_ptr(), dst, b64_prefix_len);
                            b64url_encode_raw(tail_raw_slice, dst.add(b64_prefix_len));
                            *dst.add(signed_lens[w_lane]) = JWT_DOT_BYTE;
                            w_lane += 1;
                        }
                        let tail_msgs: [&[u8]; 4] = [
                            slice::from_raw_parts(
                                base_ptr.add(off0 + prefix_byte_off),
                                signed_lens[0] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                base_ptr.add(off1 + prefix_byte_off),
                                signed_lens[1] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                base_ptr.add(off2 + prefix_byte_off),
                                signed_lens[2] - prefix_byte_off,
                            ),
                            slice::from_raw_parts(
                                base_ptr.add(off3 + prefix_byte_off),
                                signed_lens[3] - prefix_byte_off,
                            ),
                        ];
                        let sig_ptrs: [*mut u8; 4] = [
                            base_ptr.add(off0 + signed_lens[0] + 1),
                            base_ptr.add(off1 + signed_lens[1] + 1),
                            base_ptr.add(off2 + signed_lens[2] + 1),
                            base_ptr.add(off3 + signed_lens[3] + 1),
                        ];
                        hmac_sha256_sign_b64_batch_4_prefixed(
                            &prefix_inner_state,
                            &outer_state,
                            prefix_byte_off,
                            tail_msgs,
                            sig_ptrs,
                        );
                        out_buf.set_len(base_off + group_bytes);
                        let r_len: usize = out_ranges.len();
                        let r_ptr: *mut Range<usize> = out_ranges.as_mut_ptr().add(r_len);
                        r_ptr.write(off0..off1);
                        r_ptr.add(1).write(off1..off2);
                        r_ptr.add(2).write(off2..off3);
                        r_ptr.add(3).write(off3..base_off + group_bytes);
                        out_ranges.set_len(r_len + 4);
                    }
                } else {
                    let mut lane: usize = 0;
                    while lane < 4 {
                        let token: String = self.encode_standard_hs256(
                            subjects[idx + lane].as_ref(),
                            iss,
                            exp,
                            now,
                            key,
                        );
                        let start: usize = out_buf.len();
                        out_buf.extend_from_slice(token.as_bytes());
                        out_ranges.push(start..out_buf.len());
                        lane += 1;
                    }
                }
                idx += 4;
            }
            idx
        };
        while i < len {
            let token: String =
                self.encode_standard_hs256(subjects[i].as_ref(), iss, exp, now, key);
            let start: usize = out_buf.len();
            out_buf.extend_from_slice(token.as_bytes());
            out_ranges.push(start..out_buf.len());
            i += 1;
        }
    }

    /// Formats a `u64` as ASCII decimal digits directly into `out`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination byte buffer.
    /// - `u64` - Non-negative 64-bit integer to append.
    #[inline]
    pub(crate) fn push_u64_ascii(out: &mut Vec<u8>, mut value: u64) {
        let mut digits: [u8; 20] = [0u8; 20];
        let mut pos: usize = 20;
        while value >= 100 {
            let pair_idx: usize = ((value % 100) as usize) * 2;
            value /= 100;
            pos -= 2;
            digits[pos] = DIGIT_PAIRS[pair_idx];
            digits[pos + 1] = DIGIT_PAIRS[pair_idx + 1];
        }
        if value >= 10 {
            let pair_idx: usize = (value as usize) * 2;
            pos -= 2;
            digits[pos] = DIGIT_PAIRS[pair_idx];
            digits[pos + 1] = DIGIT_PAIRS[pair_idx + 1];
        } else {
            pos -= 1;
            digits[pos] = ASCII_DIGIT_ZERO + (value as u8);
        }
        out.extend_from_slice(&digits[pos..]);
    }

    /// Appends a JSON-quoted string directly into `out`, escaping only when required.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination JSON byte buffer.
    /// - `&[u8]` - Raw UTF-8 string bytes.
    #[inline]
    fn push_json_quoted(out: &mut Vec<u8>, bytes: &[u8]) {
        out.push(JSON_QUOTE);
        if Self::needs_json_escape(bytes) {
            Self::push_json_escaped(out, bytes);
        } else {
            out.extend_from_slice(bytes);
        }
        out.push(JSON_QUOTE);
    }

    /// Prepares or reuses the Base64URL header+payload prefix and pre-absorbed inner SHA-256 midstate for extra-claims HS256 tokens (`{"iss":"...","exp":...,"iat":...,"sub":"`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Unescaped issuer byte slice (`len <= INLINE_HMAC_KEY_CAP`).
    /// - `usize` - Expiration Unix timestamp.
    /// - `usize` - Issued-at Unix timestamp.
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `([u32; 8], [u32; 8], usize, usize, usize)` - `(prefix_inner_state, outer_state, prefix_byte_off, b64_prefix_len, rem_raw_len)`.
    #[inline]
    fn prepare_extra_prefix_template(
        &mut self,
        iss_bytes: &[u8],
        exp: usize,
        iat: usize,
        key: &EncodingKey,
    ) -> ([u32; 8], [u32; 8], usize, usize, usize) {
        let (inner_state, outer_state): ([u32; 8], [u32; 8]) = {
            let (inner, outer): (&[u32; 8], &[u32; 8]) =
                self.get_or_init_hmac_states(key.as_bytes());
            (*inner, *outer)
        };
        let iss_len: usize = iss_bytes.len();
        {
            let Self {
                batch_prefix_kind,
                batch_iss_buf,
                batch_iss_len,
                batch_exp,
                batch_now,
                batch_b64_prefix_len,
                batch_rem_raw_len,
                batch_prefix_byte_off,
                batch_prefix_inner_state,
                ..
            } = self;
            if *batch_prefix_kind == 2
                && *batch_iss_len == iss_len
                && ((*batch_exp ^ exp) | (*batch_now ^ iat)) == 0
                && bytes_eq_inline(&batch_iss_buf[..iss_len], iss_bytes)
            {
                return (
                    *batch_prefix_inner_state,
                    outer_state,
                    *batch_prefix_byte_off,
                    *batch_b64_prefix_len,
                    *batch_rem_raw_len,
                );
            }
        }
        let mut raw_prefix: [u8; STACK_JSON_BUF_LEN] = [0u8; STACK_JSON_BUF_LEN];
        let mut off: usize = 0;
        unsafe {
            let dst: *mut u8 = raw_prefix.as_mut_ptr();
            copy_nonoverlapping(
                JSON_ISS_FIRST_PREFIX.as_ptr(),
                dst,
                JSON_ISS_FIRST_PREFIX.len(),
            );
            off += JSON_ISS_FIRST_PREFIX.len();
            copy_short_bytes(iss_bytes.as_ptr(), dst.add(off), iss_len);
            off += iss_len;
            copy_nonoverlapping(
                JSON_EXP_PREFIX.as_ptr(),
                dst.add(off),
                JSON_EXP_PREFIX.len(),
            );
            off += JSON_EXP_PREFIX.len();
            off += Self::write_usize_ascii_buf(&mut raw_prefix[off..], exp);
            copy_nonoverlapping(
                JSON_IAT_PREFIX.as_ptr(),
                dst.add(off),
                JSON_IAT_PREFIX.len(),
            );
            off += JSON_IAT_PREFIX.len();
            off += Self::write_usize_ascii_buf(&mut raw_prefix[off..], iat);
            copy_nonoverlapping(
                JSON_SUB_LAST_PREFIX.as_ptr(),
                dst.add(off),
                JSON_SUB_LAST_PREFIX.len(),
            );
            off += JSON_SUB_LAST_PREFIX.len();
        }
        let aligned_raw_len: usize = (off / 3) * 3;
        let rem_raw_len: usize = off - aligned_raw_len;
        let mut rem_raw_local: [u8; 2] = [0u8; 2];
        let mut r: usize = 0;
        while r < rem_raw_len {
            rem_raw_local[r] = raw_prefix[aligned_raw_len + r];
            r += 1;
        }
        let aligned_b64_len: usize = (aligned_raw_len / 3) * 4;
        let b64_prefix_len: usize = HS256_HEADER_PREFIX.len() + aligned_b64_len;
        let Self {
            batch_prefix_kind,
            batch_iss_buf,
            batch_iss_len,
            batch_exp,
            batch_now,
            batch_b64_prefix,
            batch_b64_prefix_len,
            batch_rem_raw,
            batch_rem_raw_len,
            batch_prefix_byte_off,
            batch_prefix_inner_state,
            ..
        } = self;
        unsafe {
            copy_nonoverlapping(
                HS256_HEADER_PREFIX.as_ptr(),
                batch_b64_prefix.as_mut_ptr(),
                HS256_HEADER_PREFIX.len(),
            );
            b64url_encode_raw(
                &raw_prefix[..aligned_raw_len],
                batch_b64_prefix.as_mut_ptr().add(HS256_HEADER_PREFIX.len()),
            );
        }
        let (prefix_inner_state, prefix_byte_off): ([u32; 8], usize) =
            sha256_absorb_prefix_blocks(&inner_state, &batch_b64_prefix[..b64_prefix_len]);
        *batch_b64_prefix_len = b64_prefix_len;
        *batch_rem_raw = rem_raw_local;
        *batch_rem_raw_len = rem_raw_len;
        *batch_prefix_byte_off = prefix_byte_off;
        *batch_prefix_inner_state = prefix_inner_state;
        batch_iss_buf[..iss_len].copy_from_slice(iss_bytes);
        *batch_iss_len = iss_len;
        *batch_exp = exp;
        *batch_now = iat;
        *batch_prefix_kind = 2;
        (
            prefix_inner_state,
            outer_state,
            prefix_byte_off,
            b64_prefix_len,
            rem_raw_len,
        )
    }

    /// Serializes extra-claims `sub` + map entries + closing `}` into `buf`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination JSON byte buffer.
    /// - `&[u8]` - Subject string bytes.
    /// - `&HashMap<String, Value>` - Extra claim map entries.
    #[inline(always)]
    fn push_extra_claims_tail(buf: &mut Vec<u8>, sub_bytes: &[u8], extra: &HashMap<String, Value>) {
        if Self::needs_json_escape(sub_bytes) {
            Self::push_json_escaped(buf, sub_bytes);
        } else {
            buf.extend_from_slice(sub_bytes);
        }
        buf.push(JSON_QUOTE);
        for (extra_key, extra_val) in extra {
            buf.push(JSON_COMMA);
            Self::push_json_quoted(buf, extra_key.as_bytes());
            buf.push(JSON_COLON);
            match extra_val {
                Value::Null => buf.extend_from_slice(JSON_NULL_BYTES),
                Value::Bool(flag) => {
                    buf.extend_from_slice(if *flag {
                        JSON_TRUE_BYTES
                    } else {
                        JSON_FALSE_BYTES
                    });
                }
                Value::String(text) => Self::push_json_quoted(buf, text.as_bytes()),
                Value::Number(num) => {
                    if let Some(u) = num.as_u64() {
                        Self::push_u64_ascii(buf, u);
                    } else if let Some(i) = num.as_i64() {
                        buf.push(b'-');
                        Self::push_u64_ascii(buf, i.unsigned_abs());
                    } else {
                        let _: Result<(), serde_json::Error> =
                            serde_json::to_writer(&mut *buf, num);
                    }
                }
                Value::Array(_) | Value::Object(_) => {
                    let _: Result<(), serde_json::Error> =
                        serde_json::to_writer(&mut *buf, extra_val);
                }
            }
        }
        buf.push(JSON_CLOSE_BRACE);
    }

    /// Encodes `BorrowedExtraClaims` directly into `json_buf` reusing cached prefix SHA-256 midstates without `serde(flatten)` reflection overhead and signs with HS256.
    ///
    /// # Arguments
    ///
    /// - `&BorrowedExtraClaims<'_>` - Borrowed standard + extra map claims.
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `String` - Encoded JWT string.
    pub(crate) fn encode_extra_claims_hs256(
        &mut self,
        claims: &BorrowedExtraClaims<'_>,
        key: &EncodingKey,
    ) -> String {
        let iss_bytes: &[u8] = claims.iss.as_bytes();
        let sub_bytes: &[u8] = claims.sub.as_bytes();
        let cached_iss_ok: bool = {
            let Self {
                batch_prefix_kind,
                batch_iss_buf,
                batch_iss_len,
                ..
            } = self;
            *batch_prefix_kind == 2
                && *batch_iss_len == iss_bytes.len()
                && bytes_eq_inline(&batch_iss_buf[..iss_bytes.len()], iss_bytes)
        };
        if iss_bytes.len() <= INLINE_HMAC_KEY_CAP
            && (cached_iss_ok || !Self::needs_json_escape(iss_bytes))
        {
            let (prefix_inner_state, outer_state, prefix_byte_off, b64_prefix_len, rem_raw_len): (
                [u32; 8],
                [u32; 8],
                usize,
                usize,
                usize,
            ) = self.prepare_extra_prefix_template(iss_bytes, claims.exp, claims.iat, key);
            let rem_raw: [u8; 2] = {
                let Self { batch_rem_raw, .. } = self;
                *batch_rem_raw
            };
            let buf: &mut Vec<u8> = self.get_mut_json_buf();
            buf.clear();
            buf.extend_from_slice(&rem_raw[..rem_raw_len]);
            Self::push_extra_claims_tail(buf, sub_bytes, claims.extra);
            let tail_raw_len: usize = buf.len();
            let tail_b64_len: usize = Self::b64url_encoded_len(tail_raw_len);
            let signed_len: usize = b64_prefix_len + tail_b64_len;
            let total_len: usize = signed_len + 1 + HS256_SIGNATURE_B64_LEN;
            let mut out: Vec<u8> = Vec::with_capacity(total_len);
            let dst: *mut u8 = out.as_mut_ptr();
            let Self {
                batch_b64_prefix,
                json_buf,
                ..
            } = self;
            // SAFETY: `b64_prefix_len >= 37` and `out` has exact capacity `total_len`.
            unsafe {
                copy_prefix_bytes_inline(batch_b64_prefix.as_ptr(), dst, b64_prefix_len);
                b64url_encode_raw(json_buf, dst.add(b64_prefix_len));
                out.set_len(signed_len);
                *dst.add(signed_len) = JWT_DOT_BYTE;
                #[cfg(target_arch = "aarch64")]
                #[cfg(target_endian = "little")]
                #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                hmac_sha256_b64_into_prefixed_aarch64(
                    &prefix_inner_state,
                    &outer_state,
                    &out,
                    prefix_byte_off,
                    dst.add(signed_len + 1),
                );
                #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                hmac_sha256_b64_into_prefixed_portable(
                    &prefix_inner_state,
                    &outer_state,
                    &out,
                    prefix_byte_off,
                    dst.add(signed_len + 1),
                );
                out.set_len(total_len);
            }
            if self.get_json_buf().capacity() > MAX_RETAINED_SCRATCH_CAPACITY {
                let trim_buf: &mut Vec<u8> = self.get_mut_json_buf();
                trim_buf.clear();
                trim_buf.shrink_to(INITIAL_SCRATCH_CAPACITY);
            }
            return unsafe { String::from_utf8_unchecked(out) };
        }
        let buf: &mut Vec<u8> = self.get_mut_json_buf();
        buf.clear();
        buf.extend_from_slice(JSON_ISS_FIRST_PREFIX);
        if Self::needs_json_escape(iss_bytes) {
            Self::push_json_escaped(buf, iss_bytes);
        } else {
            buf.extend_from_slice(iss_bytes);
        }
        buf.extend_from_slice(JSON_EXP_PREFIX);
        Self::push_usize_ascii(buf, claims.exp);
        buf.extend_from_slice(JSON_IAT_PREFIX);
        Self::push_usize_ascii(buf, claims.iat);
        buf.extend_from_slice(JSON_SUB_LAST_PREFIX);
        Self::push_extra_claims_tail(buf, sub_bytes, claims.extra);
        self.finalize_hs256_token(key)
    }

    /// Verifies an HS256 token signature and returns its Base64URL payload slice when eligible.
    ///
    /// When `forbid_nbf` is `true`, rejects configurations requiring or validating `nbf` in the same
    /// single pass over `validation.required_spec_claims`.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Raw JWT token bytes.
    /// - `&DecodingKey` - Decoding key.
    /// - `&Validation` - Validation rules.
    /// - `bool` - Whether `nbf` validation/requirement disqualifies the fast path.
    ///
    /// # Returns
    ///
    /// - `Result<Option<&'a [u8]>, JwtValidationError>` - Verified payload Base64URL slice, `None` for fallback, or error.
    #[inline]
    pub(crate) fn verify_hs256_token_ex<'a>(
        &mut self,
        token: &'a [u8],
        key: &DecodingKey,
        validation: &Validation,
        forbid_nbf: bool,
    ) -> Result<Option<&'a [u8]>, JwtValidationError> {
        let DecodingKeyKind::SecretOrDer(secret) = key.kind() else {
            return Ok(None);
        };
        if key.family() != AlgorithmFamily::Hmac {
            return Ok(None);
        }
        let key_bytes: &[u8] = secret.as_slice();
        if !Self::validation_supports_hs256_fast_ex(validation, forbid_nbf) {
            return Ok(None);
        }
        let Some((dot1, dot2, sig_b64)) = Self::split_hs256_parts(token) else {
            return Ok(None);
        };
        let payload_b64: &[u8] = &token[dot1 + 1..dot2];
        if !self.verify_hs256_b64(key_bytes, &token[..dot2], payload_b64, sig_b64)? {
            return Ok(None);
        }
        Ok(Some(payload_b64))
    }

    /// Verifies an HS256 token signature and returns its Base64URL payload slice when eligible.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Raw JWT token bytes.
    /// - `&DecodingKey` - Decoding key.
    /// - `&Validation` - Validation rules.
    ///
    /// # Returns
    ///
    /// - `Result<Option<&'a [u8]>, JwtValidationError>` - Verified payload Base64URL slice, `None` for fallback, or error.
    #[inline(always)]
    pub(crate) fn verify_hs256_token<'a>(
        &mut self,
        token: &'a [u8],
        key: &DecodingKey,
        validation: &Validation,
    ) -> Result<Option<&'a [u8]>, JwtValidationError> {
        self.verify_hs256_token_ex(token, key, validation, false)
    }

    /// Shrinks `payload_buf` if an unusually large token grew it past the retention cap.
    #[inline(always)]
    pub(crate) fn trim_payload_buf(&mut self) {
        if self.get_payload_buf().capacity() > MAX_RETAINED_SCRATCH_CAPACITY {
            let buf: &mut Vec<u8> = self.get_mut_payload_buf();
            buf.clear();
            buf.shrink_to(INITIAL_SCRATCH_CAPACITY);
        }
    }

    /// Checks multi-algorithm and multi-required-claim validation configurations on the cold path.
    ///
    /// # Arguments
    ///
    /// - `&Validation` - Validation configuration.
    /// - `bool` - Whether `nbf` in `required_spec_claims` disqualifies the fast path.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when HS256 fast path applies.
    #[cold]
    #[inline(never)]
    fn validation_supports_hs256_slow(validation: &Validation, forbid_nbf: bool) -> bool {
        if validation.algorithms.len() > 1 {
            let mut has_hs256: bool = false;
            for alg in &validation.algorithms {
                if alg.family() != AlgorithmFamily::Hmac {
                    return false;
                }
                if *alg == Algorithm::HS256 {
                    has_hs256 = true;
                }
            }
            if !has_hs256 {
                return false;
            }
        }
        for req in &validation.required_spec_claims {
            let req_str: &str = req.as_str();
            if req_str == CLAIM_NBF {
                if forbid_nbf {
                    return false;
                }
                continue;
            }
            if req_str != CLAIM_EXP
                && req_str != CLAIM_SUB
                && req_str != CLAIM_ISS
                && req_str != CLAIM_IAT
            {
                return false;
            }
        }
        true
    }

    /// Checks whether `validation` can be evaluated cleanly on the HS256 fast path in a single pass.
    ///
    /// # Arguments
    ///
    /// - `&Validation` - Validation configuration.
    /// - `bool` - Whether `nbf` validation or requirement disqualifies the fast path.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when HS256 fast path applies.
    #[inline(always)]
    pub(crate) fn validation_supports_hs256_fast_ex(
        validation: &Validation,
        forbid_nbf: bool,
    ) -> bool {
        if validation.algorithms.is_empty()
            || validation.aud.is_some()
            || validation.reject_tokens_expiring_in_less_than != 0
            || (forbid_nbf && validation.validate_nbf)
        {
            return false;
        }
        if validation.algorithms.len() == 1 {
            if validation.algorithms[0] != Algorithm::HS256 {
                return false;
            }
            if validation.required_spec_claims.len() <= 1 {
                return match validation.required_spec_claims.iter().next() {
                    None => true,
                    Some(req) => {
                        let req_str: &str = req.as_str();
                        req_str == CLAIM_EXP
                            || req_str == CLAIM_SUB
                            || req_str == CLAIM_ISS
                            || req_str == CLAIM_IAT
                            || (!forbid_nbf && req_str == CLAIM_NBF)
                    }
                };
            }
        }
        Self::validation_supports_hs256_slow(validation, forbid_nbf)
    }

    /// Validates the canonical HS256 header prefix and locates the two `.` delimiters.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw JWT bytes.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, usize, &[u8; HS256_SIGNATURE_B64_LEN])>` - Indices of the two `.` bytes and the 43-byte signature slice.
    #[inline(always)]
    pub(crate) fn split_hs256_parts(
        bytes: &[u8],
    ) -> Option<(usize, usize, &[u8; HS256_SIGNATURE_B64_LEN])> {
        let prefix: &[u8] = HS256_HEADER_PREFIX.as_bytes();
        let dot1: usize = HS256_HEADER_B64.len();
        let (head, sig_b64): (&[u8], &[u8; HS256_SIGNATURE_B64_LEN]) =
            bytes.split_last_chunk::<HS256_SIGNATURE_B64_LEN>()?;
        if head.len() <= prefix.len() || !bytes_eq_inline(&head[..prefix.len()], prefix) {
            return None;
        }
        let dot2: usize = head.len() - 1;
        if head[dot2] != JWT_DOT_BYTE {
            return None;
        }
        Some((dot1, dot2, sig_b64))
    }

    /// Returns whether `bytes` contains `"aud"` or any JSON escape sequence that could hide `"aud"`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Decoded JSON payload bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `"aud"` or a JSON backslash escape appears in `bytes`.
    #[inline(always)]
    pub(crate) fn payload_may_have_aud(bytes: &[u8]) -> bool {
        let len: usize = bytes.len();
        let needle_len: usize = AUD_CLAIM_PATTERN.len();
        let mut idx: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len >= 16 {
            let ptr: *const u8 = bytes.as_ptr();
            // SAFETY: NEON is baseline on little-endian aarch64 and `idx + 16 <= len` keeps loads in bounds.
            unsafe {
                let vbs: uint8x16_t = vdupq_n_u8(JSON_BACKSLASH);
                let vq: uint8x16_t = vdupq_n_u8(AUD_CLAIM_PATTERN[0]);
                while idx + 16 <= len {
                    let chunk: uint8x16_t = vld1q_u8(ptr.add(idx));
                    let mut mask: u64 =
                        neon_byte_mask(vorrq_u8(vceqq_u8(chunk, vbs), vceqq_u8(chunk, vq)));
                    while mask != 0 {
                        let pos: usize = idx + ((mask.trailing_zeros() as usize) >> 2);
                        let b: u8 = *ptr.add(pos);
                        if b == JSON_BACKSLASH {
                            return true;
                        }
                        if pos + needle_len <= len
                            && *ptr.add(pos + 1) == AUD_CLAIM_PATTERN[1]
                            && *ptr.add(pos + 2) == AUD_CLAIM_PATTERN[2]
                            && *ptr.add(pos + 3) == AUD_CLAIM_PATTERN[3]
                            && *ptr.add(pos + 4) == AUD_CLAIM_PATTERN[4]
                        {
                            return true;
                        }
                        mask &= mask - 1;
                    }
                    idx += 16;
                }
            }
        }
        while idx < len {
            let b: u8 = bytes[idx];
            if b == JSON_BACKSLASH {
                return true;
            }
            if b == AUD_CLAIM_PATTERN[0]
                && idx + needle_len <= len
                && bytes[idx + 1] == AUD_CLAIM_PATTERN[1]
                && bytes[idx + 2] == AUD_CLAIM_PATTERN[2]
                && bytes[idx + 3] == AUD_CLAIM_PATTERN[3]
                && bytes[idx + 4] == AUD_CLAIM_PATTERN[4]
            {
                return true;
            }
            idx += 1;
        }
        false
    }

    /// Validates standard claims against `validation` using `jsonwebtoken` semantics.
    ///
    /// # Arguments
    ///
    /// - `&Validation` - Validation settings.
    /// - `u64` - Current Unix timestamp in seconds.
    /// - `usize` - Token `exp` claim.
    /// - `Option<usize>` - Token `nbf` claim when present.
    /// - `&str` - Token `sub` claim.
    /// - `&str` - Token `iss` claim.
    ///
    /// # Returns
    ///
    /// - `Result<(), JwtValidationError>` - Ok if valid or mapped error.
    #[inline(always)]
    pub(crate) fn validate_standard_claims(
        validation: &Validation,
        now: u64,
        exp: usize,
        nbf: Option<usize>,
        sub: &str,
        iss: &str,
    ) -> Result<(), JwtValidationError> {
        JwtService::validate_standard_claims_hoisted(
            validation,
            now,
            exp,
            nbf,
            sub,
            iss,
            JwtService::extract_single_iss(validation),
        )
    }

    /// Checks whether a byte slice contains any character requiring JSON string escaping.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - UTF-8 string bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if any byte requires JSON escaping.
    #[inline(always)]
    pub(crate) fn needs_json_escape(bytes: &[u8]) -> bool {
        let len: usize = bytes.len();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len >= 16 {
            let ptr: *const u8 = bytes.as_ptr();
            // SAFETY: NEON is baseline on little-endian aarch64 and `len >= 16` keeps all 16-byte loads in bounds.
            unsafe {
                let vquote: uint8x16_t = vdupq_n_u8(JSON_QUOTE);
                let vbackslash: uint8x16_t = vdupq_n_u8(JSON_BACKSLASH);
                let vctrl: uint8x16_t = vdupq_n_u8(JSON_CONTROL_LIMIT);
                let tail: uint8x16_t = vld1q_u8(ptr.add(len - 16));
                let mut hit: uint8x16_t = vorrq_u8(
                    vorrq_u8(vceqq_u8(tail, vquote), vceqq_u8(tail, vbackslash)),
                    vcltq_u8(tail, vctrl),
                );
                let mut off: usize = 0;
                while off + 16 < len {
                    let chunk: uint8x16_t = vld1q_u8(ptr.add(off));
                    hit = vorrq_u8(
                        hit,
                        vorrq_u8(
                            vorrq_u8(vceqq_u8(chunk, vquote), vceqq_u8(chunk, vbackslash)),
                            vcltq_u8(chunk, vctrl),
                        ),
                    );
                    off += 16;
                }
                return vmaxvq_u8(hit) != 0;
            }
        }
        let mut idx: usize = 0;
        while idx < len {
            let b: u8 = bytes[idx];
            if b < JSON_CONTROL_LIMIT || b == JSON_QUOTE || b == JSON_BACKSLASH {
                return true;
            }
            idx += 1;
        }
        false
    }

    /// Formats a `usize` as ASCII decimal digits directly into `out`.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination byte buffer.
    /// - `usize` - Non-negative integer to append.
    #[inline(always)]
    pub(crate) fn push_usize_ascii(out: &mut Vec<u8>, mut value: usize) {
        let mut digits: [u8; 20] = [0u8; 20];
        let mut pos: usize = 20;
        while value >= 100 {
            let pair_idx: usize = (value % 100) * 2;
            value /= 100;
            pos -= 2;
            digits[pos] = DIGIT_PAIRS[pair_idx];
            digits[pos + 1] = DIGIT_PAIRS[pair_idx + 1];
        }
        if value >= 10 {
            let pair_idx: usize = value * 2;
            pos -= 2;
            digits[pos] = DIGIT_PAIRS[pair_idx];
            digits[pos + 1] = DIGIT_PAIRS[pair_idx + 1];
        } else {
            pos -= 1;
            digits[pos] = ASCII_DIGIT_ZERO + (value as u8);
        }
        out.extend_from_slice(&digits[pos..]);
    }

    /// Computes exact unpadded base64url output byte length for `input_len` input bytes.
    ///
    /// # Arguments
    ///
    /// - `usize` - Input byte count.
    ///
    /// # Returns
    ///
    /// - `usize` - Encoded ASCII byte count.
    #[inline(always)]
    pub(crate) fn b64url_encoded_len(input_len: usize) -> usize {
        let full_groups: usize = input_len / 3;
        let rem: usize = input_len % 3;
        full_groups * 4 + if rem == 0 { 0 } else { rem + 1 }
    }

    /// Decodes unpadded base64url `input` into `out`, returning `false` on malformed input.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Base64url-encoded ASCII bytes.
    /// - `&mut Vec<u8>` - Cleared destination buffer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when decoded cleanly, `false` when malformed.
    #[inline(always)]
    pub(crate) fn b64url_decode_into(input: &[u8], out: &mut Vec<u8>) -> bool {
        let len: usize = input.len();
        let rem: usize = len & 3;
        if rem == 1 {
            return false;
        }
        let decoded_len: usize = (len >> 2) * 3 + if rem == 0 { 0 } else { rem - 1 };
        out.reserve(decoded_len);
        let base: usize = out.len();
        // SAFETY: `out` has reserved at least `decoded_len` spare bytes past `base`.
        let written: Option<usize> =
            unsafe { b64url_decode_raw(input, out.as_mut_ptr().add(base)) };
        let Some(actual) = written else {
            return false;
        };
        // SAFETY: `b64url_decode_raw` initialized exactly `actual` bytes at `base..base + actual`.
        unsafe {
            out.set_len(base + actual);
        }
        true
    }
}

/// Implementation block for JwtService core functionality.
impl JwtService {
    /// Fallback token signer for non-HMAC encoding keys.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject claim.
    /// - `&str` - Issuer claim.
    /// - `usize` - Expiration timestamp.
    /// - `usize` - Issued-at and not-before timestamp.
    /// - `&EncodingKey` - Encoding key.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>` - Encoded JWT string or error.
    #[cold]
    #[inline(never)]
    fn generate_token_fallback(
        sub_str: &str,
        iss_str: &str,
        exp: usize,
        now: usize,
        key: &EncodingKey,
    ) -> Result<String, String> {
        let claims: BorrowedStandardClaims<'_> = BorrowedStandardClaims {
            sub: sub_str,
            iss: iss_str,
            exp,
            iat: now,
            nbf: now,
        };
        encode(&Header::new(Algorithm::HS256), &claims, key)
            .map_err(|error: errors::Error| error.to_string())
    }

    /// Non-generic core for generating a JWT token for the given subject slice.
    ///
    /// # Arguments
    ///
    /// - `&str` - The subject (user identifier) to include in the token.
    ///
    /// # Returns
    ///
    /// - `Result<JwtToken, String>` - The generated token on success, or an error message on failure.
    #[inline]
    fn generate_token_str(&self, sub_str: &str) -> Result<JwtToken, String> {
        let expiration_seconds: u64 = self.get_config().get_expiration_seconds();
        let iss_str: &str = self.get_config().get_issuer().as_str();
        let key: &EncodingKey = self.get_encoding_key();
        let token: String = if key.family() == AlgorithmFamily::Hmac {
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                // SAFETY: `JWT_TLS_SCRATCH` is thread-local and never re-entrantly borrowed.
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let now: usize = scratch.cached_unix_sec() as usize;
                let exp: usize = now + expiration_seconds as usize;
                scratch.encode_standard_hs256(sub_str, iss_str, exp, now, key)
            })
        } else {
            let now: usize = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as usize;
            let exp: usize = now + expiration_seconds as usize;
            Self::generate_token_fallback(sub_str, iss_str, exp, now, key)?
        };
        Ok(JwtToken {
            token,
            token_type: clone_short_str(BEARER),
            expires_in: expiration_seconds,
        })
    }

    /// Generates a JWT token for the given subject.
    ///
    /// # Arguments
    ///
    /// - `S` - The subject (user identifier) to include in the token.
    ///
    /// # Returns
    ///
    /// - `Result<JwtToken, String>` - The generated token on success, or an error message on failure.
    #[inline(always)]
    pub fn generate_token<S>(&self, subject: S) -> Result<JwtToken, String>
    where
        S: AsRef<str>,
    {
        self.generate_token_str(subject.as_ref())
    }

    /// Generates HS256 JWT tokens for a batch of subjects into reusable `out` using a shared template and 4-way interleaved SHA-2 + NEON Base64URL encoding.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of subject identifiers.
    /// - `&mut Vec<JwtToken>` - Reusable output buffer cleared and populated in subject order.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when all tokens are generated, or an error on encoding failure.
    #[inline]
    pub fn generate_tokens_batch_into<S>(
        &self,
        subjects: &[S],
        out: &mut Vec<JwtToken>,
    ) -> Result<(), String>
    where
        S: AsRef<str>,
    {
        let len: usize = subjects.len();
        if len == 0 {
            out.clear();
            return Ok(());
        }
        let config: &JwtConfig = self.get_config();
        let key: &EncodingKey = self.get_encoding_key();
        if key.family() == AlgorithmFamily::Hmac {
            if out.capacity() < len {
                out.reserve(len - out.len());
            }
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                // SAFETY: `JWT_TLS_SCRATCH` is thread-local and never re-entrantly borrowed.
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let now: usize = scratch.cached_unix_sec() as usize;
                scratch.encode_standard_hs256_batch_into(subjects, config, now, key, out);
            });
        } else {
            out.clear();
            let _: JwtToken = self.generate_token_str(subjects[0].as_ref())?;
        }
        Ok(())
    }

    /// Generates HS256 JWT token strings for a batch of subjects into a flat reusable byte buffer `out_buf` and `out_ranges` with zero per-token heap allocations.
    ///
    /// Every range recorded in `out_ranges` indexes valid UTF-8 ASCII JWT bytes inside `out_buf`.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of subject identifiers.
    /// - `&mut Vec<u8>` - Reusable flat output byte buffer cleared and populated contiguously.
    /// - `&mut Vec<Range<usize>>` - Reusable range vector cleared and populated in subject order.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when all tokens are generated, or an error on encoding failure.
    #[inline]
    pub fn generate_token_strings_batch_into<S>(
        &self,
        subjects: &[S],
        out_buf: &mut Vec<u8>,
        out_ranges: &mut Vec<Range<usize>>,
    ) -> Result<(), String>
    where
        S: AsRef<str>,
    {
        out_buf.clear();
        out_ranges.clear();
        let len: usize = subjects.len();
        if len == 0 {
            return Ok(());
        }
        out_ranges.reserve(len);
        let config: &JwtConfig = self.get_config();
        let key: &EncodingKey = self.get_encoding_key();
        if key.family() == AlgorithmFamily::Hmac {
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                // SAFETY: `JWT_TLS_SCRATCH` is thread-local and never re-entrantly borrowed.
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let now: usize = scratch.cached_unix_sec() as usize;
                scratch.encode_standard_hs256_flat_batch_into(
                    subjects, config, now, key, out_buf, out_ranges,
                );
            });
        } else {
            let _: JwtToken = self.generate_token_str(subjects[0].as_ref())?;
        }
        Ok(())
    }

    /// Generates HS256 JWT tokens for a batch of subjects using 4-way interleaved SHA-2 + NEON Base64URL encoding.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of subject identifiers.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<JwtToken>, String>` - Generated tokens in subject order, or an error on encoding failure.
    #[inline]
    pub fn generate_tokens_batch<S>(&self, subjects: &[S]) -> Result<Vec<JwtToken>, String>
    where
        S: AsRef<str>,
    {
        let mut out: Vec<JwtToken> = Vec::with_capacity(subjects.len());
        self.generate_tokens_batch_into(subjects, &mut out)?;
        Ok(out)
    }

    /// Cold fallback decoding standard claims via `serde_json` or heap scratch when the fast stack parser declines.
    ///
    /// # Arguments
    ///
    /// - `&mut JwtTlsScratch` - Thread-local scratch buffers.
    /// - `&[u8]` - Base64URL payload slice.
    /// - `&Validation` - Validation settings.
    ///
    /// # Returns
    ///
    /// - `Option<Result<JwtExtraJwtClaims, JwtValidationError>>` - Validated claims, error, or `None` for full fallback.
    #[cold]
    #[inline(never)]
    fn validate_token_payload_slow(
        scratch: &mut JwtTlsScratch,
        payload_b64: &[u8],
        validation: &Validation,
    ) -> Option<Result<JwtExtraJwtClaims, JwtValidationError>> {
        let now: u64 = scratch.cached_unix_sec();
        let payload_buf: &mut Vec<u8> = scratch.get_mut_payload_buf();
        payload_buf.clear();
        if !JwtTlsScratch::b64url_decode_into(payload_b64, payload_buf) {
            return None;
        }
        let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
        if let Some((sub, iss, exp, iat, nbf)) = parse_standard_claims_fast(payload_slice) {
            let outcome: Option<Result<JwtExtraJwtClaims, JwtValidationError>> =
                match JwtTlsScratch::validate_standard_claims(
                    validation,
                    now,
                    exp,
                    Some(nbf),
                    sub,
                    iss,
                ) {
                    Ok(()) => Some(Ok(JwtExtraJwtClaims {
                        sub: sub.to_owned(),
                        iss: iss.to_owned(),
                        exp,
                        iat,
                        nbf,
                    })),
                    Err(err) => Some(Err(err)),
                };
            scratch.trim_payload_buf();
            return outcome;
        }
        if validation.validate_aud && JwtTlsScratch::payload_may_have_aud(payload_slice) {
            return None;
        }
        let parsed: JwtExtraJwtClaims = match serde_json::from_slice(payload_slice) {
            Ok(claims) => claims,
            Err(_) => return None,
        };
        scratch.trim_payload_buf();
        match JwtTlsScratch::validate_standard_claims(
            validation,
            now,
            parsed.get_exp(),
            Some(parsed.get_nbf()),
            parsed.get_sub().as_str(),
            parsed.get_iss().as_str(),
        ) {
            Ok(()) => Some(Ok(parsed)),
            Err(err) => Some(Err(err)),
        }
    }

    /// Cold fallback invoking `jsonwebtoken::decode` for non-standard tokens.
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw JWT token string.
    /// - `&DecodingKey` - Decoding key.
    /// - `&Validation` - Validation rules.
    ///
    /// # Returns
    ///
    /// - `Result<JwtExtraJwtClaims, JwtValidationError>` - Validated claims or error.
    #[cold]
    #[inline(never)]
    fn validate_token_fallback(
        token_str: &str,
        key: &DecodingKey,
        validation: &Validation,
    ) -> Result<JwtExtraJwtClaims, JwtValidationError> {
        let token_data: TokenData<JwtExtraJwtClaims> =
            decode::<JwtExtraJwtClaims>(token_str, key, validation)?;
        Ok(token_data.claims)
    }

    /// Non-generic core for validating a JWT token slice against an explicit decoding key.
    ///
    /// # Arguments
    ///
    /// - `&str` - The JWT token slice to validate.
    /// - `&DecodingKey` - Decoding key used for signature verification.
    /// - `&Validation` - Validation rules enforced on the token.
    ///
    /// # Returns
    ///
    /// - `Result<JwtExtraJwtClaims, JwtValidationError>` - The claims on success, or a validation error on failure.
    #[inline]
    fn validate_token_str_with_key(
        token_str: &str,
        key: &DecodingKey,
        validation: &Validation,
    ) -> Result<JwtExtraJwtClaims, JwtValidationError> {
        let fast_result: Option<Result<JwtExtraJwtClaims, JwtValidationError>> = JWT_TLS_SCRATCH
            .with(|cell: &UnsafeCell<JwtTlsScratch>| {
                // SAFETY: `JWT_TLS_SCRATCH` is thread-local and never re-entrantly borrowed.
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let payload_b64: &[u8] =
                    match scratch.verify_hs256_token(token_str.as_bytes(), key, validation) {
                        Ok(Some(slice)) => slice,
                        Ok(None) => return None,
                        Err(err) => return Some(Err(err)),
                    };
                if payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
                    let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                        [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
                    let stack_ptr: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
                    // SAFETY: `payload_b64.len() <= 340` decodes to at most 255 bytes (`<= STACK_JSON_BUF_LEN`).
                    let decoded_len: usize =
                        (unsafe { b64url_decode_raw(payload_b64, stack_ptr) })?;
                    // SAFETY: `b64url_decode_raw` initialized exactly `decoded_len` bytes at `stack_ptr`.
                    let payload_slice: &[u8] =
                        unsafe { slice::from_raw_parts(stack_ptr, decoded_len) };
                    if let Some((sub, iss, exp, iat, nbf)) =
                        parse_standard_claims_fast(payload_slice)
                    {
                        let now: u64 = scratch.cached_unix_sec();
                        return match Self::validate_standard_claims_hoisted(
                            validation,
                            now,
                            exp,
                            Some(nbf),
                            sub,
                            iss,
                            Self::extract_single_iss(validation),
                        ) {
                            Ok(()) => Some(Ok(JwtExtraJwtClaims {
                                sub: clone_short_str(sub),
                                iss: clone_short_str(iss),
                                exp,
                                iat,
                                nbf,
                            })),
                            Err(err) => Some(Err(err)),
                        };
                    }
                }
                Self::validate_token_payload_slow(scratch, payload_b64, validation)
            });
        if let Some(outcome) = fast_result {
            return outcome;
        }
        Self::validate_token_fallback(token_str, key, validation)
    }

    /// Non-generic core for validating a JWT token slice.
    ///
    /// # Arguments
    ///
    /// - `&str` - The JWT token slice to validate.
    ///
    /// # Returns
    ///
    /// - `Result<JwtExtraJwtClaims, JwtValidationError>` - The claims on success, or a validation error on failure.
    #[inline]
    fn validate_token_str(&self, token_str: &str) -> Result<JwtExtraJwtClaims, JwtValidationError> {
        Self::validate_token_str_with_key(token_str, self.get_decoding_key(), self.get_validation())
    }

    /// Validates a JWT token and returns its claims.
    ///
    /// # Arguments
    ///
    /// - `T` - The JWT token to validate.
    ///
    /// # Returns
    ///
    /// - `Result<JwtExtraJwtClaims, JwtValidationError>` - The claims on success, or a validation error on failure.
    #[inline(always)]
    pub fn validate_token<T>(&self, token: T) -> Result<JwtExtraJwtClaims, JwtValidationError>
    where
        T: AsRef<str>,
    {
        self.validate_token_str(token.as_ref())
    }

    /// Extracts the hoisted single-issuer byte slice when `validation.iss` contains at most one entry.
    ///
    /// # Arguments
    ///
    /// - `&Validation` - Active validation settings.
    ///
    /// # Returns
    ///
    /// - `HoistedIss<'_>` - `None` if no issuer check, `Some(Ok(bytes))` for single issuer, `Some(Err(set))` for multi-issuer or empty set.
    #[inline(always)]
    fn extract_single_iss(validation: &Validation) -> HoistedIss<'_> {
        match validation.iss.as_ref() {
            None => None,
            Some(set) if set.len() == 1 => set.iter().next().map(|s: &String| Ok(s.as_bytes())),
            Some(set) => Some(Err(set)),
        }
    }

    /// Checks multi-issuer membership on the cold path to keep SipHash out of the hot verifier.
    ///
    /// # Arguments
    ///
    /// - `&HashSet<String>` - Allowed issuer set.
    /// - `&str` - Candidate token issuer.
    ///
    /// # Returns
    ///
    /// - `Result<(), JwtValidationError>` - `Ok(())` when `iss` is present in `set`, else `InvalidIssuer`.
    #[cold]
    #[inline(never)]
    fn validate_iss_set_slow(set: &HashSet<String>, iss: &str) -> Result<(), JwtValidationError> {
        if set.contains(iss) {
            Ok(())
        } else {
            Err(JwtValidationError::InvalidIssuer)
        }
    }

    /// Validates standard claims against hoisted issuer metadata without rescanning `HashSet` tables per token.
    ///
    /// # Arguments
    ///
    /// - `&Validation` - Active validation settings.
    /// - `u64` - Cached Unix timestamp in seconds.
    /// - `usize` - Token expiration timestamp.
    /// - `Option<usize>` - Optional not-before timestamp.
    /// - `&str` - Token subject claim.
    /// - `&str` - Token issuer claim.
    /// - `HoistedIss<'_>` - Pre-extracted single issuer rule from [`Self::extract_single_iss`].
    ///
    /// # Returns
    ///
    /// - `Result<(), JwtValidationError>` - `Ok(())` when all checks pass.
    #[inline(always)]
    fn validate_standard_claims_hoisted(
        validation: &Validation,
        now: u64,
        exp: usize,
        nbf: Option<usize>,
        sub: &str,
        iss: &str,
        hoisted_iss: HoistedIss<'_>,
    ) -> Result<(), JwtValidationError> {
        if validation.validate_exp && now.saturating_sub(validation.leeway) >= exp as u64 {
            return Err(JwtValidationError::Expired);
        }
        if let Some(nbf_val) = nbf
            && validation.validate_nbf
            && now.saturating_add(validation.leeway) < nbf_val as u64
        {
            return Err(JwtValidationError::NotYetValid);
        }
        if let Some(correct_sub) = validation.sub.as_deref()
            && sub != correct_sub
        {
            return Err(JwtValidationError::InvalidSubject);
        }
        match hoisted_iss {
            None => Ok(()),
            Some(Ok(expected)) => {
                if expected.len() == iss.len() && bytes_eq_inline(expected, iss.as_bytes()) {
                    Ok(())
                } else {
                    Err(JwtValidationError::InvalidIssuer)
                }
            }
            Some(Err(set)) => Self::validate_iss_set_slow(set, iss),
        }
    }

    /// Validates one pre-verified Base64URL payload slice into owned [`JwtExtraJwtClaims`] on the stack fast path.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Verified Base64URL payload bytes.
    /// - `&Validation` - Active validation settings.
    /// - `u64` - Cached Unix timestamp in seconds.
    /// - `HoistedIss<'_>` - Hoisted issuer rule.
    ///
    /// # Returns
    ///
    /// - `Option<Result<JwtExtraJwtClaims, JwtValidationError>>` - Fast-path result or `None` to fall back.
    #[inline(always)]
    fn decode_standard_claims_stack(
        payload_b64: &[u8],
        validation: &Validation,
        now: u64,
        hoisted_iss: HoistedIss<'_>,
    ) -> Option<Result<JwtExtraJwtClaims, JwtValidationError>> {
        if payload_b64.len() > STACK_PAYLOAD_B64_MAX {
            return None;
        }
        let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
            [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
        let stack_ptr: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
        // SAFETY: `payload_b64.len() <= 340` decodes to at most 255 bytes (`<= STACK_JSON_BUF_LEN`).
        let decoded_len: usize = unsafe { b64url_decode_raw(payload_b64, stack_ptr)? };
        // SAFETY: `b64url_decode_raw` initialized `decoded_len` bytes at `stack_ptr`.
        let payload_slice: &[u8] = unsafe { slice::from_raw_parts(stack_ptr, decoded_len) };
        let (sub, iss, exp, iat, nbf): (&str, &str, usize, usize, usize) =
            parse_standard_claims_fast(payload_slice)?;
        match Self::validate_standard_claims_hoisted(
            validation,
            now,
            exp,
            Some(nbf),
            sub,
            iss,
            hoisted_iss,
        ) {
            Ok(()) => Some(Ok(JwtExtraJwtClaims {
                sub: clone_short_str(sub),
                iss: clone_short_str(iss),
                exp,
                iat,
                nbf,
            })),
            Err(err) => Some(Err(err)),
        }
    }

    /// Validates a pair of JWT token slices in parallel using dual-stream ARMv8 SHA-2 when eligible.
    ///
    /// # Arguments
    ///
    /// - `[&str; 2]` - Pair of JWT token strings.
    ///
    /// # Returns
    ///
    /// - `[Result<JwtExtraJwtClaims, JwtValidationError>; 2]` - Per-token validation outcomes.
    #[inline]
    fn validate_tokens_pair_str(
        &self,
        tokens: [&str; 2],
    ) -> [Result<JwtExtraJwtClaims, JwtValidationError>; 2] {
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let b0: &[u8] = tokens[0].as_bytes();
        let b1: &[u8] = tokens[1].as_bytes();
        if let DecodingKeyKind::SecretOrDer(secret) = key.kind()
            && key.family() == AlgorithmFamily::Hmac
            && JwtTlsScratch::validation_supports_hs256_fast_ex(validation, false)
            && let (Some((d1_0, d2_0, sig0)), Some((d1_1, d2_1, sig1))) = (
                JwtTlsScratch::split_hs256_parts(b0),
                JwtTlsScratch::split_hs256_parts(b1),
            )
        {
            let hoisted_iss: HoistedIss<'_> = Self::extract_single_iss(validation);
            let (ok_pair, now): ([bool; 2], u64) =
                JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                    // SAFETY: `JWT_TLS_SCRATCH` is thread-local and never re-entrantly borrowed here.
                    let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                    let (inner, outer): (&[u32; 8], &[u32; 8]) =
                        scratch.get_or_init_hmac_states(secret.as_slice());
                    let verified: [bool; 2] = hmac_sha256_verify_b64_batch_2(
                        inner,
                        outer,
                        [&b0[..d2_0], &b1[..d2_1]],
                        [sig0, sig1],
                    );
                    (verified, scratch.cached_unix_sec())
                });
            let r0: Result<JwtExtraJwtClaims, JwtValidationError> = if ok_pair[0]
                && let Some(res) = Self::decode_standard_claims_stack(
                    &b0[d1_0 + 1..d2_0],
                    validation,
                    now,
                    hoisted_iss,
                ) {
                res
            } else {
                self.validate_token_str(tokens[0])
            };
            let r1: Result<JwtExtraJwtClaims, JwtValidationError> = if ok_pair[1]
                && let Some(res) = Self::decode_standard_claims_stack(
                    &b1[d1_1 + 1..d2_1],
                    validation,
                    now,
                    hoisted_iss,
                ) {
                res
            } else {
                self.validate_token_str(tokens[1])
            };
            return [r0, r1];
        }
        [
            self.validate_token_str(tokens[0]),
            self.validate_token_str(tokens[1]),
        ]
    }

    /// Validates two JWT tokens in parallel using dual-stream SHA-256 verification when eligible.
    ///
    /// # Arguments
    ///
    /// - `[T; 2]` - Pair of JWT tokens to validate.
    ///
    /// # Returns
    ///
    /// - `[Result<JwtExtraJwtClaims, JwtValidationError>; 2]` - Corresponding validation results.
    #[inline]
    pub fn validate_tokens_batch_2<T>(
        &self,
        tokens: [T; 2],
    ) -> [Result<JwtExtraJwtClaims, JwtValidationError>; 2]
    where
        T: AsRef<str>,
    {
        self.validate_tokens_pair_str([tokens[0].as_ref(), tokens[1].as_ref()])
    }

    /// Decodes and validates one pre-verified standard HS256 payload using hoisted Base64URL LUTs, prefix decode caching, and learned standard-claims prefix reuse.
    ///
    /// # Arguments
    ///
    /// - `(&str, &[u8], bool, bool)` - `(raw_token, payload_b64, sig_ok, known_prefix_64)` tuple.
    /// - `&mut [MaybeUninit<u8>; STACK_JSON_BUF_LEN]` - Reusable stack decode scratch buffer.
    /// - `(&Validation, u64, HoistedIss<'_>)` - `(validation, now, hoisted_iss)` validation context.
    /// - `StdBatchB64Ctx<'_>` - Preloaded Base64URL decode tables, 64-byte prefix decode cache, and learned standard-claims prefix cache.
    /// - `&mut Vec<Result<JwtExtraJwtClaims, JwtValidationError>>` - Destination output vector.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn push_verified_std_batch(
        &self,
        item: (&str, &[u8], bool, bool),
        stack_buf: &mut [MaybeUninit<u8>; STACK_JSON_BUF_LEN],
        ctx: (&Validation, u64, HoistedIss<'_>),
        b64_ctx: StdBatchB64Ctx<'_>,
        out: &mut Vec<Result<JwtExtraJwtClaims, JwtValidationError>>,
    ) {
        let (tok_s, payload_b64, sig_ok, known_prefix_64): (&str, &[u8], bool, bool) = item;
        let (validation, now, hoisted_iss): (&Validation, u64, HoistedIss<'_>) = ctx;
        let (b64_luts, b64_prefix_cache, std_cache): StdBatchB64Ctx<'_> = b64_ctx;
        if sig_ok && payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
            let hit_64: bool = known_prefix_64
                || (b64_prefix_cache.2
                    && payload_b64.len() >= 64
                    && unsafe { eq_64_bytes(payload_b64.as_ptr(), b64_prefix_cache.0.as_ptr()) });
            let cached_dec: Option<&[u8]> = if hit_64 {
                Some(&b64_prefix_cache.1[..])
            } else {
                None
            };
            let skip_copy: bool = hit_64 && b64_prefix_cache.3;
            // SAFETY: `payload_b64.len() <= 340` decodes to at most 255 bytes (`<= STACK_JSON_BUF_LEN`).
            if let Some((decoded_len, plain_ascii)) = unsafe {
                b64url_decode_raw_plain_prefix_with_luts(
                    payload_b64,
                    stack_buf.as_mut_ptr().cast::<u8>(),
                    b64_luts,
                    cached_dec,
                    skip_copy,
                )
            } {
                // SAFETY: `b64url_decode_raw_plain_prefix_with_luts` initialized `decoded_len` bytes at `stack_buf`.
                let payload_slice: &[u8] =
                    unsafe { slice::from_raw_parts(stack_buf.as_ptr().cast::<u8>(), decoded_len) };
                if hit_64 {
                    b64_prefix_cache.3 = true;
                } else if !b64_prefix_cache.2 && plain_ascii && payload_b64.len() >= 64 {
                    b64_prefix_cache.0.copy_from_slice(&payload_b64[..64]);
                    b64_prefix_cache.1.copy_from_slice(&payload_slice[..48]);
                    b64_prefix_cache.2 = true;
                    b64_prefix_cache.3 = true;
                } else {
                    b64_prefix_cache.3 = false;
                }
                let prefix_len: usize = std_cache.3;
                if std_cache.0
                    && decoded_len >= prefix_len + 2
                    && bytes_eq_inline(&payload_slice[..prefix_len], &std_cache.2[..prefix_len])
                    && let Some((sub, sub_end)) = scan_plain_json_str(payload_slice, prefix_len)
                    && &payload_slice[sub_end..] == JSON_SUB_LAST_SUFFIX
                {
                    let iss_start: usize = JSON_ISS_FIRST_PREFIX.len();
                    let iss_end: usize = iss_start + std_cache.4;
                    // SAFETY: Cached `iss` bytes were validated as UTF-8 when learned.
                    let iss: &str =
                        unsafe { from_utf8_unchecked(&std_cache.2[iss_start..iss_end]) };
                    let std_res: Result<(), JwtValidationError> = if std_cache.1 {
                        Ok(())
                    } else {
                        Self::validate_standard_claims_hoisted(
                            validation,
                            now,
                            std_cache.5,
                            Some(std_cache.7),
                            sub,
                            iss,
                            hoisted_iss,
                        )
                    };
                    let outcome: Result<JwtExtraJwtClaims, JwtValidationError> = match std_res {
                        Ok(()) => Ok(JwtExtraJwtClaims {
                            sub: clone_short_str(sub),
                            iss: clone_short_str(iss),
                            exp: std_cache.5,
                            iat: std_cache.6,
                            nbf: std_cache.7,
                        }),
                        Err(err) => Err(err),
                    };
                    out.push(outcome);
                    return;
                }
                if let Some((sub, iss, exp, iat, nbf)) = parse_standard_claims_fast(payload_slice) {
                    let std_res: Result<(), JwtValidationError> =
                        Self::validate_standard_claims_hoisted(
                            validation,
                            now,
                            exp,
                            Some(nbf),
                            sub,
                            iss,
                            hoisted_iss,
                        );
                    if !std_cache.0
                        && payload_slice.starts_with(JSON_ISS_FIRST_PREFIX)
                        && decoded_len - sub.len() - 2 <= std_cache.2.len()
                    {
                        let learned_prefix_len: usize = decoded_len - sub.len() - 2;
                        std_cache.2[..learned_prefix_len]
                            .copy_from_slice(&payload_slice[..learned_prefix_len]);
                        std_cache.0 = true;
                        std_cache.1 = std_res.is_ok() && validation.sub.is_none();
                        std_cache.3 = learned_prefix_len;
                        std_cache.4 = iss.len();
                        std_cache.5 = exp;
                        std_cache.6 = iat;
                        std_cache.7 = nbf;
                    }
                    let outcome: Result<JwtExtraJwtClaims, JwtValidationError> = match std_res {
                        Ok(()) => Ok(JwtExtraJwtClaims {
                            sub: clone_short_str(sub),
                            iss: clone_short_str(iss),
                            exp,
                            iat,
                            nbf,
                        }),
                        Err(err) => Err(err),
                    };
                    out.push(outcome);
                    return;
                }
            }
        }
        out.push(self.validate_token_str(tok_s));
    }

    /// Validates a slice of JWT tokens in pairs into a reusable `out` buffer using hoisted key midstates and dual-stream SHA-256.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Slice of JWT tokens to validate.
    /// - `&mut Vec<Result<JwtExtraJwtClaims, JwtValidationError>>` - Reusable output buffer cleared and filled in input order.
    pub fn validate_tokens_batch_into<T>(
        &self,
        tokens: &[T],
        out: &mut Vec<Result<JwtExtraJwtClaims, JwtValidationError>>,
    ) where
        T: AsRef<str>,
    {
        out.clear();
        let len: usize = tokens.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let fast_eligible: Option<&[u8]> = if let DecodingKeyKind::SecretOrDer(secret) = key.kind()
            && key.family() == AlgorithmFamily::Hmac
            && JwtTlsScratch::validation_supports_hs256_fast_ex(validation, false)
        {
            Some(secret.as_slice())
        } else {
            None
        };
        if let Some(secret_bytes) = fast_eligible {
            let hoisted_iss: HoistedIss<'_> = Self::extract_single_iss(validation);
            let (inner_copy, outer_copy, now): ([u32; 8], [u32; 8], u64) =
                JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                    // SAFETY: `JWT_TLS_SCRATCH` is thread-local and never re-entrantly borrowed here.
                    let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                    let (inner, outer): (&[u32; 8], &[u32; 8]) =
                        scratch.get_or_init_hmac_states(secret_bytes);
                    (*inner, *outer, scratch.cached_unix_sec())
                });
            let mut idx: usize = 0;
            let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
            let b64_luts: NeonB64DecodeLuts = unsafe { load_b64url_decode_plain_luts() };
            let mut cached_p64: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            let mut cached_st64: [u32; 8] = [0u32; 8];
            let mut has_p64: bool = false;
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_w01: [u8; 32] = [0u8; 32];
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_pre64: Option<Sha256W01Pre> = None;
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_w012: [u8; 48] = [0u8; 48];
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_pre64_w012: Option<Sha256W012Pre> = None;
            #[cfg(target_arch = "x86_64")]
            #[cfg(any(target_feature = "sha", not(debug_assertions)))]
            let mut cached_w01_x86: [u8; 32] = [0u8; 32];
            #[cfg(target_arch = "x86_64")]
            #[cfg(any(target_feature = "sha", not(debug_assertions)))]
            let mut cached_pre64_x86: Option<Sha256W01PreX86> = None;
            let mut b64_prefix_cache: ([u8; 64], [u8; 48], bool, bool) =
                ([0u8; 64], [0u8; 48], false, false);
            let mut std_cache: StdBatchPrefixCache = (false, false, [0u8; 128], 0, 0, 0, 0, 0);
            while idx + 4 <= len {
                let s0: &str = tokens[idx].as_ref();
                let s1: &str = tokens[idx + 1].as_ref();
                let s2: &str = tokens[idx + 2].as_ref();
                let s3: &str = tokens[idx + 3].as_ref();
                let b0: &[u8] = s0.as_bytes();
                let b1: &[u8] = s1.as_bytes();
                let b2: &[u8] = s2.as_bytes();
                let b3: &[u8] = s3.as_bytes();
                if let (
                    Some((d1_0, d2_0, sig0)),
                    Some((d1_1, d2_1, sig1)),
                    Some((d1_2, d2_2, sig2)),
                    Some((d1_3, d2_3, sig3)),
                ) = (
                    JwtTlsScratch::split_hs256_parts(b0),
                    JwtTlsScratch::split_hs256_parts(b1),
                    JwtTlsScratch::split_hs256_parts(b2),
                    JwtTlsScratch::split_hs256_parts(b3),
                ) {
                    let min_d2: usize = d2_0.min(d2_1).min(d2_2).min(d2_3);
                    let shared_64: bool = min_d2 >= SHA256_BLOCK_LEN
                        && unsafe {
                            eq_32_bytes(b0.as_ptr().add(32), b1.as_ptr().add(32))
                                && eq_32_bytes(b0.as_ptr().add(32), b2.as_ptr().add(32))
                                && eq_32_bytes(b0.as_ptr().add(32), b3.as_ptr().add(32))
                        };
                    let mut quad_b64_prefix_64: bool = false;
                    let ok_quad: [bool; 4] = if shared_64 {
                        if !(has_p64
                            && unsafe {
                                eq_32_bytes(b0.as_ptr().add(32), cached_p64.as_ptr().add(32))
                            })
                        {
                            cached_p64.copy_from_slice(&b0[..SHA256_BLOCK_LEN]);
                            let (st, _): ([u32; 8], usize) =
                                sha256_absorb_prefix_blocks(&inner_copy, &cached_p64);
                            cached_st64 = st;
                            has_p64 = true;
                            #[cfg(target_arch = "aarch64")]
                            #[cfg(target_endian = "little")]
                            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                            {
                                cached_pre64 = None;
                                cached_pre64_w012 = None;
                            }
                            #[cfg(target_arch = "x86_64")]
                            #[cfg(any(target_feature = "sha", not(debug_assertions)))]
                            {
                                cached_pre64_x86 = None;
                            }
                        }
                        let shared_96: bool = min_d2 >= SHA256_BLOCK_LEN * 2
                            && unsafe {
                                eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                    b1.as_ptr().add(SHA256_BLOCK_LEN),
                                ) && eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                    b2.as_ptr().add(SHA256_BLOCK_LEN),
                                ) && eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                    b3.as_ptr().add(SHA256_BLOCK_LEN),
                                )
                            };
                        if shared_96
                            && unsafe {
                                let m0: bool =
                                    eq_16_bytes(b0.as_ptr().add(85), b1.as_ptr().add(85))
                                        & eq_16_bytes(b0.as_ptr().add(85), b2.as_ptr().add(85));
                                m0 & eq_16_bytes(b0.as_ptr().add(85), b3.as_ptr().add(85))
                            }
                        {
                            quad_b64_prefix_64 = true;
                        }
                        #[cfg(target_arch = "aarch64")]
                        #[cfg(target_endian = "little")]
                        #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                        {
                            if shared_96 {
                                let shared_112: bool = unsafe {
                                    eq_16_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                        b1.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                    ) & eq_16_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                        b2.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                    ) & eq_16_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                        b3.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                    )
                                };
                                if shared_112 {
                                    let pre12: Sha256W012Pre = match cached_pre64_w012 {
                                        Some(p)
                                            if unsafe {
                                                eq_32_bytes(
                                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                                    cached_w012.as_ptr(),
                                                ) && eq_16_bytes(
                                                    b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                                    cached_w012.as_ptr().add(32),
                                                )
                                            } =>
                                        {
                                            p
                                        }
                                        _ => {
                                            cached_w012.copy_from_slice(
                                                &b0[SHA256_BLOCK_LEN..SHA256_BLOCK_LEN + 48],
                                            );
                                            let p: Sha256W012Pre = unsafe {
                                                let in_abcd: uint32x4_t =
                                                    vld1q_u32(cached_st64.as_ptr());
                                                let in_efgh: uint32x4_t =
                                                    vld1q_u32(cached_st64.as_ptr().add(4));
                                                sha256_precompute_w012_aarch64(
                                                    (in_abcd, in_efgh),
                                                    cached_w012.as_ptr(),
                                                    black_box(SHA256_K.as_ptr()),
                                                )
                                            };
                                            cached_pre64_w012 = Some(p);
                                            p
                                        }
                                    };
                                    unsafe {
                                        hmac_sha256_verify_b64_batch_4_prefixed_w012_aarch64(
                                            &cached_st64,
                                            pre12,
                                            &outer_copy,
                                            SHA256_BLOCK_LEN,
                                            [
                                                &b0[SHA256_BLOCK_LEN..d2_0],
                                                &b1[SHA256_BLOCK_LEN..d2_1],
                                                &b2[SHA256_BLOCK_LEN..d2_2],
                                                &b3[SHA256_BLOCK_LEN..d2_3],
                                            ],
                                            [sig0, sig1, sig2, sig3],
                                        )
                                    }
                                } else {
                                    let pre: Sha256W01Pre = match cached_pre64 {
                                        Some(p)
                                            if unsafe {
                                                eq_32_bytes(
                                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                                    cached_w01.as_ptr(),
                                                )
                                            } =>
                                        {
                                            p
                                        }
                                        _ => {
                                            cached_w01.copy_from_slice(
                                                &b0[SHA256_BLOCK_LEN..SHA256_BLOCK_LEN + 32],
                                            );
                                            let p: Sha256W01Pre = unsafe {
                                                let in_abcd: uint32x4_t =
                                                    vld1q_u32(cached_st64.as_ptr());
                                                let in_efgh: uint32x4_t =
                                                    vld1q_u32(cached_st64.as_ptr().add(4));
                                                sha256_precompute_w01_aarch64(
                                                    (in_abcd, in_efgh),
                                                    cached_w01.as_ptr(),
                                                    black_box(SHA256_K.as_ptr()),
                                                )
                                            };
                                            cached_pre64 = Some(p);
                                            p
                                        }
                                    };
                                    unsafe {
                                        hmac_sha256_verify_b64_batch_4_prefixed_w01_aarch64(
                                            &cached_st64,
                                            pre,
                                            &outer_copy,
                                            SHA256_BLOCK_LEN,
                                            [
                                                &b0[SHA256_BLOCK_LEN..d2_0],
                                                &b1[SHA256_BLOCK_LEN..d2_1],
                                                &b2[SHA256_BLOCK_LEN..d2_2],
                                                &b3[SHA256_BLOCK_LEN..d2_3],
                                            ],
                                            [sig0, sig1, sig2, sig3],
                                        )
                                    }
                                }
                            } else {
                                hmac_sha256_verify_b64_batch_4_prefixed(
                                    &cached_st64,
                                    &outer_copy,
                                    SHA256_BLOCK_LEN,
                                    [
                                        &b0[SHA256_BLOCK_LEN..d2_0],
                                        &b1[SHA256_BLOCK_LEN..d2_1],
                                        &b2[SHA256_BLOCK_LEN..d2_2],
                                        &b3[SHA256_BLOCK_LEN..d2_3],
                                    ],
                                    [sig0, sig1, sig2, sig3],
                                )
                            }
                        }
                        #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                        #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                        {
                            #[cfg(target_arch = "x86_64")]
                            #[cfg(any(target_feature = "sha", not(debug_assertions)))]
                            {
                                if shared_96 && x86_sha_available() {
                                    let pre: Sha256W01PreX86 = match cached_pre64_x86 {
                                        Some(p)
                                            if unsafe {
                                                eq_32_bytes(
                                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                                    cached_w01_x86.as_ptr(),
                                                )
                                            } =>
                                        {
                                            p
                                        }
                                        _ => {
                                            cached_w01_x86.copy_from_slice(
                                                &b0[SHA256_BLOCK_LEN..SHA256_BLOCK_LEN + 32],
                                            );
                                            let p: Sha256W01PreX86 = unsafe {
                                                sha256_precompute_w01_from_state_x86_sha(
                                                    &cached_st64,
                                                    cached_w01_x86.as_ptr(),
                                                )
                                            };
                                            cached_pre64_x86 = Some(p);
                                            p
                                        }
                                    };
                                    unsafe {
                                        hmac_sha256_verify_b64_batch_4_prefixed_w01_x86_sha(
                                            &cached_st64,
                                            pre,
                                            &outer_copy,
                                            SHA256_BLOCK_LEN,
                                            [
                                                &b0[SHA256_BLOCK_LEN..d2_0],
                                                &b1[SHA256_BLOCK_LEN..d2_1],
                                                &b2[SHA256_BLOCK_LEN..d2_2],
                                                &b3[SHA256_BLOCK_LEN..d2_3],
                                            ],
                                            [sig0, sig1, sig2, sig3],
                                        )
                                    }
                                } else {
                                    hmac_sha256_verify_b64_batch_4_prefixed(
                                        &cached_st64,
                                        &outer_copy,
                                        SHA256_BLOCK_LEN,
                                        [
                                            &b0[SHA256_BLOCK_LEN..d2_0],
                                            &b1[SHA256_BLOCK_LEN..d2_1],
                                            &b2[SHA256_BLOCK_LEN..d2_2],
                                            &b3[SHA256_BLOCK_LEN..d2_3],
                                        ],
                                        [sig0, sig1, sig2, sig3],
                                    )
                                }
                            }
                            #[cfg(target_arch = "x86_64")]
                            #[cfg(all(not(target_feature = "sha"), debug_assertions))]
                            {
                                hmac_sha256_verify_b64_batch_4_prefixed(
                                    &cached_st64,
                                    &outer_copy,
                                    SHA256_BLOCK_LEN,
                                    [
                                        &b0[SHA256_BLOCK_LEN..d2_0],
                                        &b1[SHA256_BLOCK_LEN..d2_1],
                                        &b2[SHA256_BLOCK_LEN..d2_2],
                                        &b3[SHA256_BLOCK_LEN..d2_3],
                                    ],
                                    [sig0, sig1, sig2, sig3],
                                )
                            }
                            #[cfg(not(target_arch = "x86_64"))]
                            {
                                hmac_sha256_verify_b64_batch_4_prefixed(
                                    &cached_st64,
                                    &outer_copy,
                                    SHA256_BLOCK_LEN,
                                    [
                                        &b0[SHA256_BLOCK_LEN..d2_0],
                                        &b1[SHA256_BLOCK_LEN..d2_1],
                                        &b2[SHA256_BLOCK_LEN..d2_2],
                                        &b3[SHA256_BLOCK_LEN..d2_3],
                                    ],
                                    [sig0, sig1, sig2, sig3],
                                )
                            }
                        }
                    } else {
                        hmac_sha256_verify_b64_batch_4(
                            &inner_copy,
                            &outer_copy,
                            [&b0[..d2_0], &b1[..d2_1], &b2[..d2_2], &b3[..d2_3]],
                            [sig0, sig1, sig2, sig3],
                        )
                    };
                    let p0_b64: &[u8] = &b0[d1_0 + 1..d2_0];
                    let quad_known_64: bool = quad_b64_prefix_64
                        && b64_prefix_cache.2
                        && unsafe { eq_64_bytes(p0_b64.as_ptr(), b64_prefix_cache.0.as_ptr()) };
                    let items: [(&str, &[u8], bool, bool); 4] = [
                        (s0, p0_b64, ok_quad[0], quad_known_64),
                        (s1, &b1[d1_1 + 1..d2_1], ok_quad[1], quad_known_64),
                        (s2, &b2[d1_2 + 1..d2_2], ok_quad[2], quad_known_64),
                        (s3, &b3[d1_3 + 1..d2_3], ok_quad[3], quad_known_64),
                    ];
                    for item in items {
                        self.push_verified_std_batch(
                            item,
                            &mut stack_buf,
                            (validation, now, hoisted_iss),
                            (b64_luts, &mut b64_prefix_cache, &mut std_cache),
                            out,
                        );
                    }
                } else {
                    out.push(self.validate_token_str(s0));
                    out.push(self.validate_token_str(s1));
                    out.push(self.validate_token_str(s2));
                    out.push(self.validate_token_str(s3));
                }
                idx += 4;
            }
            while idx + 2 <= len {
                let s0: &str = tokens[idx].as_ref();
                let s1: &str = tokens[idx + 1].as_ref();
                let b0: &[u8] = s0.as_bytes();
                let b1: &[u8] = s1.as_bytes();
                if let (Some((d1_0, d2_0, sig0)), Some((d1_1, d2_1, sig1))) = (
                    JwtTlsScratch::split_hs256_parts(b0),
                    JwtTlsScratch::split_hs256_parts(b1),
                ) {
                    let ok_pair: [bool; 2] = hmac_sha256_verify_b64_batch_2(
                        &inner_copy,
                        &outer_copy,
                        [&b0[..d2_0], &b1[..d2_1]],
                        [sig0, sig1],
                    );
                    let items: [(&str, &[u8], bool, bool); 2] = [
                        (s0, &b0[d1_0 + 1..d2_0], ok_pair[0], false),
                        (s1, &b1[d1_1 + 1..d2_1], ok_pair[1], false),
                    ];
                    for item in items {
                        self.push_verified_std_batch(
                            item,
                            &mut stack_buf,
                            (validation, now, hoisted_iss),
                            (b64_luts, &mut b64_prefix_cache, &mut std_cache),
                            out,
                        );
                    }
                } else {
                    out.push(self.validate_token_str(s0));
                    out.push(self.validate_token_str(s1));
                }
                idx += 2;
            }
            if idx < len {
                out.push(self.validate_token_str(tokens[idx].as_ref()));
            }
            return;
        }
        for token in tokens {
            out.push(self.validate_token_str(token.as_ref()));
        }
    }

    /// Validates a slice of JWT tokens in pairs using hoisted key midstates and dual-stream SHA-256 verification.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Slice of JWT tokens to validate.
    ///
    /// # Returns
    ///
    /// - `Vec<Result<JwtExtraJwtClaims, JwtValidationError>>` - Per-token validation results in input order.
    #[inline]
    pub fn validate_tokens_batch<T>(
        &self,
        tokens: &[T],
    ) -> Vec<Result<JwtExtraJwtClaims, JwtValidationError>>
    where
        T: AsRef<str>,
    {
        let mut results: Vec<Result<JwtExtraJwtClaims, JwtValidationError>> =
            Vec::with_capacity(tokens.len());
        self.validate_tokens_batch_into(tokens, &mut results);
        results
    }

    /// Verifies `message` against HMAC `fallback_keys` inside an active TLS scratch borrow.
    ///
    /// Returns `Ok(true)` when a fallback HMAC key matched, `Ok(false)` when a non-HMAC key or
    /// malformed signature/payload requires falling back to `jsonwebtoken::decode` (storing the
    /// resume index in `fallback_resume_idx` when applicable), or `Err(InvalidSignature)` when all
    /// fallback keys failed cleanly.
    ///
    /// # Arguments
    ///
    /// - `&mut JwtTlsScratch` - Active thread-local scratch instance.
    /// - `&[DecodingKey]` - Fallback decoding keys to try in order.
    /// - `&[u8]` - Signing input (`header_b64.payload_b64`).
    /// - `&[u8]` - Payload Base64URL segment.
    /// - `&[u8; HS256_SIGNATURE_B64_LEN]` - Candidate 43-byte Base64URL signature.
    /// - `&mut Option<usize>` - Output slot populated with the first non-HMAC fallback key index.
    ///
    /// # Returns
    ///
    /// - `Result<bool, JwtValidationError>` - Verification outcome.
    #[inline(never)]
    fn verify_hs256_fallback_keys_slice(
        scratch: &mut JwtTlsScratch,
        fallback_keys: &[DecodingKey],
        message: &[u8],
        payload_b64: &[u8],
        sig_b64: &[u8; HS256_SIGNATURE_B64_LEN],
        fallback_resume_idx: &mut Option<usize>,
    ) -> Result<bool, JwtValidationError> {
        let mut idx: usize = 0;
        while idx < fallback_keys.len() {
            let fb_key: &DecodingKey = &fallback_keys[idx];
            if let (AlgorithmFamily::Hmac, DecodingKeyKind::SecretOrDer(fb_secret)) =
                (fb_key.family(), fb_key.kind())
            {
                if scratch.verify_hs256_fallback_key(fb_secret.as_slice(), message, sig_b64) {
                    return Ok(true);
                }
            } else {
                if !is_valid_b64url_sig_43(sig_b64) || contains_byte_fast(payload_b64, JWT_DOT_BYTE)
                {
                    return Ok(false);
                }
                *fallback_resume_idx = Some(idx);
                return Ok(false);
            }
            idx += 1;
        }
        if !is_valid_b64url_sig_43(sig_b64) || contains_byte_fast(payload_b64, JWT_DOT_BYTE) {
            return Ok(false);
        }
        Err(JwtValidationError::InvalidSignature)
    }

    /// Validates a JWT token against the service's primary key and falls back to `fallback_keys` on signature mismatch.
    ///
    /// # Arguments
    ///
    /// - `T` - The JWT token to validate.
    /// - `&[DecodingKey]` - Additional decoding keys tried in order when the primary key reports invalid signature.
    ///
    /// # Returns
    ///
    /// - `Result<JwtExtraJwtClaims, JwtValidationError>` - Verified claims or validation error.
    pub fn validate_token_with_keys<T>(
        &self,
        token: T,
        fallback_keys: &[DecodingKey],
    ) -> Result<JwtExtraJwtClaims, JwtValidationError>
    where
        T: AsRef<str>,
    {
        let token_str: &str = token.as_ref();
        let primary_key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let mut fallback_resume_idx: Option<usize> = None;
        let fast_result: Option<Result<JwtExtraJwtClaims, JwtValidationError>> = JWT_TLS_SCRATCH
            .with(|cell: &UnsafeCell<JwtTlsScratch>| {
                let (AlgorithmFamily::Hmac, DecodingKeyKind::SecretOrDer(primary_secret)) =
                    (primary_key.family(), primary_key.kind())
                else {
                    return None;
                };
                if !JwtTlsScratch::validation_supports_hs256_fast_ex(validation, false) {
                    return None;
                }
                let token_bytes: &[u8] = token_str.as_bytes();
                let (dot1, dot2, sig_b64): (usize, usize, &[u8; HS256_SIGNATURE_B64_LEN]) =
                    JwtTlsScratch::split_hs256_parts(token_bytes)?;
                let message: &[u8] = &token_bytes[..dot2];
                let payload_b64: &[u8] = &token_bytes[dot1 + 1..dot2];
                // SAFETY: `JWT_TLS_SCRATCH` is thread-local and never re-entrantly borrowed.
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let _: (&[u32; 8], &[u32; 8]) =
                    scratch.get_or_init_hmac_states(primary_secret.as_slice());
                #[cfg(target_arch = "aarch64")]
                #[cfg(target_endian = "little")]
                #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                // SAFETY: ARMv8 `sha2` is guaranteed on this target and `message` starts with `HS256_HEADER_PREFIX`.
                let primary_ok: bool =
                    unsafe { hmac_sha256_verify_b64_cached_aarch64(scratch, message, sig_b64) };
                #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                let primary_ok: bool =
                    hmac_sha256_verify_b64_cached_portable(scratch, message, sig_b64);
                if !primary_ok {
                    match Self::verify_hs256_fallback_keys_slice(
                        scratch,
                        fallback_keys,
                        message,
                        payload_b64,
                        sig_b64,
                        &mut fallback_resume_idx,
                    ) {
                        Ok(true) => {}
                        Ok(false) => return None,
                        Err(err) => return Some(Err(err)),
                    }
                }
                if payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
                    let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                        [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
                    let stack_ptr: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
                    // SAFETY: `payload_b64.len() <= 340` decodes to at most 255 bytes (`<= STACK_JSON_BUF_LEN`).
                    let decoded_len: usize =
                        (unsafe { b64url_decode_raw(payload_b64, stack_ptr) })?;
                    // SAFETY: `b64url_decode_raw` initialized exactly `decoded_len` bytes at `stack_ptr`.
                    let payload_slice: &[u8] =
                        unsafe { slice::from_raw_parts(stack_ptr, decoded_len) };
                    if let Some((sub, iss, exp, iat, nbf)) =
                        parse_standard_claims_fast(payload_slice)
                    {
                        let now: u64 = scratch.cached_unix_sec();
                        return match Self::validate_standard_claims_hoisted(
                            validation,
                            now,
                            exp,
                            Some(nbf),
                            sub,
                            iss,
                            Self::extract_single_iss(validation),
                        ) {
                            Ok(()) => Some(Ok(JwtExtraJwtClaims {
                                sub: clone_short_str(sub),
                                iss: clone_short_str(iss),
                                exp,
                                iat,
                                nbf,
                            })),
                            Err(err) => Some(Err(err)),
                        };
                    }
                }
                Self::validate_token_payload_slow(scratch, payload_b64, validation)
            });
        if let Some(outcome) = fast_result {
            return outcome;
        }
        if let Some(resume_idx) = fallback_resume_idx {
            let mut last_err: JwtValidationError = JwtValidationError::InvalidSignature;
            for key in &fallback_keys[resume_idx..] {
                match Self::validate_token_str_with_key(token_str, key, validation) {
                    Ok(claims) => return Ok(claims),
                    Err(err) => last_err = err,
                }
            }
            return Err(last_err);
        }
        match self.validate_token_str(token_str) {
            Ok(claims) => Ok(claims),
            Err(JwtValidationError::InvalidSignature) => {
                let mut last_err: JwtValidationError = JwtValidationError::InvalidSignature;
                for key in fallback_keys {
                    match Self::validate_token_str_with_key(token_str, key, validation) {
                        Ok(claims) => return Ok(claims),
                        Err(err) => last_err = err,
                    }
                }
                Err(last_err)
            }
            Err(err) => Err(err),
        }
    }

    /// Cold slow path decoding and validating a subject from an oversized or non-canonical JWT payload.
    ///
    /// # Arguments
    ///
    /// - `&mut JwtTlsScratch` - Thread-local scratch state providing the reusable payload buffer.
    /// - `&[u8]` - Base64URL-encoded payload segment.
    /// - `&Validation` - Active JWT validation settings.
    /// - `u64` - Cached current Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<Result<String, JwtValidationError>>` - Extracted subject or validation error, or `None` to fall back.
    #[cold]
    #[inline(never)]
    fn get_subject_payload_slow(
        scratch: &mut JwtTlsScratch,
        payload_b64: &[u8],
        validation: &Validation,
        now: u64,
    ) -> Option<Result<String, JwtValidationError>> {
        let payload_buf: &mut Vec<u8> = scratch.get_mut_payload_buf();
        payload_buf.clear();
        if !JwtTlsScratch::b64url_decode_into(payload_b64, payload_buf) {
            return None;
        }
        let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
        if let Some((sub, iss, exp, _, nbf)) = parse_standard_claims_fast(payload_slice) {
            let check_res: Result<(), JwtValidationError> =
                JwtTlsScratch::validate_standard_claims(validation, now, exp, Some(nbf), sub, iss);
            let result: Option<Result<String, JwtValidationError>> = match check_res {
                Ok(()) => Some(Ok(sub.to_owned())),
                Err(err) => Some(Err(err)),
            };
            scratch.trim_payload_buf();
            return result;
        }
        if validation.validate_aud && JwtTlsScratch::payload_may_have_aud(payload_slice) {
            return None;
        }
        let parsed: BorrowedStandardValidate<'_> = match serde_json::from_slice(payload_slice) {
            Ok(claims) => claims,
            Err(_) => return None,
        };
        let _: usize = parsed.iat;
        let check_res: Result<(), JwtValidationError> = JwtTlsScratch::validate_standard_claims(
            validation,
            now,
            parsed.exp,
            Some(parsed.nbf),
            parsed.sub.as_ref(),
            parsed.iss.as_ref(),
        );
        let result: Option<Result<String, JwtValidationError>> = match check_res {
            Ok(()) => Some(Ok(parsed.sub.into_owned())),
            Err(err) => Some(Err(err)),
        };
        scratch.trim_payload_buf();
        result
    }

    /// Non-generic core for extracting the subject from a JWT token slice.
    ///
    /// # Arguments
    ///
    /// - `&str` - The JWT token slice to extract the subject from.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>` - The subject on success, or an error message on failure.
    #[inline]
    fn get_subject_from_token_str(&self, token_str: &str) -> Result<String, String> {
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let fast_result: Option<Result<String, JwtValidationError>> =
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let payload_b64: &[u8] =
                    match scratch.verify_hs256_token(token_str.as_bytes(), key, validation) {
                        Ok(Some(slice)) => slice,
                        Ok(None) => return None,
                        Err(err) => return Some(Err(err)),
                    };
                let now: u64 = scratch.cached_unix_sec();
                if payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
                    let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                        [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
                    let stack_ptr: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
                    let decoded_len: usize =
                        (unsafe { b64url_decode_raw(payload_b64, stack_ptr) })?;
                    let payload_slice: &[u8] =
                        unsafe { slice::from_raw_parts(stack_ptr, decoded_len) };
                    if let Some((sub, iss, exp, _, nbf)) = parse_standard_claims_fast(payload_slice)
                    {
                        return match Self::validate_standard_claims_hoisted(
                            validation,
                            now,
                            exp,
                            Some(nbf),
                            sub,
                            iss,
                            Self::extract_single_iss(validation),
                        ) {
                            Ok(()) => Some(Ok(clone_short_str(sub))),
                            Err(err) => Some(Err(err)),
                        };
                    }
                }
                Self::get_subject_payload_slow(scratch, payload_b64, validation, now)
            });
        if let Some(outcome) = fast_result {
            return outcome.map_err(|e: JwtValidationError| e.to_string());
        }
        let claims: JwtExtraJwtClaims = self
            .validate_token_str(token_str)
            .map_err(|e: JwtValidationError| e.to_string())?;
        Ok(claims.sub)
    }

    /// Extracts the subject from a JWT token.
    ///
    /// # Arguments
    ///
    /// - `T` - The JWT token to extract the subject from.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>` - The subject on success, or an error message on failure.
    #[inline(always)]
    pub fn get_subject_from_token<T>(&self, token: T) -> Result<String, String>
    where
        T: AsRef<str>,
    {
        self.get_subject_from_token_str(token.as_ref())
    }

    /// Non-generic core for checking if a JWT token slice is expired.
    ///
    /// # Arguments
    ///
    /// - `&str` - The JWT token slice to check.
    ///
    /// # Returns
    ///
    /// - `Result<bool, String>` - True if expired, false otherwise, or an error message on failure.
    fn is_token_expired_str(&self, token_str: &str) -> Result<bool, String> {
        let key: &DecodingKey = self.get_decoding_key();
        let default_validation: &Validation =
            DEFAULT_HS256_VALIDATION.get_or_init(|| Validation::new(Algorithm::HS256));
        let fast_result: Option<Result<bool, JwtValidationError>> =
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let payload_b64: &[u8] =
                    match scratch.verify_hs256_token(token_str.as_bytes(), key, default_validation)
                    {
                        Ok(Some(slice)) => slice,
                        Ok(None) => return None,
                        Err(err) => return Some(Err(err)),
                    };
                let now: u64 = scratch.cached_unix_sec();
                if payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
                    let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                        [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
                    let stack_ptr: *mut u8 = stack_buf.as_mut_ptr().cast::<u8>();
                    let decoded_len: usize =
                        (unsafe { b64url_decode_raw(payload_b64, stack_ptr) })?;
                    let payload_slice: &[u8] =
                        unsafe { slice::from_raw_parts(stack_ptr, decoded_len) };
                    let exp_u64: u64 = if let Some((_, _, exp, _, _)) =
                        parse_standard_claims_fast(payload_slice)
                    {
                        exp as u64
                    } else {
                        if JwtTlsScratch::payload_may_have_aud(payload_slice) {
                            return None;
                        }
                        let parsed: BorrowedStandardValidate<'_> =
                            match serde_json::from_slice(payload_slice) {
                                Ok(claims) => claims,
                                Err(_) => return None,
                            };
                        parsed.exp as u64
                    };
                    if exp_u64 < now.saturating_sub(default_validation.leeway) {
                        return Some(Err(JwtValidationError::Expired));
                    }
                    return Some(Ok(exp_u64 < now));
                }
                let payload_buf: &mut Vec<u8> = scratch.get_mut_payload_buf();
                payload_buf.clear();
                if !JwtTlsScratch::b64url_decode_into(payload_b64, payload_buf) {
                    return None;
                }
                let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
                let exp_u64: u64 =
                    if let Some((_, _, exp, _, _)) = parse_standard_claims_fast(payload_slice) {
                        exp as u64
                    } else {
                        let parsed: BorrowedStandardValidate<'_> =
                            match serde_json::from_slice(payload_slice) {
                                Ok(claims) => claims,
                                Err(_) => return None,
                            };
                        parsed.exp as u64
                    };
                let expired_beyond_leeway: bool =
                    exp_u64 < now.saturating_sub(default_validation.leeway);
                scratch.trim_payload_buf();
                if expired_beyond_leeway {
                    return Some(Err(JwtValidationError::Expired));
                }
                Some(Ok(exp_u64 < now))
            });
        if let Some(outcome) = fast_result {
            return match outcome {
                Ok(expired) => Ok(expired),
                Err(JwtValidationError::Expired) => {
                    Err(errors::Error::from(errors::ErrorKind::ExpiredSignature).to_string())
                }
                Err(_) => Err(errors::Error::from(errors::ErrorKind::InvalidSignature).to_string()),
            };
        }
        match decode::<JwtExtraJwtClaims>(token_str, key, default_validation) {
            Ok(token_data) => {
                let now: usize = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as usize;
                Ok(token_data.claims.get_exp() < now)
            }
            Err(error) => Err(error.to_string()),
        }
    }

    /// Checks if a JWT token is expired.
    ///
    /// # Arguments
    ///
    /// - `T` - The JWT token to check.
    ///
    /// # Returns
    ///
    /// - `Result<bool, String>` - True if expired, false otherwise, or an error message on failure.
    #[inline(always)]
    pub fn is_token_expired<T>(&self, token: T) -> Result<bool, String>
    where
        T: AsRef<str>,
    {
        self.is_token_expired_str(token.as_ref())
    }
}

/// Implementation block for JwtService with custom claims support.
impl JwtService {
    /// Non-generic HMAC-or-fallback encoding helper for custom claims.
    ///
    /// # Arguments
    ///
    /// - `&str` - The subject (user identifier) to include in the token.
    /// - `&U` - The custom claims reference to include in the token payload.
    ///
    /// # Returns
    ///
    /// - `Result<JwtToken, String>` - The generated token on success, or an error message on failure.
    fn generate_token_with_claims_str<U>(
        &self,
        sub_str: &str,
        claims: &U,
    ) -> Result<JwtToken, String>
    where
        U: Serialize,
    {
        let expiration_seconds: u64 = self.get_config().get_expiration_seconds();
        let iss_str: &str = self.get_config().get_issuer().as_str();
        let key: &EncodingKey = self.get_encoding_key();
        let mut fast_token: Option<String> = None;
        if key.family() == AlgorithmFamily::Hmac {
            let mut writer: StackJsonWriter = StackJsonWriter::new();
            let direct_res: Result<(), serde_json::Error> =
                serde_json::to_writer(&mut writer, claims);
            let _: io::Result<()> = writer.flush();
            let direct_slice: &[u8] = writer.as_slice();
            let direct_len: usize = direct_slice.len();
            if direct_res.is_ok() && direct_slice.first() == Some(&JSON_OPEN_BRACE) {
                let iss_bytes: &[u8] = iss_str.as_bytes();
                let sub_bytes: &[u8] = sub_str.as_bytes();
                fast_token = Some(JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                    // SAFETY: `JWT_TLS_SCRATCH` is thread-local and no user `Serialize` runs here.
                    let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                    let now: usize = scratch.cached_unix_sec() as usize;
                    let exp: usize = now.saturating_add(expiration_seconds as usize);
                    let cached_iss_ok: bool = {
                        let JwtTlsScratch {
                            batch_prefix_kind,
                            batch_iss_buf,
                            batch_iss_len,
                            ..
                        } = scratch;
                        *batch_prefix_kind == 2
                            && *batch_iss_len == iss_bytes.len()
                            && bytes_eq_inline(&batch_iss_buf[..iss_bytes.len()], iss_bytes)
                    };
                    if iss_bytes.len() <= INLINE_HMAC_KEY_CAP
                        && (cached_iss_ok || !JwtTlsScratch::needs_json_escape(iss_bytes))
                    {
                        let custom_inner: &[u8] = &writer.as_slice()[1..direct_len - 1];
                        let (
                            prefix_inner_state,
                            outer_state,
                            prefix_byte_off,
                            b64_prefix_len,
                            rem_raw_len,
                        ): ([u32; 8], [u32; 8], usize, usize, usize) =
                            scratch.prepare_extra_prefix_template(iss_bytes, exp, now, key);
                        let rem_raw: [u8; 2] = {
                            let JwtTlsScratch { batch_rem_raw, .. } = scratch;
                            *batch_rem_raw
                        };
                        let mut tail_writer: StackJsonWriter = StackJsonWriter::new();
                        tail_writer.push_bytes(&rem_raw[..rem_raw_len]);
                        tail_writer.push_json_str_body(sub_bytes);
                        if custom_inner.is_empty() {
                            tail_writer.push_bytes(JSON_SUB_LAST_SUFFIX);
                        } else {
                            tail_writer.push_bytes(&[JSON_QUOTE, JSON_COMMA]);
                            tail_writer.push_bytes(custom_inner);
                            tail_writer.push_bytes(&[JSON_CLOSE_BRACE]);
                        }
                        let tail_slice: &[u8] = tail_writer.as_slice();
                        let tail_b64_len: usize =
                            JwtTlsScratch::b64url_encoded_len(tail_slice.len());
                        let signed_len: usize = b64_prefix_len + tail_b64_len;
                        let total_len: usize = signed_len + 1 + HS256_SIGNATURE_B64_LEN;
                        let mut out: Vec<u8> = Vec::with_capacity(total_len);
                        let dst: *mut u8 = out.as_mut_ptr();
                        let JwtTlsScratch {
                            batch_b64_prefix, ..
                        } = scratch;
                        // SAFETY: `b64_prefix_len >= 37` and `out` has exact capacity `total_len`.
                        unsafe {
                            copy_prefix_bytes_inline(
                                batch_b64_prefix.as_ptr(),
                                dst,
                                b64_prefix_len,
                            );
                            b64url_encode_raw(tail_slice, dst.add(b64_prefix_len));
                            out.set_len(signed_len);
                            *dst.add(signed_len) = JWT_DOT_BYTE;
                            #[cfg(target_arch = "aarch64")]
                            #[cfg(target_endian = "little")]
                            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                            hmac_sha256_b64_into_prefixed_aarch64(
                                &prefix_inner_state,
                                &outer_state,
                                &out,
                                prefix_byte_off,
                                dst.add(signed_len + 1),
                            );
                            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                            #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                            hmac_sha256_b64_into_prefixed_portable(
                                &prefix_inner_state,
                                &outer_state,
                                &out,
                                prefix_byte_off,
                                dst.add(signed_len + 1),
                            );
                            out.set_len(total_len);
                            return String::from_utf8_unchecked(out);
                        }
                    }
                    let non_empty: bool = direct_len > 2;
                    writer.pop_last();
                    if non_empty {
                        writer.push_bytes(&[JSON_COMMA]);
                    }
                    writer.push_bytes(&JSON_SUB_PREFIX[1..]);
                    writer.push_json_str_body(sub_bytes);
                    writer.push_bytes(JSON_ISS_PREFIX);
                    writer.push_json_str_body(iss_bytes);
                    writer.push_bytes(JSON_EXP_PREFIX);
                    writer.push_usize(exp);
                    writer.push_bytes(JSON_IAT_PREFIX);
                    writer.push_usize(now);
                    writer.push_bytes(&[JSON_CLOSE_BRACE]);
                    scratch.finalize_hs256_slice(writer.as_slice(), key)
                }));
            }
        }
        let token: String = match fast_token {
            Some(token) => token,
            None => {
                let now: usize = JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                    // SAFETY: Borrow ends before calling user `Serialize` to prevent re-entrant aliasing.
                    let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                    scratch.cached_unix_sec() as usize
                });
                let exp: usize = now.saturating_add(expiration_seconds as usize);
                let borrowed: BorrowedCustomClaims<'_, U> = BorrowedCustomClaims {
                    custom: claims,
                    sub: sub_str,
                    iss: iss_str,
                    exp,
                    iat: now,
                };
                encode(&Header::new(Algorithm::HS256), &borrowed, key)
                    .map_err(|error: errors::Error| error.to_string())?
            }
        };
        Ok(JwtToken {
            token,
            token_type: clone_short_str(BEARER),
            expires_in: expiration_seconds,
        })
    }

    /// Generates a JWT token with custom claims.
    ///
    /// # Arguments
    ///
    /// - `S` - The subject (user identifier) to include in the token.
    /// - `U` - The custom claims to include in the token payload.
    ///
    /// # Returns
    ///
    /// - `Result<JwtToken, String>` - The generated token on success, or an error message on failure.
    #[inline(always)]
    pub fn generate_token_with_claims<U, S>(
        &self,
        subject: S,
        claims: U,
    ) -> Result<JwtToken, String>
    where
        U: Clone + Default + Serialize + for<'de> Deserialize<'de>,
        S: AsRef<str>,
    {
        self.generate_token_with_claims_str(subject.as_ref(), &claims)
    }

    /// Checks whether a custom-claims JSON tail could contain a duplicate standard claim key (`sub`, `iss`, `exp`, or `iat`).
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Custom JSON tail bytes following the leading standard claims prefix.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any 3-byte standard claim token appears in `tail`.
    #[inline]
    fn custom_tail_may_shadow_std_claim(tail: &[u8]) -> bool {
        let len: usize = tail.len();
        let mut i: usize = 0;
        while i + 5 < len {
            if tail[i] == JSON_QUOTE && tail[i + 4] == JSON_QUOTE && tail[i + 5] == JSON_COLON {
                let key: &[u8] = &tail[i + 1..i + 4];
                if key == b"sub" || key == b"iss" || key == b"exp" || key == b"iat" {
                    return true;
                }
            }
            i += 1;
        }
        false
    }

    /// Scans the canonical `generate_token_with_claims` leading prefix `{"iss":"...","exp":...,"iat":...,"sub":"..."` and returns `(iss, exp, iat, sub, tail_pos)`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Decoded JSON payload bytes.
    ///
    /// # Returns
    ///
    /// - `Option<(&str, usize, usize, &str, usize)>` - Parsed standard claims and byte offset immediately after `sub`'s closing quote.
    #[inline]
    fn scan_custom_claims_std_prefix(payload: &[u8]) -> Option<(&str, usize, usize, &str, usize)> {
        if !payload.starts_with(JSON_ISS_FIRST_PREFIX) {
            return None;
        }
        let (iss, pos): (&str, usize) = scan_plain_json_str(payload, JSON_ISS_FIRST_PREFIX.len())?;
        if !payload[pos..].starts_with(JSON_EXP_PREFIX) {
            return None;
        }
        let (exp, pos): (usize, usize) =
            scan_json_usize(payload, pos + JSON_EXP_PREFIX.len(), JSON_COMMA)?;
        if !payload[pos..].starts_with(JSON_IAT_PREFIX) {
            return None;
        }
        let (iat, pos): (usize, usize) =
            scan_json_usize(payload, pos + JSON_IAT_PREFIX.len(), JSON_COMMA)?;
        if !payload[pos..].starts_with(JSON_SUB_LAST_PREFIX) {
            return None;
        }
        let (sub, pos): (&str, usize) =
            scan_plain_json_str(payload, pos + JSON_SUB_LAST_PREFIX.len())?;
        Some((iss, exp, iat, sub, pos + 1))
    }

    /// Parses and validates decoded custom-claims JSON bytes, bypassing `#[serde(flatten)]` `Content` buffering on canonical `iss`-first tokens.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8]` - Mutable decoded JSON payload bytes.
    /// - `&Validation` - Active validation rules.
    /// - `u64` - Cached current Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<Result<CustomExtraJwtClaims<U>, JwtValidationError>>` - Validated claims, error, or `None` to fall back.
    #[inline]
    fn parse_custom_claims_payload<U>(
        payload_slice: &mut [u8],
        validation: &Validation,
        now: u64,
    ) -> Option<Result<CustomExtraJwtClaims<U>, JwtValidationError>>
    where
        U: Clone + Default + Serialize + for<'de> Deserialize<'de>,
    {
        if validation.validate_aud && JwtTlsScratch::payload_may_have_aud(payload_slice) {
            return None;
        }
        if let Some((iss, exp, iat, sub, tail_pos)) =
            Self::scan_custom_claims_std_prefix(payload_slice)
        {
            let tail_byte: Option<u8> = payload_slice.get(tail_pos).copied();
            if tail_byte == Some(JSON_CLOSE_BRACE) && tail_pos + 1 == payload_slice.len() {
                if let Err(err) = Self::validate_standard_claims_hoisted(
                    validation,
                    now,
                    exp,
                    None,
                    sub,
                    iss,
                    Self::extract_single_iss(validation),
                ) {
                    return Some(Err(err));
                }
                let empty_obj: [u8; 2] = [JSON_OPEN_BRACE, JSON_CLOSE_BRACE];
                if let Ok(custom) = serde_json::from_slice::<U>(&empty_obj) {
                    return Some(Ok(CustomExtraJwtClaims {
                        custom,
                        sub: clone_short_str(sub),
                        iss: clone_short_str(iss),
                        exp,
                        iat,
                    }));
                }
            } else if tail_byte == Some(JSON_COMMA)
                && !Self::custom_tail_may_shadow_std_claim(&payload_slice[tail_pos + 1..])
            {
                if let Err(err) = Self::validate_standard_claims_hoisted(
                    validation,
                    now,
                    exp,
                    None,
                    sub,
                    iss,
                    Self::extract_single_iss(validation),
                ) {
                    return Some(Err(err));
                }
                let sub_owned: String = clone_short_str(sub);
                let iss_owned: String = clone_short_str(iss);
                payload_slice[tail_pos] = JSON_OPEN_BRACE;
                let custom_res: Result<U, serde_json::Error> =
                    serde_json::from_slice::<U>(&payload_slice[tail_pos..]);
                payload_slice[tail_pos] = JSON_COMMA;
                if let Ok(custom) = custom_res {
                    return Some(Ok(CustomExtraJwtClaims {
                        custom,
                        sub: sub_owned,
                        iss: iss_owned,
                        exp,
                        iat,
                    }));
                }
            }
        }
        let parsed: CustomExtraJwtClaims<U> = serde_json::from_slice(payload_slice).ok()?;
        Some(
            Self::validate_standard_claims_hoisted(
                validation,
                now,
                parsed.get_exp(),
                None,
                parsed.get_sub().as_str(),
                parsed.get_iss().as_str(),
                Self::extract_single_iss(validation),
            )
            .map(|()| parsed),
        )
    }

    /// Validates a JWT token slice and returns its custom claims.
    ///
    /// # Arguments
    ///
    /// - `&str` - The JWT token slice to validate.
    ///
    /// # Returns
    ///
    /// - `Result<CustomExtraJwtClaims<U>, JwtValidationError>` - The custom claims on success, or a validation error on failure.
    fn validate_token_with_claims_str<U>(
        &self,
        token_str: &str,
    ) -> Result<CustomExtraJwtClaims<U>, JwtValidationError>
    where
        U: Clone + Default + Serialize + for<'de> Deserialize<'de>,
    {
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let verified: Result<Option<(&[u8], u64)>, JwtValidationError> =
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                // SAFETY: Borrow ends before calling user `Deserialize` to prevent re-entrant aliasing.
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                match scratch.verify_hs256_token_ex(token_str.as_bytes(), key, validation, true) {
                    Ok(Some(b64)) => Ok(Some((b64, scratch.cached_unix_sec()))),
                    Ok(None) => Ok(None),
                    Err(err) => Err(err),
                }
            });
        if let Some((payload_b64, now)) = verified? {
            if payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
                let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                    [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
                // SAFETY: `payload_b64.len() <= 340` decodes to at most 255 bytes (`<= STACK_JSON_BUF_LEN`).
                if let Some(decoded_len) =
                    unsafe { b64url_decode_raw(payload_b64, stack_buf.as_mut_ptr().cast::<u8>()) }
                {
                    // SAFETY: `b64url_decode_raw` initialized `decoded_len` bytes at `stack_buf`.
                    let payload_slice: &mut [u8] = unsafe {
                        slice::from_raw_parts_mut(stack_buf.as_mut_ptr().cast::<u8>(), decoded_len)
                    };
                    if let Some(outcome) =
                        Self::parse_custom_claims_payload::<U>(payload_slice, validation, now)
                    {
                        return outcome;
                    }
                }
            } else {
                let mut heap_buf: Vec<u8> = Vec::new();
                if JwtTlsScratch::b64url_decode_into(payload_b64, &mut heap_buf)
                    && let Some(outcome) =
                        Self::parse_custom_claims_payload::<U>(&mut heap_buf, validation, now)
                {
                    return outcome;
                }
            }
        }
        let token_data: TokenData<CustomExtraJwtClaims<U>> =
            decode::<CustomExtraJwtClaims<U>>(token_str, key, validation)?;
        Ok(token_data.claims)
    }

    /// Validates a JWT token and returns its custom claims.
    ///
    /// # Arguments
    ///
    /// - `T` - The JWT token to validate.
    ///
    /// # Returns
    ///
    /// - `Result<CustomExtraJwtClaims<U>, JwtValidationError>` - The custom claims on success, or a validation error on failure.
    #[inline(always)]
    pub fn validate_token_with_claims<U, T>(
        &self,
        token: T,
    ) -> Result<CustomExtraJwtClaims<U>, JwtValidationError>
    where
        U: Clone + Default + Serialize + for<'de> Deserialize<'de>,
        T: AsRef<str>,
    {
        self.validate_token_with_claims_str(token.as_ref())
    }

    /// Non-generic core for generating a JWT token with extra custom fields.
    ///
    /// # Arguments
    ///
    /// - `&str` - The subject (user identifier) to include in the token.
    /// - `HashMap<String, Value>` - Additional key-value pairs to include in the token payload.
    ///
    /// # Returns
    ///
    /// - `Result<JwtToken, String>` - The generated token on success, or an error message on failure.
    fn generate_token_with_extra_claims_str(
        &self,
        sub_str: &str,
        extra: HashMap<String, Value>,
    ) -> Result<JwtToken, String> {
        let expiration_seconds: u64 = self.get_config().get_expiration_seconds();
        let iss_str: &str = self.get_config().get_issuer().as_str();
        let key: &EncodingKey = self.get_encoding_key();
        let token: String = if key.family() == AlgorithmFamily::Hmac {
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let now: usize = scratch.cached_unix_sec() as usize;
                let borrowed: BorrowedExtraClaims<'_> = BorrowedExtraClaims {
                    sub: sub_str,
                    iss: iss_str,
                    exp: now + expiration_seconds as usize,
                    iat: now,
                    extra: &extra,
                };
                scratch.encode_extra_claims_hs256(&borrowed, key)
            })
        } else {
            let now: usize = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as usize;
            let borrowed: BorrowedExtraClaims<'_> = BorrowedExtraClaims {
                sub: sub_str,
                iss: iss_str,
                exp: now + expiration_seconds as usize,
                iat: now,
                extra: &extra,
            };
            encode(&Header::new(Algorithm::HS256), &borrowed, key)
                .map_err(|error: errors::Error| error.to_string())?
        };
        Ok(JwtToken {
            token,
            token_type: clone_short_str(BEARER),
            expires_in: expiration_seconds,
        })
    }

    /// Generates a JWT token with extra custom fields.
    ///
    /// # Arguments
    ///
    /// - `S` - The subject (user identifier) to include in the token.
    /// - `HashMap<String, Value>` - Additional key-value pairs to include in the token payload.
    ///
    /// # Returns
    ///
    /// - `Result<JwtToken, String>` - The generated token on success, or an error message on failure.
    #[inline(always)]
    pub fn generate_token_with_extra_claims<S>(
        &self,
        subject: S,
        extra: HashMap<String, Value>,
    ) -> Result<JwtToken, String>
    where
        S: AsRef<str>,
    {
        self.generate_token_with_extra_claims_str(subject.as_ref(), extra)
    }

    /// Validates decoded extra claims JSON bytes via the single-pass flat scanner or `serde_json` fallback.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Decoded JSON payload bytes.
    /// - `&Validation` - Active validation settings.
    /// - `u64` - Current Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<Result<ExtraJwtClaims, JwtValidationError>>` - Fast-path outcome or `None` to fall back.
    #[inline]
    fn parse_extra_claims_from_payload<const PLAIN_ASCII: bool>(
        payload_slice: &[u8],
        validation: &Validation,
        now: u64,
    ) -> Option<Result<ExtraJwtClaims, JwtValidationError>> {
        if let Some((sub, iss, exp, iat, saw_aud, extra)) =
            parse_extra_claims_fast::<PLAIN_ASCII>(payload_slice)
        {
            if validation.validate_aud && saw_aud {
                return None;
            }
            return match Self::validate_standard_claims_hoisted(
                validation,
                now,
                exp,
                None,
                sub,
                iss,
                Self::extract_single_iss(validation),
            ) {
                Ok(()) => Some(Ok(ExtraJwtClaims {
                    sub: clone_short_str(sub),
                    iss: clone_short_str(iss),
                    exp,
                    iat,
                    extra,
                })),
                Err(err) => Some(Err(err)),
            };
        }
        if validation.validate_aud && JwtTlsScratch::payload_may_have_aud(payload_slice) {
            return None;
        }
        let parsed: ExtraJwtClaims = match serde_json::from_slice(payload_slice) {
            Ok(claims) => claims,
            Err(_) => return None,
        };
        match JwtTlsScratch::validate_standard_claims(
            validation,
            now,
            parsed.get_exp(),
            None,
            parsed.get_sub().as_str(),
            parsed.get_iss().as_str(),
        ) {
            Ok(()) => Some(Ok(parsed)),
            Err(err) => Some(Err(err)),
        }
    }

    /// Cold slow path decoding an oversized extra-claims payload via the reusable heap buffer.
    ///
    /// # Arguments
    ///
    /// - `&mut JwtTlsScratch` - Thread-local scratch state providing the reusable payload buffer.
    /// - `&[u8]` - Base64URL-encoded payload segment.
    /// - `&Validation` - Active JWT validation settings.
    /// - `u64` - Cached current Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<Result<ExtraJwtClaims, JwtValidationError>>` - Parsed extra claims or validation error, or `None` to fall back.
    #[cold]
    #[inline(never)]
    fn validate_token_extra_payload_slow(
        scratch: &mut JwtTlsScratch,
        payload_b64: &[u8],
        validation: &Validation,
        now: u64,
    ) -> Option<Result<ExtraJwtClaims, JwtValidationError>> {
        let payload_buf: &mut Vec<u8> = scratch.get_mut_payload_buf();
        payload_buf.clear();
        if !JwtTlsScratch::b64url_decode_into(payload_b64, payload_buf) {
            return None;
        }
        let outcome: Option<Result<ExtraJwtClaims, JwtValidationError>> =
            Self::parse_extra_claims_from_payload::<false>(
                scratch.get_payload_buf().as_slice(),
                validation,
                now,
            );
        scratch.trim_payload_buf();
        outcome
    }

    /// Non-generic core for validating a JWT token slice and returning its extra claims.
    ///
    /// # Arguments
    ///
    /// - `&str` - The JWT token slice to validate.
    ///
    /// # Returns
    ///
    /// - `Result<ExtraJwtClaims, JwtValidationError>` - The claims with extra fields on success, or a validation error on failure.
    #[inline]
    fn validate_token_with_extra_claims_str(
        &self,
        token_str: &str,
    ) -> Result<ExtraJwtClaims, JwtValidationError> {
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let fast_result: Option<Result<ExtraJwtClaims, JwtValidationError>> =
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let payload_b64: &[u8] = match scratch.verify_hs256_token_ex(
                    token_str.as_bytes(),
                    key,
                    validation,
                    true,
                ) {
                    Ok(Some(b64)) => b64,
                    Ok(None) => return None,
                    Err(err) => return Some(Err(err)),
                };
                let now: u64 = scratch.cached_unix_sec();
                if payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
                    let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                        [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
                    let (decoded_len, plain_ascii): (usize, bool) = unsafe {
                        b64url_decode_raw_plain(payload_b64, stack_buf.as_mut_ptr().cast::<u8>())?
                    };
                    let payload_slice: &[u8] = unsafe {
                        slice::from_raw_parts(stack_buf.as_ptr().cast::<u8>(), decoded_len)
                    };
                    return if plain_ascii {
                        Self::parse_extra_claims_from_payload::<true>(
                            payload_slice,
                            validation,
                            now,
                        )
                    } else {
                        Self::parse_extra_claims_from_payload::<false>(
                            payload_slice,
                            validation,
                            now,
                        )
                    };
                }
                Self::validate_token_extra_payload_slow(scratch, payload_b64, validation, now)
            });
        if let Some(outcome) = fast_result {
            return outcome;
        }
        let token_data: TokenData<ExtraJwtClaims> =
            decode::<ExtraJwtClaims>(token_str, key, validation)?;
        Ok(token_data.claims)
    }

    /// Validates a JWT token and returns its claims with extra fields.
    ///
    /// # Arguments
    ///
    /// - `T` - The JWT token to validate.
    ///
    /// # Returns
    ///
    /// - `Result<ExtraJwtClaims, JwtValidationError>` - The claims with extra fields on success, or a validation error on failure.
    #[inline(always)]
    pub fn validate_token_with_extra_claims<T>(
        &self,
        token: T,
    ) -> Result<ExtraJwtClaims, JwtValidationError>
    where
        T: AsRef<str>,
    {
        self.validate_token_with_extra_claims_str(token.as_ref())
    }

    /// Cold fallback for [`JwtService::validate_token_extra_borrowed`] when payloads exceed stack limits or contain nested/escaped JSON.
    ///
    /// # Arguments
    ///
    /// - `&str` - The JWT token slice to validate.
    /// - `F` - Visitor closure receiving the borrowed claims view.
    ///
    /// # Returns
    ///
    /// - `Result<R, JwtValidationError>` - Visitor return value on success, or a validation error.
    #[cold]
    #[inline(never)]
    fn validate_token_extra_borrowed_slow<R, F>(
        &self,
        token_str: &str,
        visitor: F,
    ) -> Result<R, JwtValidationError>
    where
        F: FnOnce(&ExtraClaimsRef<'_>) -> R,
    {
        let owned: ExtraJwtClaims = self.validate_token_with_extra_claims_str(token_str)?;
        let extra_map: &HashMap<String, Value> = owned.get_extra();
        let mut entries: Vec<(&str, ExtraClaimValueRef<'_>)> = Vec::with_capacity(extra_map.len());
        for (k, v) in extra_map {
            entries.push((k.as_str(), value_to_extra_ref(v)));
        }
        let claims_ref: ExtraClaimsRef<'_> = ExtraClaimsRef {
            sub: owned.get_sub().as_str(),
            iss: owned.get_iss().as_str(),
            exp: owned.get_exp(),
            iat: owned.get_iat(),
            entries: entries.as_slice(),
        };
        Ok(visitor(&claims_ref))
    }

    /// Validates a JWT token with extra claims and invokes `visitor` on a zero-allocation borrowed [`ExtraClaimsRef`].
    ///
    /// Standard HS256 tokens with flat unescaped extra claims (`<= 16` fields, `<= 255B` decoded JSON)
    /// are verified, decoded, parsed, and passed to `visitor` completely on the stack with zero heap
    /// allocations. Larger or nested tokens transparently fall back to full JSON deserialization.
    ///
    /// # Arguments
    ///
    /// - `T` - The JWT token to validate.
    /// - `F` - Closure receiving the validated borrowed [`ExtraClaimsRef`].
    ///
    /// # Returns
    ///
    /// - `Result<R, JwtValidationError>` - Closure return value on success, or a validation error.
    #[inline]
    pub fn validate_token_extra_borrowed<T, R, F>(
        &self,
        token: T,
        visitor: F,
    ) -> Result<R, JwtValidationError>
    where
        T: AsRef<str>,
        F: FnOnce(&ExtraClaimsRef<'_>) -> R,
    {
        let token_str: &str = token.as_ref();
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let verified: Result<Option<(&[u8], u64)>, JwtValidationError> =
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                // SAFETY: Borrow ends before calling user `visitor` to prevent re-entrant aliasing.
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                match scratch.verify_hs256_token_ex(token_str.as_bytes(), key, validation, true) {
                    Ok(Some(b64)) => Ok(Some((b64, scratch.cached_unix_sec()))),
                    Ok(None) => Ok(None),
                    Err(err) => Err(err),
                }
            });
        if let Some((payload_b64, now)) = verified?
            && payload_b64.len() <= STACK_PAYLOAD_B64_MAX
        {
            let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
            // SAFETY: `payload_b64.len() <= 340` decodes to at most 255 bytes (`<= STACK_JSON_BUF_LEN`).
            if let Some((decoded_len, plain_ascii)) =
                unsafe { b64url_decode_raw_plain(payload_b64, stack_buf.as_mut_ptr().cast::<u8>()) }
            {
                // SAFETY: `b64url_decode_raw_plain` initialized `decoded_len` bytes at `stack_buf`.
                let payload_slice: &[u8] =
                    unsafe { slice::from_raw_parts(stack_buf.as_ptr().cast::<u8>(), decoded_len) };
                let mut staged: [MaybeUninit<(&str, ExtraClaimValueRef<'_>)>; EXTRA_STACK_SLOTS] =
                    [const { MaybeUninit::uninit() }; EXTRA_STACK_SLOTS];
                let scanned: Option<BorrowedExtraScan<'_>> = if plain_ascii {
                    scan_extra_claims_borrowed::<true>(payload_slice, &mut staged)
                } else {
                    scan_extra_claims_borrowed::<false>(payload_slice, &mut staged)
                };
                if let Some((sub, iss, exp, iat, saw_aud, staged_len)) = scanned
                    && !(validation.validate_aud && saw_aud)
                {
                    Self::validate_standard_claims_hoisted(
                        validation,
                        now,
                        exp,
                        None,
                        sub,
                        iss,
                        Self::extract_single_iss(validation),
                    )?;
                    // SAFETY: `scan_extra_claims_borrowed*` initialized `staged[..staged_len]`.
                    let entries: &[(&str, ExtraClaimValueRef<'_>)] = unsafe {
                        slice::from_raw_parts(
                            staged.as_ptr().cast::<(&str, ExtraClaimValueRef<'_>)>(),
                            staged_len,
                        )
                    };
                    let claims_ref: ExtraClaimsRef<'_> = ExtraClaimsRef {
                        sub,
                        iss,
                        exp,
                        iat,
                        entries,
                    };
                    return Ok(visitor(&claims_ref));
                }
            }
        }
        self.validate_token_extra_borrowed_slow(token_str, visitor)
    }

    /// Cold fallback scanning an extra-claims payload without a schema-cache hit.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - Decoded JSON payload bytes.
    /// - `bool` - Whether all bytes in `payload_slice` are pre-validated printable ASCII.
    /// - `&mut [MaybeUninit<(&'a str, ExtraClaimValueRef<'a>)>; EXTRA_STACK_SLOTS]` - Stack buffer receiving borrowed extra entries.
    ///
    /// # Returns
    ///
    /// - `Option<BorrowedExtraScan<'a>>` - Scanned claims metadata on fast-path hit, else `None`.
    #[cold]
    #[inline(never)]
    fn scan_extra_claims_borrowed_cold<'a>(
        payload_slice: &'a [u8],
        plain_ascii: bool,
        staged: &mut [MaybeUninit<(&'a str, ExtraClaimValueRef<'a>)>; EXTRA_STACK_SLOTS],
    ) -> Option<BorrowedExtraScan<'a>> {
        if plain_ascii {
            scan_extra_claims_borrowed::<true>(payload_slice, staged)
        } else {
            scan_extra_claims_borrowed::<false>(payload_slice, staged)
        }
    }

    /// Validates a single pre-verified extra-claims token onto `out` using stack decoding, batch schema caching, and fallback.
    ///
    /// # Arguments
    ///
    /// - `(&str, &[u8], bool, u8)` - `(raw_token, payload_b64, sig_ok, known_prefix_blocks)` tuple.
    /// - `&mut [MaybeUninit<u8>; STACK_JSON_BUF_LEN]` - Reusable stack decode scratch buffer.
    /// - `(&Validation, u64, HoistedIss<'_>)` - `(validation, now, hoisted_iss)` validation context.
    /// - `ExtraBatchB64Ctx<'_>` - Preloaded Base64URL decode tables, 128-byte prefix decode cache, and learned batch schema cache.
    /// - `&mut Vec<Result<R, JwtValidationError>>` - Destination output vector.
    /// - `&mut F` - User visitor callback.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn push_verified_extra_borrowed<R, F>(
        &self,
        item: (&str, &[u8], bool, u8),
        stack_buf: &mut [MaybeUninit<u8>; STACK_JSON_BUF_LEN],
        ctx: (&Validation, u64, HoistedIss<'_>),
        b64_ctx: ExtraBatchB64Ctx<'_>,
        out: &mut Vec<Result<R, JwtValidationError>>,
        visitor: &mut F,
    ) where
        F: FnMut(&ExtraClaimsRef<'_>) -> R,
    {
        let (tok_s, payload_b64, sig_ok, known_prefix_blocks): (&str, &[u8], bool, u8) = item;
        let (validation, now, hoisted_iss): (&Validation, u64, HoistedIss<'_>) = ctx;
        let (b64_luts, b64_prefix_cache, schema_cache): ExtraBatchB64Ctx<'_> = b64_ctx;
        let mut handled: Option<Result<R, JwtValidationError>> = None;
        if sig_ok && payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
            let hit_blocks: u8 = if known_prefix_blocks != 0 {
                known_prefix_blocks
            } else if b64_prefix_cache.2 >= 2
                && payload_b64.len() >= 128
                && unsafe { eq_128_bytes(payload_b64.as_ptr(), b64_prefix_cache.0.as_ptr()) }
            {
                2
            } else if b64_prefix_cache.2 >= 1
                && payload_b64.len() >= 64
                && unsafe { eq_64_bytes(payload_b64.as_ptr(), b64_prefix_cache.0.as_ptr()) }
            {
                1
            } else {
                0
            };
            let cached_dec: Option<&[u8]> = if hit_blocks == 2 {
                Some(&b64_prefix_cache.1[..96])
            } else if hit_blocks == 1 {
                Some(&b64_prefix_cache.1[..48])
            } else {
                None
            };
            let skip_copy: bool = hit_blocks != 0 && b64_prefix_cache.3 >= hit_blocks;
            let prefix_dec_len: usize = (hit_blocks as usize) * 48;
            // SAFETY: `payload_b64.len() <= 340` decodes to at most 255 bytes (`<= STACK_JSON_BUF_LEN`).
            if let Some((decoded_len, plain_ascii)) = unsafe {
                b64url_decode_raw_plain_prefix_with_luts(
                    payload_b64,
                    stack_buf.as_mut_ptr().cast::<u8>(),
                    b64_luts,
                    cached_dec,
                    skip_copy,
                )
            } {
                // SAFETY: `b64url_decode_raw_plain_prefix_with_luts` initialized `decoded_len` bytes at `stack_buf`.
                let payload_slice: &[u8] =
                    unsafe { slice::from_raw_parts(stack_buf.as_ptr().cast::<u8>(), decoded_len) };
                if hit_blocks != 0 {
                    b64_prefix_cache.3 = hit_blocks;
                } else if b64_prefix_cache.2 == 0 && plain_ascii && payload_b64.len() >= 64 {
                    if payload_b64.len() >= 128 {
                        b64_prefix_cache.0.copy_from_slice(&payload_b64[..128]);
                        b64_prefix_cache.1.copy_from_slice(&payload_slice[..96]);
                        b64_prefix_cache.2 = 2;
                        b64_prefix_cache.3 = 2;
                    } else {
                        b64_prefix_cache.0[..64].copy_from_slice(&payload_b64[..64]);
                        b64_prefix_cache.1[..48].copy_from_slice(&payload_slice[..48]);
                        b64_prefix_cache.2 = 1;
                        b64_prefix_cache.3 = 1;
                    }
                } else {
                    b64_prefix_cache.3 = 0;
                }
                let mut staged: [MaybeUninit<(&str, ExtraClaimValueRef<'_>)>; EXTRA_STACK_SLOTS] =
                    [const { MaybeUninit::uninit() }; EXTRA_STACK_SLOTS];
                let mut schema_hit: bool = false;
                let scanned: Option<BorrowedExtraScan<'_>> = if plain_ascii && schema_cache.valid {
                    if let Some(hit) = scan_extra_claims_with_schema(
                        payload_slice,
                        prefix_dec_len,
                        schema_cache,
                        &mut staged,
                    ) {
                        schema_hit = true;
                        Some(hit)
                    } else {
                        Self::scan_extra_claims_borrowed_cold(payload_slice, true, &mut staged)
                    }
                } else {
                    Self::scan_extra_claims_borrowed_cold(payload_slice, plain_ascii, &mut staged)
                };
                if let Some((sub, iss, exp, iat, saw_aud, staged_len)) = scanned
                    && !(validation.validate_aud && saw_aud)
                {
                    let std_result: Result<(), JwtValidationError> =
                        if schema_hit && schema_cache.std_claims_ok {
                            Ok(())
                        } else {
                            Self::validate_standard_claims_hoisted(
                                validation,
                                now,
                                exp,
                                None,
                                sub,
                                iss,
                                hoisted_iss,
                            )
                        };
                    if plain_ascii && !schema_cache.valid {
                        let std_ok_no_sub: bool = std_result.is_ok() && validation.sub.is_none();
                        learn_extra_batch_schema(
                            payload_slice,
                            &(sub, iss, exp, iat, saw_aud, staged_len),
                            std_ok_no_sub,
                            schema_cache,
                        );
                    }
                    handled = match std_result {
                        Ok(()) => {
                            // SAFETY: `scan_extra_claims_borrowed` initialized `staged[..staged_len]`.
                            let entries: &[(&str, ExtraClaimValueRef<'_>)] = unsafe {
                                slice::from_raw_parts(
                                    staged.as_ptr().cast::<(&str, ExtraClaimValueRef<'_>)>(),
                                    staged_len,
                                )
                            };
                            let claims_ref: ExtraClaimsRef<'_> = ExtraClaimsRef {
                                sub,
                                iss,
                                exp,
                                iat,
                                entries,
                            };
                            Some(Ok(visitor(&claims_ref)))
                        }
                        Err(err) => Some(Err(err)),
                    };
                }
            }
        }
        if let Some(outcome) = handled {
            out.push(outcome);
        } else {
            out.push(self.validate_token_extra_borrowed(tok_s, visitor));
        }
    }

    /// Validates a batch of JWT tokens in pairs into reusable `out` using dual-stream SHA-256 and zero-allocation borrowed claims.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Slice of JWT tokens to validate.
    /// - `&mut Vec<Result<R, JwtValidationError>>` - Reusable output buffer cleared and populated in input order.
    /// - `F` - Visitor invoked once per valid token with a borrowed [`ExtraClaimsRef`].
    pub fn validate_tokens_extra_borrowed_batch_into<T, R, F>(
        &self,
        tokens: &[T],
        out: &mut Vec<Result<R, JwtValidationError>>,
        mut visitor: F,
    ) where
        T: AsRef<str>,
        F: FnMut(&ExtraClaimsRef<'_>) -> R,
    {
        out.clear();
        let len: usize = tokens.len();
        if len == 0 {
            return;
        }
        out.reserve(len);
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let fast_eligible: Option<&[u8]> = if let DecodingKeyKind::SecretOrDer(secret) = key.kind()
            && key.family() == AlgorithmFamily::Hmac
            && JwtTlsScratch::validation_supports_hs256_fast_ex(validation, true)
        {
            Some(secret.as_slice())
        } else {
            None
        };
        if let Some(secret_bytes) = fast_eligible {
            let hoisted_iss: HoistedIss<'_> = Self::extract_single_iss(validation);
            let (inner_copy, outer_copy, now): ([u32; 8], [u32; 8], u64) =
                JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                    // SAFETY: Borrow ends before invoking user `visitor` to prevent re-entrant aliasing.
                    let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                    let (inner, outer): (&[u32; 8], &[u32; 8]) =
                        scratch.get_or_init_hmac_states(secret_bytes);
                    (*inner, *outer, scratch.cached_unix_sec())
                });
            let mut idx: usize = 0;
            let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
            let b64_luts: NeonB64DecodeLuts = unsafe { load_b64url_decode_plain_luts() };
            let mut cached_p128: [u8; SHA256_BLOCK_LEN * 2] = [0u8; SHA256_BLOCK_LEN * 2];
            let mut cached_st128: [u32; 8] = [0u32; 8];
            let mut has_p128: bool = false;
            let mut cached_p64: [u8; SHA256_BLOCK_LEN] = [0u8; SHA256_BLOCK_LEN];
            let mut cached_st64: [u32; 8] = [0u32; 8];
            let mut has_p64: bool = false;
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_w01: [u8; 32] = [0u8; 32];
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_pre64: Option<Sha256W01Pre> = None;
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_w012: [u8; 48] = [0u8; 48];
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_pre64_w012: Option<Sha256W012Pre> = None;
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_w012_128: [u8; 48] = [0u8; 48];
            #[cfg(target_arch = "aarch64")]
            #[cfg(target_endian = "little")]
            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
            let mut cached_pre128_w012: Option<Sha256W012Pre> = None;
            #[cfg(target_arch = "x86_64")]
            #[cfg(any(target_feature = "sha", not(debug_assertions)))]
            let mut cached_w01_x86: [u8; 32] = [0u8; 32];
            #[cfg(target_arch = "x86_64")]
            #[cfg(any(target_feature = "sha", not(debug_assertions)))]
            let mut cached_pre64_x86: Option<Sha256W01PreX86> = None;
            let mut b64_prefix_cache: ([u8; 128], [u8; 96], u8, u8) = ([0u8; 128], [0u8; 96], 0, 0);
            let mut schema_cache: ExtraBatchSchemaCache = ExtraBatchSchemaCache {
                valid: false,
                iss_first: false,
                sub_ge_48: false,
                std_claims_ok: false,
                mid: [0u8; EXTRA_SCHEMA_MID_CAP],
                mid_len: 0,
                iss_len: 0,
                exp: 0,
                iat: 0,
            };
            while idx + 4 <= len {
                let s0: &str = tokens[idx].as_ref();
                let s1: &str = tokens[idx + 1].as_ref();
                let s2: &str = tokens[idx + 2].as_ref();
                let s3: &str = tokens[idx + 3].as_ref();
                let b0: &[u8] = s0.as_bytes();
                let b1: &[u8] = s1.as_bytes();
                let b2: &[u8] = s2.as_bytes();
                let b3: &[u8] = s3.as_bytes();
                if let (
                    Some((d1_0, d2_0, sig0)),
                    Some((d1_1, d2_1, sig1)),
                    Some((d1_2, d2_2, sig2)),
                    Some((d1_3, d2_3, sig3)),
                ) = (
                    JwtTlsScratch::split_hs256_parts(b0),
                    JwtTlsScratch::split_hs256_parts(b1),
                    JwtTlsScratch::split_hs256_parts(b2),
                    JwtTlsScratch::split_hs256_parts(b3),
                ) {
                    let min_d2: usize = d2_0.min(d2_1).min(d2_2).min(d2_3);
                    let shared_64: bool = min_d2 >= SHA256_BLOCK_LEN
                        && unsafe {
                            eq_32_bytes(b0.as_ptr().add(32), b1.as_ptr().add(32))
                                & eq_32_bytes(b0.as_ptr().add(32), b2.as_ptr().add(32))
                                & eq_32_bytes(b0.as_ptr().add(32), b3.as_ptr().add(32))
                        };
                    let mut quad_b64_prefix_blocks: u8 = 0;
                    let ok_quad: [bool; 4] = if shared_64 {
                        let shared_96: bool = min_d2 >= SHA256_BLOCK_LEN * 2
                            && unsafe {
                                eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                    b1.as_ptr().add(SHA256_BLOCK_LEN),
                                ) & eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                    b2.as_ptr().add(SHA256_BLOCK_LEN),
                                ) & eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN),
                                    b3.as_ptr().add(SHA256_BLOCK_LEN),
                                )
                            };
                        let shared_128: bool = shared_96
                            && unsafe {
                                eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                    b1.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                ) & eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                    b2.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                ) & eq_32_bytes(
                                    b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                    b3.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                )
                            };
                        if shared_128 {
                            quad_b64_prefix_blocks = 1;
                            if !(has_p128
                                && unsafe { eq_128_bytes(b0.as_ptr(), cached_p128.as_ptr()) })
                            {
                                cached_p128.copy_from_slice(&b0[..SHA256_BLOCK_LEN * 2]);
                                let (st, _): ([u32; 8], usize) =
                                    sha256_absorb_prefix_blocks(&inner_copy, &cached_p128);
                                cached_st128 = st;
                                has_p128 = true;
                                #[cfg(target_arch = "aarch64")]
                                #[cfg(target_endian = "little")]
                                #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                                {
                                    cached_pre128_w012 = None;
                                }
                            }
                            let shared_176: bool = min_d2 >= SHA256_BLOCK_LEN * 3
                                && unsafe {
                                    let m0: bool = eq_32_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN * 2),
                                        b1.as_ptr().add(SHA256_BLOCK_LEN * 2),
                                    ) & eq_32_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN * 2),
                                        b2.as_ptr().add(SHA256_BLOCK_LEN * 2),
                                    );
                                    let m1: bool = eq_32_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN * 2),
                                        b3.as_ptr().add(SHA256_BLOCK_LEN * 2),
                                    ) & eq_16_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN * 2 + 32),
                                        b1.as_ptr().add(SHA256_BLOCK_LEN * 2 + 32),
                                    );
                                    let m2: bool = eq_16_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN * 2 + 32),
                                        b2.as_ptr().add(SHA256_BLOCK_LEN * 2 + 32),
                                    ) & eq_16_bytes(
                                        b0.as_ptr().add(SHA256_BLOCK_LEN * 2 + 32),
                                        b3.as_ptr().add(SHA256_BLOCK_LEN * 2 + 32),
                                    );
                                    (m0 & m1) & m2
                                };
                            if shared_176 {
                                quad_b64_prefix_blocks = 2;
                            }
                            #[cfg(target_arch = "aarch64")]
                            #[cfg(target_endian = "little")]
                            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                            {
                                if shared_176 {
                                    let pre12: Sha256W012Pre = match cached_pre128_w012 {
                                        Some(p)
                                            if unsafe {
                                                eq_32_bytes(
                                                    b0.as_ptr().add(SHA256_BLOCK_LEN * 2),
                                                    cached_w012_128.as_ptr(),
                                                ) && eq_16_bytes(
                                                    b0.as_ptr().add(SHA256_BLOCK_LEN * 2 + 32),
                                                    cached_w012_128.as_ptr().add(32),
                                                )
                                            } =>
                                        {
                                            p
                                        }
                                        _ => {
                                            cached_w012_128.copy_from_slice(
                                                &b0[SHA256_BLOCK_LEN * 2
                                                    ..SHA256_BLOCK_LEN * 2 + 48],
                                            );
                                            let p: Sha256W012Pre = unsafe {
                                                let in_abcd: uint32x4_t =
                                                    vld1q_u32(cached_st128.as_ptr());
                                                let in_efgh: uint32x4_t =
                                                    vld1q_u32(cached_st128.as_ptr().add(4));
                                                sha256_precompute_w012_aarch64(
                                                    (in_abcd, in_efgh),
                                                    cached_w012_128.as_ptr(),
                                                    black_box(SHA256_K.as_ptr()),
                                                )
                                            };
                                            cached_pre128_w012 = Some(p);
                                            p
                                        }
                                    };
                                    unsafe {
                                        hmac_sha256_verify_b64_batch_4_prefixed_w012_aarch64(
                                            &cached_st128,
                                            pre12,
                                            &outer_copy,
                                            SHA256_BLOCK_LEN * 2,
                                            [
                                                &b0[SHA256_BLOCK_LEN * 2..d2_0],
                                                &b1[SHA256_BLOCK_LEN * 2..d2_1],
                                                &b2[SHA256_BLOCK_LEN * 2..d2_2],
                                                &b3[SHA256_BLOCK_LEN * 2..d2_3],
                                            ],
                                            [sig0, sig1, sig2, sig3],
                                        )
                                    }
                                } else {
                                    hmac_sha256_verify_b64_batch_4_prefixed(
                                        &cached_st128,
                                        &outer_copy,
                                        SHA256_BLOCK_LEN * 2,
                                        [
                                            &b0[SHA256_BLOCK_LEN * 2..d2_0],
                                            &b1[SHA256_BLOCK_LEN * 2..d2_1],
                                            &b2[SHA256_BLOCK_LEN * 2..d2_2],
                                            &b3[SHA256_BLOCK_LEN * 2..d2_3],
                                        ],
                                        [sig0, sig1, sig2, sig3],
                                    )
                                }
                            }
                            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                            #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                            hmac_sha256_verify_b64_batch_4_prefixed(
                                &cached_st128,
                                &outer_copy,
                                SHA256_BLOCK_LEN * 2,
                                [
                                    &b0[SHA256_BLOCK_LEN * 2..d2_0],
                                    &b1[SHA256_BLOCK_LEN * 2..d2_1],
                                    &b2[SHA256_BLOCK_LEN * 2..d2_2],
                                    &b3[SHA256_BLOCK_LEN * 2..d2_3],
                                ],
                                [sig0, sig1, sig2, sig3],
                            )
                        } else {
                            if !(has_p64
                                && unsafe {
                                    eq_32_bytes(b0.as_ptr().add(32), cached_p64.as_ptr().add(32))
                                })
                            {
                                cached_p64.copy_from_slice(&b0[..SHA256_BLOCK_LEN]);
                                let (st, _): ([u32; 8], usize) =
                                    sha256_absorb_prefix_blocks(&inner_copy, &cached_p64);
                                cached_st64 = st;
                                has_p64 = true;
                                #[cfg(target_arch = "aarch64")]
                                #[cfg(target_endian = "little")]
                                #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                                {
                                    cached_pre64 = None;
                                    cached_pre64_w012 = None;
                                }
                                #[cfg(target_arch = "x86_64")]
                                #[cfg(any(target_feature = "sha", not(debug_assertions)))]
                                {
                                    cached_pre64_x86 = None;
                                }
                            }
                            if shared_96
                                && unsafe {
                                    let m0: bool =
                                        eq_16_bytes(b0.as_ptr().add(85), b1.as_ptr().add(85))
                                            & eq_16_bytes(b0.as_ptr().add(85), b2.as_ptr().add(85));
                                    m0 & eq_16_bytes(b0.as_ptr().add(85), b3.as_ptr().add(85))
                                }
                            {
                                quad_b64_prefix_blocks = 1;
                            }
                            #[cfg(target_arch = "aarch64")]
                            #[cfg(target_endian = "little")]
                            #[cfg(any(target_feature = "sha2", target_os = "macos"))]
                            {
                                if shared_96 {
                                    let shared_112: bool = unsafe {
                                        eq_16_bytes(
                                            b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                            b1.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                        ) & eq_16_bytes(
                                            b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                            b2.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                        ) & eq_16_bytes(
                                            b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                            b3.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                        )
                                    };
                                    if shared_112 {
                                        let pre12: Sha256W012Pre = match cached_pre64_w012 {
                                            Some(p)
                                                if unsafe {
                                                    eq_32_bytes(
                                                        b0.as_ptr().add(SHA256_BLOCK_LEN),
                                                        cached_w012.as_ptr(),
                                                    ) && eq_16_bytes(
                                                        b0.as_ptr().add(SHA256_BLOCK_LEN + 32),
                                                        cached_w012.as_ptr().add(32),
                                                    )
                                                } =>
                                            {
                                                p
                                            }
                                            _ => {
                                                cached_w012.copy_from_slice(
                                                    &b0[SHA256_BLOCK_LEN..SHA256_BLOCK_LEN + 48],
                                                );
                                                let p: Sha256W012Pre = unsafe {
                                                    let in_abcd: uint32x4_t =
                                                        vld1q_u32(cached_st64.as_ptr());
                                                    let in_efgh: uint32x4_t =
                                                        vld1q_u32(cached_st64.as_ptr().add(4));
                                                    sha256_precompute_w012_aarch64(
                                                        (in_abcd, in_efgh),
                                                        cached_w012.as_ptr(),
                                                        black_box(SHA256_K.as_ptr()),
                                                    )
                                                };
                                                cached_pre64_w012 = Some(p);
                                                p
                                            }
                                        };
                                        unsafe {
                                            hmac_sha256_verify_b64_batch_4_prefixed_w012_aarch64(
                                                &cached_st64,
                                                pre12,
                                                &outer_copy,
                                                SHA256_BLOCK_LEN,
                                                [
                                                    &b0[SHA256_BLOCK_LEN..d2_0],
                                                    &b1[SHA256_BLOCK_LEN..d2_1],
                                                    &b2[SHA256_BLOCK_LEN..d2_2],
                                                    &b3[SHA256_BLOCK_LEN..d2_3],
                                                ],
                                                [sig0, sig1, sig2, sig3],
                                            )
                                        }
                                    } else {
                                        let pre: Sha256W01Pre = match cached_pre64 {
                                            Some(p)
                                                if unsafe {
                                                    eq_32_bytes(
                                                        b0.as_ptr().add(SHA256_BLOCK_LEN),
                                                        cached_w01.as_ptr(),
                                                    )
                                                } =>
                                            {
                                                p
                                            }
                                            _ => {
                                                cached_w01.copy_from_slice(
                                                    &b0[SHA256_BLOCK_LEN..SHA256_BLOCK_LEN + 32],
                                                );
                                                let p: Sha256W01Pre = unsafe {
                                                    let in_abcd: uint32x4_t =
                                                        vld1q_u32(cached_st64.as_ptr());
                                                    let in_efgh: uint32x4_t =
                                                        vld1q_u32(cached_st64.as_ptr().add(4));
                                                    sha256_precompute_w01_aarch64(
                                                        (in_abcd, in_efgh),
                                                        cached_w01.as_ptr(),
                                                        black_box(SHA256_K.as_ptr()),
                                                    )
                                                };
                                                cached_pre64 = Some(p);
                                                p
                                            }
                                        };
                                        unsafe {
                                            hmac_sha256_verify_b64_batch_4_prefixed_w01_aarch64(
                                                &cached_st64,
                                                pre,
                                                &outer_copy,
                                                SHA256_BLOCK_LEN,
                                                [
                                                    &b0[SHA256_BLOCK_LEN..d2_0],
                                                    &b1[SHA256_BLOCK_LEN..d2_1],
                                                    &b2[SHA256_BLOCK_LEN..d2_2],
                                                    &b3[SHA256_BLOCK_LEN..d2_3],
                                                ],
                                                [sig0, sig1, sig2, sig3],
                                            )
                                        }
                                    }
                                } else {
                                    hmac_sha256_verify_b64_batch_4_prefixed(
                                        &cached_st64,
                                        &outer_copy,
                                        SHA256_BLOCK_LEN,
                                        [
                                            &b0[SHA256_BLOCK_LEN..d2_0],
                                            &b1[SHA256_BLOCK_LEN..d2_1],
                                            &b2[SHA256_BLOCK_LEN..d2_2],
                                            &b3[SHA256_BLOCK_LEN..d2_3],
                                        ],
                                        [sig0, sig1, sig2, sig3],
                                    )
                                }
                            }
                            #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
                            #[cfg(not(all(target_arch = "aarch64", target_feature = "sha2")))]
                            {
                                #[cfg(target_arch = "x86_64")]
                                #[cfg(any(target_feature = "sha", not(debug_assertions)))]
                                {
                                    if shared_96 && x86_sha_available() {
                                        let pre: Sha256W01PreX86 = match cached_pre64_x86 {
                                            Some(p)
                                                if unsafe {
                                                    eq_32_bytes(
                                                        b0.as_ptr().add(SHA256_BLOCK_LEN),
                                                        cached_w01_x86.as_ptr(),
                                                    )
                                                } =>
                                            {
                                                p
                                            }
                                            _ => {
                                                cached_w01_x86.copy_from_slice(
                                                    &b0[SHA256_BLOCK_LEN..SHA256_BLOCK_LEN + 32],
                                                );
                                                let p: Sha256W01PreX86 = unsafe {
                                                    sha256_precompute_w01_from_state_x86_sha(
                                                        &cached_st64,
                                                        cached_w01_x86.as_ptr(),
                                                    )
                                                };
                                                cached_pre64_x86 = Some(p);
                                                p
                                            }
                                        };
                                        unsafe {
                                            hmac_sha256_verify_b64_batch_4_prefixed_w01_x86_sha(
                                                &cached_st64,
                                                pre,
                                                &outer_copy,
                                                SHA256_BLOCK_LEN,
                                                [
                                                    &b0[SHA256_BLOCK_LEN..d2_0],
                                                    &b1[SHA256_BLOCK_LEN..d2_1],
                                                    &b2[SHA256_BLOCK_LEN..d2_2],
                                                    &b3[SHA256_BLOCK_LEN..d2_3],
                                                ],
                                                [sig0, sig1, sig2, sig3],
                                            )
                                        }
                                    } else {
                                        hmac_sha256_verify_b64_batch_4_prefixed(
                                            &cached_st64,
                                            &outer_copy,
                                            SHA256_BLOCK_LEN,
                                            [
                                                &b0[SHA256_BLOCK_LEN..d2_0],
                                                &b1[SHA256_BLOCK_LEN..d2_1],
                                                &b2[SHA256_BLOCK_LEN..d2_2],
                                                &b3[SHA256_BLOCK_LEN..d2_3],
                                            ],
                                            [sig0, sig1, sig2, sig3],
                                        )
                                    }
                                }
                                #[cfg(target_arch = "x86_64")]
                                #[cfg(all(not(target_feature = "sha"), debug_assertions))]
                                {
                                    hmac_sha256_verify_b64_batch_4_prefixed(
                                        &cached_st64,
                                        &outer_copy,
                                        SHA256_BLOCK_LEN,
                                        [
                                            &b0[SHA256_BLOCK_LEN..d2_0],
                                            &b1[SHA256_BLOCK_LEN..d2_1],
                                            &b2[SHA256_BLOCK_LEN..d2_2],
                                            &b3[SHA256_BLOCK_LEN..d2_3],
                                        ],
                                        [sig0, sig1, sig2, sig3],
                                    )
                                }
                                #[cfg(not(target_arch = "x86_64"))]
                                {
                                    hmac_sha256_verify_b64_batch_4_prefixed(
                                        &cached_st64,
                                        &outer_copy,
                                        SHA256_BLOCK_LEN,
                                        [
                                            &b0[SHA256_BLOCK_LEN..d2_0],
                                            &b1[SHA256_BLOCK_LEN..d2_1],
                                            &b2[SHA256_BLOCK_LEN..d2_2],
                                            &b3[SHA256_BLOCK_LEN..d2_3],
                                        ],
                                        [sig0, sig1, sig2, sig3],
                                    )
                                }
                            }
                        }
                    } else {
                        hmac_sha256_verify_b64_batch_4(
                            &inner_copy,
                            &outer_copy,
                            [&b0[..d2_0], &b1[..d2_1], &b2[..d2_2], &b3[..d2_3]],
                            [sig0, sig1, sig2, sig3],
                        )
                    };
                    let p0_b64: &[u8] = &b0[d1_0 + 1..d2_0];
                    let quad_known_blocks: u8 = if quad_b64_prefix_blocks >= 2
                        && b64_prefix_cache.2 >= 2
                        && unsafe { eq_128_bytes(p0_b64.as_ptr(), b64_prefix_cache.0.as_ptr()) }
                    {
                        2
                    } else if quad_b64_prefix_blocks >= 1
                        && b64_prefix_cache.2 >= 1
                        && unsafe { eq_64_bytes(p0_b64.as_ptr(), b64_prefix_cache.0.as_ptr()) }
                    {
                        1
                    } else {
                        0
                    };
                    let payloads: [(&str, &[u8], bool, u8); 4] = [
                        (s0, p0_b64, ok_quad[0], quad_known_blocks),
                        (s1, &b1[d1_1 + 1..d2_1], ok_quad[1], quad_known_blocks),
                        (s2, &b2[d1_2 + 1..d2_2], ok_quad[2], quad_known_blocks),
                        (s3, &b3[d1_3 + 1..d2_3], ok_quad[3], quad_known_blocks),
                    ];
                    for item in payloads {
                        self.push_verified_extra_borrowed(
                            item,
                            &mut stack_buf,
                            (validation, now, hoisted_iss),
                            (b64_luts, &mut b64_prefix_cache, &mut schema_cache),
                            out,
                            &mut visitor,
                        );
                    }
                } else {
                    out.push(self.validate_token_extra_borrowed(s0, &mut visitor));
                    out.push(self.validate_token_extra_borrowed(s1, &mut visitor));
                    out.push(self.validate_token_extra_borrowed(s2, &mut visitor));
                    out.push(self.validate_token_extra_borrowed(s3, &mut visitor));
                }
                idx += 4;
            }
            while idx + 2 <= len {
                let s0: &str = tokens[idx].as_ref();
                let s1: &str = tokens[idx + 1].as_ref();
                let b0: &[u8] = s0.as_bytes();
                let b1: &[u8] = s1.as_bytes();
                if let (Some((d1_0, d2_0, sig0)), Some((d1_1, d2_1, sig1))) = (
                    JwtTlsScratch::split_hs256_parts(b0),
                    JwtTlsScratch::split_hs256_parts(b1),
                ) {
                    let ok_pair: [bool; 2] = hmac_sha256_verify_b64_batch_2(
                        &inner_copy,
                        &outer_copy,
                        [&b0[..d2_0], &b1[..d2_1]],
                        [sig0, sig1],
                    );
                    let payloads: [(&str, &[u8], bool, u8); 2] = [
                        (s0, &b0[d1_0 + 1..d2_0], ok_pair[0], 0),
                        (s1, &b1[d1_1 + 1..d2_1], ok_pair[1], 0),
                    ];
                    for item in payloads {
                        self.push_verified_extra_borrowed(
                            item,
                            &mut stack_buf,
                            (validation, now, hoisted_iss),
                            (b64_luts, &mut b64_prefix_cache, &mut schema_cache),
                            out,
                            &mut visitor,
                        );
                    }
                } else {
                    out.push(self.validate_token_extra_borrowed(s0, &mut visitor));
                    out.push(self.validate_token_extra_borrowed(s1, &mut visitor));
                }
                idx += 2;
            }
            if idx < len {
                out.push(self.validate_token_extra_borrowed(tokens[idx].as_ref(), &mut visitor));
            }
            return;
        }
        for token in tokens {
            out.push(self.validate_token_extra_borrowed(token.as_ref(), &mut visitor));
        }
    }

    /// Validates a batch of JWT tokens in pairs using dual-stream SHA-256 and passes zero-allocation borrowed claims to `visitor`.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Slice of JWT tokens to validate.
    /// - `F` - Visitor invoked once per valid token with a borrowed [`ExtraClaimsRef`].
    ///
    /// # Returns
    ///
    /// - `Vec<Result<R, JwtValidationError>>` - Per-token visitor results or validation errors in input order.
    #[inline]
    pub fn validate_tokens_extra_borrowed_batch<T, R, F>(
        &self,
        tokens: &[T],
        visitor: F,
    ) -> Vec<Result<R, JwtValidationError>>
    where
        T: AsRef<str>,
        F: FnMut(&ExtraClaimsRef<'_>) -> R,
    {
        let mut results: Vec<Result<R, JwtValidationError>> = Vec::with_capacity(tokens.len());
        self.validate_tokens_extra_borrowed_batch_into(tokens, &mut results, visitor);
        results
    }

    /// Validates decoded extra claims bytes and extracts `target_key` without intermediate allocation.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Decoded JSON payload bytes.
    /// - `&str` - Target extra claim key.
    /// - `&Validation` - Active token validation settings.
    /// - `u64` - Current Unix timestamp in seconds.
    ///
    /// # Returns
    ///
    /// - `Option<Result<Option<Value>, JwtValidationError>>` - Fast-path outcome or `None` to fall back.
    #[inline]
    fn extract_extra_claim_from_payload<const PLAIN_ASCII: bool>(
        payload_slice: &[u8],
        target_key: &str,
        validation: &Validation,
        now: u64,
    ) -> Option<Result<Option<Value>, JwtValidationError>> {
        if let Some((sub, iss, exp, saw_aud, found)) =
            extract_extra_claim_fast::<PLAIN_ASCII>(payload_slice, target_key)
        {
            if validation.validate_aud && saw_aud {
                return None;
            }
            return match Self::validate_standard_claims_hoisted(
                validation,
                now,
                exp,
                None,
                sub,
                iss,
                Self::extract_single_iss(validation),
            ) {
                Ok(()) => Some(Ok(found)),
                Err(err) => Some(Err(err)),
            };
        }
        let mut de: serde_json::Deserializer<SliceRead<'_>> =
            serde_json::Deserializer::from_slice(payload_slice);
        let captured: SingleFieldCapture<'_> =
            match (SingleFieldSeed { target_key }).deserialize(&mut de) {
                Ok(val) => val,
                Err(_) => return None,
            };
        if de.end().is_err() {
            return None;
        }
        if validation.validate_aud && captured.saw_aud {
            return None;
        }
        if !captured.has_exp || !captured.has_iat {
            return None;
        }
        let (Some(sub), Some(iss)) = (captured.sub, captured.iss) else {
            return None;
        };
        match JwtTlsScratch::validate_standard_claims(
            validation,
            now,
            captured.exp,
            None,
            sub.as_ref(),
            iss.as_ref(),
        ) {
            Ok(()) => Some(Ok(captured.target_value)),
            Err(err) => Some(Err(err)),
        }
    }

    /// Non-generic core for extracting a specific field value from a JWT token's extra claims.
    ///
    /// # Arguments
    ///
    /// - `&str` - The JWT token slice to extract the field from.
    /// - `&str` - The key of the field to retrieve.
    ///
    /// # Returns
    ///
    /// - `Result<Option<Value>, JwtValidationError>` - The field value if found, or None, or a validation error.
    fn get_from_token_str(
        &self,
        token_str: &str,
        target_key: &str,
    ) -> Result<Option<Value>, JwtValidationError> {
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let fast_result: Option<Result<Option<Value>, JwtValidationError>> =
            JWT_TLS_SCRATCH.with(|cell: &UnsafeCell<JwtTlsScratch>| {
                let scratch: &mut JwtTlsScratch = unsafe { &mut *cell.get() };
                let payload_b64: &[u8] = match scratch.verify_hs256_token_ex(
                    token_str.as_bytes(),
                    key,
                    validation,
                    true,
                ) {
                    Ok(Some(b64)) => b64,
                    Ok(None) => return None,
                    Err(err) => return Some(Err(err)),
                };
                let now: u64 = scratch.cached_unix_sec();
                if payload_b64.len() <= STACK_PAYLOAD_B64_MAX {
                    let mut stack_buf: [MaybeUninit<u8>; STACK_JSON_BUF_LEN] =
                        [MaybeUninit::uninit(); STACK_JSON_BUF_LEN];
                    let (decoded_len, plain_ascii): (usize, bool) = unsafe {
                        b64url_decode_raw_plain(payload_b64, stack_buf.as_mut_ptr().cast::<u8>())?
                    };
                    let payload_slice: &[u8] = unsafe {
                        slice::from_raw_parts(stack_buf.as_ptr().cast::<u8>(), decoded_len)
                    };
                    return if plain_ascii {
                        Self::extract_extra_claim_from_payload::<true>(
                            payload_slice,
                            target_key,
                            validation,
                            now,
                        )
                    } else {
                        Self::extract_extra_claim_from_payload::<false>(
                            payload_slice,
                            target_key,
                            validation,
                            now,
                        )
                    };
                }
                let payload_buf: &mut Vec<u8> = scratch.get_mut_payload_buf();
                payload_buf.clear();
                if !JwtTlsScratch::b64url_decode_into(payload_b64, payload_buf) {
                    return None;
                }
                let outcome: Option<Result<Option<Value>, JwtValidationError>> =
                    Self::extract_extra_claim_from_payload::<false>(
                        scratch.get_payload_buf().as_slice(),
                        target_key,
                        validation,
                        now,
                    );
                scratch.trim_payload_buf();
                outcome
            });
        if let Some(outcome) = fast_result {
            return outcome;
        }
        let mut claims: ExtraJwtClaims = self.validate_token_with_extra_claims_str(token_str)?;
        Ok(claims.remove(target_key))
    }

    /// Extracts a specific field value from a JWT token's extra claims.
    ///
    /// # Arguments
    ///
    /// - `T` - The JWT token to extract the field from.
    /// - `K` - The key of the field to retrieve.
    ///
    /// # Returns
    ///
    /// - `Result<Option<Value>, JwtValidationError>` - The field value if found, or None, or a validation error.
    #[inline(always)]
    pub fn get_from_token<T, K>(
        &self,
        token: T,
        field_key: K,
    ) -> Result<Option<Value>, JwtValidationError>
    where
        T: AsRef<str>,
        K: AsRef<str>,
    {
        self.get_from_token_str(token.as_ref(), field_key.as_ref())
    }
}

/// Implementation block for ExtraJwtClaims helper methods.
impl ExtraJwtClaims {
    /// Inserts a key-value pair into the extra claims.
    ///
    /// # Arguments
    ///
    /// - `String` - The key to insert.
    /// - `Value` - The value to associate with the key.
    ///
    /// # Returns
    ///
    /// - `Self` - The modified ExtraJwtClaims instance for chaining.
    #[inline(always)]
    pub fn insert(mut self, key: String, value: Value) -> Self {
        self.get_mut_extra().insert(key, value);
        self
    }

    /// Extends the extra claims with additional key-value pairs.
    ///
    /// # Arguments
    ///
    /// - `HashMap<String, Value>` - A HashMap of key-value pairs to add.
    ///
    /// # Returns
    ///
    /// - `Self` - The modified ExtraJwtClaims instance for chaining.
    #[inline(always)]
    pub fn extend_extra(mut self, extra: HashMap<String, Value>) -> Self {
        self.get_mut_extra().extend(extra);
        self
    }

    /// Retrieves a value from the extra claims by key.
    ///
    /// # Arguments
    ///
    /// - `K` - The key to look up.
    ///
    /// # Returns
    ///
    /// - `Option<&Value>` - The value if found, or None.
    #[inline(always)]
    pub fn get<K>(&self, key: K) -> Option<&Value>
    where
        K: AsRef<str>,
    {
        self.get_extra().get(key.as_ref())
    }

    /// Checks if a key exists in the extra claims.
    ///
    /// # Arguments
    ///
    /// - `K` - The key to check.
    ///
    /// # Returns
    ///
    /// - `bool` - True if the key exists, false otherwise.
    #[inline(always)]
    pub fn contains_key<K>(&self, key: K) -> bool
    where
        K: AsRef<str>,
    {
        self.get_extra().contains_key(key.as_ref())
    }

    /// Removes a key from the extra claims and returns its value.
    ///
    /// # Arguments
    ///
    /// - `K` - The key to remove.
    ///
    /// # Returns
    ///
    /// - `Option<Value>` - The removed value if found, or None.
    #[inline(always)]
    pub fn remove<K>(&mut self, key: K) -> Option<Value>
    where
        K: AsRef<str>,
    {
        self.get_mut_extra().remove(key.as_ref())
    }
}

/// Accessor helpers for [`ExtraClaimValueRef`].
impl<'a> ExtraClaimValueRef<'a> {
    /// Returns the borrowed string slice if this value is [`ExtraClaimValueRef::Str`].
    ///
    /// # Returns
    ///
    /// - `Option<&'a str>` - Borrowed string slice or `None`.
    #[inline(always)]
    pub fn as_str(self) -> Option<&'a str> {
        match self {
            ExtraClaimValueRef::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Returns the `u64` integer if this value is [`ExtraClaimValueRef::U64`].
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Unsigned integer value or `None`.
    #[inline(always)]
    pub fn as_u64(self) -> Option<u64> {
        match self {
            ExtraClaimValueRef::U64(n) => Some(n),
            _ => None,
        }
    }

    /// Returns the `i64` integer if this value is [`ExtraClaimValueRef::I64`].
    ///
    /// # Returns
    ///
    /// - `Option<i64>` - Signed integer value or `None`.
    #[inline(always)]
    pub fn as_i64(self) -> Option<i64> {
        match self {
            ExtraClaimValueRef::I64(n) => Some(n),
            _ => None,
        }
    }

    /// Returns the `f64` value if this value is [`ExtraClaimValueRef::F64`].
    ///
    /// # Returns
    ///
    /// - `Option<f64>` - Floating-point value or `None`.
    #[inline(always)]
    pub fn as_f64(self) -> Option<f64> {
        match self {
            ExtraClaimValueRef::F64(v) => Some(v),
            _ => None,
        }
    }

    /// Returns the boolean value if this value is [`ExtraClaimValueRef::Bool`].
    ///
    /// # Returns
    ///
    /// - `Option<bool>` - Boolean value or `None`.
    #[inline(always)]
    pub fn as_bool(self) -> Option<bool> {
        match self {
            ExtraClaimValueRef::Bool(b) => Some(b),
            _ => None,
        }
    }

    /// Returns `true` if this value is [`ExtraClaimValueRef::Null`].
    ///
    /// # Returns
    ///
    /// - `bool` - Whether this claim is JSON `null`.
    #[inline(always)]
    pub fn is_null(self) -> bool {
        matches!(self, ExtraClaimValueRef::Null)
    }

    /// Returns the borrowed nested [`Value`] if this value is [`ExtraClaimValueRef::Json`].
    ///
    /// # Returns
    ///
    /// - `Option<&'a Value>` - Borrowed `serde_json::Value` or `None`.
    #[inline(always)]
    pub fn as_json(self) -> Option<&'a Value> {
        match self {
            ExtraClaimValueRef::Json(v) => Some(v),
            _ => None,
        }
    }
}

/// Lookup helpers for [`ExtraClaimsRef`].
impl<'a> ExtraClaimsRef<'a> {
    /// Looks up an extra claim by key, returning the last occurrence to match JSON object semantics.
    ///
    /// # Arguments
    ///
    /// - `K` - Claim key to search for.
    ///
    /// # Returns
    ///
    /// - `Option<ExtraClaimValueRef<'a>>` - Matching borrowed claim value or `None`.
    #[inline(always)]
    pub fn get<K>(&self, key: K) -> Option<ExtraClaimValueRef<'a>>
    where
        K: AsRef<str>,
    {
        let target: &str = key.as_ref();
        let entries: &[(&'a str, ExtraClaimValueRef<'a>)] = self.get_entries();
        let mut idx: usize = entries.len();
        while idx > 0 {
            idx -= 1;
            let (k, v): (&'a str, ExtraClaimValueRef<'a>) = entries[idx];
            if k == target {
                return Some(v);
            }
        }
        None
    }

    /// Returns whether an extra claim with `key` is present.
    ///
    /// # Arguments
    ///
    /// - `K` - Claim key to test.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `key` exists in extra claims.
    #[inline(always)]
    pub fn contains_key<K>(&self, key: K) -> bool
    where
        K: AsRef<str>,
    {
        self.get(key).is_some()
    }

    /// Returns the number of extra claim entries.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of extra claim entries.
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.get_entries().len()
    }

    /// Returns `true` when no extra claims are present.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether extra claims are empty.
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.get_entries().is_empty()
    }
}
