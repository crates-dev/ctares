/// Byte mask extracting the lowest 8 bits of a CRC32 accumulator.
#[cfg(not(all(target_arch = "aarch64", target_feature = "crc")))]
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const BYTE_MASK: u32 = 0xFF;

/// Initial accumulator value for IEEE 802.3 CRC32.
pub(crate) const CRC32_INIT: u32 = 0xFFFF_FFFF;

/// Reversed IEEE 802.3 CRC32 generator polynomial.
#[cfg(not(all(target_arch = "aarch64", target_feature = "crc")))]
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const CRC32_POLY: u32 = 0xEDB8_8320;

/// Bit shift applied on each byte-table lookup step.
#[cfg(not(all(target_arch = "aarch64", target_feature = "crc")))]
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const BYTE_SHIFT: u32 = 8;

/// Bit shift isolating byte 2 inside a 32-bit CRC32 word.
#[cfg(not(all(target_arch = "aarch64", target_feature = "crc")))]
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const WORD_SHIFT_16: u32 = 16;

/// Bit shift isolating byte 3 inside a 32-bit CRC32 word.
#[cfg(not(all(target_arch = "aarch64", target_feature = "crc")))]
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const WORD_SHIFT_24: u32 = 24;

/// Number of parallel byte tables used by slice-by-8 IEEE 802.3 CRC32.
pub(crate) const SLICE_COUNT: usize = 8;

/// Number of entries in each precomputed byte-wise CRC32 lookup table.
#[cfg(not(all(target_arch = "aarch64", target_feature = "crc")))]
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const TABLE_LEN: usize = 256;

/// Final XOR mask for IEEE 802.3 CRC32.
pub(crate) const CRC32_FINAL: u32 = 0xFFFF_FFFF;

/// Precomputed slice-by-8 IEEE 802.3 CRC32 lookup tables.
#[cfg(not(all(target_arch = "aarch64", target_feature = "crc")))]
#[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
pub(crate) const CRC32_TABLES: [[u32; TABLE_LEN]; SLICE_COUNT] = {
    let mut tables: [[u32; TABLE_LEN]; SLICE_COUNT] = [[0; TABLE_LEN]; SLICE_COUNT];
    let mut entry_idx: usize = 0;
    while entry_idx < TABLE_LEN {
        let mut value: u32 = entry_idx as u32;
        let mut bit_idx: usize = 0;
        while bit_idx < 8 {
            if (value & 1) != 0 {
                value = (value >> 1) ^ CRC32_POLY;
            } else {
                value >>= 1;
            }
            bit_idx += 1;
        }
        tables[0][entry_idx] = value;
        entry_idx += 1;
    }
    let mut slice_idx: usize = 1;
    while slice_idx < SLICE_COUNT {
        let mut idx: usize = 0;
        while idx < TABLE_LEN {
            let prev: u32 = tables[slice_idx - 1][idx];
            tables[slice_idx][idx] = (prev >> BYTE_SHIFT) ^ tables[0][(prev & BYTE_MASK) as usize];
            idx += 1;
        }
        slice_idx += 1;
    }
    tables
};
