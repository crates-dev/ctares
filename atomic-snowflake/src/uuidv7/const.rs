/// Exact ASCII byte length of a hyphenated canonical UUID string.
pub const UUID_STR_LEN: usize = 36;

/// Lowercase hexadecimal ASCII digit lookup alphabet for NEON vector table encoding.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const HEX_LOWER_ALPHABET: &[u8; 16] = b"0123456789abcdef";

/// Precomputed lowercase hexadecimal ASCII character pairs indexed by byte value.
pub(crate) const HEX_LOWER_PAIRS: [[u8; 2]; 256] = {
    let hex: &[u8; 16] = b"0123456789abcdef";
    let mut table: [[u8; 2]; 256] = [[0u8; 2]; 256];
    let mut i: usize = 0;
    while i < 256 {
        table[i] = [hex[i >> 4], hex[i & 0x0f]];
        i += 1;
    }
    table
};

/// Case-insensitive hexadecimal ASCII nibble decoding table (`0xff` marks invalid bytes).
pub(crate) const HEX_DECODE: [u8; 256] = {
    let mut table: [u8; 256] = [0xff; 256];
    let mut i: u8 = 0;
    while i < 10 {
        table[(b'0' + i) as usize] = i;
        i += 1;
    }
    let mut j: u8 = 0;
    while j < 6 {
        table[(b'a' + j) as usize] = 10 + j;
        table[(b'A' + j) as usize] = 10 + j;
        j += 1;
    }
    table
};

pub(crate) const UUID_V7_VERSION_NIBBLE: u64 = 0x7000;
pub(crate) const UUID_V7_SEQ_MASK: u64 = 0x0fff;
pub(crate) const UUID_VARIANT_RFC4122_HI: u64 = 0x8000_0000_0000_0000;
