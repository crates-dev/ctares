use super::*;

/// Canonical wire-tag encoding for [`EpisodePayload`].
impl EpisodePayload {
    /// Returns the canonical 4-bit codec tag (`0..=5`) for this payload variant.
    ///
    /// # Returns
    ///
    /// - `u8` - Variant tag (`0` raw, `1` symbol, `2` text, `3` triple, `4` scalar, `5` labelled).
    #[inline(always)]
    #[must_use]
    pub(crate) const fn to_tag(self) -> u8 {
        match self {
            Self::Raw => TAG_RAW,
            Self::Symbol(_) => PAYLOAD_TAG_SYMBOL,
            Self::Text(_) => PAYLOAD_TAG_TEXT,
            Self::Triple { .. } => TAG_TRIPLE,
            Self::Scalar { .. } => TAG_SCALAR,
            Self::Labelled { .. } => TAG_LABELLED,
        }
    }
}
