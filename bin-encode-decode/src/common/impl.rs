use super::*;

/// Provides display formatting for EncodeError.
///
/// Implements human-readable error messages for encoding failures.
impl fmt::Display for EncodeError {
    /// Formats the EncodeError for display purposes.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - The formatter to use.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Result of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncodeError::CharsetError => write!(
                f,
                "EncodeError: Charset is invalid. Please ensure the charset contains exactly {CHARSET_LEN} unique characters."
            ),
        }
    }
}

/// Provides display formatting for DecodeError.
///
/// Implements human-readable error messages for decoding failures.
impl fmt::Display for DecodeError {
    /// Formats the DecodeError for display purposes.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - The formatter to use.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Result of the formatting operation.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::CharsetError => write!(
                f,
                "DecodeError: Charset is invalid. Please ensure the charset contains exactly {CHARSET_LEN} unique characters."
            ),
        }
    }
}

/// Provides default implementation for Charset.
///
/// Creates a new Charset instance with empty string as default charset.
///
/// # Returns
///
/// - `Charset<'a>` - New instance with empty charset.
impl<'a> Default for Charset<'a> {
    /// Creates an empty charset instance.
    #[inline(always)]
    fn default() -> Self {
        Charset(EMPTY_STR)
    }
}

impl<'a> Charset<'a> {
    /// Creates a new Charset instance with default charset.
    ///
    /// # Returns
    ///
    /// - `Charset<'a>` - New instance with empty charset.
    #[inline(always)]
    pub fn new() -> Self {
        Charset::default()
    }

    /// Validates that an ASCII charset byte slice contains exactly 64 unique bytes.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate ASCII character set bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if the charset contains exactly 64 unique bytes.
    #[inline(always)]
    pub(crate) fn validate_ascii_charset(bytes: &[u8]) -> bool {
        let mut seen: [u64; 2] = [0u64; 2];
        for &byte in bytes {
            let word: usize = (byte >> 6) as usize;
            seen[word] |= 1u64 << (byte & SIX_BIT_MASK);
        }
        (seen[0].count_ones() + seen[1].count_ones()) as usize == CHARSET_LEN
    }

