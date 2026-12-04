use super::*;

/// Inherent implementation of [`Decode`].
impl Decode {
    /// Emits up to 3 decoded non-zero bytes from four charset symbol indices.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - Destination decoded byte buffer.
    /// - `usize` - First symbol index.
    /// - `usize` - Second symbol index.
    /// - `usize` - Third symbol index.
    /// - `usize` - Fourth symbol index.
    #[inline(always)]
    fn push_decoded_group(decoded: &mut Vec<u8>, v0: usize, v1: usize, v2: usize, v3: usize) {
        let high_bits: usize = v0 | v1;
        let low_high: usize = (v2 >> 2) | (v3 >> 6);
        if (high_bits | low_high) == 0 {
            let b2: u8 = ((v2 << 6) | v3) as u8;
            if b2 != 0 {
                decoded.push(b2);
            }
            return;
        }
        let combined: usize = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        let b0: u8 = (combined >> 16) as u8;
        let b1: u8 = (combined >> 8) as u8;
        let b2: u8 = combined as u8;
        if b0 != 0 {
            decoded.push(b0);
        }
        if b1 != 0 {
            decoded.push(b1);
        }
        if b2 != 0 {
            decoded.push(b2);
        }
    }

    /// Decodes an encoded string using specified character set.
    ///
    /// Processes 4-character groups to reconstruct original bytes by mapping each
    /// character to its position in the charset.
    ///
    /// # Arguments
    ///
    /// - `&str` - The character set used for decoding.
    /// - `&str` - The string to decode.
    ///
    /// # Returns
    ///
    /// - `Result<String, DecodeError>` - Result of decoding operation.
    pub fn execute(charset: &str, decode_str: &str) -> Result<String, DecodeError> {
        if charset.is_ascii() {
            let charset_bytes: &[u8] = charset.as_bytes();
            let bytes: &[u8] = decode_str.as_bytes();
            let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len() / 4);
            if charset_bytes.len() == CHARSET_LEN {
                return ASCII_CHARSET_CACHE.with(|cell: &RefCell<AsciiCharsetCache>| {
                    let mut cache: RefMut<'_, AsciiCharsetCache> = cell.borrow_mut();
                    if !cache.valid || cache.charset.as_slice() != charset_bytes {
                        let lut: [u8; DECODE_LUT_LEN] =
                            Charset::build_ascii_decode_lut_exact(charset_bytes)
                                .ok_or(DecodeError::CharsetError)?;
                        cache.charset.copy_from_slice(charset_bytes);
                        cache.decode_lut = lut;
                        cache.valid = true;
                    }
                    let lut: &[u8; DECODE_LUT_LEN] = &cache.decode_lut;
                    let c0_pair: u16 = u16::from_ne_bytes([charset_bytes[0], charset_bytes[0]]);
                    let mut pos: usize = 0;
                    let out_ptr: *mut u8 = decoded.as_mut_ptr();
                    let mut out_len: usize = 0;
                    let mut ascii_or: u8 = 0;
                    for &[b0, b1, b2_in, b3] in bytes.as_chunks::<4>().0 {
                        if u16::from_ne_bytes([b0, b1]) != c0_pair {
                            break;
                        }
                        let v2: u8 = lut[b2_in as usize];
                        let v3: u8 = lut[b3 as usize];
                        if ((v2 >> 2) | (v3 & !SIX_BIT_MASK)) != 0 {
                            break;
                        }
                        let b2: u8 = (v2 << 6) | v3;
                        ascii_or |= b2;
                        unsafe {
                            *out_ptr.add(out_len) = b2;
                        }
                        out_len += usize::from(b2 != 0);
                        pos += 4;
                    }
                    unsafe {
                        decoded.set_len(out_len);
                    }
                    if pos == bytes.len() && (ascii_or & 0x80) == 0 {
                        return Ok(unsafe { String::from_utf8_unchecked(decoded) });
                    }
                    let mut group: [usize; 4] = [0usize; 4];
                    let mut group_len: usize = 0;
                    for &byte in &bytes[pos..] {
                        let val: u8 = lut[byte as usize];
                        if val != INVALID_DECODE_VAL {
                            group[group_len] = val as usize;
                            group_len += 1;
                            if group_len == 4 {
                                Self::push_decoded_group(
                                    &mut decoded,
                                    group[0],
                                    group[1],
                                    group[2],
                                    group[3],
                                );
                                group_len = 0;
                            }
                        }
                    }
                    Ok(String::from_utf8(decoded).unwrap_or_default())
                });
            }
            let lut: [usize; DECODE_LUT_LEN] =
                Charset::build_ascii_decode_lut_general(charset_bytes)
                    .ok_or(DecodeError::CharsetError)?;
            let mut group: [usize; 4] = [0usize; 4];
            let mut group_len: usize = 0;
            for &byte in bytes {
                let val: usize = lut[byte as usize];
                if val != INVALID_DECODE_INDEX {
                    group[group_len] = val;
                    group_len += 1;
                    if group_len == 4 {
                        Self::push_decoded_group(
                            &mut decoded,
                            group[0],
                            group[1],
                            group[2],
                            group[3],
                        );
                        group_len = 0;
                    }
                }
            }
            return Ok(String::from_utf8(decoded).unwrap_or_default());
        }
        let charset_bytes: &[u8] = charset.as_bytes();
        UNICODE_CHARSET_CACHE.with(|cell: &RefCell<UnicodeCharsetCache>| {
            let mut cache: RefMut<'_, UnicodeCharsetCache> = cell.borrow_mut();
            if cache.raw.as_slice() != charset_bytes {
                let table: [char; CHARSET_LEN] = Charset::build_unicode_encode_table(charset)
                    .ok_or(DecodeError::CharsetError)?;
                let decode_table: [(u32, u32); UNICODE_HASH_SLOTS] =
                    Charset::build_unicode_decode_table(charset)
                        .ok_or(DecodeError::CharsetError)?;
                let mut idx: usize = 0;
                while idx < CHARSET_LEN {
                    let encoded: &str = table[idx].encode_utf8(&mut cache.utf8_bufs[idx]);
                    cache.utf8_lens[idx] = encoded.len() as u8;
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
                    cache.prefixes[p][c0_pair_len..c0_pair_len + l2]
                        .copy_from_slice(&p_bytes[..l2]);
                    cache.prefix_lens[p] = c0_pair_len + l2;
                    p += 1;
                }
                cache.max_bytes_per_in = c0_pair_len + 8;
                cache.decode_table = decode_table;
                cache.raw.clear();
                cache.raw.extend_from_slice(charset_bytes);
            }
            let table: &[(u32, u32); UNICODE_HASH_SLOTS] = &cache.decode_table;
            let mut decoded: Vec<u8> = Vec::with_capacity(decode_str.len() / 4);
            let mut group: [usize; 4] = [0usize; 4];
            let mut group_len: usize = 0;
            let mut ascii_or: u8 = 0;
            for ch in decode_str.chars() {
                let key: u32 = ch as u32;
                let mut slot: usize =
                    (key.wrapping_mul(UNICODE_HASH_MULT) >> 25) as usize & UNICODE_HASH_MASK;
                loop {
                    let entry: (u32, u32) = table[slot];
                    if entry.1 == UNICODE_EMPTY_SLOT {
                        break;
                    }
                    if entry.0 == key {
                        group[group_len] = entry.1 as usize;
                        group_len += 1;
                        if group_len == 4 {
                            let v0: usize = group[0];
                            let v1: usize = group[1];
                            let v2: usize = group[2];
                            let v3: usize = group[3];
                            let hi_a: usize = v0 | v1;
                            let hi_b: usize = (v2 >> 2) | (v3 >> 6);
                            if (hi_a | hi_b) == 0 {
                                let b2: u8 = ((v2 << 6) | v3) as u8;
                                if b2 != 0 {
                                    ascii_or |= b2;
                                    decoded.push(b2);
                                }
                            } else {
                                ascii_or = 0x80;
                                Self::push_decoded_group(&mut decoded, v0, v1, v2, v3);
                            }
                            group_len = 0;
                        }
                        break;
                    }
                    slot = (slot + 1) & UNICODE_HASH_MASK;
                }
            }
            if (ascii_or & 0x80) == 0 {
                return Ok(unsafe { String::from_utf8_unchecked(decoded) });
            }
            Ok(String::from_utf8(decoded).unwrap_or_default())
        })
    }
}
