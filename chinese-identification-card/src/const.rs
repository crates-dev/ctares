/// Expected byte length of a standard 18-digit Chinese ID card number.
pub(crate) const ID_CARD_LEN: usize = 18;

/// Number of weighted payload digits preceding the check code.
pub(crate) const ID_BODY_LEN: usize = 17;

/// ASCII digit zero byte.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Weight values used for Chinese ID card number validation.
pub(crate) const WEIGHTS: [u32; 17] = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];

/// Check code ASCII bytes used for Chinese ID card validation.
pub(crate) const CHECK_CODES: [u8; 11] = *b"10X98765432";
