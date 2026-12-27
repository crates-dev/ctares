/// Maximum prefix length for an IPv6 CIDR block.
pub const IPV6_MAX_PREFIX_LEN: u8 = 128;

/// Number of 16-bit hexadecimal groups in an IPv6 address.
pub(crate) const IPV6_GROUP_COUNT: usize = 8;

/// Maximum group count preceding an embedded 32-bit IPv4 suffix.
pub(crate) const IPV6_MAX_EMBEDDED_V4_GROUPS: usize = 6;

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

/// SWAR broadcast mask clearing bit 7 of each byte.
pub(crate) const SWAR_LO7: u64 = 0x7F7F_7F7F_7F7F_7F7F;

/// SWAR broadcast mask keeping bit 7 of each byte.
pub(crate) const SWAR_HI1: u64 = 0x8080_8080_8080_8080;

/// SWAR broadcast constant `0x80 - b'0'` (`0x50`) for lower-bound `'0'..=':'` check.
pub(crate) const SWAR_ADD_DIG_LO: u64 = 0x5050_5050_5050_5050;

/// SWAR broadcast constant `0x7F - b':'` (`0x45`) for upper-bound `'0'..=':'` check.
pub(crate) const SWAR_ADD_DIG_HI: u64 = 0x4545_4545_4545_4545;

/// SWAR broadcast ASCII case-fold mask (`0x20`).
pub(crate) const SWAR_LOWER: u64 = 0x2020_2020_2020_2020;

/// SWAR broadcast constant `0x80 - b'a'` (`0x1F`) for lower-bound `'a'..='f'` check.
pub(crate) const SWAR_ADD_HEX_LO: u64 = 0x1F1F_1F1F_1F1F_1F1F;

/// SWAR broadcast constant `0x7F - b'f'` (`0x19`) for upper-bound `'a'..='f'` check.
pub(crate) const SWAR_ADD_HEX_HI: u64 = 0x1919_1919_1919_1919;

/// SWAR broadcast colon byte (`0x3A`).
pub(crate) const SWAR_COLON: u64 = 0x3A3A_3A3A_3A3A_3A3A;

/// SWAR broadcast `0x01` per byte.
pub(crate) const SWAR_ONES: u64 = 0x0101_0101_0101_0101;

/// SWAR broadcast `0x0F` per byte for nibble extraction.
pub(crate) const SWAR_NIBBLE_MASK: u64 = 0x0F0F_0F0F_0F0F_0F0F;

/// SWAR multiplier packing 8 per-byte bit-0 flags into the top byte (`bits 56..64`).
pub(crate) const SWAR_PACK_BITS_MAGIC: u64 = 0x0102_0408_1020_4080;

/// Colon bitmask for a full 39-byte canonical IPv6 address (`xxxx:xxxx:...:xxxx`, colons at 4, 9, 14, 19, 24, 29, 34).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
pub(crate) const IPV6_FULL_39_COLON_MASK: u64 = 0x0000_0004_2108_4210;

/// Lowercase ASCII hexadecimal digits for direct RFC 5952 IPv6 CIDR formatting.
pub(crate) const IPV6_HEX_LOWER: [u8; 16] = *b"0123456789abcdef";

/// Maximum stack buffer length needed for canonical `Ipv6Cidr` formatting (`39` addr + `/` + `3` prefix digits).
pub(crate) const IPV6_DISPLAY_BUF_LEN: usize = 43;

/// Per-lane bit weight table used by ARM64 NEON to pack 16 byte masks into a `u16` bitmask.
#[cfg(target_arch = "aarch64")]
pub(crate) const IPV6_NEON_BITMASK: [u8; 16] =
    [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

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
