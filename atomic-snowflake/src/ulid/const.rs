/// Exact ASCII byte length of a canonical Crockford Base32 ULID string.
pub const ULID_STR_LEN: usize = 26;

pub(crate) const CROCKFORD_ENCODE: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Precomputed 2-character Crockford Base32 pairs indexed by 10-bit values (`0..1024`) as native-endian `u16`.
pub(crate) const CROCKFORD_PAIRS_U16: [u16; 1024] = {
    let mut pairs: [u16; 1024] = [0u16; 1024];
    let mut hi: usize = 0;
    while hi < 32 {
        let mut lo: usize = 0;
        while lo < 32 {
            pairs[(hi << 5) | lo] =
                u16::from_ne_bytes([CROCKFORD_ENCODE[hi], CROCKFORD_ENCODE[lo]]);
            lo += 1;
        }
        hi += 1;
    }
    pairs
};
#[cfg(not(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(target_arch = "x86_64", target_feature = "ssse3")
)))]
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
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(target_arch = "x86_64", target_feature = "ssse3")
))]
pub(crate) const CROCKFORD_NEON_LUT: [u8; 64] = {
    let mut table: [u8; 64] = [0u8; 64];
    let mut i: usize = 0;
    while i < 32 {
        let ch: u8 = CROCKFORD_ENCODE[i];
        table[(ch - b'0') as usize] = (i as u8) | 0x80;
        i += 1;
    }
    table[(b'O' - b'0') as usize] = 0x80;
    table[(b'I' - b'0') as usize] = 0x81;
    table[(b'L' - b'0') as usize] = 0x81;
    table
};
pub(crate) const ULID_TS_MASK_48: u64 = (1u64 << 48) - 1;
pub(crate) const ULID_HI_SEQ_MASK: u64 = 0xffff;
pub(crate) const ULID_HI_INIT_MASK: u64 = 0x7fff;
pub(crate) const ULID_LO_BASE_MASK: u64 = (1u64 << 63) - 1;
pub(crate) const ULID_LEASE_BATCH: u32 = 4_096;
pub(crate) const ULID_MIX_SALT: u64 = 0xbf58_476d_1ce4_e5b9;
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_LOWER_MIN_M1: i8 = (b'a' - 1) as i8;
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_LOWER_MAX_P1: i8 = (b'z' + 1) as i8;
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_ASCII_ZERO_I8: i8 = b'0' as i8;
