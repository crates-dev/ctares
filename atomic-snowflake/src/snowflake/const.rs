/// Default Snowflake custom epoch (`2020-01-01T00:00:00Z` in Unix milliseconds).
pub const DEFAULT_SNOWFLAKE_EPOCH_MS: u64 = 1_577_836_800_000;
/// Maximum valid 10-bit worker/node identifier (`1023`).
pub const MAX_NODE_ID: u16 = 1023;
/// Maximum 12-bit sequence number per millisecond (`4095`).
pub const MAX_SEQUENCE: u16 = 4095;

pub(crate) const NODE_BITS: u32 = 10;
pub(crate) const SEQUENCE_BITS: u32 = 12;
pub(crate) const TIMESTAMP_SHIFT: u32 = NODE_BITS + SEQUENCE_BITS;
pub(crate) const NODE_MASK: u64 = (1u64 << NODE_BITS) - 1;
pub(crate) const SEQUENCE_MASK: u64 = (1u64 << SEQUENCE_BITS) - 1;
pub(crate) const TIMESTAMP_MASK: u64 = (1u64 << 41) - 1;
pub(crate) const BASE62_ALPHABET: &[u8; 62] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
pub(crate) const BASE62_STACK_CAP: usize = 11;
pub(crate) const BASE62_RADIX_SQ: u64 = 3844;
pub(crate) const BASE62_RADIX_CUBE: u32 = 238_328;
pub(crate) const BASE62_RADIX_QUAD: u64 = 14_776_336;
pub(crate) const BASE62_RADIX_SIX: u64 = 56_800_235_584;
pub(crate) const SNOWFLAKE_OWNER_BATCH: u64 = 4_096;
pub(crate) const ZERO_STR: &str = "0";
pub(crate) const ASCII_ZERO_BYTE: u8 = b'0';

/// Precomputed 2-character Base62 digit pairs (`0..3844`) packed as native-endian `u16`.
pub(crate) const BASE62_PAIRS_U16: [u16; 3844] = {
    let mut pairs: [u16; 3844] = [0u16; 3844];
    let mut hi: usize = 0;
    while hi < 62 {
        let mut lo: usize = 0;
        while lo < 62 {
            pairs[hi * 62 + lo] = u16::from_ne_bytes([BASE62_ALPHABET[hi], BASE62_ALPHABET[lo]]);
            lo += 1;
        }
        hi += 1;
    }
    pairs
};

/// Precomputed 2-digit decimal ASCII pairs (`00`..=`99`) packed as native-endian `u16`.
pub(crate) const DEC_PAIRS_U16: [u16; 100] = {
    let mut pairs: [u16; 100] = [0u16; 100];
    let mut i: usize = 0;
    while i < 100 {
        pairs[i] = u16::from_ne_bytes([b'0' + (i / 10) as u8, b'0' + (i % 10) as u8]);
        i += 1;
    }
    pairs
};

/// Maximum decimal string length of a `u64` value (`18446744073709551615`).
pub(crate) const U64_MAX_DEC_LEN: usize = 20;

/// SWAR constant subtracting `'0'` from all 8 packed ASCII byte lanes.
pub(crate) const SWAR_ASCII_ZERO: u64 = 0x3030_3030_3030_3030;

/// SWAR constant carrying into bit 7 for any ASCII byte strictly greater than `'9'`.
pub(crate) const SWAR_ABOVE_NINE_BIAS: u64 = 0x4646_4646_4646_4646;

/// SWAR bitmask isolating the sign bit of all 8 packed byte lanes.
pub(crate) const SWAR_SIGN_BITS: u64 = 0x8080_8080_8080_8080;

/// SWAR bitmask isolating even byte lanes after decimal pair folding.
pub(crate) const SWAR_PAIR_MASK: u64 = 0x00FF_00FF_00FF_00FF;

/// SWAR bitmask isolating low `u16` halves of each 32-bit lane after decimal quad folding.
pub(crate) const SWAR_QUAD_MASK: u64 = 0x0000_FFFF_0000_FFFF;

/// Radix multiplier `10^8` for combining 8-digit SWAR decimal chunks.
pub(crate) const POW10_8: u64 = 100_000_000;

/// Radix multiplier `10^16` for parallel extraction and combination of leading 1..=4 Snowflake decimal digits.
pub(crate) const POW10_16: u64 = 10_000_000_000_000_000;

