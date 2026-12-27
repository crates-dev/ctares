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

/// Zero-allocation borrowed view of validated JWT standard and extra claims.
#[derive(Clone, Copy, Debug, Getter)]
pub struct ExtraClaimsRef<'a> {
    /// The subject (user identifier) of the token.
    #[get(type(copy))]
    pub(crate) sub: &'a str,
    /// The issuer of the token.
    #[get(type(copy))]
    pub(crate) iss: &'a str,
    /// Expiration time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) exp: usize,
    /// Issued at time as a Unix timestamp.
    #[get(type(copy))]
    pub(crate) iat: usize,
    /// Borrowed extra claim key-value pairs.
    #[get(type(copy))]
    pub(crate) entries: &'a [(&'a str, ExtraClaimValueRef<'a>)],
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

/// Borrowed serialization payload for extra map JWT claims (`iss`-first for shared SHA-256 prefix reuse).
#[derive(Serialize)]
pub(crate) struct BorrowedExtraClaims<'a> {
    /// Issuer claim slice.
    pub(crate) iss: &'a str,
    /// Expiration Unix timestamp.
    pub(crate) exp: usize,
    /// Issued-at Unix timestamp.
    pub(crate) iat: usize,
    /// Subject claim slice.
    pub(crate) sub: &'a str,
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

/// Zero-allocation stack-first byte writer spilling to a heap `Vec<u8>` only beyond `STACK_JSON_BUF_LEN` bytes.
pub(crate) struct StackJsonWriter {
    /// Inline stack byte buffer for small JSON payloads.
    pub(crate) stack: [MaybeUninit<u8>; STACK_JSON_BUF_LEN],
    /// Number of initialized bytes stored inside `stack` when `heap` is empty.
    pub(crate) len: usize,
    /// Overflow heap buffer used once total written bytes exceed `STACK_JSON_BUF_LEN`.
    pub(crate) heap: Vec<u8>,
}

/// Thread-local reusable HMAC-SHA256 midstate cache and encoding/decoding buffers.
/// Cached HMAC-SHA256 midstate slot for fallback verification keys during key rotation.
#[derive(Clone, Copy)]
pub(crate) struct FallbackHmacSlot {
    /// Inline secret bytes for HS256 fallback keys up to `INLINE_HMAC_KEY_CAP` bytes.
    pub(crate) key_inline: [u8; INLINE_HMAC_KEY_CAP],
    /// Byte length of the cached fallback key.
    pub(crate) key_len: usize,
    /// Whether `inner_state` and `outer_state` are populated for this slot.
    pub(crate) ready: bool,
    /// Precomputed inner `SHA256(key ^ ipad)` 8-word midstate.
    pub(crate) inner_state: [u32; 8],
    /// Precomputed outer `SHA256(key ^ opad)` 8-word midstate.
    pub(crate) outer_state: [u32; 8],
    /// Precomputed 8-round SHA-256 state for the constant 32-byte HS256 header prefix (`aarch64`).
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    pub(crate) hdr_w01_pre: Sha256W01Pre,
}

