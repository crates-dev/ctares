/// Exact ASCII byte length of a hyphenated canonical UUID string.
pub const UUID_STR_LEN: usize = 36;

/// Lowercase hexadecimal ASCII digit lookup alphabet for SIMD vector table encoding.
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(
        target_arch = "x86_64",
        any(target_feature = "ssse3", not(debug_assertions))
    )
))]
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

/// Single-register SIMD shuffle mask emitting bytes `0..16` of a hyphenated UUID from `hex0` (`0xff` zeros hyphen lanes).
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(
        target_arch = "x86_64",
        any(target_feature = "ssse3", not(debug_assertions))
    )
))]
pub(crate) const UUID_ENC_SHUF0: [u8; 16] =
    [0, 1, 2, 3, 4, 5, 6, 7, 0xff, 8, 9, 10, 11, 0xff, 12, 13];

/// Hyphen OR mask setting bytes 8 and 13 of a hyphenated UUID to `b'-'`.
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(
        target_arch = "x86_64",
        any(target_feature = "ssse3", not(debug_assertions))
    )
))]
pub(crate) const UUID_ENC_HYPHEN0: [u8; 16] = [
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    UUID_HYPHEN_BYTE,
    0,
    0,
    0,
    0,
    UUID_HYPHEN_BYTE,
    0,
    0,
];

/// Four-register NEON `vqtbl4q_u8` lookup table mapping `ascii - b'0'` (`0..=63`) directly to `0x80 | nibble` (`0` invalid) for case-insensitive hex.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const HEX_NEON_LUT64: [u8; 64] = {
    let mut table: [u8; 64] = [0u8; 64];
    let mut i: usize = 0;
    while i < 10 {
        table[i] = (i as u8) | 0x80;
        i += 1;
    }
    let mut j: usize = 0;
    while j < 6 {
        table[(b'A' - b'0') as usize + j] = (10 + j as u8) | 0x80;
        table[(b'a' - b'0') as usize + j] = (10 + j as u8) | 0x80;
        j += 1;
    }
    table
};

/// Two-register NEON `vqtbl2q_u8` shuffle mask emitting bytes `16..32` of a hyphenated UUID (`0xff` zeros hyphen lanes).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_ENC_SHUF1: [u8; 16] = [
    14, 15, 0xff, 16, 17, 18, 19, 0xff, 20, 21, 22, 23, 24, 25, 26, 27,
];

/// Zero-bswap LE NEON `vqtbl1q_u8` mask emitting bytes `0..16` directly from `zipped.1`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_ENC_SHUF0_LE: [u8; 16] =
    [14, 15, 12, 13, 10, 11, 8, 9, 0xff, 6, 7, 4, 5, 0xff, 2, 3];

/// Zero-bswap LE NEON `vqtbl2q_u8` mask emitting bytes `16..32` directly from `(zipped.0, zipped.1)`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_ENC_SHUF1_LE: [u8; 16] =
    [16, 17, 0xff, 14, 15, 12, 13, 0xff, 10, 11, 8, 9, 6, 7, 4, 5];

/// Zero-bswap LE NEON `vqtbl1q_u8` mask emitting overlapping tail bytes `20..36` directly from `zipped.0`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_ENC_SHUF2_LE: [u8; 16] =
    [15, 12, 13, 0xff, 10, 11, 8, 9, 6, 7, 4, 5, 2, 3, 0, 1];

/// Hyphen OR mask setting byte 23 (lane 3 of the overlapping tail vector `20..36`) to `b'-'`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const UUID_ENC_HYPHEN2: [u8; 16] = [
    0,
    0,
    0,
    UUID_HYPHEN_BYTE,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
];

/// Hyphen OR mask setting bytes 18 and 23 (lanes 2 and 7 of the second 16-byte vector) to `b'-'`.
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(
        target_arch = "x86_64",
        any(target_feature = "ssse3", not(debug_assertions))
    )
))]
pub(crate) const UUID_ENC_HYPHEN1: [u8; 16] = [
    0,
    0,
    UUID_HYPHEN_BYTE,
    0,
    0,
    0,
    0,
    UUID_HYPHEN_BYTE,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
];

