/// SHA-256 digest length in bytes (`32`).
pub const SHA256_DIGEST_LEN: usize = 32;
/// SHA-256 block size in bytes (`64`).
pub const SHA256_BLOCK_LEN: usize = 64;

pub(crate) const SHA256_INIT_STATE: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];
/// Lowercase hexadecimal ASCII alphabet for NEON `vqtbl1q_u8` lookups.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
pub(crate) const HEX_LOWER_ALPHABET: &[u8; 16] = b"0123456789abcdef";

/// 64-byte NEON `vqtbx4q_u8` hex decode table indexed by `byte.wrapping_sub(b'0')` (`0x80` = invalid).
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
pub(crate) const HEX_DECODE_NEON_64: [u8; 64] = {
    let mut tbl: [u8; 64] = [0x80; 64];
    let mut i: u8 = 0;
    while i < 10 {
        tbl[i as usize] = i;
        i += 1;
    }
    let mut j: u8 = 0;
    while j < 6 {
        tbl[(b'A' - b'0' + j) as usize] = 10 + j;
        tbl[(b'a' - b'0' + j) as usize] = 10 + j;
        j += 1;
    }
    tbl
};

/// NEON `vqtbl1q_u8` shuffle tables mapping the last `k` bytes of a 16-byte tail load into big-endian `u32x4` words.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const SHA256_TAIL_BE_IDX: [[u8; 16]; 16] = {
    let mut tbl: [[u8; 16]; 16] = [[0xFF; 16]; 16];
    let mut k: usize = 0;
    while k < 16 {
        let mut lane: usize = 0;
        while lane < 16 {
            let j: usize = lane ^ 3;
            if j < k {
                tbl[k][lane] = (16 - k + j) as u8;
            }
            lane += 1;
        }
        k += 1;
    }
    tbl
};

/// Big-endian `0x80` SHA-256 padding byte masks indexed by partial chunk length `k in 0..16`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const SHA256_TAIL_0X80_BE: [[u8; 16]; 16] = {
    let mut tbl: [[u8; 16]; 16] = [[0u8; 16]; 16];
    let mut k: usize = 0;
    while k < 16 {
        tbl[k][k ^ 3] = 0x80;
        k += 1;
    }
    tbl
};

/// Lowercase hexadecimal ASCII character pairs indexed by byte value (`0x00..=0xff`).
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

/// Hexadecimal ASCII nibble decoding table (`0xff` marks invalid bytes).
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

/// Pre-padded trailing 32 bytes for the single-block outer HMAC-SHA256 compression (96 bytes = 768 bits).
#[cfg(not(all(
    target_arch = "aarch64",
    target_endian = "little",
    any(target_feature = "sha2", target_os = "macos")
)))]
pub(crate) const SHA256_OUTER_PAD_TAIL: [u8; 32] = [
    0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0x03, 0x00,
];

/// Precomputed decimal moduli for 6- to 9-digit HOTP/TOTP truncation.
pub(crate) const TOTP_MODULOS: [u32; 4] = [1_000_000, 10_000_000, 100_000_000, 1_000_000_000];

/// Upper bound on TOTP verification skew steps to prevent unbounded CPU loops.
pub(crate) const MAX_TOTP_SKEW_STEPS: u64 = 3_600;

/// ASCII zero digit byte `'0'`.
pub(crate) const ASCII_ZERO_BYTE: u8 = b'0';

/// ASCII dot separator byte `'.'` used between signed token fields.
pub(crate) const TOKEN_DOT_BYTE: u8 = b'.';

/// Precomputed two-digit ASCII decimal pairs from `00` to `99`.
pub(crate) const DIGIT_PAIRS: &[u8; 200] = b"00010203040506070809\
10111213141516171819\
20212223242526272829\
30313233343536373839\
40414243444546474849\
50515253545556575859\
60616263646566676869\
70717273747576777879\
80818283848586878889\
90919293949596979899";
