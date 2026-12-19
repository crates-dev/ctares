use super::*;

/// Human-readable diagnostic formatting for [`EngramError`].
impl Display for EngramError {
    /// Formats a concise English explanation of this error.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "{MSG_INVALID_CONFIG}: {msg}"),
            Self::DimensionMismatch { expected, actual } => {
                write!(f, "SDR width mismatch: expected {expected}, got {actual}")
            }
            Self::BitOutOfRange { bit, width } => {
                write!(f, "SDR bit index {bit} is out of range for width {width}")
            }
            Self::UnsortedOrDuplicateBits => f.write_str(MSG_UNSORTED_OR_DUPLICATE_BITS),
            Self::CellOutOfRange { cell, total } => write!(
                f,
                "cortical cell index {cell} is out of range for total {total}"
            ),
            Self::UnknownSymbol(id) => write!(f, "unknown lexicon symbol id {id}"),
            Self::UnknownEpisode(id) => write!(f, "unknown episode id {id}"),
            Self::UnknownConcept(id) => write!(f, "unknown concept id {id}"),
            Self::UnknownMotif(id) => write!(f, "unknown codec motif id {id}"),
            Self::InvalidMagic => f.write_str(MSG_INVALID_MAGIC),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported snapshot version {version}")
            }
            Self::UnsupportedFlags(flags) => {
                write!(f, "unsupported snapshot flags 0x{flags:04x}")
            }
            Self::ChecksumMismatch { expected, actual } => write!(
                f,
                "snapshot checksum mismatch: expected 0x{expected:08x}, got 0x{actual:08x}"
            ),
            Self::UnexpectedEof => f.write_str(MSG_UNEXPECTED_EOF),
            Self::TrailingBytes(count) => {
                write!(
                    f,
                    "unexpected {count} trailing byte(s) after snapshot payload"
                )
            }
            Self::PayloadTooLarge(len) => {
                write!(f, "payload length {len} bytes exceeds maximum")
            }
            Self::InvalidUtf8 => f.write_str(MSG_INVALID_UTF8),
            Self::CorruptData(msg) => write!(f, "{MSG_CORRUPT_DATA}: {msg}"),
            Self::Io(msg) => write!(f, "{MSG_IO}: {msg}"),
        }
    }
}

/// Standard error trait implementation for [`EngramError`].
impl Error for EngramError {}

/// Converts standard I/O errors into [`EngramError::Io`].
impl From<io::Error> for EngramError {
    /// Wraps an I/O error message as an [`EngramError`].
    ///
    /// # Arguments
    ///
    /// - `io::Error` - The source I/O error.
    ///
    /// # Returns
    ///
    /// - `Self` - The converted error variant.
    #[inline(always)]
    fn from(error: io::Error) -> Self {
        Self::Io(error.to_string())
    }
}
