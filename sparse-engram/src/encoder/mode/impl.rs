use super::*;

/// Canonical byte-tag conversion methods for [`EncodingMode`].
impl EncodingMode {
    /// Converts this encoding mode into its canonical single-byte tag.
    ///
    /// # Returns
    ///
    /// - `u8` - Canonical wire tag in `0..=3`.
    #[inline(always)]
    #[must_use]
    pub(crate) const fn to_tag(self) -> u8 {
        match self {
            Self::Symbol => MODE_TAG_SYMBOL,
            Self::Text => MODE_TAG_TEXT,
            Self::Category => TAG_CATEGORY,
            Self::ScalarChannel => TAG_SCALAR_CHANNEL,
        }
    }

    /// Reconstructs an encoding mode from its canonical single-byte tag.
    ///
    /// # Arguments
    ///
    /// - `u8` - Canonical wire tag byte.
    ///
    /// # Returns
    ///
    /// - `Result<Self, EngramError>` - Matching mode or [`EngramError::CorruptData`].
    #[inline(always)]
    pub(crate) fn from_tag(tag: u8) -> Result<Self, EngramError> {
        match tag {
            MODE_TAG_SYMBOL => Ok(Self::Symbol),
            MODE_TAG_TEXT => Ok(Self::Text),
            TAG_CATEGORY => Ok(Self::Category),
            TAG_SCALAR_CHANNEL => Ok(Self::ScalarChannel),
            _ => Err(EngramError::CorruptData(ERR_UNKNOWN_MODE.to_string())),
        }
    }
}
