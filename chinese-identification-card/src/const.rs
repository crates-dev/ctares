/// Expected byte length of a standard 18-digit Chinese ID card number.
pub(crate) const ID_CARD_LEN: usize = 18;

/// Number of weighted payload digits preceding the check code.
pub(crate) const ID_BODY_LEN: usize = 17;

/// ASCII digit zero byte.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Weight values used for Chinese ID card number validation.
pub(crate) const WEIGHTS: [u8; 17] = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];

/// Check code ASCII bytes padded to 16 bytes for NEON `vqtbl1_u8` batch lookup.
#[cfg(target_arch = "aarch64")]
pub(crate) const CHECK_CODES_16: [u8; 16] = *b"10X9876543200000";

/// Check code ASCII bytes used for Chinese ID card validation.
pub(crate) const CHECK_CODES: [u8; 11] = *b"10X98765432";

/// Minimum accepted birth year when parsing a Chinese ID card number.
pub(crate) const MIN_BIRTH_YEAR: u16 = 1900;

/// Maximum accepted birth year when parsing a Chinese ID card number.
pub(crate) const MAX_BIRTH_YEAR: u16 = 2100;

/// Masking byte used to redact birth-date digits (`6..14`).
pub(crate) const MASK_BYTE: u8 = b'*';

/// Inclusive start byte offset of redacted birth-date digits.
pub(crate) const MASK_START: usize = 6;

/// Exclusive end byte offset of redacted birth-date digits.
pub(crate) const MASK_END: usize = 14;

/// Days per calendar month in a non-leap year (`Jan..=Dec`).
pub(crate) const DAYS_IN_MONTH: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
