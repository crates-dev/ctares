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
        let encoding_key: EncodingKey = EncodingKey::from_secret(config.get_secret().as_bytes());
        let decoding_key: DecodingKey = DecodingKey::from_secret(config.get_secret().as_bytes());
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

    /// Takes ownership of an already-allocated string.
    ///
    /// # Arguments
    ///
    /// - `String` - Owned string.
    ///
    /// # Returns
    ///
    /// - `Result<Self::Value, E>` - Owned string wrapper.
    #[inline(always)]
    fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(BorrowedStr(Cow::Owned(v)))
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
            hmac_key: Vec::new(),
            hmac_ready: false,
            inner_state: [0u32; 8],
            outer_state: [0u32; 8],
            json_buf: Vec::with_capacity(INITIAL_SCRATCH_CAPACITY),
            payload_buf: Vec::with_capacity(INITIAL_SCRATCH_CAPACITY),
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

    /// Ensures the cached HS256 midstates match `key_bytes` and computes the 32-byte tag.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes.
    /// - `&[u8]` - Signing input (`header_b64.payload_b64`).
    ///
    /// # Returns
    ///
    /// - `[u8; SHA256_DIGEST_LEN]` - Computed 32-byte HMAC-SHA256 digest.
    #[inline(always)]
    fn sign_hs256_bytes(&mut self, key_bytes: &[u8], message: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
        let Self {
            hmac_key,
            hmac_ready,
            inner_state,
            outer_state,
            ..
        } = self;
        if !*hmac_ready || hmac_key.as_slice() != key_bytes {
            let (inner, outer): ([u32; 8], [u32; 8]) = hmac_sha256_midstate(key_bytes);
            hmac_key.clear();
            hmac_key.extend_from_slice(key_bytes);
            *inner_state = inner;
            *outer_state = outer;
            *hmac_ready = true;
        }
        hmac_sha256_from_midstate(inner_state, outer_state, message)
    }

    /// Verifies `message` against a stack-decoded 32-byte `expected_sig` using cached HS256 midstates.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Secret key bytes.
    /// - `&[u8]` - Signed input (`header_b64.payload_b64`).
    /// - `&[u8; SHA256_DIGEST_LEN]` - Decoded candidate signature bytes.
    ///
    /// # Returns
    ///
    /// - `Result<(), JwtValidationError>` - Ok on matching signature or `InvalidSignature`.
    #[inline(always)]
    fn verify_hs256(
        &mut self,
        key_bytes: &[u8],
        message: &[u8],
        expected_sig: &[u8; SHA256_DIGEST_LEN],
    ) -> Result<(), JwtValidationError> {
        let computed: [u8; SHA256_DIGEST_LEN] = self.sign_hs256_bytes(key_bytes, message);
        if constant_time_eq_32(&computed, expected_sig) {
            Ok(())
        } else {
            Err(JwtValidationError::InvalidSignature)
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
    /// - `Result<String, String>` - Complete `header.payload.signature` JWT string.
    fn finalize_hs256_token(&mut self, key: &EncodingKey) -> Result<String, String> {
        let json_len: usize = self.get_json_buf().len();
        let payload_b64_len: usize = Self::b64url_encoded_len(json_len);
        let total_len: usize =
            HS256_HEADER_PREFIX.len() + payload_b64_len + 1 + HS256_SIGNATURE_B64_LEN;
        let mut out: Vec<u8> = Vec::with_capacity(total_len);
        out.extend_from_slice(HS256_HEADER_PREFIX.as_bytes());
        Self::b64url_encode_into(self.get_json_buf(), &mut out);
        let sig_bytes: [u8; SHA256_DIGEST_LEN] = self.sign_hs256_bytes(key.as_bytes(), &out);
        out.push(JWT_DOT_BYTE);
        Self::b64url_encode_into(&sig_bytes, &mut out);
        if self.get_json_buf().capacity() > MAX_RETAINED_SCRATCH_CAPACITY {
            let buf: &mut Vec<u8> = self.get_mut_json_buf();
            buf.clear();
            buf.shrink_to(INITIAL_SCRATCH_CAPACITY);
        }
        Ok(unsafe { String::from_utf8_unchecked(out) })
    }

    /// Encodes standard claims into `json_buf` without intermediate String allocations and signs.
    ///
    /// # Arguments
    ///
    /// - `&str` - Subject claim.
    /// - `&str` - Issuer claim.
    /// - `usize` - Expiration timestamp.
    /// - `usize` - Issued-at timestamp.
    /// - `usize` - Not-before timestamp.
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>` - Encoded JWT string.
    pub(crate) fn encode_standard_hs256(
        &mut self,
        sub: &str,
        iss: &str,
        exp: usize,
        iat: usize,
        nbf: usize,
        key: &EncodingKey,
    ) -> Result<String, String> {
        let buf: &mut Vec<u8> = self.get_mut_json_buf();
        buf.clear();
        if !Self::needs_json_escape(sub.as_bytes()) && !Self::needs_json_escape(iss.as_bytes()) {
            buf.reserve(sub.len() + iss.len() + 96);
            buf.extend_from_slice(JSON_SUB_PREFIX);
            buf.extend_from_slice(sub.as_bytes());
            buf.extend_from_slice(JSON_ISS_PREFIX);
            buf.extend_from_slice(iss.as_bytes());
            buf.extend_from_slice(JSON_EXP_PREFIX);
            Self::push_usize_ascii(buf, exp);
            buf.extend_from_slice(JSON_IAT_PREFIX);
            Self::push_usize_ascii(buf, iat);
            buf.extend_from_slice(JSON_NBF_PREFIX);
            Self::push_usize_ascii(buf, nbf);
            buf.push(JSON_CLOSE_BRACE);
        } else {
            let claims: BorrowedStandardClaims<'_> = BorrowedStandardClaims {
                sub,
                iss,
                exp,
                iat,
                nbf,
            };
            serde_json::to_writer(buf, &claims)
                .map_err(|error: serde_json::Error| error.to_string())?;
        }
        self.finalize_hs256_token(key)
    }

    /// Encodes arbitrary serializable claims into `json_buf` and signs with HS256.
    ///
    /// # Arguments
    ///
    /// - `&T` - Borrowed claims struct implementing `Serialize`.
    /// - `&EncodingKey` - HMAC encoding key.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>` - Encoded JWT string.
    pub(crate) fn encode_serializable_hs256<T>(
        &mut self,
        claims: &T,
        key: &EncodingKey,
    ) -> Result<String, String>
    where
        T: Serialize,
    {
        let buf: &mut Vec<u8> = self.get_mut_json_buf();
        buf.clear();
        serde_json::to_writer(buf, claims).map_err(|error: serde_json::Error| error.to_string())?;
        self.finalize_hs256_token(key)
    }

    /// Verifies an HS256 token with the standard header and decodes its payload into `payload_buf`.
    ///
    /// Returns `Ok(true)` when verified and decoded into `payload_buf`, `Ok(false)` when caller
    /// should fall back to `jsonwebtoken::decode`, or `Err(JwtValidationError)` on definite failure.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw JWT token bytes.
    /// - `&DecodingKey` - Decoding key.
    /// - `&Validation` - Validation rules.
    ///
    /// # Returns
    ///
    /// - `Result<bool, JwtValidationError>` - Fast-path status or validation error.
    pub(crate) fn verify_and_decode_payload(
        &mut self,
        token: &[u8],
        key: &DecodingKey,
        validation: &Validation,
    ) -> Result<bool, JwtValidationError> {
        if key.family() != AlgorithmFamily::Hmac {
            return Ok(false);
        }
        let key_bytes: &[u8] = match key.kind() {
            DecodingKeyKind::SecretOrDer(secret) => secret.as_slice(),
            DecodingKeyKind::RsaModulusExponent { .. } => return Ok(false),
        };
        if !Self::validation_supports_hs256_fast(validation) {
            return Ok(false);
        }
        let Some((dot1, dot2)) = Self::split_hs256_parts(token) else {
            return Ok(false);
        };
        let sig_b64: &[u8] = &token[dot2 + 1..];
        let Some(sig_bytes) = b64url_decode_sig_32(sig_b64) else {
            return Ok(false);
        };
        self.verify_hs256(key_bytes, &token[..dot2], &sig_bytes)?;
        let payload_b64: &[u8] = &token[dot1 + 1..dot2];
        let payload_buf: &mut Vec<u8> = self.get_mut_payload_buf();
        payload_buf.clear();
        Ok(Self::b64url_decode_into(payload_b64, payload_buf))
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

    /// Checks whether `validation` can be evaluated cleanly on the HS256 fast path.
    ///
    /// # Arguments
    ///
    /// - `&Validation` - Validation configuration.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when HS256 fast path applies.
    #[inline(always)]
    pub(crate) fn validation_supports_hs256_fast(validation: &Validation) -> bool {
        if validation.algorithms.is_empty()
            || validation.aud.is_some()
            || validation.reject_tokens_expiring_in_less_than != 0
        {
            return false;
        }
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
        for req in &validation.required_spec_claims {
            let req_str: &str = req.as_str();
            if req_str != CLAIM_EXP
                && req_str != CLAIM_SUB
                && req_str != CLAIM_ISS
                && req_str != CLAIM_IAT
                && req_str != CLAIM_NBF
            {
                return false;
            }
        }
        true
    }

    /// Checks whether `validation` requires `nbf` or enables `nbf` checking.
    ///
    /// # Arguments
    ///
    /// - `&Validation` - Validation configuration.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if `nbf` must be inspected.
    #[inline(always)]
    pub(crate) fn validation_needs_nbf(validation: &Validation) -> bool {
        validation.validate_nbf
            || (!validation.required_spec_claims.is_empty()
                && validation.required_spec_claims.contains(CLAIM_NBF))
    }

    /// Validates the canonical HS256 header prefix and locates the two `.` delimiters.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw JWT bytes.
    ///
    /// # Returns
    ///
    /// - `Option<(usize, usize)>` - Indices of the first and second `.` bytes for HS256 tokens.
    #[inline(always)]
    pub(crate) fn split_hs256_parts(bytes: &[u8]) -> Option<(usize, usize)> {
        let prefix: &[u8] = HS256_HEADER_PREFIX.as_bytes();
        let dot1: usize = HS256_HEADER_B64.len();
        let min_len: usize = prefix.len() + 1 + HS256_SIGNATURE_B64_LEN;
        if bytes.len() < min_len || !bytes.starts_with(prefix) {
            return None;
        }
        let dot2: usize = bytes.len() - HS256_SIGNATURE_B64_LEN - 1;
        if bytes[dot2] != JWT_DOT_BYTE {
            return None;
        }
        if bytes[dot1 + 1..dot2].contains(&JWT_DOT_BYTE) {
            return None;
        }
        Some((dot1, dot2))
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
        exp: usize,
        nbf: Option<usize>,
        sub: &str,
        iss: &str,
    ) -> Result<(), JwtValidationError> {
        let exp_u64: u64 = exp as u64;
        if validation.validate_exp || validation.validate_nbf {
            let now: u64 = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if exp_u64 < validation.reject_tokens_expiring_in_less_than {
                return Err(JwtValidationError::Other(String::new()));
            }
            if validation.validate_exp
                && exp_u64 - validation.reject_tokens_expiring_in_less_than
                    < now.saturating_sub(validation.leeway)
            {
                return Err(JwtValidationError::Expired);
            }
            if let Some(nbf_val) = nbf
                && validation.validate_nbf
                && (nbf_val as u64) > now.saturating_add(validation.leeway)
            {
                return Err(JwtValidationError::NotYetValid);
            }
        }
        if let Some(correct_sub) = validation.sub.as_deref()
            && sub != correct_sub
        {
            return Err(JwtValidationError::InvalidSubject);
        }
        if let Some(correct_iss) = validation.iss.as_ref()
            && !correct_iss.contains(iss)
        {
            return Err(JwtValidationError::InvalidIssuer);
        }
        Ok(())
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
        let mut idx: usize = 0;
        let len: usize = bytes.len();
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

    /// Encodes `input` using unpadded base64url directly into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input bytes.
    /// - `&mut Vec<u8>` - Destination buffer with sufficient capacity.
    #[inline(always)]
    pub(crate) fn b64url_encode_into(input: &[u8], out: &mut Vec<u8>) {
        let add_len: usize = Self::b64url_encoded_len(input.len());
        out.reserve(add_len);
        let base: usize = out.len();
        let mut dst: *mut u8 = unsafe { out.as_mut_ptr().add(base) };
        let (chunks, rem): (&[[u8; 3]], &[u8]) = input.as_chunks::<3>();
        for chunk in chunks {
            let n: usize =
                ((chunk[0] as usize) << 16) | ((chunk[1] as usize) << 8) | (chunk[2] as usize);
            unsafe {
                *dst = B64URL_ENCODE_TABLE[(n >> 18) & 0x3F];
                *dst.add(1) = B64URL_ENCODE_TABLE[(n >> 12) & 0x3F];
                *dst.add(2) = B64URL_ENCODE_TABLE[(n >> 6) & 0x3F];
                *dst.add(3) = B64URL_ENCODE_TABLE[n & 0x3F];
                dst = dst.add(4);
            }
        }
        if rem.len() == 1 {
            let b0: usize = rem[0] as usize;
            unsafe {
                *dst = B64URL_ENCODE_TABLE[b0 >> 2];
                *dst.add(1) = B64URL_ENCODE_TABLE[(b0 & 0x03) << 4];
            }
        } else if rem.len() == 2 {
            let b0: usize = rem[0] as usize;
            let b1: usize = rem[1] as usize;
            unsafe {
                *dst = B64URL_ENCODE_TABLE[b0 >> 2];
                *dst.add(1) = B64URL_ENCODE_TABLE[((b0 & 0x03) << 4) | (b1 >> 4)];
                *dst.add(2) = B64URL_ENCODE_TABLE[(b1 & 0x0F) << 2];
            }
        }
        unsafe {
            out.set_len(base + add_len);
        }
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
        let full_groups: usize = len >> 2;
        let decoded_len: usize = full_groups * 3 + if rem == 0 { 0 } else { rem - 1 };
        out.reserve(decoded_len);
        let base: usize = out.len();
        let mut dst: *mut u8 = unsafe { out.as_mut_ptr().add(base) };
        let mut bad: u8 = 0;
        let (chunks, tail): (&[[u8; 4]], &[u8]) = input.as_chunks::<4>();
        for chunk in chunks {
            let c0: u8 = B64URL_DECODE_TABLE[chunk[0] as usize];
            let c1: u8 = B64URL_DECODE_TABLE[chunk[1] as usize];
            let c2: u8 = B64URL_DECODE_TABLE[chunk[2] as usize];
            let c3: u8 = B64URL_DECODE_TABLE[chunk[3] as usize];
            bad |= c0 | c1;
            bad |= c2 | c3;
            unsafe {
                *dst = (c0 << 2) | (c1 >> 4);
                *dst.add(1) = (c1 << 4) | (c2 >> 2);
                *dst.add(2) = (c2 << 6) | c3;
                dst = dst.add(3);
            }
        }
        if rem == 2 {
            let c0: u8 = B64URL_DECODE_TABLE[tail[0] as usize];
            let c1: u8 = B64URL_DECODE_TABLE[tail[1] as usize];
            bad |= c0 | c1;
            if (c1 & 0x0F) != 0 {
                return false;
            }
            unsafe {
                *dst = (c0 << 2) | (c1 >> 4);
            }
        } else if rem == 3 {
            let c0: u8 = B64URL_DECODE_TABLE[tail[0] as usize];
            let c1: u8 = B64URL_DECODE_TABLE[tail[1] as usize];
            let c2: u8 = B64URL_DECODE_TABLE[tail[2] as usize];
            bad |= c0 | c1;
            bad |= c2;
            if (c2 & 0x03) != 0 {
                return false;
            }
            unsafe {
                *dst = (c0 << 2) | (c1 >> 4);
                *dst.add(1) = (c1 << 4) | (c2 >> 2);
            }
        }
        if (bad & 0x80) != 0 {
            return false;
        }
        unsafe {
            out.set_len(base + decoded_len);
        }
        true
    }
}

/// Implementation block for JwtService core functionality.
impl JwtService {
    /// Generates a JWT token for the given subject.
    ///
    /// # Arguments
    ///
    /// - `S` - The subject (user identifier) to include in the token.
    ///
    /// # Returns
    ///
    /// - `Result<JwtToken, String>` - The generated token on success, or an error message on failure.
    pub fn generate_token<S>(&self, subject: S) -> Result<JwtToken, String>
    where
        S: AsRef<str>,
    {
        let now: usize = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as usize;
        let expiration_seconds: u64 = self.get_config().get_expiration_seconds();
        let exp: usize = now + expiration_seconds as usize;
        let sub_str: &str = subject.as_ref();
        let iss_str: &str = self.get_config().get_issuer().as_str();
        let key: &EncodingKey = self.get_encoding_key();
        let token: String = if key.family() == AlgorithmFamily::Hmac {
            JWT_TLS_SCRATCH.with(|cell: &RefCell<JwtTlsScratch>| {
                cell.borrow_mut()
                    .encode_standard_hs256(sub_str, iss_str, exp, now, now, key)
            })?
        } else {
            let claims: BorrowedStandardClaims<'_> = BorrowedStandardClaims {
                sub: sub_str,
                iss: iss_str,
                exp,
                iat: now,
                nbf: now,
            };
            encode(&Header::new(Algorithm::HS256), &claims, key)
                .map_err(|error: errors::Error| error.to_string())?
        };
        Ok(JwtToken {
            token,
            token_type: String::from(BEARER),
            expires_in: expiration_seconds,
        })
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
    pub fn validate_token<T>(&self, token: T) -> Result<JwtExtraJwtClaims, JwtValidationError>
    where
        T: AsRef<str>,
    {
        let token_str: &str = token.as_ref();
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let fast_result: Option<Result<JwtExtraJwtClaims, JwtValidationError>> = JWT_TLS_SCRATCH
            .with(|cell: &RefCell<JwtTlsScratch>| {
                let mut scratch: RefMut<'_, JwtTlsScratch> = cell.borrow_mut();
                let verified: bool = match scratch.verify_and_decode_payload(
                    token_str.as_bytes(),
                    key,
                    validation,
                ) {
                    Ok(flag) => flag,
                    Err(err) => return Some(Err(err)),
                };
                if !verified {
                    return None;
                }
                let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
                if let Some((sub, iss, exp, iat, nbf)) = parse_standard_claims_fast(payload_slice) {
                    let check_res: Result<(), JwtValidationError> =
                        JwtTlsScratch::validate_standard_claims(
                            validation,
                            exp,
                            Some(nbf),
                            sub,
                            iss,
                        );
                    let outcome: Option<Result<JwtExtraJwtClaims, JwtValidationError>> =
                        match check_res {
                            Ok(()) => Some(Ok(JwtExtraJwtClaims {
                                sub: sub.to_owned(),
                                iss: iss.to_owned(),
                                exp,
                                iat,
                                nbf,
                            })),
                            Err(JwtValidationError::Other(_)) => None,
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
                    parsed.get_exp(),
                    Some(parsed.get_nbf()),
                    parsed.get_sub().as_str(),
                    parsed.get_iss().as_str(),
                ) {
                    Ok(()) => Some(Ok(parsed)),
                    Err(JwtValidationError::Other(_)) => None,
                    Err(err) => Some(Err(err)),
                }
            });
        if let Some(outcome) = fast_result {
            return outcome;
        }
        let token_data: TokenData<JwtExtraJwtClaims> =
            decode::<JwtExtraJwtClaims>(token_str, key, validation)?;
        Ok(token_data.claims)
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
    pub fn get_subject_from_token<T>(&self, token: T) -> Result<String, String>
    where
        T: AsRef<str>,
    {
        let token_str: &str = token.as_ref();
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        let fast_result: Option<Result<String, JwtValidationError>> =
            JWT_TLS_SCRATCH.with(|cell: &RefCell<JwtTlsScratch>| {
                let mut scratch: RefMut<'_, JwtTlsScratch> = cell.borrow_mut();
                let verified: bool = match scratch.verify_and_decode_payload(
                    token_str.as_bytes(),
                    key,
                    validation,
                ) {
                    Ok(flag) => flag,
                    Err(err) => return Some(Err(err)),
                };
                if !verified {
                    return None;
                }
                let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
                if let Some((sub, iss, exp, _, nbf)) = parse_standard_claims_fast(payload_slice) {
                    let check_res: Result<(), JwtValidationError> =
                        JwtTlsScratch::validate_standard_claims(
                            validation,
                            exp,
                            Some(nbf),
                            sub,
                            iss,
                        );
                    let result: Option<Result<String, JwtValidationError>> = match check_res {
                        Ok(()) => Some(Ok(sub.to_owned())),
                        Err(JwtValidationError::Other(_)) => None,
                        Err(err) => Some(Err(err)),
                    };
                    scratch.trim_payload_buf();
                    return result;
                }
                if validation.validate_aud && JwtTlsScratch::payload_may_have_aud(payload_slice) {
                    return None;
                }
                let parsed: BorrowedStandardValidate<'_> =
                    match serde_json::from_slice(payload_slice) {
                        Ok(claims) => claims,
                        Err(_) => return None,
                    };
                let _: usize = parsed.iat;
                let check_res: Result<(), JwtValidationError> =
                    JwtTlsScratch::validate_standard_claims(
                        validation,
                        parsed.exp,
                        Some(parsed.nbf),
                        parsed.sub.as_ref(),
                        parsed.iss.as_ref(),
                    );
                let result: Option<Result<String, JwtValidationError>> = match check_res {
                    Ok(()) => Some(Ok(parsed.sub.into_owned())),
                    Err(JwtValidationError::Other(_)) => None,
                    Err(err) => Some(Err(err)),
                };
                scratch.trim_payload_buf();
                result
            });
        if let Some(outcome) = fast_result {
            return outcome.map_err(|e: JwtValidationError| e.to_string());
        }
        let claims: JwtExtraJwtClaims = self
            .validate_token(token_str)
            .map_err(|e: JwtValidationError| e.to_string())?;
        Ok(claims.sub)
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
    pub fn is_token_expired<T>(&self, token: T) -> Result<bool, String>
    where
        T: AsRef<str>,
    {
        let token_str: &str = token.as_ref();
        let key: &DecodingKey = self.get_decoding_key();
        let default_validation: &Validation =
            DEFAULT_HS256_VALIDATION.get_or_init(|| Validation::new(Algorithm::HS256));
        let fast_result: Option<Result<bool, JwtValidationError>> =
            JWT_TLS_SCRATCH.with(|cell: &RefCell<JwtTlsScratch>| {
                let mut scratch: RefMut<'_, JwtTlsScratch> = cell.borrow_mut();
                let verified: bool = match scratch.verify_and_decode_payload(
                    token_str.as_bytes(),
                    key,
                    default_validation,
                ) {
                    Ok(flag) => flag,
                    Err(err) => return Some(Err(err)),
                };
                if !verified {
                    return None;
                }
                let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
                let exp_u64: u64 =
                    if let Some((_, _, exp, _, _)) = parse_standard_claims_fast(payload_slice) {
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
                let now: u64 = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let expired_beyond_leeway: bool =
                    exp_u64 < now.saturating_sub(default_validation.leeway);
                scratch.trim_payload_buf();
                if expired_beyond_leeway {
                    return Some(Err(JwtValidationError::Expired));
                }
                Some(Ok(exp_u64 < now))
            });
        match fast_result {
            Some(Ok(expired)) => return Ok(expired),
            Some(Err(JwtValidationError::Expired)) => {
                return Err(errors::Error::from(errors::ErrorKind::ExpiredSignature).to_string());
            }
            Some(Err(JwtValidationError::InvalidSignature)) => {
                return Err(errors::Error::from(errors::ErrorKind::InvalidSignature).to_string());
            }
            _ => {}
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
}

/// Implementation block for JwtService with custom claims support.
impl JwtService {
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
    pub fn generate_token_with_claims<U, S>(
        &self,
        subject: S,
        claims: U,
    ) -> Result<JwtToken, String>
    where
        U: Clone + Default + Serialize + for<'de> Deserialize<'de>,
        S: AsRef<str>,
    {
        let now: usize = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as usize;
        let expiration_seconds: u64 = self.get_config().get_expiration_seconds();
        let borrowed: BorrowedCustomClaims<'_, U> = BorrowedCustomClaims {
            custom: &claims,
            sub: subject.as_ref(),
            iss: self.get_config().get_issuer().as_str(),
            exp: now + expiration_seconds as usize,
            iat: now,
        };
        let key: &EncodingKey = self.get_encoding_key();
        let token: String = if key.family() == AlgorithmFamily::Hmac {
            JWT_TLS_SCRATCH.with(|cell: &RefCell<JwtTlsScratch>| {
                cell.borrow_mut().encode_serializable_hs256(&borrowed, key)
            })?
        } else {
            encode(&Header::new(Algorithm::HS256), &borrowed, key)
                .map_err(|error: errors::Error| error.to_string())?
        };
        Ok(JwtToken {
            token,
            token_type: String::from(BEARER),
            expires_in: expiration_seconds,
        })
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
    pub fn validate_token_with_claims<U, T>(
        &self,
        token: T,
    ) -> Result<CustomExtraJwtClaims<U>, JwtValidationError>
    where
        U: Clone + Default + Serialize + for<'de> Deserialize<'de>,
        T: AsRef<str>,
    {
        let token_str: &str = token.as_ref();
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        if !JwtTlsScratch::validation_needs_nbf(validation) {
            let fast_result: Option<Result<CustomExtraJwtClaims<U>, JwtValidationError>> =
                JWT_TLS_SCRATCH.with(|cell: &RefCell<JwtTlsScratch>| {
                    let mut scratch: RefMut<'_, JwtTlsScratch> = cell.borrow_mut();
                    let verified: bool = match scratch.verify_and_decode_payload(
                        token_str.as_bytes(),
                        key,
                        validation,
                    ) {
                        Ok(flag) => flag,
                        Err(err) => return Some(Err(err)),
                    };
                    if !verified {
                        return None;
                    }
                    let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
                    if validation.validate_aud && JwtTlsScratch::payload_may_have_aud(payload_slice)
                    {
                        return None;
                    }
                    let parsed: CustomExtraJwtClaims<U> =
                        match serde_json::from_slice(payload_slice) {
                            Ok(claims) => claims,
                            Err(_) => return None,
                        };
                    scratch.trim_payload_buf();
                    match JwtTlsScratch::validate_standard_claims(
                        validation,
                        parsed.get_exp(),
                        None,
                        parsed.get_sub().as_str(),
                        parsed.get_iss().as_str(),
                    ) {
                        Ok(()) => Some(Ok(parsed)),
                        Err(JwtValidationError::Other(_)) => None,
                        Err(err) => Some(Err(err)),
                    }
                });
            if let Some(outcome) = fast_result {
                return outcome;
            }
        }
        let token_data: TokenData<CustomExtraJwtClaims<U>> =
            decode::<CustomExtraJwtClaims<U>>(token_str, key, validation)?;
        Ok(token_data.claims)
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
    pub fn generate_token_with_extra_claims<S>(
        &self,
        subject: S,
        extra: HashMap<String, Value>,
    ) -> Result<JwtToken, String>
    where
        S: AsRef<str>,
    {
        let now: usize = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as usize;
        let expiration_seconds: u64 = self.get_config().get_expiration_seconds();
        let borrowed: BorrowedExtraClaims<'_> = BorrowedExtraClaims {
            sub: subject.as_ref(),
            iss: self.get_config().get_issuer().as_str(),
            exp: now + expiration_seconds as usize,
            iat: now,
            extra: &extra,
        };
        let key: &EncodingKey = self.get_encoding_key();
        let token: String = if key.family() == AlgorithmFamily::Hmac {
            JWT_TLS_SCRATCH.with(|cell: &RefCell<JwtTlsScratch>| {
                cell.borrow_mut().encode_serializable_hs256(&borrowed, key)
            })?
        } else {
            encode(&Header::new(Algorithm::HS256), &borrowed, key)
                .map_err(|error: errors::Error| error.to_string())?
        };
        Ok(JwtToken {
            token,
            token_type: String::from(BEARER),
            expires_in: expiration_seconds,
        })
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
    pub fn validate_token_with_extra_claims<T>(
        &self,
        token: T,
    ) -> Result<ExtraJwtClaims, JwtValidationError>
    where
        T: AsRef<str>,
    {
        let token_str: &str = token.as_ref();
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        if !JwtTlsScratch::validation_needs_nbf(validation) {
            let fast_result: Option<Result<ExtraJwtClaims, JwtValidationError>> = JWT_TLS_SCRATCH
                .with(|cell: &RefCell<JwtTlsScratch>| {
                    let mut scratch: RefMut<'_, JwtTlsScratch> = cell.borrow_mut();
                    let verified: bool = match scratch.verify_and_decode_payload(
                        token_str.as_bytes(),
                        key,
                        validation,
                    ) {
                        Ok(flag) => flag,
                        Err(err) => return Some(Err(err)),
                    };
                    if !verified {
                        return None;
                    }
                    let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
                    if validation.validate_aud && JwtTlsScratch::payload_may_have_aud(payload_slice)
                    {
                        return None;
                    }
                    let parsed: ExtraJwtClaims = match serde_json::from_slice(payload_slice) {
                        Ok(claims) => claims,
                        Err(_) => return None,
                    };
                    scratch.trim_payload_buf();
                    match JwtTlsScratch::validate_standard_claims(
                        validation,
                        parsed.get_exp(),
                        None,
                        parsed.get_sub().as_str(),
                        parsed.get_iss().as_str(),
                    ) {
                        Ok(()) => Some(Ok(parsed)),
                        Err(JwtValidationError::Other(_)) => None,
                        Err(err) => Some(Err(err)),
                    }
                });
            if let Some(outcome) = fast_result {
                return outcome;
            }
        }
        let token_data: TokenData<ExtraJwtClaims> =
            decode::<ExtraJwtClaims>(token_str, key, validation)?;
        Ok(token_data.claims)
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
    pub fn get_from_token<T, K>(
        &self,
        token: T,
        field_key: K,
    ) -> Result<Option<Value>, JwtValidationError>
    where
        T: AsRef<str>,
        K: AsRef<str>,
    {
        let token_str: &str = token.as_ref();
        let target_key: &str = field_key.as_ref();
        let key: &DecodingKey = self.get_decoding_key();
        let validation: &Validation = self.get_validation();
        if !JwtTlsScratch::validation_needs_nbf(validation) {
            let fast_result: Option<Result<Option<Value>, JwtValidationError>> = JWT_TLS_SCRATCH
                .with(|cell: &RefCell<JwtTlsScratch>| {
                    let mut scratch: RefMut<'_, JwtTlsScratch> = cell.borrow_mut();
                    let verified: bool = match scratch.verify_and_decode_payload(
                        token_str.as_bytes(),
                        key,
                        validation,
                    ) {
                        Ok(flag) => flag,
                        Err(err) => return Some(Err(err)),
                    };
                    if !verified {
                        return None;
                    }
                    let payload_slice: &[u8] = scratch.get_payload_buf().as_slice();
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
                    let check_res: Result<(), JwtValidationError> =
                        JwtTlsScratch::validate_standard_claims(
                            validation,
                            captured.exp,
                            None,
                            sub.as_ref(),
                            iss.as_ref(),
                        );
                    let outcome: Option<Result<Option<Value>, JwtValidationError>> = match check_res
                    {
                        Ok(()) => Some(Ok(captured.target_value)),
                        Err(JwtValidationError::Other(_)) => None,
                        Err(err) => Some(Err(err)),
                    };
                    scratch.trim_payload_buf();
                    outcome
                });
            if let Some(outcome) = fast_result {
                return outcome;
            }
        }
        let mut claims: ExtraJwtClaims = self.validate_token_with_extra_claims(token_str)?;
        Ok(claims.remove(target_key))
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