    /// Populates all encode, scalar decode, and SIMD affine decode tables inside `cache`.
    ///
    /// # Arguments
    ///
    /// - `&mut AsciiCharsetCache` - Target thread-local cache slot to populate.
    /// - `&[u8]` - Validated 64-byte ASCII charset.
    /// - `[u8; DECODE_LUT_LEN]` - Precomputed 256-entry scalar decode lookup table.
    pub(crate) fn populate_ascii_cache(
        cache: &mut AsciiCharsetCache,
        table: &[u8],
        lut: [u8; DECODE_LUT_LEN],
    ) {
        let c0: u8 = table[0];
        let mut b: usize = 0;
        while b < DECODE_LUT_LEN {
            let b2: u8 = table[b >> 6];
            let b3: u8 = table[b & (SIX_BIT_MASK as usize)];
            cache.encode_lut[b] = u32::from_ne_bytes([c0, c0, b2, b3]);
            b += 1;
        }
        cache.charset.copy_from_slice(table);
        cache.decode_lut = lut;
        cache.simd_decode_lut = [0u8; 144];
        cache.valid_lo = [0u8; 16];
        let mut min_ch: u8 = u8::MAX;
        let mut max_ch: u8 = 0;
        let mut all_contiguous: bool = true;
        let mut s_idx: usize = 0;
        while s_idx < CHARSET_LEN {
            let ch: u8 = table[s_idx];
            if ch != c0.wrapping_add(s_idx as u8) {
                all_contiguous = false;
            }
            if ch < min_ch {
                min_ch = ch;
            }
            if ch > max_ch {
                max_ch = ch;
            }
            cache.simd_decode_lut[ch as usize] = (s_idx as u8) | 0x80;
            cache.valid_lo[(ch & 0x0F) as usize] |= 1u8 << (ch >> 4);
            s_idx += 1;
        }
        let c2_contiguous: bool = table[1] == c0.wrapping_add(1)
            && table[2] == c0.wrapping_add(2)
            && table[3] == c0.wrapping_add(3);
        cache.min_ch = min_ch;
        cache.compact_80_ok = c2_contiguous && (max_ch - min_ch) < 80;
        cache.delta_hi = [0u8; 16];
        cache.exc0_ch = INVALID_DECODE_VAL;
        cache.exc0_idx = 0;
        cache.exc1_ch = INVALID_DECODE_VAL;
        cache.exc1_idx = 0;
        let mut exc_count: usize = 0;
        if c2_contiguous {
            let mut hi: usize = 0;
            while hi < 8 {
                let mut bucket_ch: [u8; 16] = [0u8; 16];
                let mut bucket_idx: [u8; 16] = [0u8; 16];
                let mut bucket_delta: [u8; 16] = [0u8; 16];
                let mut count: usize = 0;
                let mut idx: usize = 0;
                while idx < CHARSET_LEN {
                    let ch: u8 = table[idx];
                    if (ch >> 4) as usize == hi {
                        bucket_ch[count] = ch;
                        bucket_idx[count] = idx as u8;
                        bucket_delta[count] = (idx as u8).wrapping_sub(ch);
                        count += 1;
                    }
                    idx += 1;
                }
                if count > 0 {
                    let mut best_delta: u8 = bucket_delta[0];
                    let mut best_freq: usize = 0;
                    let mut i: usize = 0;
                    while i < count {
                        let cand: u8 = bucket_delta[i];
                        let mut freq: usize = 0;
                        let mut j: usize = 0;
                        while j < count {
                            if bucket_delta[j] == cand {
                                freq += 1;
                            }
                            j += 1;
                        }
                        if freq > best_freq {
                            best_freq = freq;
                            best_delta = cand;
                        }
                        i += 1;
                    }
                    cache.delta_hi[hi] = best_delta;
                    let mut k: usize = 0;
                    while k < count {
                        if bucket_delta[k] != best_delta {
                            if exc_count == 0 {
                                cache.exc0_ch = bucket_ch[k];
                                cache.exc0_idx = bucket_idx[k];
                            } else if exc_count == 1 {
                                cache.exc1_ch = bucket_ch[k];
                                cache.exc1_idx = bucket_idx[k];
                            }
                            exc_count += 1;
                        }
                        k += 1;
                    }
                }
                hi += 1;
            }
        }
        cache.c2_contiguous = c2_contiguous;
        cache.all_contiguous = all_contiguous;
        cache.fast_decode_ok = c2_contiguous && exc_count <= 2;
        cache.valid = true;
    }

    /// Validates an exact-length 64-byte ASCII charset and builds a compact 256-entry decode LUT.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate 64-byte ASCII character set.
    ///
    /// # Returns
    ///
    /// - `Option<[u8; DECODE_LUT_LEN]>` - Byte-to-index table if all 64 bytes are unique.
    #[inline(always)]
    pub(crate) fn build_ascii_decode_lut_exact(bytes: &[u8]) -> Option<[u8; DECODE_LUT_LEN]> {
        let mut lut: [u8; DECODE_LUT_LEN] = [INVALID_DECODE_VAL; DECODE_LUT_LEN];
        for (idx, &byte) in bytes.iter().enumerate() {
            let slot: &mut u8 = &mut lut[byte as usize];
            if *slot != INVALID_DECODE_VAL {
                return None;
            }
            *slot = idx as u8;
        }
        Some(lut)
    }

