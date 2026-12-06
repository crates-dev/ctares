use super::*;

/// Provides encoding functionality.
impl Encode {
    /// Encodes input string using specified character set.
    ///
    /// Processes 3-byte chunks to produce 4-character encoded segments.
    ///
    /// # Arguments
    ///
    /// - `&str` - The character set used for encoding.
    /// - `&str` - String to encode.
    ///
    /// # Returns
    ///
    /// - `Result<String, EncodeError>` - Encoded string or error.
    pub fn execute(charset: &str, encode_str: &str) -> Result<String, EncodeError> {
        let table: &[u8] = charset.as_bytes();
        let input: &[u8] = encode_str.as_bytes();
        if table.len() == CHARSET_LEN {
            let cached_res: Option<Result<String, EncodeError>> = ASCII_CHARSET_CACHE.with(
                |cell: &UnsafeCell<AsciiCharsetCache>| -> Option<Result<String, EncodeError>> {
                    let cache: &mut AsciiCharsetCache = unsafe { &mut *cell.get() };
                    if !(cache.valid && cache.charset.as_slice() == table) {
                        if !charset.is_ascii() {
                            return None;
                        }
                        let Some(lut) = Charset::build_ascii_decode_lut_exact(table) else {
                            return Some(Err(EncodeError::CharsetError));
                        };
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
                        cache.valid = true;
                    }
                    let out_len: usize = input.len() * 4;
                    let mut out: Vec<u8> = Vec::with_capacity(out_len);
                    let enc_lut_ptr: *const u32 = cache.encode_lut.as_ptr();
                    let out_u32: *mut u32 = out.as_mut_ptr().cast::<u32>();
                    let mut idx: usize = 0;
                    let len: usize = input.len();
                    let in_ptr: *const u8 = input.as_ptr();
                    while idx + 4 <= len {
                        unsafe {
                            let x0: usize = *in_ptr.add(idx) as usize;
                            let x1: usize = *in_ptr.add(idx + 1) as usize;
                            let x2: usize = *in_ptr.add(idx + 2) as usize;
                            let x3: usize = *in_ptr.add(idx + 3) as usize;
                            out_u32.add(idx).write_unaligned(*enc_lut_ptr.add(x0));
                            out_u32.add(idx + 1).write_unaligned(*enc_lut_ptr.add(x1));
                            out_u32.add(idx + 2).write_unaligned(*enc_lut_ptr.add(x2));
                            out_u32.add(idx + 3).write_unaligned(*enc_lut_ptr.add(x3));
                        }
                        idx += 4;
                    }
                    while idx < len {
                        unsafe {
                            let x: usize = *in_ptr.add(idx) as usize;
                            out_u32.add(idx).write_unaligned(*enc_lut_ptr.add(x));
                        }
                        idx += 1;
                    }
                    unsafe {
                        out.set_len(out_len);
                        Some(Ok(String::from_utf8_unchecked(out)))
                    }
                },
            );
            if let Some(res) = cached_res {
                return res;
            }
        } else if charset.is_ascii() {
            if !Charset::validate_ascii_charset(table) {
                return Err(EncodeError::CharsetError);
            }
            let out_len: usize = input.len() * 4;
            let mut out: Vec<u8> = Vec::with_capacity(out_len);
            let table_ptr: *const u8 = table.as_ptr();
            let c0: u8 = unsafe { *table_ptr };
            let out_chunks: *mut [u8; 4] = out.as_mut_ptr().cast::<[u8; 4]>();
            for (idx, &byte) in input.iter().enumerate() {
                let b2: u8 = unsafe { *table_ptr.add((byte >> 6) as usize) };
                let b3: u8 = unsafe { *table_ptr.add((byte & SIX_BIT_MASK) as usize) };
                unsafe {
                    *out_chunks.add(idx) = [c0, c0, b2, b3];
                }
            }
            unsafe {
                out.set_len(out_len);
                return Ok(String::from_utf8_unchecked(out));
            }
        }
        UNICODE_CHARSET_CACHE.with(
            |cell: &UnsafeCell<UnicodeCharsetCache>| -> Result<String, EncodeError> {
                let cache: &mut UnicodeCharsetCache = unsafe { &mut *cell.get() };
                if cache.raw.as_slice() != table {
                    let UnicodeTables {
                        encode: uni_table,
                        decode: decode_table,
                    } = Charset::build_unicode_tables(charset).ok_or(EncodeError::CharsetError)?;
                    let mut idx: usize = 0;
                    while idx < CHARSET_LEN {
                        let encoded: &str = uni_table[idx].encode_utf8(&mut cache.utf8_bufs[idx]);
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
                    cache.raw.extend_from_slice(table);
                }
                let mut out: Vec<u8> =
                    Vec::with_capacity(input.len() * cache.max_bytes_per_in + 16);
                let dst: *mut u8 = out.as_mut_ptr();
                let mut out_len: usize = 0;
                for &byte in input {
                    let i2: usize = (byte >> 6) as usize;
                    let i3: usize = (byte & SIX_BIT_MASK) as usize;
                    let pl: usize = cache.prefix_lens[i2];
                    let l3: usize = cache.utf8_lens[i3] as usize;
                    unsafe {
                        copy_nonoverlapping(cache.prefixes[i2].as_ptr(), dst.add(out_len), 16);
                        out_len += pl;
                        copy_nonoverlapping(cache.utf8_bufs[i3].as_ptr(), dst.add(out_len), 4);
                        out_len += l3;
                    }
                }
                unsafe {
                    out.set_len(out_len);
                    Ok(String::from_utf8_unchecked(out))
                }
            },
        )
    }
}
