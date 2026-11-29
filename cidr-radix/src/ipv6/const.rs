/// Maximum prefix length for an IPv6 CIDR block.
pub const IPV6_MAX_PREFIX_LEN: u8 = 128;

/// Number of 16-bit hexadecimal groups in an IPv6 address.
pub(crate) const IPV6_GROUP_COUNT: usize = 8;

/// Maximum group count preceding an embedded 32-bit IPv4 suffix.
pub(crate) const IPV6_MAX_EMBEDDED_V4_GROUPS: usize = 6;

/// Sentinel index indicating no `::` zero-compression marker has been observed.
pub(crate) const IPV6_NO_COMPRESS: usize = 9;

/// Maximum hexadecimal digits permitted in a single 16-bit IPv6 group.
pub(crate) const IPV6_MAX_GROUP_DIGITS: usize = 4;

/// Maximum valid nibble value in `IPV6_HEX_LUT`.
pub(crate) const IPV6_MAX_HEX_VALUE: u8 = 15;

/// ASCII byte for CIDR prefix separator.
pub(crate) const IPV6_ASCII_SLASH: u8 = b'/';

/// ASCII byte for IPv6 group separator.
pub(crate) const IPV6_ASCII_COLON: u8 = b':';

/// ASCII byte for IPv4-embedded octet separator.
pub(crate) const IPV6_ASCII_DOT: u8 = b'.';

/// ASCII byte for digit zero.
pub(crate) const IPV6_ASCII_ZERO: u8 = b'0';

/// Maximum ASCII digit value (`0..=9`).
pub(crate) const IPV6_MAX_DECIMAL_DIGIT: u8 = 9;

/// 256-entry lookup table mapping ASCII bytes to hex nibble values (`0..=15`) or `0xFF` when invalid.
pub(crate) const IPV6_HEX_LUT: [u8; 256] = {
    let mut lut: [u8; 256] = [0xFF; 256];
    let mut b: usize = b'0' as usize;
    while b <= b'9' as usize {
        lut[b] = (b - b'0' as usize) as u8;
        b += 1;
    }
    let mut lo: usize = b'a' as usize;
    while lo <= b'f' as usize {
        lut[lo] = (lo - b'a' as usize + 10) as u8;
        lo += 1;
    }
    let mut hi: usize = b'A' as usize;
    while hi <= b'F' as usize {
        lut[hi] = (hi - b'A' as usize + 10) as u8;
        hi += 1;
    }
    lut
};
