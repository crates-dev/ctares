use super::*;

/// Canonical tag encoding and decoding helpers for [`SegmentKind`].
impl SegmentKind {
    /// Converts this segment kind into its canonical single-byte codec tag.
    ///
    /// # Returns
    ///
    /// - `u8` - `0` for `Distal` or `1` for `Apical`.
    #[inline(always)]
    #[must_use]
    pub fn to_tag(&self) -> u8 {
        match self {
            Self::Distal => TAG_DISTAL,
            Self::Apical => TAG_APICAL,
        }
    }

    /// Decodes a canonical single-byte codec tag into a [`SegmentKind`].
    ///
    /// # Arguments
    ///
    /// - `u8` - Encoded tag byte (`0` or `1`).
    ///
    /// # Returns
    ///
    /// - `EngramResult<Self>` - Decoded segment kind or `Err(EngramError::CorruptData(_))`.
    #[inline(always)]
    pub fn from_tag(tag: u8) -> EngramResult<Self> {
        match tag {
            TAG_DISTAL => Ok(Self::Distal),
            TAG_APICAL => Ok(Self::Apical),
            _ => Err(EngramError::CorruptData(ERR_SEGMENT_TAG.to_string())),
        }
    }
}
