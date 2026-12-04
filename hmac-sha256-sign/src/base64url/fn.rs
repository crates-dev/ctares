use super::*;

/// Computes the exact unpadded Base64URL byte length for `input_len` raw bytes.
///
/// # Arguments
///
/// - `usize` - Raw byte length.
///
/// # Returns
///
/// - `usize` - Exact unpadded Base64URL length.
#[inline(always)]
pub(crate) fn base64url_encoded_len(input_len: usize) -> usize {
    let full: usize = input_len / 3;
    let rem: usize = input_len % 3;
    full * 4 + if rem == 0 { 0 } else { rem + 1 }
}

/// Appends unpadded RFC 4648 Base64URL ASCII bytes for `input` directly into `out`.
///
/// # Arguments
///
/// - `&[u8]` - Raw input bytes.
/// - `&mut Vec<u8>` - Destination byte vector.
#[inline(always)]
pub(crate) fn base64url_encode_into(input: &[u8], out: &mut Vec<u8>) {
    let add_len: usize = base64url_encoded_len(input.len());
    out.reserve(add_len);
    let base: usize = out.len();
    let mut dst: *mut u8 = unsafe { out.as_mut_ptr().add(base) };
    let (chunks, rem): (&[[u8; 3]], &[u8]) = input.as_chunks::<3>();
    for chunk in chunks {
        let n: usize =
            ((chunk[0] as usize) << 16) | ((chunk[1] as usize) << 8) | (chunk[2] as usize);
        unsafe {
            *dst = B64URL_ENCODE[(n >> 18) & 0x3f];
            *dst.add(1) = B64URL_ENCODE[(n >> 12) & 0x3f];
            *dst.add(2) = B64URL_ENCODE[(n >> 6) & 0x3f];
            *dst.add(3) = B64URL_ENCODE[n & 0x3f];
            dst = dst.add(4);
        }
    }
    if rem.len() == 1 {
        let b0: usize = rem[0] as usize;
        unsafe {
            *dst = B64URL_ENCODE[b0 >> 2];
            *dst.add(1) = B64URL_ENCODE[(b0 & 0x03) << 4];
        }
    } else if rem.len() == 2 {
        let b0: usize = rem[0] as usize;
        let b1: usize = rem[1] as usize;
        unsafe {
            *dst = B64URL_ENCODE[b0 >> 2];
            *dst.add(1) = B64URL_ENCODE[((b0 & 0x03) << 4) | (b1 >> 4)];
            *dst.add(2) = B64URL_ENCODE[(b1 & 0x0f) << 2];
        }
    }
    unsafe {
        out.set_len(base + add_len);
    }
}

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
    let mut out: Vec<u8> = Vec::with_capacity(base64url_encoded_len(input.len()));
    base64url_encode_into(input, &mut out);
    unsafe { String::from_utf8_unchecked(out) }
}

/// Decodes a 32-byte Base64URL digest directly onto the stack without heap allocation.
///
/// # Arguments
///
/// - `&[u8]` - Base64URL-encoded bytes (43 unpadded chars, optionally `=`-padded).
///
/// # Returns
///
/// - `Option<[u8; SHA256_DIGEST_LEN]>` - Decoded 32-byte array or `None` if malformed.
#[inline(always)]
pub(crate) fn base64url_decode_32(mut bytes: &[u8]) -> Option<[u8; SHA256_DIGEST_LEN]> {
    while let Some((&b'=', rest)) = bytes.split_last() {
        bytes = rest;
    }
    if bytes.len() != 43 {
        return None;
    }
    let mut out: [u8; SHA256_DIGEST_LEN] = [0u8; SHA256_DIGEST_LEN];
    let mut bad: u8 = 0;
    let mut src_idx: usize = 0;
    let mut dst_idx: usize = 0;
    while src_idx < 40 {
        let a: u8 = B64URL_DECODE[bytes[src_idx] as usize];
        let b: u8 = B64URL_DECODE[bytes[src_idx + 1] as usize];
        let c: u8 = B64URL_DECODE[bytes[src_idx + 2] as usize];
        let d: u8 = B64URL_DECODE[bytes[src_idx + 3] as usize];
        bad |= a | b;
        bad |= c | d;
        out[dst_idx] = (a << 2) | (b >> 4);
        out[dst_idx + 1] = (b << 4) | (c >> 2);
        out[dst_idx + 2] = (c << 6) | d;
        src_idx += 4;
        dst_idx += 3;
    }
    let a: u8 = B64URL_DECODE[bytes[40] as usize];
    let b: u8 = B64URL_DECODE[bytes[41] as usize];
    let c: u8 = B64URL_DECODE[bytes[42] as usize];
    bad |= a | b;
    bad |= c;
    if (bad & 0x80) != 0 {
        return None;
    }
    out[30] = (a << 2) | (b >> 4);
    out[31] = (b << 4) | (c >> 2);
    Some(out)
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
#[inline(always)]
pub fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    base64url_decode_bytes(input.as_bytes())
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
pub fn base64url_decode_bytes(mut bytes: &[u8]) -> Option<Vec<u8>> {
    while let Some((&b'=', rest)) = bytes.split_last() {
        bytes = rest;
    }
    let rem: usize = bytes.len() & 3;
    if rem == 1 {
        return None;
    }
    let full_groups: usize = bytes.len() >> 2;
    let out_len: usize = full_groups * 3 + if rem == 0 { 0 } else { rem - 1 };
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    let mut dst: *mut u8 = out.as_mut_ptr();
    let mut bad: u8 = 0;
    let (chunks, tail): (&[[u8; 4]], &[u8]) = bytes.as_chunks::<4>();
    for chunk in chunks {
        let a: u8 = B64URL_DECODE[chunk[0] as usize];
        let b: u8 = B64URL_DECODE[chunk[1] as usize];
        let c: u8 = B64URL_DECODE[chunk[2] as usize];
        let d: u8 = B64URL_DECODE[chunk[3] as usize];
        bad |= a | b;
        bad |= c | d;
        unsafe {
            *dst = (a << 2) | (b >> 4);
            *dst.add(1) = (b << 4) | (c >> 2);
            *dst.add(2) = (c << 6) | d;
            dst = dst.add(3);
        }
    }
    if rem == 2 {
        let a: u8 = B64URL_DECODE[tail[0] as usize];
        let b: u8 = B64URL_DECODE[tail[1] as usize];
        bad |= a | b;
        unsafe {
            *dst = (a << 2) | (b >> 4);
        }
    } else if rem == 3 {
        let a: u8 = B64URL_DECODE[tail[0] as usize];
        let b: u8 = B64URL_DECODE[tail[1] as usize];
        let c: u8 = B64URL_DECODE[tail[2] as usize];
        bad |= a | b;
        bad |= c;
        unsafe {
            *dst = (a << 2) | (b >> 4);
            *dst.add(1) = (b << 4) | (c >> 2);
        }
    }
    if (bad & 0x80) != 0 {
        return None;
    }
    unsafe {
        out.set_len(out_len);
    }
    Some(out)
}