pub(crate) struct JwtTlsScratch {
    /// Hardware counter anchor captured at last wall-clock calibration (`aarch64`).
    #[cfg(target_arch = "aarch64")]
    pub(crate) anchor_ticks: u64,
    /// Hardware tick budget (`<= 1ms` and within `anchor_sec`) before re-anchoring.
    #[cfg(target_arch = "aarch64")]
    pub(crate) resync_ticks: u64,
    /// Cached whole Unix seconds at last wall-clock calibration.
    #[cfg(target_arch = "aarch64")]
    pub(crate) anchor_sec: u64,
    /// Inline secret bytes cache for HS256 secrets up to `INLINE_HMAC_KEY_CAP` bytes.
    pub(crate) hmac_key_inline: [u8; INLINE_HMAC_KEY_CAP],
    /// Byte length of the cached HS256 secret.
    pub(crate) hmac_key_len: usize,
    /// Heap fallback for HS256 secrets exceeding `INLINE_HMAC_KEY_CAP` bytes.
    pub(crate) hmac_key_heap: Vec<u8>,
    /// Whether `inner_state` and `outer_state` hold valid midstates for the cached key.
    pub(crate) hmac_ready: bool,
    /// Precomputed inner `SHA256(key ^ ipad)` 8-word midstate.
    pub(crate) inner_state: [u32; 8],
    /// Precomputed outer `SHA256(key ^ opad)` 8-word midstate.
    pub(crate) outer_state: [u32; 8],
    /// Precomputed 8-round SHA-256 state for the constant 32-byte HS256 header prefix (`aarch64`).
    #[cfg(target_arch = "aarch64")]
    #[cfg(target_endian = "little")]
    #[cfg(any(target_feature = "sha2", target_os = "macos"))]
    pub(crate) hdr_w01_pre: Sha256W01Pre,
    /// Cached `exp` timestamp for the formatted JSON tail.
    pub(crate) last_exp: usize,
    /// Cached `iat`/`nbf` timestamp for the formatted JSON tail.
    pub(crate) last_now: usize,
    /// Whether `ts_tail_buf[..ts_tail_len]` holds valid formatted tail bytes.
    pub(crate) ts_tail_ready: bool,
    /// Cached `","exp":<exp>,"iat":<now>,"nbf":<now>}` suffix bytes.
    pub(crate) ts_tail_buf: [u8; JSON_TS_TAIL_BUF_LEN],
    /// Valid byte length inside `ts_tail_buf`.
    pub(crate) ts_tail_len: usize,
    /// Cached batch prefix template mode (`0` = empty, `1` = standard claims, `2` = extra claims).
    pub(crate) batch_prefix_kind: u8,
    /// Inline issuer bytes associated with the cached batch prefix template.
    pub(crate) batch_iss_buf: [u8; INLINE_HMAC_KEY_CAP],
    /// Byte length of the cached batch issuer.
    pub(crate) batch_iss_len: usize,
    /// Cached expiration timestamp for the batch prefix template.
    pub(crate) batch_exp: usize,
    /// Cached issued-at / not-before timestamp for the batch prefix template.
    pub(crate) batch_now: usize,
    /// Cached Base64URL header+payload prefix bytes for batch token generation.
    pub(crate) batch_b64_prefix: [u8; BATCH_B64_PREFIX_BUF_LEN],
    /// Valid byte length inside `batch_b64_prefix`.
    pub(crate) batch_b64_prefix_len: usize,
    /// Cached trailing unencoded raw prefix bytes (`0..=2`).
    pub(crate) batch_rem_raw: [u8; 2],
    /// Number of valid trailing unencoded raw prefix bytes (`0..=2`).
    pub(crate) batch_rem_raw_len: usize,
    /// Number of pre-compressed prefix bytes absorbed into `batch_prefix_inner_state`.
    pub(crate) batch_prefix_byte_off: usize,
    /// Cached inner SHA-256 midstate after absorbing `ipad` and `batch_prefix_byte_off` prefix bytes.
    pub(crate) batch_prefix_inner_state: [u32; 8],
    /// Cached maximum unescaped subject byte length supported by the batch fast path.
    pub(crate) batch_max_sub_len: usize,
    /// Cached `message[32..192]` prefix bytes for single-token HS256 verification midstate reuse.
    pub(crate) verify_prefix_bytes: [u8; 160],
    /// Cached inner SHA-256 midstate after absorbing `ipad` and block 0 (`message[0..64]`).
    pub(crate) verify_blk0_state: [u32; 8],
    /// Cached inner SHA-256 midstate after absorbing `ipad` and blocks 0..2 (`message[0..128]`).
    pub(crate) verify_blk1_state: [u32; 8],
    /// Cached inner SHA-256 midstate after absorbing `ipad` and blocks 0..3 (`message[0..192]`).
    pub(crate) verify_blk2_state: [u32; 8],
    /// Number of valid cached verification prefix blocks (`0`, `1`, `2`, or `3`).
    pub(crate) verify_prefix_blocks: u8,
    /// Reusable JSON serialization scratch buffer.
    pub(crate) json_buf: Vec<u8>,
    /// Reusable base64url-decoded payload scratch buffer.
    pub(crate) payload_buf: Vec<u8>,
    /// Four-slot round-robin HMAC midstate cache for fallback verification keys.
    pub(crate) fallback_hmac_slots: [FallbackHmacSlot; FALLBACK_HMAC_CACHE_SLOTS],
    /// Next eviction slot index into `fallback_hmac_slots`.
    pub(crate) fallback_hmac_next: usize,
}

/// Learned per-batch standard-prefix layout cache for zero-scan extra-claims validation.
pub(crate) struct ExtraBatchSchemaCache {
    /// Whether a valid standard-prefix template has been learned from the current batch.
    pub(crate) valid: bool,
    /// Whether the learned template uses `iss`-first layout (`{"iss":"...","exp":...,"iat":...,"sub":"`) vs legacy `sub`-first.
    pub(crate) iss_first: bool,
    /// Whether the opening `{"sub":"...` (or `iss`-first prefix) runs at least 48 decoded bytes.
    pub(crate) sub_ge_48: bool,
    /// Whether standard claims (`exp`, `iss`) already passed validation with no `sub` constraint.
    pub(crate) std_claims_ok: bool,
    /// Cached standard-claim byte template (`{"iss":...,"sub":"` or `","iss":"...","exp":...,"iat":...`).
    pub(crate) mid: [u8; EXTRA_SCHEMA_MID_CAP],
    /// Valid byte length inside `mid`.
    pub(crate) mid_len: usize,
    /// Byte length of the cached `iss` value inside `mid`.
    pub(crate) iss_len: usize,
    /// Cached numeric `exp` claim value.
    pub(crate) exp: usize,
    /// Cached numeric `iat` claim value.
    pub(crate) iat: usize,
}
