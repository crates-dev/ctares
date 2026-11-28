/// Maximum prefix length for an IPv4 CIDR block.
pub const IPV4_MAX_PREFIX_LEN: u8 = 32;

/// Number of dotted-decimal octets in an IPv4 address.
pub(crate) const IPV4_OCTET_COUNT: usize = 4;

/// Maximum value of a single IPv4 octet.
pub(crate) const IPV4_MAX_OCTET: u32 = 255;

/// ASCII byte for dot separator in IPv4 addresses.
pub(crate) const ASCII_DOT: u8 = b'.';

/// ASCII byte for CIDR prefix separator.
pub(crate) const ASCII_SLASH: u8 = b'/';

/// ASCII byte for digit zero.
pub(crate) const ASCII_ZERO: u8 = b'0';

/// Decimal radix multiplier for integer parsing.
pub(crate) const DECIMAL_BASE: u32 = 10;

/// Maximum ASCII digit value (`0..=9`).
pub(crate) const MAX_DECIMAL_DIGIT: u8 = 9;
