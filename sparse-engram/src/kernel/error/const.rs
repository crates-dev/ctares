/// Display prefix for [`EngramError::InvalidConfig`].
pub(crate) const MSG_INVALID_CONFIG: &str = "invalid configuration";

/// Display message for [`EngramError::UnsortedOrDuplicateBits`].
pub(crate) const MSG_UNSORTED_OR_DUPLICATE_BITS: &str =
    "SDR bit indices must be strictly ascending and unique";

/// Display message for [`EngramError::InvalidMagic`].
pub(crate) const MSG_INVALID_MAGIC: &str = "invalid snapshot magic header";

/// Display message for [`EngramError::UnexpectedEof`].
pub(crate) const MSG_UNEXPECTED_EOF: &str = "unexpected end of input";

/// Display message for [`EngramError::InvalidUtf8`].
pub(crate) const MSG_INVALID_UTF8: &str = "invalid UTF-8 string";

/// Display prefix for [`EngramError::CorruptData`].
pub(crate) const MSG_CORRUPT_DATA: &str = "corrupt data";

/// Display prefix for [`EngramError::Io`].
pub(crate) const MSG_IO: &str = "I/O error";
