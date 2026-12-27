pub(crate) const B64URL_ENCODE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Precomputed 12-bit 2-character Base64URL lookup pairs (`0..4096`).
pub(crate) const B64URL_PAIRS: [[u8; 2]; 4096] = {
    let mut pairs: [[u8; 2]; 4096] = [[0u8; 2]; 4096];
    let mut hi: usize = 0;
    while hi < 64 {
        let mut lo: usize = 0;
        while lo < 64 {
            pairs[(hi << 6) | lo] = [B64URL_ENCODE[hi], B64URL_ENCODE[lo]];
            lo += 1;
        }
        hi += 1;
    }
    pairs
};
pub(crate) const B64URL_DECODE: [u8; 256] = {
    let mut table: [u8; 256] = [0xff; 256];
    let mut i: usize = 0;
    while i < 64 {
        table[B64URL_ENCODE[i] as usize] = i as u8;
        i += 1;
    }
    table
};

/// NEON lookup table for ASCII bytes `45..=108` (`val` in `0..=63` for valid chars, `0x80` for invalid).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_NEON_LO: [u8; 64] = {
    let mut table: [u8; 64] = [0x80; 64];
    let mut i: usize = 0;
    while i < 64 {
        let val: u8 = B64URL_DECODE[45 + i];
        if val != 0xff {
            table[i] = val;
        }
        i += 1;
    }
    table
};

/// NEON lookup table for ASCII bytes `109..=124` (`val` in `0..=63` for valid chars, `0x80` for invalid).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_NEON_HI: [u8; 16] = {
    let mut table: [u8; 16] = [0x80; 16];
    let mut i: usize = 0;
    while i < 16 {
        let val: u8 = B64URL_DECODE[109 + i];
        if val != 0xff {
            table[i] = val;
        }
        i += 1;
    }
    table
};

/// NEON `vqtbl2q_u8` byte indices selecting byte 0 of each 3-byte group from a 32-byte digest.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_32_IDX_C0: [u8; 16] = [
    0, 3, 6, 9, 12, 15, 18, 21, 24, 27, 30, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

/// NEON `vqtbl2q_u8` byte indices selecting byte 1 of each 3-byte group from a 32-byte digest.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_32_IDX_C1: [u8; 16] = [
    1, 4, 7, 10, 13, 16, 19, 22, 25, 28, 31, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

/// NEON `vqtbl2q_u8` byte indices selecting byte 2 of each 3-byte group from a 32-byte digest.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_32_IDX_C2: [u8; 16] = [
    2, 5, 8, 11, 14, 17, 20, 23, 26, 29, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

/// NEON `vqtbl1q_u8` shuffle expanding 12 raw bytes into four 32-bit `[b1, b0, b2, b1]` lanes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_ENC12_SHUF: [u8; 16] = [1, 0, 2, 1, 4, 3, 5, 4, 7, 6, 8, 7, 10, 9, 11, 10];

/// NEON `vqtbl1q_u8` shuffle packing four 24-bit big-endian lanes into 12 contiguous decoded bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_DEC16_PACK: [u8; 16] = [
    2, 1, 0, 6, 5, 4, 10, 9, 8, 14, 13, 12, 0xFF, 0xFF, 0xFF, 0xFF,
];

/// CPUID feature information leaf used for runtime x86_64 SSSE3 detection.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "ssse3"))]
#[cfg(not(debug_assertions))]
pub(crate) const X86_CPUID_FEATURE_LEAF: u32 = 1;

/// CPUID leaf 1 ECX bit 9 indicating hardware SSSE3 support on x86_64.
#[cfg(target_arch = "x86_64")]
#[cfg(not(target_feature = "ssse3"))]
#[cfg(not(debug_assertions))]
pub(crate) const X86_CPUID_ECX_SSSE3_BIT: u32 = 1u32 << 9;