/// SSSE3/AVX2 `pshufb` mask extracting `hex0[14..16]` into lanes `0..2` of bytes `16..32`.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_ENC_SHUF1_A_X86: [u8; 16] = [
    14, 15, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

/// SSSE3/AVX2 `pshufb` mask placing `hex1[0..12]` into lanes `3..7` and `8..16` of bytes `16..32`.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_ENC_SHUF1_B_X86: [u8; 16] =
    [0xff, 0xff, 0xff, 0, 1, 2, 3, 0xff, 4, 5, 6, 7, 8, 9, 10, 11];

/// SSSE3/AVX2 `pshufb` mask extracting high-nibble hex bytes from chunk 0 (`b[0..16]`) of a 36-byte UUID.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_HI_SHUF0_X86: [u8; 16] = [
    0, 2, 4, 6, 9, 11, 14, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

/// SSSE3/AVX2 `pshufb` mask extracting high-nibble hex bytes from chunk 1 (`b[16..32]`) of a 36-byte UUID.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_HI_SHUF1_X86: [u8; 16] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 3, 5, 8, 10, 12, 14, 0xff, 0xff,
];

/// SSSE3/AVX2 `pshufb` mask extracting high-nibble hex bytes from chunk 2 (`b[20..36]`) of a 36-byte UUID.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_HI_SHUF2_X86: [u8; 16] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 12, 14,
];

/// SSSE3/AVX2 `pshufb` mask extracting low-nibble hex bytes from chunk 0 (`b[0..16]`) of a 36-byte UUID.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_LO_SHUF0_X86: [u8; 16] = [
    1, 3, 5, 7, 10, 12, 15, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

/// SSSE3/AVX2 `pshufb` mask extracting low-nibble hex bytes from chunk 1 (`b[16..32]`) of a 36-byte UUID.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_LO_SHUF1_X86: [u8; 16] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 1, 4, 6, 9, 11, 13, 15, 0xff, 0xff,
];

/// SSSE3/AVX2 `pshufb` mask extracting low-nibble hex bytes from chunk 2 (`b[20..36]`) of a 36-byte UUID.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_LO_SHUF2_X86: [u8; 16] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 13, 15,
];

/// SSSE3 `pshufb` mask de-interleaving even (high-nibble) bytes of a 16-byte compact hex half.
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const UUID_COMPACT_EVEN_X86: [u8; 16] = [
    0, 2, 4, 6, 8, 10, 12, 14, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

/// SSSE3 `pshufb` mask de-interleaving odd (low-nibble) bytes of a 16-byte compact hex half.
#[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
pub(crate) const UUID_COMPACT_ODD_X86: [u8; 16] = [
    1, 3, 5, 7, 9, 11, 13, 15, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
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
#[cfg(not(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(target_arch = "x86_64", target_feature = "ssse3")
)))]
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

/// ASCII `'0'` byte as `i8` for SSSE3/AVX2 hex decoding.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_ASCII_ZERO_I8: i8 = b'0' as i8;

/// ASCII `'0' - 1` bound as `i8` for SSSE3/AVX2 decimal digit range checks.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_ASCII_ZERO_M1_I8: i8 = (b'0' - 1) as i8;

/// ASCII `'9' + 1` bound as `i8` for SSSE3/AVX2 decimal digit range checks.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_ASCII_NINE_P1_I8: i8 = (b'9' + 1) as i8;

/// ASCII `'a' - 1` bound as `i8` for SSSE3/AVX2 lowercase hex range checks.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_ASCII_A_M1_I8: i8 = (b'a' - 1) as i8;

/// ASCII `'f' + 1` bound as `i8` for SSSE3/AVX2 lowercase hex range checks.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_ASCII_F_P1_I8: i8 = (b'f' + 1) as i8;

/// Subtractive bias mapping lowercase ASCII `'a'..='f'` to `10..=15` in SSSE3/AVX2 hex decoding.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "ssse3", not(debug_assertions))
))]
pub(crate) const UUID_ASCII_HEX_BIAS_I8: i8 = (b'a' - 10) as i8;
