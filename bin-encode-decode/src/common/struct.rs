use super::*;

/// Handles string encoding and decoding operations.
///
/// Uses a custom character set for the encoding/decoding process.
///
/// The character set should contain unique characters and ideally have 64 characters
/// for base64-like encoding.
#[derive(Clone, Copy, Debug)]
pub struct Charset<'a>(
    /// Reference to the character set used for encoding/decoding.
    pub &'a str,
);

/// Cached exact-length 64-byte ASCII charset validation, encode LUT, and decode LUT.
pub(crate) struct AsciiCharsetCache {
    /// Whether `charset`, `encode_lut`, and `decode_lut` hold a valid cached entry.
    pub(crate) valid: bool,
    /// Last validated 64-byte ASCII charset.
    pub(crate) charset: [u8; CHARSET_LEN],
    /// Precomputed 256-entry 4-byte `u32` encode table (`[c0, c0, b2, b3]` per input byte).
    pub(crate) encode_lut: [u32; DECODE_LUT_LEN],
    /// Precomputed 256-byte ASCII decode lookup table for `charset`.
    pub(crate) decode_lut: [u8; DECODE_LUT_LEN],
    /// Precomputed 144-byte NEON ASCII decode lookup table (`idx | 0x80` for valid bytes, `0` otherwise).
    pub(crate) simd_decode_lut: [u8; 144],
    /// Minimum ASCII byte value in `charset` for compact shifted-table NEON lookups.
    pub(crate) min_ch: u8,
    /// Whether `c2_contiguous` holds and all 64 symbols fit within an 80-byte ASCII span (`vqtbl4` + `vqtbx1`).
    pub(crate) compact_80_ok: bool,
    /// Whether `charset[0..4]` consists of four consecutive ASCII byte values (`c0, c0+1, c0+2, c0+3`).
    pub(crate) c2_contiguous: bool,
    /// Whether all 64 symbols form a single contiguous ASCII range (`charset[i] == c0 + i`).
    pub(crate) all_contiguous: bool,
    /// Whether `charset[0..4]` is contiguous and `delta_hi` + `<= 2` exceptions exactly decode all 64 symbols.
    pub(crate) fast_decode_ok: bool,
    /// 16-byte low-nibble ASCII membership bitmask (`bit h` set iff `(h << 4) | lo` is in `charset`).
    pub(crate) valid_lo: [u8; 16],
    /// 16-byte per-high-nibble additive offset (`byte.wrapping_add(delta_hi[byte >> 4]) == idx`).
    pub(crate) delta_hi: [u8; 16],
    /// First affine exception byte (`0xFF` when unused) and its decoded 6-bit index.
    pub(crate) exc0_ch: u8,
    /// Decoded 6-bit index for `exc0_ch`.
    pub(crate) exc0_idx: u8,
    /// Second affine exception byte (`0xFF` when unused) and its decoded 6-bit index.
    pub(crate) exc1_ch: u8,
    /// Decoded 6-bit index for `exc1_ch`.
    pub(crate) exc1_idx: u8,
}

