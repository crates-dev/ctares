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

/// Environment variable holding the endpoint's signing secret.
pub(crate) const SECRET_KEY: &str = "STRIPE_WEBHOOK_SECRET";

/// Header key byte identifying the signed timestamp entry (`t`).
pub(crate) const TIMESTAMP_KEY_BYTE: u8 = b't';

/// First header key byte identifying the `v1` signature scheme.
pub(crate) const SCHEME_KEY_V_BYTE: u8 = b'v';

/// Second header key byte identifying the `v1` signature scheme.
pub(crate) const SCHEME_KEY_ONE_BYTE: u8 = b'1';

/// Second header key byte identifying the legacy `v0` signature scheme.
pub(crate) const SCHEME_KEY_ZERO_BYTE: u8 = b'0';

/// Byte separating comma-delimited entries in a `Stripe-Signature` header.
pub(crate) const TIMESTAMP_SEPARATOR_BYTE: u8 = b',';

/// Byte separating a header entry's key from its value.
pub(crate) const KEY_VALUE_SEPARATOR_BYTE: u8 = b'=';

/// ASCII plus sign byte for signed timestamp parsing.
pub(crate) const ASCII_PLUS: u8 = b'+';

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

/// Inline secret cache buffer size avoiding heap indirection for secrets up to 64 bytes.
pub(crate) const INLINE_SECRET_CAP: usize = 64;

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

/// Precomputed 32-byte SHA-256 padding tail for an HMAC outer block (64 + 32 = 96 bytes = 768 bits).
#[cfg(not(all(
    target_arch = "aarch64",
    target_endian = "little",
    any(target_feature = "sha2", target_os = "macos")
)))]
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

/// Lowercase hexadecimal alphabet for 1-instruction NEON nibble lookup.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const HEX_LOWER_LUT: [u8; 16] = *b"0123456789abcdef";

/// NEON `vqtbl2q_u8` shuffle indices assembling big-endian word vector 0 of `ts[0..10] || '.' || payload[0..5]`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const BLK0_M0_BE_IDX: [u8; 16] =
    [3, 2, 1, 0, 7, 6, 5, 4, 16, 0xFF, 9, 8, 20, 19, 18, 17];

/// Big-endian byte mask inserting `SIGNED_PAYLOAD_DOT` (`'.'`) at byte offset 10 (NEON lane 9).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const BLK0_DOT_BE: [u8; 16] = [
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    SIGNED_PAYLOAD_DOT,
    0,
    0,
    0,
    0,
    0,
    0,
];

/// NEON `vqtbl1q_u8` shuffle tables mapping the last `k` bytes of a 16-byte tail load into big-endian `u32x4` words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const TAIL_BE_IDX: [[u8; 16]; 16] = {
    let mut tbl: [[u8; 16]; 16] = [[0xFF; 16]; 16];
    let mut k: usize = 0;
    while k < 16 {
        let mut lane: usize = 0;
        while lane < 16 {
            let j: usize = lane ^ 3;
            if j < k {
                tbl[k][lane] = (16 - k + j) as u8;
            }
            lane += 1;
        }
        k += 1;
    }
    tbl
};

/// Big-endian `0x80` SHA-256 padding byte masks indexed by partial chunk length `k in 0..16`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const TAIL_0X80_BE: [[u8; 16]; 16] = {
    let mut tbl: [[u8; 16]; 16] = [[0u8; 16]; 16];
    let mut k: usize = 0;
    while k < 16 {
        tbl[k][k ^ 3] = 0x80;
        k += 1;
    }
    tbl
};

/// Precomputed lowercase 2-character ASCII hex pairs for every byte `0..=255`.
#[cfg(not(all(
    target_arch = "aarch64",
    target_endian = "little",
    any(target_feature = "sha2", target_os = "macos")
)))]
pub(crate) const HEX_LOWER_PAIRS: &[u8; 512] = b"\
000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f\
202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f\
404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f\
606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f\
808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f\
a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf\
c0c1c2c3c4c5c6c7c8c9cacbcccdcecfd0d1d2d3d4d5d6d7d8d9dadbdcdddedf\
e0e1e2e3e4e5e6e7e8e9eaebecedeeeff0f1f2f3f4f5f6f7f8f9fafbfcfdfeff";
