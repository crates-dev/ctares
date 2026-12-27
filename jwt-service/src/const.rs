pub(crate) const BEARER: &str = "Bearer";
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", target_feature = "sha", not(debug_assertions)))]
pub(crate) const BEARER_LO4: u32 = u32::from_le_bytes(*b"Bear");
#[cfg(target_endian = "little")]
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(any(target_arch = "aarch64", target_feature = "sha", not(debug_assertions)))]
pub(crate) const BEARER_HI4: u32 = u32::from_le_bytes(*b"arer");
pub(crate) const HS256_HEADER_B64: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9";
pub(crate) const HS256_HEADER_PREFIX: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.";
pub(crate) const JWT_DOT_BYTE: u8 = b'.';
pub(crate) const HS256_SIGNATURE_B64_LEN: usize = 43;
pub(crate) const INITIAL_SCRATCH_CAPACITY: usize = 256;
pub(crate) const MAX_RETAINED_SCRATCH_CAPACITY: usize = 4096;
pub(crate) const INLINE_HMAC_KEY_CAP: usize = 64;
pub(crate) const FALLBACK_HMAC_CACHE_SLOTS: usize = 4;
pub(crate) const JSON_TS_TAIL_BUF_LEN: usize = 96;
pub(crate) const STACK_JSON_BUF_LEN: usize = 256;
pub(crate) const STACK_PAYLOAD_B64_MAX: usize = 340;
pub(crate) const EXTRA_STACK_SLOTS: usize = 16;
pub(crate) const AUD_CLAIM_PATTERN: &[u8] = b"\"aud\"";
pub(crate) const CLAIM_EXP: &str = "exp";
pub(crate) const CLAIM_NBF: &str = "nbf";
pub(crate) const CLAIM_ISS: &str = "iss";
pub(crate) const CLAIM_SUB: &str = "sub";
pub(crate) const CLAIM_IAT: &str = "iat";
pub(crate) const CLAIM_AUD: &str = "aud";
pub(crate) const CLAIM_SUB_U32: u32 = u32::from_le_bytes([b's', b'u', b'b', 0]);
pub(crate) const CLAIM_ISS_U32: u32 = u32::from_le_bytes([b'i', b's', b's', 0]);
pub(crate) const CLAIM_EXP_U32: u32 = u32::from_le_bytes([b'e', b'x', b'p', 0]);
pub(crate) const CLAIM_IAT_U32: u32 = u32::from_le_bytes([b'i', b'a', b't', 0]);
pub(crate) const CLAIM_AUD_U32: u32 = u32::from_le_bytes([b'a', b'u', b'd', 0]);
pub(crate) const EXPECTING_JWT_CLAIMS: &str = "a JWT claims object";
pub(crate) const EXPECTING_STRING: &str = "a string";
pub(crate) const JSON_SUB_PREFIX: &[u8] = b"{\"sub\":\"";
pub(crate) const JSON_ISS_PREFIX: &[u8] = b"\",\"iss\":\"";
pub(crate) const JSON_ISS_FIRST_PREFIX: &[u8] = b"{\"iss\":\"";
pub(crate) const JSON_EXP_FIRST_PREFIX: &[u8] = b"{\"exp\":";
pub(crate) const JSON_ISS_AFTER_NUM_PREFIX: &[u8] = b",\"iss\":\"";
pub(crate) const JSON_SUB_AFTER_STR_PREFIX: &[u8] = b"\",\"sub\":\"";
pub(crate) const JSON_SUB_LAST_PREFIX: &[u8] = b",\"sub\":\"";
pub(crate) const JSON_SUB_LAST_SUFFIX: &[u8] = b"\"}";
pub(crate) const EXTRA_SCHEMA_MID_CAP: usize = 96;
pub(crate) const JSON_TRUE_U32: u32 = u32::from_le_bytes(*b"true");
pub(crate) const JSON_FALS_U32: u32 = u32::from_le_bytes(*b"fals");
pub(crate) const JSON_NULL_U32: u32 = u32::from_le_bytes(*b"null");
pub(crate) const BATCH_B64_PREFIX_BUF_LEN: usize =
    HS256_HEADER_PREFIX.len() + STACK_JSON_BUF_LEN * 2;
pub(crate) const JSON_EXP_PREFIX: &[u8] = b"\",\"exp\":";
pub(crate) const JSON_IAT_PREFIX: &[u8] = b",\"iat\":";
pub(crate) const JSON_NBF_PREFIX: &[u8] = b",\"nbf\":";
pub(crate) const JSON_OPEN_BRACE: u8 = b'{';
pub(crate) const JSON_CLOSE_BRACE: u8 = b'}';
pub(crate) const JSON_COMMA: u8 = b',';
pub(crate) const JSON_COLON: u8 = b':';
pub(crate) const JSON_TRUE_BYTES: &[u8] = b"true";
pub(crate) const JSON_FALSE_BYTES: &[u8] = b"false";
pub(crate) const JSON_NULL_BYTES: &[u8] = b"null";
pub(crate) const JSON_QUOTE: u8 = b'"';
pub(crate) const JSON_BACKSLASH: u8 = b'\\';
pub(crate) const JSON_CONTROL_LIMIT: u8 = 0x20;
pub(crate) const ASCII_DIGIT_ZERO: u8 = b'0';
pub(crate) const B64URL_INVALID: u8 = 0xFF;
pub(crate) const B64URL_ENCODE_TABLE: [u8; 64] =
    *b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Precomputed 12-bit 2-character Base64URL lookup pairs (`0..4096`).
