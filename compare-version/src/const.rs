/// ASCII digit zero byte.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Dot separator byte between version components.
pub(crate) const DOT_SEP: u8 = b'.';

/// Dash separator byte before a pre-release suffix.
pub(crate) const DASH_SEP: u8 = b'-';

/// Caret prefix for major-compatible version ranges.
pub(crate) const CARET_PREFIX: char = '^';

/// Tilde prefix for minor-compatible version ranges.
pub(crate) const TILDE_PREFIX: char = '~';

/// Maximum decimal digit length that cannot overflow `u32`.
pub(crate) const MAX_FAST_U32_DIGITS: usize = 9;

/// Error message for unsupported version range syntax.
pub(crate) const INVALID_RANGE_MSG: &str =
    "Unsupported range format, only '^' or '~' are supported";

/// Error message for major version parsing failure.
pub(crate) const MAJOR_VERSION_ERR_MSG: &str = "Major version parsing error";

/// Error message for minor version parsing failure.
pub(crate) const MINOR_VERSION_ERR_MSG: &str = "Minor version parsing error";

/// Error message for patch version parsing failure.
pub(crate) const PATCH_VERSION_ERR_MSG: &str = "Patch version parsing error";
