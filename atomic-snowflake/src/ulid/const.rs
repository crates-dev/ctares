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

/// SIMD byte-pair shuffle mask preparing big-endian `u16` lanes for ULID symbols `0..16` (`0xff` zeros lane 0 high byte).
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_ENC_SHUF0: [u8; 16] = [0, 0xff, 2, 1, 3, 2, 4, 3, 5, 4, 7, 6, 8, 7, 9, 8];

/// SIMD byte-pair shuffle mask preparing big-endian `u16` lanes for ULID symbols `10..26`.
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_ENC_SHUF1: [u8; 16] =
    [7, 6, 8, 7, 9, 8, 10, 9, 12, 11, 13, 12, 14, 13, 15, 14];

/// Little-endian ARM64 NEON shuffle mask loading ULID symbols `0..16` directly from `u128` memory without byte-swap.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const ULID_ENC_SHUF0_LE: [u8; 16] =
    [15, 0xff, 13, 14, 12, 13, 11, 12, 10, 11, 8, 9, 7, 8, 6, 7];

/// Little-endian ARM64 NEON shuffle mask loading ULID symbols `10..26` directly from `u128` memory without byte-swap.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const ULID_ENC_SHUF1_LE: [u8; 16] = [8, 9, 7, 8, 6, 7, 5, 6, 3, 4, 2, 3, 1, 2, 0, 1];

/// NEON negative right-shift counts extracting even ULID symbols (`0, 2, ..., 14`) from `ULID_ENC_SHUF0`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const ULID_NEON_SHIFT0_EVEN: [i16; 8] = [-5, -11, -9, -7, -5, -11, -9, -7];

/// NEON negative right-shift counts extracting odd ULID symbols (`1, 3, ..., 15`) from `ULID_ENC_SHUF0`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const ULID_NEON_SHIFT0_ODD: [i16; 8] = [0, -6, -4, -2, 0, -6, -4, -2];

/// NEON negative right-shift counts extracting even ULID symbols (`10, 12, ..., 24`) from `ULID_ENC_SHUF1`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const ULID_NEON_SHIFT1_EVEN: [i16; 8] = [-11, -9, -7, -5, -11, -9, -7, -5];

/// NEON negative right-shift counts extracting odd ULID symbols (`11, 13, ..., 25`) from `ULID_ENC_SHUF1`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const ULID_NEON_SHIFT1_ODD: [i16; 8] = [-6, -4, -2, 0, -6, -4, -2, 0];

/// x86_64 `pmulhuw` multipliers right-shifting even ULID symbols (`0, 2, ..., 14`) into the low byte of each `u16` lane.
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_X86_MUL0_EVEN: [u16; 8] = [2048, 32, 128, 512, 2048, 32, 128, 512];

/// x86_64 `pmullw` multipliers shifting odd ULID symbols (`1, 3, ..., 15`) directly into the high byte of each `u16` lane.
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_X86_MUL0_ODD: [u16; 8] = [256, 4, 16, 64, 256, 4, 16, 64];

/// x86_64 `pmulhuw` multipliers right-shifting even ULID symbols (`10, 12, ..., 24`) into the low byte of each `u16` lane.
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_X86_MUL1_EVEN: [u16; 8] = [32, 128, 512, 2048, 32, 128, 512, 2048];

/// x86_64 `pmullw` multipliers shifting odd ULID symbols (`11, 13, ..., 25`) directly into the high byte of each `u16` lane.
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const ULID_X86_MUL1_ODD: [u16; 8] = [4, 16, 64, 256, 4, 16, 64, 256];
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
    all(target_arch = "x86_64", target_feature = "ssse3"),
    all(target_arch = "x86_64", not(debug_assertions))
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
/// 48-byte ARM64 NEON unified Crockford Base32 LUT (`'0'..='Z'` folded via `vqtbl3q_u8`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const CROCKFORD_NEON_LUT48: [u8; 48] = {
    let mut table: [u8; 48] = [0u8; 48];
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
/// 32-byte ARM64 NEON letter-only Crockford Base32 LUT (`(ch & 0xdf) - b'A'`, 2-register `vqtbl2q_u8`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const CROCKFORD_LETTER_LUT: [u8; 32] = {
    let mut table: [u8; 32] = [0u8; 32];
    let mut i: usize = 10;
    while i < 32 {
        let ch: u8 = CROCKFORD_ENCODE[i];
        table[(ch - b'A') as usize] = (i as u8) | 0x80;
        i += 1;
    }
    table[(b'O' - b'A') as usize] = 0x80;
    table[(b'I' - b'A') as usize] = 0x81;
    table[(b'L' - b'A') as usize] = 0x81;
    table
};
/// Lane-0 NEON bias folding ULID leading-digit overflow (`> 7`) into the single `< 0x80` validity check.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const ULID_LANE0_BIAS: [u8; 16] = [0x78, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
pub(crate) const ULID_TS_MASK_48: u64 = (1u64 << 48) - 1;
pub(crate) const ULID_HI_SEQ_MASK: u64 = 0xffff;
pub(crate) const ULID_HI_INIT_MASK: u64 = 0x7fff;
pub(crate) const ULID_LO_BASE_MASK: u64 = (1u64 << 63) - 1;
pub(crate) const ULID_LEASE_BATCH: u32 = 4_096;
pub(crate) const ULID_MIX_SALT: u64 = 0xbf58_476d_1ce4_e5b9;
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const ULID_LOWER_MIN_M1: i8 = (b'a' - 1) as i8;
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const ULID_LOWER_MAX_P1: i8 = (b'z' + 1) as i8;
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const ULID_ASCII_ZERO_I8: i8 = b'0' as i8;
