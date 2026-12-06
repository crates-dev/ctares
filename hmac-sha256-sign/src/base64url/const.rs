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

/// NEON lookup table for ASCII bytes `45..=108` (`val | 0x80` for valid chars, `0x00` for invalid).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_NEON_LO: [u8; 64] = {
    let mut table: [u8; 64] = [0x00; 64];
    let mut i: usize = 0;
    while i < 64 {
        let val: u8 = B64URL_DECODE[45 + i];
        if val != 0xff {
            table[i] = val | 0x80;
        }
        i += 1;
    }
    table
};

/// NEON lookup table for ASCII bytes `109..=124` (`val | 0x80` for valid chars, `0x00` for invalid).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const B64URL_NEON_HI: [u8; 16] = {
    let mut table: [u8; 16] = [0x00; 16];
    let mut i: usize = 0;
    while i < 16 {
        let val: u8 = B64URL_DECODE[109 + i];
        if val != 0xff {
            table[i] = val | 0x80;
        }
        i += 1;
    }
    table
};
