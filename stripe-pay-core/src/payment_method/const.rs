/// Wire string for a Visa card.
pub(crate) const CARD_BRAND_VISA: &str = "visa";

/// Wire string for a Mastercard card.
pub(crate) const CARD_BRAND_MASTERCARD: &str = "mastercard";

/// Wire string for an American Express card.
pub(crate) const CARD_BRAND_AMEX: &str = "amex";

/// Wire string for a Discover card.
pub(crate) const CARD_BRAND_DISCOVER: &str = "discover";

/// Wire string for a JCB card.
pub(crate) const CARD_BRAND_JCB: &str = "jcb";

/// Wire string for a Diners Club card.
pub(crate) const CARD_BRAND_DINERS: &str = "diners";

/// Wire string for a UnionPay card.
pub(crate) const CARD_BRAND_UNIONPAY: &str = "unionpay";

/// Wire string for a brand outside the set this crate enumerates.
pub(crate) const CARD_BRAND_OTHER: &str = "other";

/// Packed little-endian `u32` wire prefix for `"jcb\0"`.
pub(crate) const CARD_BRAND_JCB_U32: u32 = u32::from_le_bytes([b'j', b'c', b'b', 0]);

/// Packed little-endian `u32` wire prefix for `"visa"`.
pub(crate) const CARD_BRAND_VISA_U32: u32 = u32::from_le_bytes(*b"visa");

/// Packed little-endian `u32` wire prefix for `"amex"`.
pub(crate) const CARD_BRAND_AMEX_U32: u32 = u32::from_le_bytes(*b"amex");

/// Packed little-endian `u32` leading bytes for `"diners"`.
pub(crate) const CARD_BRAND_DINERS_LO_U32: u32 = u32::from_le_bytes(*b"dine");

/// Packed little-endian `u16` trailing bytes for `"diners"`.
pub(crate) const CARD_BRAND_DINERS_HI_U16: u16 = u16::from_le_bytes(*b"rs");

/// Packed little-endian `u64` wire prefix for `"discover"`.
pub(crate) const CARD_BRAND_DISCOVER_U64: u64 = u64::from_le_bytes(*b"discover");

/// Packed little-endian `u64` wire prefix for `"unionpay"`.
pub(crate) const CARD_BRAND_UNIONPAY_U64: u64 = u64::from_le_bytes(*b"unionpay");

/// Packed little-endian `u64` leading bytes for `"mastercard"`.
pub(crate) const CARD_BRAND_MASTERCARD_LO_U64: u64 = u64::from_le_bytes(*b"masterca");

/// Packed little-endian `u16` trailing bytes for `"mastercard"`.
pub(crate) const CARD_BRAND_MASTERCARD_HI_U16: u16 = u16::from_le_bytes(*b"rd");

/// Number of trailing digits Stripe retains for a card.
pub(crate) const CARD_LAST4_CHARS: usize = 4;
