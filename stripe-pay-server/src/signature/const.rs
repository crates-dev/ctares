/// Header carrying the signed timestamp and digest.
pub const HEADER_SIGNATURE: &str = "stripe-signature";

/// Number of hex characters in one SHA-256 digest.
pub const DIGEST_HEX_CHARS: usize = 64;

/// Drift Stripe recommends tolerating, in seconds.
pub const DEFAULT_TOLERANCE_SECONDS: i64 = 300;

/// Diagnostic when the signature header carries no digest at all.
pub const MESSAGE_NO_SIGNATURE: &str = "webhook signature header contains no digest";

/// Diagnostic when the signed body and the digest disagree.
pub const MESSAGE_SIGNATURE_MISMATCH: &str = "webhook signature does not match the payload";

/// Diagnostic when the configured signing secret is empty.
pub const MESSAGE_EMPTY_SECRET: &str = "webhook signing secret is empty";

/// Signature scheme Stripe prefixes to every webhook digest.
pub(crate) const SIGNATURE_SCHEME: &str = "v1";

/// Environment variable holding the endpoint's signing secret.
pub(crate) const SECRET_KEY: &str = "STRIPE_WEBHOOK_SECRET";

/// Header key whose value is the signed timestamp.
pub(crate) const TIMESTAMP_FIELD: &str = "t";

/// Separator between the timestamp and each digest in the header.
pub(crate) const TIMESTAMP_SEPARATOR: char = ',';

/// Separator between a header key and its value.
pub(crate) const KEY_VALUE_SEPARATOR: char = '=';

/// Diagnostic when the signed timestamp falls outside the tolerance.
pub(crate) const MESSAGE_TIMESTAMP_OUT_OF_TOLERANCE: &str =
    "webhook timestamp is outside the accepted tolerance";

/// Separator byte between timestamp and payload in Stripe's signed message.
pub(crate) const SIGNED_PAYLOAD_DOT: u8 = b'.';

/// ASCII minus sign byte for negative timestamp formatting.
pub(crate) const ASCII_MINUS: u8 = b'-';

/// ASCII zero digit byte for decimal timestamp formatting.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Stack buffer capacity for formatted `"{timestamp}."` prefixes.
pub(crate) const TIMESTAMP_PREFIX_BUF_LEN: usize = 24;

/// Number of raw bytes in one SHA-256 digest.
pub(crate) const DIGEST_RAW_BYTES: usize = 32;

/// Number of 64-bit chunks in a 64-byte hex-encoded SHA-256 digest.
pub(crate) const DIGEST_HEX_WORDS: usize = 8;
