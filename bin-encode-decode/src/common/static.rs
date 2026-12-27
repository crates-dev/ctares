use super::*;

thread_local! {
    /// Thread-local 1-entry cache for 64-byte ASCII charset validation and LUTs.
    pub(crate) static ASCII_CHARSET_CACHE: UnsafeCell<AsciiCharsetCache> = const {
        UnsafeCell::new(AsciiCharsetCache {
            valid: false,
            charset: [0u8; CHARSET_LEN],
            encode_lut: [0u32; DECODE_LUT_LEN],
            decode_lut: [INVALID_DECODE_VAL; DECODE_LUT_LEN],
            simd_decode_lut: [0u8; 144],
            min_ch: 0,
            compact_80_ok: false,
            c2_contiguous: false,
            all_contiguous: false,
            fast_decode_ok: false,
            valid_lo: [0u8; 16],
            delta_hi: [0u8; 16],
            exc0_ch: INVALID_DECODE_VAL,
            exc0_idx: 0,
            exc1_ch: INVALID_DECODE_VAL,
            exc1_idx: 0,
        })
    };

    /// Thread-local 1-entry cache for non-64 ASCII charset validation and decode LUTs.
    pub(crate) static NON64_ASCII_CACHE: UnsafeCell<Non64AsciiCache> = const {
        UnsafeCell::new(Non64AsciiCache {
            raw: Vec::new(),
            c0: 0,
            c2_contiguous: false,
            all_contiguous: false,
            encode_lut: [0u32; DECODE_LUT_LEN],
            decode_lut: [INVALID_DECODE_VAL; DECODE_LUT_LEN],
            #[cfg(target_arch = "aarch64")]
            neon_tbl_lo: [0u8; 64],
            #[cfg(target_arch = "aarch64")]
            neon_tbl_hi: [0u8; 64],
        })
    };

    /// Thread-local 1-entry cache for Unicode charset encode/decode tables.
    pub(crate) static UNICODE_CHARSET_CACHE: UnsafeCell<UnicodeCharsetCache> = const {
        UnsafeCell::new(UnicodeCharsetCache {
            raw: Vec::new(),
            prefixes: [[0u8; 16]; 4],
            prefix_lens: [0usize; 4],
            utf8_bufs: [[0u8; 4]; CHARSET_LEN],
            utf8_lens: [0u8; CHARSET_LEN],
            max_bytes_per_in: 0,
            uniform_char_len: 0,
            uniform_single_prefix: false,
            uniform_dual_prefix: false,
            single_prefix_enc_tail: [0u8; CHARSET_LEN],
            single_prefix_tail_lut: [INVALID_DECODE_VAL; CHARSET_LEN],
            dual_prefix_b: [0u8; 4],
            dual_prefix_enc_is_b: [0u8; CHARSET_LEN],
            dual_prefix_tail_lut_a: [INVALID_DECODE_VAL; CHARSET_LEN],
            dual_prefix_tail_lut_b: [INVALID_DECODE_VAL; CHARSET_LEN],
            c2_raw_patterns: [0u32; 4],
            uniform_enc_lut: [[0u8; 16]; DECODE_LUT_LEN],
            mixed_enc_lens: [0u8; DECODE_LUT_LEN],
            mixed_ascii_lut: [INVALID_DECODE_VAL; 128],
            raw_decode_table: [(0u32, UNICODE_EMPTY_SLOT); UNICODE_HASH_SLOTS],
            decode_table: [(0u32, UNICODE_EMPTY_SLOT); UNICODE_HASH_SLOTS],
        })
    };
}
