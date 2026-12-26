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

/// NEON `vqtbl3q_u8` shuffle mask emitting bytes `0..16` of a hyphenated UUID from `(hex0, hex1, hyphens)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_ENC_SHUF0: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 32, 8, 9, 10, 11, 32, 12, 13];

/// NEON `vqtbl3q_u8` shuffle mask emitting bytes `16..32` of a hyphenated UUID from `(hex0, hex1, hyphens)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_ENC_SHUF1: [u8; 16] = [
    14, 15, 32, 16, 17, 18, 19, 32, 20, 21, 22, 23, 24, 25, 26, 27,
];

/// NEON `vqtbl3q_u8` shuffle mask extracting the 16 high-nibble hex bytes from a 36-byte hyphenated UUID.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_HI_SHUF: [u8; 16] =
    [0, 2, 4, 6, 9, 11, 14, 16, 19, 21, 24, 26, 28, 30, 44, 46];

/// NEON `vqtbl3q_u8` shuffle mask extracting the 16 low-nibble hex bytes from a 36-byte hyphenated UUID.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_LO_SHUF: [u8; 16] =
    [1, 3, 5, 7, 10, 12, 15, 17, 20, 22, 25, 27, 29, 31, 45, 47];

/// Case-insensitive hexadecimal ASCII nibble decoding table (`0xff` marks invalid bytes).
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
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
pub(crate) const UUID_HYPHEN_BYTE: u8 = b'-';

/// Number of consecutive `(timestamp, sequence)` UUIDv7 slots leased per CAS into each thread's local cache.
pub(crate) const UUID_V7_LEASE_BATCH: u64 = 64;