    /// Validates an ASCII charset of length `<= 255` and builds a compact `u8` decode LUT.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate ASCII character set bytes (`len <= 255`).
    ///
    /// # Returns
    ///
    /// - `Option<[u8; DECODE_LUT_LEN]>` - Byte-to-first-index table if exactly 64 unique bytes exist.
    pub(crate) fn build_ascii_decode_lut_u8_general(bytes: &[u8]) -> Option<[u8; DECODE_LUT_LEN]> {
        if bytes.len() < CHARSET_LEN {
            return None;
        }
        let mut lut: [u8; DECODE_LUT_LEN] = [INVALID_DECODE_VAL; DECODE_LUT_LEN];
        let mut unique_count: usize = 0;
        for (idx, &byte) in bytes.iter().enumerate() {
            let slot: &mut u8 = unsafe { lut.get_unchecked_mut(byte as usize) };
            if *slot == INVALID_DECODE_VAL {
                *slot = idx as u8;
                unique_count += 1;
            }
        }
        if unique_count == CHARSET_LEN {
            Some(lut)
        } else {
            None
        }
    }

    /// Validates an arbitrary-length ASCII charset and builds a collision-free `usize` decode LUT.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate ASCII character set bytes.
    ///
    /// # Returns
    ///
    /// - `Option<[usize; DECODE_LUT_LEN]>` - Byte-to-first-index table if exactly 64 unique bytes exist.
    pub(crate) fn build_ascii_decode_lut_general(bytes: &[u8]) -> Option<[usize; DECODE_LUT_LEN]> {
        let mut lut: [usize; DECODE_LUT_LEN] = [INVALID_DECODE_INDEX; DECODE_LUT_LEN];
        let mut unique_count: usize = 0;
        for (idx, &byte) in bytes.iter().enumerate() {
            let slot: &mut usize = &mut lut[byte as usize];
            if *slot == INVALID_DECODE_INDEX {
                *slot = idx;
                unique_count += 1;
            }
        }
        if unique_count == CHARSET_LEN {
            Some(lut)
        } else {
            None
        }
    }

    /// Validates a non-ASCII charset in a single pass and builds both encode and decode tables.
    ///
    /// # Arguments
    ///
    /// - `&str` - Candidate Unicode character set.
    ///
    /// # Returns
    ///
    /// - `Option<UnicodeTables>` - Encode and decode tables when the charset has exactly 64 unique characters.
    pub(crate) fn build_unicode_tables(charset: &str) -> Option<UnicodeTables> {
        let mut decode: [(u32, u32); UNICODE_HASH_SLOTS] =
            [(0u32, UNICODE_EMPTY_SLOT); UNICODE_HASH_SLOTS];
        let mut encode: [char; CHARSET_LEN] = [NULL_CHAR; CHARSET_LEN];
        let mut unique_count: usize = 0;
        for (pos, ch) in charset.chars().enumerate() {
            if pos < CHARSET_LEN {
                encode[pos] = ch;
            }
            let key: u32 = ch as u32;
            let mut slot: usize =
                (key.wrapping_mul(UNICODE_HASH_MULT) >> 25) as usize & UNICODE_HASH_MASK;
            loop {
                let entry: &mut (u32, u32) = &mut decode[slot];
                if entry.1 == UNICODE_EMPTY_SLOT {
                    if unique_count == CHARSET_LEN {
                        return None;
                    }
                    *entry = (key, pos as u32);
                    unique_count += 1;
                    break;
                }
                if entry.0 == key {
                    break;
                }
                slot = (slot + 1) & UNICODE_HASH_MASK;
            }
        }
        if unique_count == CHARSET_LEN {
            Some(UnicodeTables { encode, decode })
        } else {
            None
        }
    }

