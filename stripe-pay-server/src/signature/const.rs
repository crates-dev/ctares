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

/// SHA-256 initial hash values (FIPS 180-4).
pub(crate) const SHA256_IV: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// SHA-256 round constants (FIPS 180-4).
pub(crate) const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Precomputed 32-byte SHA-256 padding tail for an HMAC outer block (64 + 32 = 96 bytes = 768 bits).
pub(crate) const SHA256_OUTER_PAD_TAIL: [u8; 32] = [
    0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0x03, 0x00,
];

/// Precomputed two-digit ASCII lookup table for `00..=99`.
pub(crate) const DIGIT_PAIRS: &[u8; 200] = b"\
0001020304050607080910111213141516171819\
2021222324252627282930313233343536373839\
4041424344454647484950515253545556575859\
6061626364656667686970717273747576777879\
8081828384858687888990919293949596979899";

/// Precomputed lowercase 2-character ASCII hex pairs for every byte `0..=255`.
pub(crate) const HEX_LOWER_PAIRS: &[u8; 512] = b"\
000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f\
202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f\
404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f\
606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f\
808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f\
a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf\
c0c1c2c3c4c5c6c7c8c9cacbcccdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddedf\
e0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff";
