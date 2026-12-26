/// Standard length for character sets used in encoding/decoding.
///
/// Represents the required number of unique characters (64) for base64-like encoding.
pub(crate) const CHARSET_LEN: usize = 64;

/// Size of the byte lookup table used for O(1) ASCII decoding.
pub(crate) const DECODE_LUT_LEN: usize = 256;

/// Sentinel value marking empty slots in the Unicode decode hash table.
pub(crate) const UNICODE_EMPTY_SLOT: u32 = u32::MAX;

/// Sentinel value marking bytes absent from the active exact-length ASCII decoding charset.
pub(crate) const INVALID_DECODE_VAL: u8 = 0xFF;

/// Sentinel value marking bytes absent from a variable-length ASCII decoding charset.
pub(crate) const INVALID_DECODE_INDEX: usize = usize::MAX;

/// Bitmask selecting the lower 6 bits of a byte.
pub(crate) const SIX_BIT_MASK: u8 = 0x3F;

/// Sentinel placeholder char used when initializing fixed-size Unicode tables.
pub(crate) const NULL_CHAR: char = '\0';

/// Power-of-two slot count for the stack open-addressing Unicode decode table.
pub(crate) const UNICODE_HASH_SLOTS: usize = 128;

/// Bitmask for indexing into the Unicode decode hash table.
pub(crate) const UNICODE_HASH_MASK: usize = UNICODE_HASH_SLOTS - 1;

/// Fibonacci hashing multiplier for Unicode scalar values.
pub(crate) const UNICODE_HASH_MULT: u32 = 0x9E37_79B9;

/// Empty string literal used as the default unset charset.
pub(crate) const EMPTY_STR: &str = "";

/// High-nibble bit lookup table (`1 << hi` for ASCII `0..8`, `0` for non-ASCII `8..16`).
#[cfg(any(
    target_arch = "aarch64",
    all(
        target_arch = "x86_64",
        any(target_feature = "avx2", not(debug_assertions))
    )
))]
pub(crate) const HI_BIT_LUT: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];

/// AVX-512 VBMI `vpermi2b` index vector interleaving low 32 bytes of `b2` and `b3`.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "avx512vbmi", not(debug_assertions))
))]
pub(crate) const VBMI_ENC_PAIR_LO: [u8; 64] = [
    0, 64, 1, 65, 2, 66, 3, 67, 4, 68, 5, 69, 6, 70, 7, 71, 8, 72, 9, 73, 10, 74, 11, 75, 12, 76,
    13, 77, 14, 78, 15, 79, 16, 80, 17, 81, 18, 82, 19, 83, 20, 84, 21, 85, 22, 86, 23, 87, 24, 88,
    25, 89, 26, 90, 27, 91, 28, 92, 29, 93, 30, 94, 31, 95,
];

/// AVX-512 VBMI `vpermi2b` index vector interleaving high 32 bytes of `b2` and `b3`.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "avx512vbmi", not(debug_assertions))
))]
pub(crate) const VBMI_ENC_PAIR_HI: [u8; 64] = [
    32, 96, 33, 97, 34, 98, 35, 99, 36, 100, 37, 101, 38, 102, 39, 103, 40, 104, 41, 105, 42, 106,
    43, 107, 44, 108, 45, 109, 46, 110, 47, 111, 48, 112, 49, 113, 50, 114, 51, 115, 52, 116, 53,
    117, 54, 118, 55, 119, 56, 120, 57, 121, 58, 122, 59, 123, 60, 124, 61, 125, 62, 126, 63, 127,
];

/// AVX-512 VBMI `vpermi2b` index vector expanding `[c0, c0]` + low 32 bytes of `(b2, b3)` pairs to 64 bytes.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "avx512vbmi", not(debug_assertions))
))]
pub(crate) const VBMI_ENC_QUAD_LO: [u8; 64] = [
    0, 0, 64, 65, 0, 0, 66, 67, 0, 0, 68, 69, 0, 0, 70, 71, 0, 0, 72, 73, 0, 0, 74, 75, 0, 0, 76,
    77, 0, 0, 78, 79, 0, 0, 80, 81, 0, 0, 82, 83, 0, 0, 84, 85, 0, 0, 86, 87, 0, 0, 88, 89, 0, 0,
    90, 91, 0, 0, 92, 93, 0, 0, 94, 95,
];

/// AVX-512 VBMI `vpermi2b` index vector expanding `[c0, c0]` + high 32 bytes of `(b2, b3)` pairs to 64 bytes.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "avx512vbmi", not(debug_assertions))
))]
pub(crate) const VBMI_ENC_QUAD_HI: [u8; 64] = [
    0, 0, 96, 97, 0, 0, 98, 99, 0, 0, 100, 101, 0, 0, 102, 103, 0, 0, 104, 105, 0, 0, 106, 107, 0,
    0, 108, 109, 0, 0, 110, 111, 0, 0, 112, 113, 0, 0, 114, 115, 0, 0, 116, 117, 0, 0, 118, 119, 0,
    0, 120, 121, 0, 0, 122, 123, 0, 0, 124, 125, 0, 0, 126, 127,
];

/// AVX-512 VBMI `vpermi2b` index vector extracting 32 `c2` bytes (`0..32`) and 32 `c3` bytes (`32..64`) from 128B input.
#[cfg(all(
    target_arch = "x86_64",
    any(target_feature = "avx512vbmi", not(debug_assertions))
))]
pub(crate) const VBMI_DEC_C2_C3_PAIR: [u8; 64] = [
    2, 6, 10, 14, 18, 22, 26, 30, 34, 38, 42, 46, 50, 54, 58, 62, 66, 70, 74, 78, 82, 86, 90, 94,
    98, 102, 106, 110, 114, 118, 122, 126, 3, 7, 11, 15, 19, 23, 27, 31, 35, 39, 43, 47, 51, 55,
    59, 63, 67, 71, 75, 79, 83, 87, 91, 95, 99, 103, 107, 111, 115, 119, 123, 127,
];
