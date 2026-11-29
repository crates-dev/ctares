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

pub(crate) const ERR_MISSING_SIGNER: &str = "missing signer";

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