pub(crate) const B64URL_PAIRS: [[u8; 2]; 4096] = {
    let mut pairs: [[u8; 2]; 4096] = [[0u8; 2]; 4096];
    let mut hi: usize = 0;
    while hi < 64 {
        let mut lo: usize = 0;
        while lo < 64 {
            pairs[(hi << 6) | lo] = [B64URL_ENCODE_TABLE[hi], B64URL_ENCODE_TABLE[lo]];
            lo += 1;
        }
        hi += 1;
    }
    pairs
};
pub(crate) const B64URL_DECODE_TABLE: [u8; 256] = {
    let mut table: [u8; 256] = [B64URL_INVALID; 256];
    let mut idx: usize = 0;
    while idx < 64 {
        table[B64URL_ENCODE_TABLE[idx] as usize] = idx as u8;
        idx += 1;
    }
    table
};

/// Single-register SIMD Base64URL high-nibble validity class bitmask (`0..=15`).
#[cfg(all(
    target_arch = "x86_64",
    any(
        target_feature = "ssse3",
        target_feature = "avx2",
        not(debug_assertions)
    )
))]
pub(crate) const B64URL_SIMD_HI_VALID: [u8; 16] = [
    0x00, 0x00, 0x01, 0x02, 0x04, 0x18, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// Single-register SIMD Base64URL low-nibble validity class bitmask (`0..=15`).
#[cfg(all(
    target_arch = "x86_64",
    any(
        target_feature = "ssse3",
        target_feature = "avx2",
        not(debug_assertions)
    )
))]
pub(crate) const B64URL_SIMD_LO_VALID: [u8; 16] = [
    0x0A, 0x0E, 0x0E, 0x0E, 0x0E, 0x0E, 0x0E, 0x0E, 0x0E, 0x0E, 0x0C, 0x04, 0x04, 0x05, 0x04, 0x14,
];

/// Single-register SIMD Base64URL ASCII-to-6bit additive offset indexed by high nibble (`_` adjusted by `+33`).
#[cfg(all(
    target_arch = "x86_64",
    any(
        target_feature = "ssse3",
        target_feature = "avx2",
        not(debug_assertions)
    )
))]
pub(crate) const B64URL_SIMD_SHIFT: [u8; 16] =
    [0, 0, 17, 4, 191, 191, 185, 185, 0, 0, 0, 0, 0, 0, 0, 0];

/// AArch64 NEON 64-byte Base64URL decode table for ASCII `0x2D..=0x6C`, storing `0x80 | val6` on valid characters and `0x00` otherwise.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_NEON_DEC_LO64: [u8; 64] = {
    let mut tbl: [u8; 64] = [0u8; 64];
    let mut i: usize = 0;
    while i < 64 {
        let dec: u8 = B64URL_DECODE_TABLE[0x2D + i];
        if dec != B64URL_INVALID {
            tbl[i] = 0x80u8 | dec;
        }
        i += 1;
    }
    tbl
};

/// AArch64 NEON 16-byte Base64URL decode table for ASCII `0x6D..=0x7C`, storing `0x80 | val6` on valid characters and `0x00` otherwise.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_NEON_DEC_HI16: [u8; 16] = {
    let mut tbl: [u8; 16] = [0u8; 16];
    let mut i: usize = 0;
    while i < 16 {
        let dec: u8 = B64URL_DECODE_TABLE[0x6D + i];
        if dec != B64URL_INVALID {
            tbl[i] = 0x80u8 | dec;
        }
        i += 1;
    }
    tbl
};

/// SSSE3/AVX2 byte-pack shuffle condensing four 24-bit Base64URL groups per 128-bit lane into 12 contiguous bytes.
#[cfg(all(
    target_arch = "x86_64",
    any(
        target_feature = "ssse3",
        target_feature = "avx2",
        not(debug_assertions)
    )
))]
pub(crate) const B64URL_SSSE3_PACK_SHUF: [u8; 16] = [
    2, 1, 0, 6, 5, 4, 10, 9, 8, 14, 13, 12, 0x80, 0x80, 0x80, 0x80,
];

