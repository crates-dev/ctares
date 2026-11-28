/// Maximum prefix length for an IPv6 CIDR block.
pub const IPV6_MAX_PREFIX_LEN: u8 = 128;

/// ASCII byte for CIDR prefix separator.
pub(crate) const IPV6_ASCII_SLASH: u8 = b'/';

/// ASCII byte for digit zero.
pub(crate) const IPV6_ASCII_ZERO: u8 = b'0';

/// Maximum ASCII digit value (`0..=9`).
pub(crate) const IPV6_MAX_DECIMAL_DIGIT: u8 = 9;
