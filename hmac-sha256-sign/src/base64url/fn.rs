use super::*;

/// Encodes `input` into unpadded RFC 4648 Base64URL text.
///
/// # Arguments
///
/// - `&[u8]` - Raw bytes to encode.
///
/// # Returns
///
/// - `String` - Unpadded Base64URL string.
pub fn base64url_encode(input: &[u8]) -> String {
    let cap: usize = input.len().div_ceil(3) * 4;
    let mut out: Vec<u8> = Vec::with_capacity(cap);
    let mut i: usize = 0;
    while i + 3 <= input.len() {
        let n: u32 =
            (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8) | u32::from(input[i + 2]);
        out.push(B64URL_ENCODE[((n >> 18) & 0x3f) as usize]);
        out.push(B64URL_ENCODE[((n >> 12) & 0x3f) as usize]);
        out.push(B64URL_ENCODE[((n >> 6) & 0x3f) as usize]);
        out.push(B64URL_ENCODE[(n & 0x3f) as usize]);
        i += 3;
    }
    let rem: usize = input.len() - i;
    if rem == 1 {
        let n: u32 = u32::from(input[i]) << 16;
        out.push(B64URL_ENCODE[((n >> 18) & 0x3f) as usize]);
        out.push(B64URL_ENCODE[((n >> 12) & 0x3f) as usize]);
    } else if rem == 2 {
        let n: u32 = (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8);
        out.push(B64URL_ENCODE[((n >> 18) & 0x3f) as usize]);
        out.push(B64URL_ENCODE[((n >> 12) & 0x3f) as usize]);
        out.push(B64URL_ENCODE[((n >> 6) & 0x3f) as usize]);
    }
    String::from_utf8(out).unwrap_or_default()
}

/// Decodes an unpadded (or `=`-padded) RFC 4648 Base64URL string.
///
/// # Arguments
///
/// - `&str` - Base64URL string.
///
/// # Returns
///
/// - `Option<Vec<u8>>` - Decoded bytes or `None` on malformed length or character.
pub fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    let trimmed: &str = input.trim_end_matches('=');
    let bytes: &[u8] = trimmed.as_bytes();
    let rem: usize = bytes.len() % 4;
    if rem == 1 {
        return None;
    }
    let mut out: Vec<u8> = Vec::with_capacity((bytes.len() / 4) * 3 + 2);
    let mut i: usize = 0;
    while i + 4 <= bytes.len() {
        let a: u8 = B64URL_DECODE[bytes[i] as usize];
        let b: u8 = B64URL_DECODE[bytes[i + 1] as usize];
        let c: u8 = B64URL_DECODE[bytes[i + 2] as usize];
        let d: u8 = B64URL_DECODE[bytes[i + 3] as usize];
        if ((a | b) | (c | d)) == 0xff {
            return None;
        }
        out.push((a << 2) | (b >> 4));
        out.push((b << 4) | (c >> 2));
        out.push((c << 6) | d);
        i += 4;
    }
    if rem == 2 {
        let a: u8 = B64URL_DECODE[bytes[i] as usize];
        let b: u8 = B64URL_DECODE[bytes[i + 1] as usize];
        if (a | b) == 0xff {
            return None;
        }
        out.push((a << 2) | (b >> 4));
    } else if rem == 3 {
        let a: u8 = B64URL_DECODE[bytes[i] as usize];
        let b: u8 = B64URL_DECODE[bytes[i + 1] as usize];
        let c: u8 = B64URL_DECODE[bytes[i + 2] as usize];
        if ((a | b) | c) == 0xff {
            return None;
        }
        out.push((a << 2) | (b >> 4));
        out.push((b << 4) | (c >> 2));
    }
    Some(out)
}

/// Decodes UTF-8 Base64URL byte input into raw bytes.
///
/// # Arguments
///
/// - `&[u8]` - Raw ASCII Base64URL bytes.
///
/// # Returns
///
/// - `Option<Vec<u8>>` - Decoded bytes or `None` on invalid UTF-8 or Base64URL input.
pub fn base64url_decode_bytes(input: &[u8]) -> Option<Vec<u8>> {
    let text: &str = from_utf8(input).ok()?;
    base64url_decode(text)
}
