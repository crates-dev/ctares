/// Exact ASCII byte length of a canonical Crockford Base32 ULID string.
pub const ULID_STR_LEN: usize = 26;

pub(crate) const CROCKFORD_ENCODE: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Precomputed 2-character Crockford Base32 pairs indexed by 10-bit values (`0..1024`).
pub(crate) const CROCKFORD_PAIRS: [[u8; 2]; 1024] = {
    let mut pairs: [[u8; 2]; 1024] = [[0u8; 2]; 1024];
    let mut hi: usize = 0;
    while hi < 32 {
        let mut lo: usize = 0;
        while lo < 32 {
            pairs[(hi << 5) | lo] = [CROCKFORD_ENCODE[hi], CROCKFORD_ENCODE[lo]];
            lo += 1;
        }
        hi += 1;
    }
    pairs
};
pub(crate) const CROCKFORD_DECODE: [u8; 256] = {
    let mut table: [u8; 256] = [0xff; 256];
    let mut i: usize = 0;
    while i < 32 {
        let ch: u8 = CROCKFORD_ENCODE[i];
        table[ch as usize] = i as u8;
        if ch >= b'A' && ch <= b'Z' {
            table[(ch + 32) as usize] = i as u8;
        }
        i += 1;
    }
    table[b'O' as usize] = 0;
    table[b'o' as usize] = 0;
    table[b'I' as usize] = 1;
    table[b'i' as usize] = 1;
    table[b'L' as usize] = 1;
    table[b'l' as usize] = 1;
    table
};
pub(crate) const ULID_TS_MASK_48: u64 = (1u64 << 48) - 1;
