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
pub(crate) const BASE62_RADIX_QUAD: u64 = 14_776_336;
pub(crate) const BASE62_RADIX_SIX: u64 = 56_800_235_584;
pub(crate) const SNOWFLAKE_OWNER_BATCH: u64 = 256;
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