    /// Populates `cache` from a validated non-ASCII charset, computing uniform UTF-8 width metadata.
    ///
    /// # Arguments
    ///
    /// - `&mut UnicodeCharsetCache` - Thread-local Unicode cache slot to populate.
    /// - `&str` - Candidate Unicode character set string.
    /// - `&[u8]` - Raw UTF-8 byte view of `charset`.
    ///
    /// # Returns
    ///
    /// - `Option<()>` - `Some(())` when `charset` contains 64 unique Unicode characters, `None` otherwise.
    pub(crate) fn populate_unicode_cache(
        cache: &mut UnicodeCharsetCache,
        charset: &str,
        raw_bytes: &[u8],
    ) -> Option<()> {
        let UnicodeTables {
            encode: uni_table,
            decode: decode_table,
        } = Self::build_unicode_tables(charset)?;
        let mut first_len: u8 = 0;
        let mut uniform: bool = true;
        let mut idx: usize = 0;
        while idx < CHARSET_LEN {
            let encoded: &str = uni_table[idx].encode_utf8(&mut cache.utf8_bufs[idx]);
            let elen: u8 = encoded.len() as u8;
            cache.utf8_lens[idx] = elen;
            if idx == 0 {
                first_len = elen;
            } else if elen != first_len {
                uniform = false;
            }
            idx += 1;
        }
        let c0_len: usize = cache.utf8_lens[0] as usize;
        let c0_pair_len: usize = c0_len * 2;
        let mut p: usize = 0;
        while p < 4 {
            let l2: usize = cache.utf8_lens[p] as usize;
            let c0_bytes: [u8; 4] = cache.utf8_bufs[0];
            let p_bytes: [u8; 4] = cache.utf8_bufs[p];
            cache.prefixes[p][..c0_len].copy_from_slice(&c0_bytes[..c0_len]);
            cache.prefixes[p][c0_len..c0_pair_len].copy_from_slice(&c0_bytes[..c0_len]);
            cache.prefixes[p][c0_pair_len..c0_pair_len + l2].copy_from_slice(&p_bytes[..l2]);
            cache.prefix_lens[p] = c0_pair_len + l2;
            p += 1;
        }
        cache.max_bytes_per_in = c0_pair_len + 8;
        let ulen: u8 = if uniform { first_len } else { 0 };
        cache.uniform_char_len = ulen;
        cache.uniform_single_prefix = false;
        cache.uniform_dual_prefix = false;
        if ulen != 0 {
            let w: usize = ulen as usize;
            let pl: usize = w * 3;
            let mut b: usize = 0;
            while b < DECODE_LUT_LEN {
                let p_idx: usize = b >> 6;
                let s_idx: usize = b & (SIX_BIT_MASK as usize);
                cache.uniform_enc_lut[b][..pl].copy_from_slice(&cache.prefixes[p_idx][..pl]);
                cache.uniform_enc_lut[b][pl..pl + w].copy_from_slice(&cache.utf8_bufs[s_idx][..w]);
                b += 1;
            }
            let pre_len: usize = w - 1;
            let p_ref: [u8; 4] = cache.utf8_bufs[0];
            let mut single_pre: bool = true;
            let mut s: usize = 1;
            while s < CHARSET_LEN {
                if cache.utf8_bufs[s][..pre_len] != p_ref[..pre_len] {
                    single_pre = false;
                    break;
                }
                s += 1;
            }
            cache.uniform_single_prefix = single_pre;
            if single_pre {
                cache.single_prefix_tail_lut = [INVALID_DECODE_VAL; CHARSET_LEN];
                let mut sym: usize = 0;
                while sym < CHARSET_LEN {
                    let tail_byte: u8 = cache.utf8_bufs[sym][pre_len];
                    cache.single_prefix_enc_tail[sym] = tail_byte;
                    let tail_b: usize = (tail_byte & SIX_BIT_MASK) as usize;
                    cache.single_prefix_tail_lut[tail_b] = sym as u8;
                    sym += 1;
                }
            } else {
                let mut found_b: bool = false;
                let mut p_b: [u8; 4] = [0u8; 4];
                let mut dual_pre: bool = true;
                let mut ds: usize = 1;
                while ds < CHARSET_LEN {
                    let cur: [u8; 4] = cache.utf8_bufs[ds];
                    if cur[..pre_len] != p_ref[..pre_len] {
                        if !found_b {
                            p_b = cur;
                            found_b = true;
                        } else if cur[..pre_len] != p_b[..pre_len] {
                            dual_pre = false;
                            break;
                        }
                    }
                    ds += 1;
                }
                if dual_pre {
                    cache.uniform_dual_prefix = true;
                    cache.dual_prefix_b = p_b;
                    cache.dual_prefix_tail_lut_a = [INVALID_DECODE_VAL; CHARSET_LEN];
                    cache.dual_prefix_tail_lut_b = [INVALID_DECODE_VAL; CHARSET_LEN];
                    let mut sym: usize = 0;
                    while sym < CHARSET_LEN {
                        let ub: [u8; 4] = cache.utf8_bufs[sym];
                        let tail_byte: u8 = ub[pre_len];
                        cache.single_prefix_enc_tail[sym] = tail_byte;
                        let tail_b: usize = (tail_byte & SIX_BIT_MASK) as usize;
                        if ub[..pre_len] == p_ref[..pre_len] {
                            cache.dual_prefix_tail_lut_a[tail_b] = sym as u8;
                            cache.dual_prefix_enc_is_b[sym] = 0;
                        } else {
                            cache.dual_prefix_tail_lut_b[tail_b] = sym as u8;
                            cache.dual_prefix_enc_is_b[sym] = 0xFF;
                        }
                        sym += 1;
                    }
                }
                cache.raw_decode_table = [(0u32, UNICODE_EMPTY_SLOT); UNICODE_HASH_SLOTS];
                let mut sym: usize = 0;
                while sym < CHARSET_LEN {
                    let ub: [u8; 4] = cache.utf8_bufs[sym];
                    let raw_key: u32 = if w == 2 {
                        u32::from(u16::from_le_bytes([ub[0], ub[1]]))
                    } else if w == 3 {
                        u32::from_le_bytes([ub[0], ub[1], ub[2], 0])
                    } else {
                        u32::from_le_bytes(ub)
                    };
                    if sym < 4 {
                        cache.c2_raw_patterns[sym] = raw_key;
                    }
                    let mut slot: usize = (raw_key.wrapping_mul(UNICODE_HASH_MULT) >> 25) as usize
                        & UNICODE_HASH_MASK;
                    loop {
                        let entry: &mut (u32, u32) = &mut cache.raw_decode_table[slot];
                        if entry.1 == UNICODE_EMPTY_SLOT {
                            *entry = (raw_key, sym as u32);
                            break;
                        }
                        slot = (slot + 1) & UNICODE_HASH_MASK;
                    }
                    sym += 1;
                }
            }
        } else {
            cache.mixed_ascii_lut = [INVALID_DECODE_VAL; 128];
            let mut sym: usize = 0;
            while sym < CHARSET_LEN {
                if cache.utf8_lens[sym] == 1 {
                    cache.mixed_ascii_lut[cache.utf8_bufs[sym][0] as usize] = sym as u8;
                }
                sym += 1;
            }
            let mut b: usize = 0;
            while b < DECODE_LUT_LEN {
                let p_idx: usize = b >> 6;
                let s_idx: usize = b & (SIX_BIT_MASK as usize);
                let pl: usize = cache.prefix_lens[p_idx];
                let sl: usize = cache.utf8_lens[s_idx] as usize;
                cache.uniform_enc_lut[b][..pl].copy_from_slice(&cache.prefixes[p_idx][..pl]);
                cache.uniform_enc_lut[b][pl..pl + sl]
                    .copy_from_slice(&cache.utf8_bufs[s_idx][..sl]);
                cache.mixed_enc_lens[b] = (pl + sl) as u8;
                b += 1;
            }
        }
        cache.decode_table = decode_table;
        cache.raw.clear();
        cache.raw.extend_from_slice(raw_bytes);
        Some(())
    }

