/// ASCII digit zero byte.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Dot separator byte between version components.
pub(crate) const DOT_SEP: u8 = b'.';

/// Dash separator byte before a pre-release suffix.
pub(crate) const DASH_SEP: u8 = b'-';

/// Caret prefix byte for major-compatible version ranges.
pub(crate) const CARET_BYTE: u8 = b'^';

/// Tilde prefix byte for minor-compatible version ranges.
pub(crate) const TILDE_BYTE: u8 = b'~';

/// Equals prefix byte for exact or inclusive version comparators.
pub(crate) const EQ_BYTE: u8 = b'=';

/// Greater-than prefix byte for lower-bounded version comparators.
pub(crate) const GT_BYTE: u8 = b'>';

/// Less-than prefix byte for upper-bounded version comparators.
pub(crate) const LT_BYTE: u8 = b'<';

/// Maximum decimal digit length that cannot overflow `u32`.
pub(crate) const MAX_FAST_U32_DIGITS: usize = 9;

/// Maximum decimal digit length per component on the single-register packed `u64` fast path (`< 1_000_000 < 2^21`).
pub(crate) const PACKED_MAX_DIGITS: usize = 6;

/// Bit shift of the major component inside a packed `(major << 42) | (minor << 21) | patch` word.
pub(crate) const PACKED_MAJOR_SHIFT: u32 = 42;

/// Bit shift of the minor component inside a packed `(major << 42) | (minor << 21) | patch` word.
pub(crate) const PACKED_MINOR_SHIFT: u32 = 21;

/// Internal error tag for major version parsing failure.
pub(crate) const ERR_TAG_MAJOR: u8 = 1;

/// Internal error tag for minor version parsing failure.
pub(crate) const ERR_TAG_MINOR: u8 = 2;

/// Internal error tag for patch version parsing failure.
pub(crate) const ERR_TAG_PATCH: u8 = 3;

/// Error message for unsupported version range syntax.
pub(crate) const INVALID_RANGE_MSG: &str =
    "Unsupported range format, only '^' or '~' are supported";

/// Error message for major version parsing failure.
pub(crate) const MAJOR_VERSION_ERR_MSG: &str = "Major version parsing error";

/// Error message for minor version parsing failure.
pub(crate) const MINOR_VERSION_ERR_MSG: &str = "Minor version parsing error";

/// Error message for patch version parsing failure.
pub(crate) const PATCH_VERSION_ERR_MSG: &str = "Patch version parsing error";