/// Cached Unicode charset encode prefixes and open-addressed decode table.
pub(crate) struct UnicodeCharsetCache {
    /// Cached raw UTF-8 charset bytes for fast slice equality check.
    pub(crate) raw: Vec<u8>,
    /// Precomputed 4 prefixes (`c0 + c0 + table[0..4]`) for 2-copy encoding.
    pub(crate) prefixes: [[u8; 16]; 4],
    /// Byte lengths of the 4 precomputed prefixes.
    pub(crate) prefix_lens: [usize; 4],
    /// UTF-8 byte representations of all 64 charset symbols.
    pub(crate) utf8_bufs: [[u8; 4]; CHARSET_LEN],
    /// UTF-8 byte lengths of all 64 charset symbols.
    pub(crate) utf8_lens: [u8; CHARSET_LEN],
    /// Maximum encoded byte length per input byte (`c0_pair_len + 8`).
    pub(crate) max_bytes_per_in: usize,
    /// Uniform UTF-8 byte width across all 64 charset symbols (`2`, `3`, or `4`), or `0` when mixed.
    pub(crate) uniform_char_len: u8,
    /// Whether all 64 uniform-width symbols share the same leading `uniform_char_len - 1` UTF-8 bytes.
    pub(crate) uniform_single_prefix: bool,
    /// Whether all 64 uniform-width symbols span exactly two distinct `uniform_char_len - 1`-byte UTF-8 prefixes.
    pub(crate) uniform_dual_prefix: bool,
    /// Trailing UTF-8 byte for each of the 64 uniform-width charset symbols (used by NEON single/dual-prefix encode).
    pub(crate) single_prefix_enc_tail: [u8; CHARSET_LEN],
    /// Direct 64-entry decode LUT mapping `(last_utf8_byte & 0x3F)` to symbol index (`0xFF` = invalid).
    pub(crate) single_prefix_tail_lut: [u8; CHARSET_LEN],
    /// Second distinct UTF-8 prefix bytes when `uniform_dual_prefix` is true.
    pub(crate) dual_prefix_b: [u8; 4],
    /// Per-symbol selector mask (`0x00` for prefix A, `0xFF` for prefix B) when `uniform_dual_prefix` is true.
    pub(crate) dual_prefix_enc_is_b: [u8; CHARSET_LEN],
    /// Direct 64-entry decode LUT for prefix A symbols when `uniform_dual_prefix` is true.
    pub(crate) dual_prefix_tail_lut_a: [u8; CHARSET_LEN],
    /// Direct 64-entry decode LUT for prefix B symbols when `uniform_dual_prefix` is true.
    pub(crate) dual_prefix_tail_lut_b: [u8; CHARSET_LEN],
    /// Raw packed UTF-8 byte representations of `charset[0..4]` for zero-hash `c2` decoding.
    pub(crate) c2_raw_patterns: [u32; 4],
    /// Precomputed 256-entry L1 encode LUT holding exact `[c0, c0, c2, c3]` UTF-8 bytes.
    pub(crate) uniform_enc_lut: [[u8; 16]; DECODE_LUT_LEN],
    /// Precomputed 256-entry encoded byte lengths for mixed-length (`uniform_char_len == 0`) charsets.
    pub(crate) mixed_enc_lens: [u8; DECODE_LUT_LEN],
    /// Direct 128-entry ASCII decode LUT for 1-byte symbols in mixed-length Unicode charsets.
    pub(crate) mixed_ascii_lut: [u8; 128],
    /// Open-addressed raw-UTF8-to-position decode table for multi-page uniform Unicode charsets.
    pub(crate) raw_decode_table: [(u32, u32); UNICODE_HASH_SLOTS],
    /// Open-addressed Unicode scalar-to-position decode table.
    pub(crate) decode_table: [(u32, u32); UNICODE_HASH_SLOTS],
}

/// Cached non-64 ASCII charset validation (`len <= 255`), encode LUT, decode LUT, and NEON shifted lookup tables.
pub(crate) struct Non64AsciiCache {
    /// Cached raw ASCII charset bytes for slice equality checks.
    pub(crate) raw: Vec<u8>,
    /// First charset byte (`charset[0]`) corresponding to symbol index `0`.
    pub(crate) c0: u8,
    /// Whether `charset[0..4]` consists of four consecutive ASCII byte values (`c0, c0+1, c0+2, c0+3`).
    pub(crate) c2_contiguous: bool,
    /// Whether all 64 encoding symbols form a single contiguous ASCII range (`charset[i] == c0 + i`).
    pub(crate) all_contiguous: bool,
    /// Precomputed 256-entry 4-byte `u32` encode table (`[c0, c0, b2, b3]` per input byte).
    pub(crate) encode_lut: [u32; DECODE_LUT_LEN],
    /// Precomputed 256-entry ASCII decode lookup table.
    pub(crate) decode_lut: [u8; DECODE_LUT_LEN],
    /// Precomputed 64-byte NEON table for ASCII `0..64` (`idx + 1` when `< 64`, `0` otherwise).
    #[cfg(target_arch = "aarch64")]
    pub(crate) neon_tbl_lo: [u8; 64],
    /// Precomputed 64-byte NEON table for ASCII `64..128` (`idx + 1` when `< 64`, `0` otherwise).
    #[cfg(target_arch = "aarch64")]
    pub(crate) neon_tbl_hi: [u8; 64],
}

/// Validated Unicode encode and open-addressed decode lookup tables.
pub(crate) struct UnicodeTables {
    /// First 64 charset characters used for encoding.
    pub(crate) encode: [char; CHARSET_LEN],
    /// Open-addressed Unicode scalar-to-position decode table.
    pub(crate) decode: [(u32, u32); UNICODE_HASH_SLOTS],
}
