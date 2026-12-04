pub(crate) const BEARER: &str = "Bearer";

pub(crate) const HS256_HEADER_B64: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9";

pub(crate) const HS256_HEADER_PREFIX: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.";

pub(crate) const JWT_DOT_BYTE: u8 = b'.';

pub(crate) const HS256_SIGNATURE_B64_LEN: usize = 43;

pub(crate) const INITIAL_SCRATCH_CAPACITY: usize = 256;

pub(crate) const MAX_RETAINED_SCRATCH_CAPACITY: usize = 4096;

pub(crate) const AUD_CLAIM_PATTERN: &[u8] = b"\"aud\"";

pub(crate) const CLAIM_EXP: &str = "exp";

pub(crate) const CLAIM_NBF: &str = "nbf";

pub(crate) const CLAIM_ISS: &str = "iss";

pub(crate) const CLAIM_SUB: &str = "sub";

pub(crate) const CLAIM_IAT: &str = "iat";

pub(crate) const CLAIM_AUD: &str = "aud";

pub(crate) const EXPECTING_JWT_CLAIMS: &str = "a JWT claims object";

pub(crate) const EXPECTING_STRING: &str = "a string";

pub(crate) const JSON_SUB_PREFIX: &[u8] = b"{\"sub\":\"";

pub(crate) const JSON_ISS_PREFIX: &[u8] = b"\",\"iss\":\"";

pub(crate) const JSON_EXP_PREFIX: &[u8] = b"\",\"exp\":";

pub(crate) const JSON_IAT_PREFIX: &[u8] = b",\"iat\":";

pub(crate) const JSON_NBF_PREFIX: &[u8] = b",\"nbf\":";

pub(crate) const JSON_CLOSE_BRACE: u8 = b'}';

pub(crate) const JSON_QUOTE: u8 = b'"';

pub(crate) const JSON_BACKSLASH: u8 = b'\\';

pub(crate) const JSON_CONTROL_LIMIT: u8 = 0x20;

pub(crate) const ASCII_DIGIT_ZERO: u8 = b'0';

pub(crate) const B64URL_INVALID: u8 = 0xFF;

pub(crate) const B64URL_ENCODE_TABLE: [u8; 64] =
    *b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub(crate) const B64URL_DECODE_TABLE: [u8; 256] = {
    let mut table: [u8; 256] = [B64URL_INVALID; 256];
    let mut idx: usize = 0;
    while idx < 64 {
        table[B64URL_ENCODE_TABLE[idx] as usize] = idx as u8;
        idx += 1;
    }
    table
};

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

/// Standard FIPS 180-4 SHA-256 round constants.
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

/// Pre-padded 32-byte tail for single-block outer HMAC-SHA256 compression (96 bytes = 768 bits).
pub(crate) const SHA256_OUTER_PAD_TAIL: [u8; 32] = [
    0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0x03, 0x00,
];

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
