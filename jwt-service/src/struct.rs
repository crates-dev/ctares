use super::*;

/// JWT configuration struct containing secret key, expiration time, and issuer.
#[derive(Clone, Data, Debug, Default, Deserialize, Serialize)]
pub struct JwtConfig {
    /// The secret key used for signing JWT tokens.
    pub(crate) secret: String,
    /// Token expiration time in seconds.
    #[get(type(copy))]
    pub(crate) expiration_seconds: u64,
    /// The issuer of the JWT token.
    pub(crate) issuer: String,
}

/// Standard JWT claims struct with common fields.
#[derive(Clone, Data, Debug, Default, Deserialize, Serialize)]
pub struct JwtExtraJwtClaims {
    /// The subject (user identifier) of the token.
    pub(crate) sub: String,
    /// The issuer of the token.
    pub(crate) iss: String,
    /// Expiration time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) exp: usize,
    /// Issued at time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) iat: usize,
    /// Not before time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) nbf: usize,
}

/// JWT token response struct containing the token and metadata.
#[derive(Clone, Data, Debug, Default, Deserialize, Serialize)]
pub struct JwtToken {
    /// The encoded JWT token string.
    pub(crate) token: String,
    /// The token type (typically the `Bearer` scheme).
    pub(crate) token_type: String,
    /// Token expiration time in seconds.
    #[get(type(copy))]
    pub(crate) expires_in: u64,
}

/// JWT service struct providing token generation and validation functionality.
#[derive(Clone, Data, Debug)]
pub struct JwtService {
    /// The JWT configuration.
    pub(crate) config: JwtConfig,
    /// The encoding key for signing tokens.
    pub(crate) encoding_key: EncodingKey,
    /// The decoding key for verifying tokens.
    pub(crate) decoding_key: DecodingKey,
    /// The validation settings for token verification.
    pub(crate) validation: Validation,
}

/// Generic JWT claims struct that supports custom payload data.
#[derive(Clone, Data, Debug, Default, Deserialize, Serialize)]
pub struct CustomExtraJwtClaims<T: Default> {
    /// The custom payload data.
    #[serde(flatten)]
    pub(crate) custom: T,
    /// The subject (user identifier) of the token.
    pub(crate) sub: String,
    /// The issuer of the token.
    pub(crate) iss: String,
    /// Expiration time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) exp: usize,
    /// Issued at time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) iat: usize,
}

/// Extended JWT claims struct with support for custom extra fields.
#[derive(Clone, Data, Debug, Default, Deserialize, Serialize)]
pub struct ExtraJwtClaims {
    /// The subject (user identifier) of the token.
    pub(crate) sub: String,
    /// The issuer of the token.
    pub(crate) iss: String,
    /// Expiration time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) exp: usize,
    /// Issued at time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) iat: usize,
    /// Additional custom claims.
    #[serde(flatten)]
    pub(super) extra: HashMap<String, Value>,
}

/// Borrowed serialization payload for standard JWT claims.
#[derive(Serialize)]
pub(crate) struct BorrowedStandardClaims<'a> {
    /// Subject claim slice.
    pub(crate) sub: &'a str,
    /// Issuer claim slice.
    pub(crate) iss: &'a str,
    /// Expiration Unix timestamp.
    pub(crate) exp: usize,
    /// Issued-at Unix timestamp.
    pub(crate) iat: usize,
    /// Not-before Unix timestamp.
    pub(crate) nbf: usize,
}

/// Borrowed serialization payload for custom generic JWT claims.
#[derive(Serialize)]
pub(crate) struct BorrowedCustomClaims<'a, U> {
    /// Flattened custom payload reference.
    #[serde(flatten)]
    pub(crate) custom: &'a U,
    /// Subject claim slice.
    pub(crate) sub: &'a str,
    /// Issuer claim slice.
    pub(crate) iss: &'a str,
    /// Expiration Unix timestamp.
    pub(crate) exp: usize,
    /// Issued-at Unix timestamp.
    pub(crate) iat: usize,
}

