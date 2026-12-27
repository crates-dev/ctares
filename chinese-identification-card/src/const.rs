/// Expected byte length of a standard 18-digit Chinese ID card number.
pub(crate) const ID_CARD_LEN: usize = 18;

/// Number of weighted payload digits preceding the check code.
pub(crate) const ID_BODY_LEN: usize = 17;

/// ASCII digit zero byte.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Weight values used for Chinese ID card number validation.
pub(crate) const WEIGHTS: [u8; 17] = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];

/// Check code ASCII bytes padded to 16 bytes for SIMD `vqtbl1_u8` / `pshufb` batch lookup.
#[cfg(any(
    target_arch = "aarch64",
    all(
        target_arch = "x86_64",
        any(target_feature = "avx2", not(debug_assertions))
    )
))]
pub(crate) const CHECK_CODES_16: [u8; 16] = *b"10X9876543200000";

/// Check code ASCII bytes used for Chinese ID card validation.
pub(crate) const CHECK_CODES: [u8; 11] = *b"10X98765432";

/// Minimum accepted birth year when parsing a Chinese ID card number.
pub(crate) const MIN_BIRTH_YEAR: u16 = 1900;

/// Maximum accepted birth year when parsing a Chinese ID card number.
pub(crate) const MAX_BIRTH_YEAR: u16 = 2100;

/// Masking byte used to redact birth-date digits (`6..14`).
pub(crate) const MASK_BYTE: u8 = b'*';

/// 16-byte SIMD selection mask with `0xFF` on birth-date bytes `6..14` and `0x00` elsewhere.
#[cfg(target_arch = "aarch64")]
pub(crate) const MASK_SELECT_6_14: [u8; 16] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00,
];

/// Inclusive start byte offset of redacted birth-date digits.
pub(crate) const MASK_START: usize = 6;

/// Exclusive end byte offset of redacted birth-date digits.
pub(crate) const MASK_END: usize = 14;

/// Days per calendar month in a non-leap year (`Jan..=Dec`).
pub(crate) const DAYS_IN_MONTH: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Alternating `(10, 1)` byte weights for SIMD 2-digit pair packing.
#[cfg(any(
    target_arch = "aarch64",
    all(
        target_arch = "x86_64",
        any(target_feature = "avx2", not(debug_assertions))
    )
))]
pub(crate) const PAIR_WEIGHTS_16: [u8; 16] =
    [10, 1, 10, 1, 10, 1, 10, 1, 10, 1, 10, 1, 10, 1, 10, 1];

/// Shuffle indices extracting `[r01x4, r23x4, r45_u16x4]` from two packed 4-ID pair vectors.
#[cfg(target_arch = "aarch64")]
pub(crate) const IDX_REGION_16: [u8; 16] =
    [0, 8, 16, 24, 1, 9, 17, 25, 2, 32, 10, 32, 18, 32, 26, 32];

/// Shuffle indices extracting `[y01x4, y23x4, monx4, dayx4]` from two packed 4-ID pair vectors.
#[cfg(target_arch = "aarch64")]
pub(crate) const IDX_DATE_16: [u8; 16] =
    [3, 11, 19, 27, 4, 12, 20, 28, 5, 13, 21, 29, 6, 14, 22, 30];

/// Padded 16-byte month-day lookup table returning `0` for out-of-range month indices (`>= 12`).
#[cfg(any(
    target_arch = "aarch64",
    all(
        target_arch = "x86_64",
        any(target_feature = "avx2", not(debug_assertions))
    )
))]
pub(crate) const DAYS_IN_MONTH_16: [u8; 16] =
    [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31, 0, 0, 0, 0];

/// Shuffle indices expanding validity bytes 0 and 1 into two 64-bit masks.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const MASK_EXPAND_01: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1];

/// Shuffle indices expanding validity bytes 2 and 3 into two 64-bit masks.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const MASK_EXPAND_23: [u8; 16] = [2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3];
