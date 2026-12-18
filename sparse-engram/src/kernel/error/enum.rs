use super::*;

/// Unified error type returned by fallible Engram operations.
#[derive(Clone, Debug, DisplayDebug, Eq, PartialEq)]
pub enum EngramError {
    /// Configuration failed invariant validation.
    InvalidConfig(String),
    /// Two inputs had incompatible SDR widths.
    DimensionMismatch {
        /// Expected SDR width.
        expected: u16,
        /// Actual SDR width encountered.
        actual: u16,
    },
    /// Active bit index was greater than or equal to the SDR width.
    BitOutOfRange {
        /// Out-of-range bit index.
        bit: u16,
        /// Exclusive SDR width upper bound.
        width: u16,
    },
    /// SDR bit indices were not strictly ascending and unique.
    UnsortedOrDuplicateBits,
    /// Cortical cell identifier exceeded the total cell count.
    CellOutOfRange {
        /// Out-of-range cell identifier.
        cell: u16,
        /// Total valid cell count.
        total: u16,
    },
    /// Referenced lexicon symbol identifier does not exist.
    UnknownSymbol(u32),
    /// Referenced hippocampal episode identifier does not exist.
    UnknownEpisode(u32),
    /// Referenced neocortical concept identifier does not exist.
    UnknownConcept(u32),
    /// Referenced codec motif identifier does not exist.
    UnknownMotif(u32),
    /// Binary snapshot header magic bytes did not match `ENGR`.
    InvalidMagic,
    /// Binary snapshot format version is not supported.
    UnsupportedVersion(u16),
    /// Binary snapshot header contained unsupported flags.
    UnsupportedFlags(u16),
    /// Binary snapshot IEEE CRC32 checksum did not match.
    ChecksumMismatch {
        /// Expected checksum read from the header.
        expected: u32,
        /// Checksum computed over header and payload.
        actual: u32,
    },
    /// Input buffer ended before a complete record could be decoded.
    UnexpectedEof,
    /// Input buffer contained unconsumed bytes after the payload.
    TrailingBytes(usize),
    /// Declared payload length exceeded the codec safety limit.
    PayloadTooLarge(usize),
    /// Decoded lexicon string was not valid UTF-8.
    InvalidUtf8,
    /// Decoded data violated internal structural invariants.
    CorruptData(String),
    /// Underlying filesystem or stream I/O error message.
    Io(String),
}