/// Borrowed serialization payload for extra map JWT claims.
#[derive(Serialize)]
pub(crate) struct BorrowedExtraClaims<'a> {
    /// Subject claim slice.
    pub(crate) sub: &'a str,
    /// Issuer claim slice.
    pub(crate) iss: &'a str,
    /// Expiration Unix timestamp.
    pub(crate) exp: usize,
    /// Issued-at Unix timestamp.
    pub(crate) iat: usize,
    /// Flattened extra claims map reference.
    #[serde(flatten)]
    pub(crate) extra: &'a HashMap<String, Value>,
}

/// Zero-allocation borrowed payload for checking token expiration.
#[derive(Deserialize)]
pub(crate) struct BorrowedStandardValidate<'a> {
    /// Subject claim borrowed from the JSON buffer when unescaped.
    #[serde(borrow)]
    pub(crate) sub: Cow<'a, str>,
    /// Issuer claim borrowed from the JSON buffer when unescaped.
    #[serde(borrow)]
    pub(crate) iss: Cow<'a, str>,
    /// Expiration Unix timestamp.
    pub(crate) exp: usize,
    /// Issued-at Unix timestamp.
    pub(crate) iat: usize,
    /// Not-before Unix timestamp.
    pub(crate) nbf: usize,
}

/// Result of single-pass extraction of one target extra claim and standard validation fields.
pub(crate) struct SingleFieldCapture<'a> {
    /// Subject claim value.
    pub(crate) sub: Option<Cow<'a, str>>,
    /// Issuer claim value.
    pub(crate) iss: Option<Cow<'a, str>>,
    /// Expiration Unix timestamp.
    pub(crate) exp: usize,
    /// Whether an `exp` claim appeared in the payload.
    pub(crate) has_exp: bool,
    /// Whether an `iat` claim appeared in the payload.
    pub(crate) has_iat: bool,
    /// Whether an `aud` claim appeared in the payload.
    pub(crate) saw_aud: bool,
    /// Extracted target value when present in extra fields.
    pub(crate) target_value: Option<Value>,
}

/// Deserialization seed capturing only one named extra claim while skipping all others.
pub(crate) struct SingleFieldSeed<'a> {
    /// Target extra claim key to extract.
    pub(crate) target_key: &'a str,
}

/// Map visitor for `SingleFieldSeed`.
pub(crate) struct SingleFieldVisitor<'a> {
    /// Target extra claim key to extract.
    pub(crate) target_key: &'a str,
}

/// Zero-copy borrowed string wrapper for serde deserialization from byte slices.
pub(crate) struct BorrowedStr<'a>(pub(crate) Cow<'a, str>);

/// Visitor for zero-copy deserialization of `BorrowedStr`.
pub(crate) struct BorrowedStrVisitor;

/// Thread-local reusable HMAC signer/verifier cache and encoding/decoding buffers.
pub(crate) struct JwtTlsScratch {
    /// Secret bytes associated with the cached HS256 signer.
    pub(crate) signer_key: Vec<u8>,
    /// Cached HS256 signing provider from the active `CryptoProvider`.
    pub(crate) signer: Option<Box<dyn JwtSigner>>,
    /// Secret bytes associated with the cached HS256 verifier.
    pub(crate) verifier_key: Vec<u8>,
    /// Cached HS256 verifying provider from the active `CryptoProvider`.
    pub(crate) verifier: Option<Box<dyn JwtVerifier>>,
    /// Reusable JSON serialization scratch buffer.
    pub(crate) json_buf: Vec<u8>,
    /// Reusable base64url-decoded payload scratch buffer.
    pub(crate) payload_buf: Vec<u8>,
    /// Reusable base64url-decoded signature scratch buffer.
    pub(crate) sig_buf: Vec<u8>,
}