/// Maximum lower-16-digit suffix allowed when the leading 4 digits of a 20-digit `u64` equal `1844`.
pub(crate) const U64_MAX_TAIL16: u64 = 6_744_073_709_551_615;

/// Powers of 10 indexed by overlapping SWAR tail digit count (`0..=8`).
pub(crate) const POW10_SWAR: [u64; 9] = [
    1,
    10,
    100,
    1_000,
    10_000,
    100_000,
    1_000_000,
    10_000_000,
    100_000_000,
];

/// SWAR constant multiplying 8 packed decimal digits into 4 little-endian `u16` pairs (`256 * 10 + 1`).
pub(crate) const SWAR_PAIR_MUL: u64 = 2_561;

/// SWAR constant multiplying 4 packed 2-digit `u16` pairs into 2 little-endian `u32` quads (`65536 * 100 + 1`).
pub(crate) const SWAR_QUAD_MUL: u64 = 6_553_601;

/// SWAR constant combining 2 packed 4-digit `u32` quads into 1 `u64` 8-digit integer (`10_000 * 2^32 + 1`).
pub(crate) const SWAR_OCT_MUL: u64 = (10_000u64 << 32) | 1;

/// Exact AVX2 `_mm256_mulhi_epu16` magic multiplier for `x / 100` (`>> 6`, valid for `0..=9999`).
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) const AVX2_DIV_100_MAGIC: i16 = 41_944u16 as i16;

/// Exact AVX2 `_mm256_mulhi_epu16` magic multiplier for `p / 10` (`>> 0`, valid for `0..=99`).
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
pub(crate) const AVX2_DIV_10_MAGIC: i16 = 6_554;

/// Exact NEON `vqdmulhq_s32` magic multiplier for `x / 10_000` (`>> 13`, valid for `0..10^8`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_DIV_10000_MAGIC: i32 = 1_759_218_605;

/// Exact NEON `vqdmulhq_s16` magic multiplier for `y / 100` (`>> 4`, valid for `0..10_000`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_DIV_100_MAGIC: i16 = 5_243;

/// Exact NEON `vqdmulhq_s16` magic multiplier for `p / 10` (`>> 0`, valid for `0..100`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_DIV_10_MAGIC: i16 = 3_277;

/// Precomputed packed `(len_u8 << 32) | ascii_digits_u32` table for leading `1..=4` digits (`0..=1844`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const TOP_DEC_LUT: [u64; 1845] = {
    let mut table: [u64; 1845] = [0u64; 1845];
    let mut i: usize = 0;
    while i < 1845 {
        let (bytes, len): ([u8; 4], u64) = if i >= 1_000 {
            (
                [
                    b'0' + (i / 1_000) as u8,
                    b'0' + ((i / 100) % 10) as u8,
                    b'0' + ((i / 10) % 10) as u8,
                    b'0' + (i % 10) as u8,
                ],
                4,
            )
        } else if i >= 100 {
            (
                [
                    b'0' + (i / 100) as u8,
                    b'0' + ((i / 10) % 10) as u8,
                    b'0' + (i % 10) as u8,
                    0,
                ],
                3,
            )
        } else if i >= 10 {
            ([b'0' + (i / 10) as u8, b'0' + (i % 10) as u8, 0, 0], 2)
        } else {
            ([b'0' + i as u8, 0, 0, 0], 1)
        };
        table[i] = (len << 32) | (u32::from_le_bytes(bytes) as u64);
        i += 1;
    }
    table
};

/// Maximum 10-digit Base62 prefix (`u64::MAX / 62`) before appending the 11th Base62 digit.
pub(crate) const BASE62_MAX_PREFIX10: u64 = u64::MAX / 62;

/// Maximum 11th Base62 digit (`u64::MAX % 62`) allowed when the 10-digit prefix equals `BASE62_MAX_PREFIX10`.
pub(crate) const BASE62_MAX_LAST10: u8 = (u64::MAX % 62) as u8;

/// Base62 ASCII decoding table (`0xff` marks invalid bytes).
pub(crate) const BASE62_DECODE: [u8; 256] = {
    let mut table: [u8; 256] = [0xff; 256];
    let mut i: usize = 0;
    while i < 62 {
        table[BASE62_ALPHABET[i] as usize] = i as u8;
        i += 1;
    }
    table
};