    /// Populates `cache` for a validated non-64 ASCII charset (`bytes.len() <= 255`).
    ///
    /// # Arguments
    ///
    /// - `&mut Non64AsciiCache` - Thread-local cache entry to populate.
    /// - `&[u8]` - Candidate non-64 ASCII charset bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when `bytes` is a valid ASCII charset, `false` otherwise.
    #[cold]
    #[inline(never)]
    pub(crate) fn populate_non64_ascii_cache(cache: &mut Non64AsciiCache, bytes: &[u8]) -> bool {
        let Some(lut) = Self::build_ascii_decode_lut_u8_general(bytes) else {
            return false;
        };
        cache.raw.clear();
        cache.raw.extend_from_slice(bytes);
        let c0: u8 = bytes[0];
        cache.c0 = c0;
        let mut all_contiguous: bool = true;
        let mut s_idx: usize = 0;
        while s_idx < CHARSET_LEN {
            if bytes[s_idx] != c0.wrapping_add(s_idx as u8) {
                all_contiguous = false;
                break;
            }
            s_idx += 1;
        }
        cache.all_contiguous = all_contiguous;
        cache.c2_contiguous = bytes[1] == c0.wrapping_add(1)
            && bytes[2] == c0.wrapping_add(2)
            && bytes[3] == c0.wrapping_add(3);
        let mut b: usize = 0;
        while b < DECODE_LUT_LEN {
            let b2: u8 = bytes[b >> 6];
            let b3: u8 = bytes[b & (SIX_BIT_MASK as usize)];
            cache.encode_lut[b] = u32::from_ne_bytes([c0, c0, b2, b3]);
            b += 1;
        }
        cache.decode_lut = lut;
        #[cfg(target_arch = "aarch64")]
        {
            let mut idx: usize = 0;
            while idx < 64 {
                let lo: u8 = lut[idx];
                cache.neon_tbl_lo[idx] = if lo < CHARSET_LEN as u8 { lo + 1 } else { 0 };
                let hi: u8 = lut[idx + 64];
                cache.neon_tbl_hi[idx] = if hi < CHARSET_LEN as u8 { hi + 1 } else { 0 };
                idx += 1;
            }
        }
        true
    }

