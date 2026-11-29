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
        if charset.is_ascii() {
            let table: &[u8] = charset.as_bytes();
            if !Charset::validate_ascii_charset(table) {
                return Err(EncodeError::CharsetError);
            }
            let input: &[u8] = encode_str.as_bytes();
            let out_len: usize = input.len() * 4;
            let mut out: Vec<u8> = Vec::with_capacity(out_len);
            let table_ptr: *const u8 = table.as_ptr();
            let c0: u8 = unsafe { *table_ptr };
            let ptr: *mut u8 = out.as_mut_ptr();
            let mut offset: usize = 0;
            for &byte in input {
                unsafe {
                    *ptr.add(offset) = c0;
                    *ptr.add(offset + 1) = c0;
                    *ptr.add(offset + 2) = *table_ptr.add((byte >> 6) as usize);
                    *ptr.add(offset + 3) = *table_ptr.add((byte & SIX_BIT_MASK) as usize);
                }
                offset += 4;
            }
            unsafe {
                out.set_len(out_len);
                return Ok(String::from_utf8_unchecked(out));
            }
        }
        let table: [char; CHARSET_LEN] =
            Charset::build_unicode_encode_table(charset).ok_or(EncodeError::CharsetError)?;
        let mut utf8_bufs: [[u8; 4]; CHARSET_LEN] = [[0u8; 4]; CHARSET_LEN];
        let mut utf8_lens: [u8; CHARSET_LEN] = [0u8; CHARSET_LEN];
        let mut idx: usize = 0;
        while idx < CHARSET_LEN {
            let encoded: &str = table[idx].encode_utf8(&mut utf8_bufs[idx]);
            utf8_lens[idx] = encoded.len() as u8;
            idx += 1;
        }
        let c0_len: usize = utf8_lens[0] as usize;
        let c0_pair_len: usize = c0_len * 2;
        let mut c0_pair: [u8; 8] = [0u8; 8];
        c0_pair[..c0_len].copy_from_slice(&utf8_bufs[0][..c0_len]);
        c0_pair[c0_len..c0_pair_len].copy_from_slice(&utf8_bufs[0][..c0_len]);
        let input: &[u8] = encode_str.as_bytes();
        let mut out: Vec<u8> = Vec::with_capacity(input.len() * (c0_pair_len + 8));
        let dst: *mut u8 = out.as_mut_ptr();
        let mut out_len: usize = 0;
        for &byte in input {
            let i2: usize = (byte >> 6) as usize;
            let i3: usize = (byte & SIX_BIT_MASK) as usize;
            let l2: usize = utf8_lens[i2] as usize;
            let l3: usize = utf8_lens[i3] as usize;
            unsafe {
                copy_nonoverlapping(c0_pair.as_ptr(), dst.add(out_len), c0_pair_len);
                out_len += c0_pair_len;
                copy_nonoverlapping(utf8_bufs[i2].as_ptr(), dst.add(out_len), l2);
                out_len += l2;
                copy_nonoverlapping(utf8_bufs[i3].as_ptr(), dst.add(out_len), l3);
                out_len += l3;
            }
        }
        unsafe {
            out.set_len(out_len);
            Ok(String::from_utf8_unchecked(out))
        }
    }
}
