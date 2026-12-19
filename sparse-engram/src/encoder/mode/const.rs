/// Canonical wire tag for [`EncodingMode::Text`].
pub(crate) const MODE_TAG_TEXT: u8 = 1;

/// Canonical wire tag for [`EncodingMode::Symbol`].
pub(crate) const MODE_TAG_SYMBOL: u8 = 0;

/// Canonical wire tag for [`EncodingMode::Category`].
pub(crate) const TAG_CATEGORY: u8 = 2;

/// Canonical wire tag for [`EncodingMode::ScalarChannel`].
pub(crate) const TAG_SCALAR_CHANNEL: u8 = 3;

/// Error message returned when decoding an unknown encoding mode byte tag.
pub(crate) const ERR_UNKNOWN_MODE: &str = "unknown encoding mode tag";