    /// Sets the character set for encoding/decoding operations.
    ///
    /// # Arguments
    ///
    /// - `&'b str` - The character set to use.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - Self reference for method chaining.
    #[inline(always)]
    pub fn charset<'b>(&mut self, charset: &'b str) -> &mut Self
    where
        'b: 'a,
    {
        if !self.0.is_empty() {
            return self;
        }
        self.0 = charset;
        self
    }

    /// Encodes input string using current charset.
    ///
    /// # Arguments
    ///
    /// - `&str` - The string to encode.
    ///
    /// # Returns
    ///
    /// - `Result<String, EncodeError>` - Encoding result.
    #[inline(always)]
    pub fn encode(&self, encode_str: &str) -> Result<String, EncodeError> {
        Encode::execute(self.0, encode_str)
    }

    /// Encodes input string using current charset directly into a reusable output buffer.
    ///
    /// # Arguments
    ///
    /// - `&str` - The string to encode.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    ///
    /// # Returns
    ///
    /// - `Result<(), EncodeError>` - Encoding result.
    #[inline(always)]
    pub fn encode_into(&self, encode_str: &str, out: &mut String) -> Result<(), EncodeError> {
        Encode::execute_into(self.0, encode_str, out)
    }

    /// Decodes input string using current charset.
    ///
    /// # Arguments
    ///
    /// - `&str` - The string to decode.
    ///
    /// # Returns
    ///
    /// - `Result<String, DecodeError>` - Decoding result.
    #[inline(always)]
    pub fn decode(&self, decode_str: &str) -> Result<String, DecodeError> {
        Decode::execute(self.0, decode_str)
    }

    /// Decodes input string using current charset directly into a reusable output buffer.
    ///
    /// # Arguments
    ///
    /// - `&str` - The string to decode.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    ///
    /// # Returns
    ///
    /// - `Result<(), DecodeError>` - Decoding result.
    #[inline(always)]
    pub fn decode_into(&self, decode_str: &str, out: &mut String) -> Result<(), DecodeError> {
        Decode::execute_into(self.0, decode_str, out)
    }
}