/// Mask selecting only the 12 active decoded byte lanes (`0..12`) per 128-bit lane in AVX2 fused plain-ASCII Base64URL decode.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "avx2", not(debug_assertions))
))]
pub(crate) const B64URL_AVX2_PLAIN_LANE_MASK: [u8; 16] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0,
];

/// SHA-256 block length in bytes (`64`).
pub(crate) const SHA256_BLOCK_LEN: usize = 64;

/// SHA-256 digest length in bytes (`32`).
pub(crate) const SHA256_DIGEST_LEN: usize = 32;

/// RFC 2104 inner pad XOR constant (`0x36`).
pub(crate) const HMAC_IPAD_BYTE: u8 = 0x36;

/// RFC 2104 outer pad XOR constant (`0x5c`).
pub(crate) const HMAC_OPAD_BYTE: u8 = 0x5c;

/// Standard FIPS 180-4 SHA-256 initial hash values.
pub(crate) const SHA256_INIT_STATE: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// Pre-padded 32-byte tail for single-block outer HMAC-SHA256 compression (96 bytes = 768 bits).
#[cfg(not(all(
    target_arch = "aarch64",
    target_endian = "little",
    any(target_feature = "sha2", target_os = "macos")
)))]
#[cfg(not(all(target_arch = "x86_64", target_feature = "sha")))]
pub(crate) const SHA256_OUTER_PAD_TAIL: [u8; 32] = [
    0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0x03, 0x00,
];

/// Lowercase hexadecimal digits for escaping JSON control bytes.
pub(crate) const HEX_LOWER: [u8; 16] = *b"0123456789abcdef";

/// Prefix for Unicode-escaped JSON control bytes (`\u00XX`).
pub(crate) const JSON_UNICODE_ESCAPE_PREFIX: &[u8] = b"\\u00";

/// Number of nanoseconds in one second for monotonic clock calibration.
#[cfg(target_arch = "aarch64")]
pub(crate) const NANOS_PER_SEC: u64 = 1_000_000_000;

/// Bitmask isolating the low bit of each 4-bit nibble produced by `vshrn_n_u16(..., 4)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_NIBBLE_LO: u64 = 0x1111_1111_1111_1111;

/// NEON byte-shuffle indices expanding 12 input bytes into four 32-bit Base64URL bit-extraction words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_SIG_SHUF: [u8; 16] = [1, 0, 2, 1, 4, 3, 5, 4, 7, 6, 8, 7, 10, 9, 11, 10];

/// NEON signed 16-bit lane right-shift counts for even Base64URL 6-bit fields (`-10`, `-6`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_SIG_SHIFT_EVEN: [i16; 8] = [-10, -6, -10, -6, -10, -6, -10, -6];

/// NEON signed 16-bit lane left-shift counts for odd Base64URL 6-bit fields (`+4`, `+8`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_SIG_SHIFT_ODD: [i16; 8] = [4, 8, 4, 8, 4, 8, 4, 8];

/// SWAR broadcast constant `0x0101_0101_0101_0101` for zero-byte detection.
pub(crate) const SWAR_LO: u64 = 0x0101_0101_0101_0101;

/// SWAR high-bit mask `0x8080_8080_8080_8080` for zero-byte detection.
pub(crate) const SWAR_HI: u64 = 0x8080_8080_8080_8080;

/// SWAR broadcast of ASCII `"` (`0x22`) across all 8 lanes.
pub(crate) const SWAR_QUOTE: u64 = 0x2222_2222_2222_2222;

/// Precomputed `vqtbl1q_u8` shuffle indices folding big-endian `vrev32q_u8` for packing `0..=15` trailing bytes from the last 16 bytes of a slice.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const SHA256_TAIL_SHUF_16: [[u8; 16]; 16] = {
    let mut tbl: [[u8; 16]; 16] = [[0x80u8; 16]; 16];
    let mut rem: usize = 0;
    while rem < 16 {
        let mut b: usize = 0;
        while b < 16 {
            let orig: usize = b ^ 3;
            if orig < rem {
                tbl[rem][b] = (16 - rem + orig) as u8;
            }
            b += 1;
        }
        rem += 1;
    }
    tbl
};

/// Precomputed `0x80` SHA-256 padding byte masks aligned to `vrev32q_u8` word order for `0..=15` trailing bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const SHA256_TAIL_PAD80_16: [[u8; 16]; 16] = {
    let mut tbl: [[u8; 16]; 16] = [[0u8; 16]; 16];
    let mut rem: usize = 0;
    while rem < 16 {
        tbl[rem][rem ^ 3] = 0x80u8;
        rem += 1;
    }
    tbl
};

/// Precomputed two-digit ASCII decimal pairs from `00` to `99`.
pub(crate) const DIGIT_PAIRS: &[u8; 200] = b"00010203040506070809\
10111213141516171819\
20212223242526272829\
30313233343536373839\
40414243444546474849\
50515253545556575859\
60616263646566676869\
70717273747576777879\
80818283848586878889\
90919293949596979899";
