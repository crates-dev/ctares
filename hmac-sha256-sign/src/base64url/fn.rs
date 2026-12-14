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

/// Encodes `input` directly at `dst` and returns the number of written ASCII bytes.
///
/// # Arguments
///
/// - `&[u8]` - Raw input bytes.
/// - `*mut u8` - Destination pointer with at least `base64url_encoded_len(input.len())` writable bytes.
///
/// # Returns
///
/// - `usize` - Number of ASCII bytes written.
#[inline(always)]
unsafe fn base64url_encode_raw(input: &[u8], mut dst: *mut u8) -> usize {
    let add_len: usize = base64url_encoded_len(input.len());
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let rest: &[u8] = {
        let len: usize = input.len();
        if len >= 48 {
            let aligned: usize = len - (len % 3);
            let dst_base: *mut u8 = dst;
            let src_base: *const u8 = input.as_ptr();
            // SAFETY: Caller guarantees `dst` has `add_len` writable bytes and NEON is baseline on aarch64.
            unsafe {
                let tbl_ptr: *const u8 = B64URL_ENCODE.as_ptr();
                let tbl: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(tbl_ptr),
                    vld1q_u8(tbl_ptr.add(16)),
                    vld1q_u8(tbl_ptr.add(32)),
                    vld1q_u8(tbl_ptr.add(48)),
                );
                let mask_3f: uint8x16_t = vdupq_n_u8(0x3f);
                let mut src_off: usize = 0;
                while src_off + 48 <= aligned {
                    let raw: uint8x16x3_t = vld3q_u8(src_base.add(src_off));
                    let i0: uint8x16_t = vshrq_n_u8(raw.0, 2);
                    let i1: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.1, 4), raw.0, 4), mask_3f);
                    let i2: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.2, 6), raw.1, 2), mask_3f);
                    let i3: uint8x16_t = vandq_u8(raw.2, mask_3f);
                    vst4q_u8(
                        dst,
                        uint8x16x4_t(
                            vqtbl4q_u8(tbl, i0),
                            vqtbl4q_u8(tbl, i1),
                            vqtbl4q_u8(tbl, i2),
                            vqtbl4q_u8(tbl, i3),
                        ),
                    );
                    src_off += 48;
                    dst = dst.add(64);
                }
                if src_off < aligned {
                    let tail_src: usize = aligned - 48;
                    let tail_dst: usize = (tail_src / 3) * 4;
                    let raw: uint8x16x3_t = vld3q_u8(src_base.add(tail_src));
                    let i0: uint8x16_t = vshrq_n_u8(raw.0, 2);
                    let i1: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.1, 4), raw.0, 4), mask_3f);
                    let i2: uint8x16_t =
                        vandq_u8(vsliq_n_u8(vshrq_n_u8(raw.2, 6), raw.1, 2), mask_3f);
                    let i3: uint8x16_t = vandq_u8(raw.2, mask_3f);
                    vst4q_u8(
                        dst_base.add(tail_dst),
                        uint8x16x4_t(
                            vqtbl4q_u8(tbl, i0),
                            vqtbl4q_u8(tbl, i1),
                            vqtbl4q_u8(tbl, i2),
                            vqtbl4q_u8(tbl, i3),
                        ),
                    );
                    dst = dst_base.add((aligned / 3) * 4);
                }
            }
            &input[aligned..]
        } else {
            input
        }
    };
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    let rest: &[u8] = input;
    let (chunks, rem): (&[[u8; 3]], &[u8]) = rest.as_chunks::<3>();
    for chunk in chunks {
        let n: usize =
            ((chunk[0] as usize) << 16) | ((chunk[1] as usize) << 8) | (chunk[2] as usize);
        let p0: [u8; 2] = B64URL_PAIRS[n >> 12];
        let p1: [u8; 2] = B64URL_PAIRS[n & 0xfff];
        // SAFETY: Caller guarantees `dst` has sufficient remaining capacity.
        unsafe {
            *dst = p0[0];
            *dst.add(1) = p0[1];
            *dst.add(2) = p1[0];
            *dst.add(3) = p1[1];
            dst = dst.add(4);
        }
    }
    if rem.len() == 1 {
        let b0: usize = rem[0] as usize;
        // SAFETY: Caller guarantees 2 trailing bytes fit at `dst`.
        unsafe {
            *dst = B64URL_ENCODE[b0 >> 2];
            *dst.add(1) = B64URL_ENCODE[(b0 & 0x03) << 4];
        }
    } else if rem.len() == 2 {
        let n: usize = ((rem[0] as usize) << 4) | ((rem[1] as usize) >> 4);
        let p0: [u8; 2] = B64URL_PAIRS[n];
        // SAFETY: Caller guarantees 3 trailing bytes fit at `dst`.
        unsafe {
            *dst = p0[0];
            *dst.add(1) = p0[1];
            *dst.add(2) = B64URL_ENCODE[((rem[1] as usize) & 0x0f) << 2];
        }
    }
    add_len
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
    unsafe {
        let _: usize = base64url_encode_raw(input, out.as_mut_ptr().add(base));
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
#[inline(always)]
pub fn base64url_encode(input: &[u8]) -> String {
    let out_len: usize = base64url_encoded_len(input.len());
    let mut out: Vec<u8> = Vec::with_capacity(out_len);
    unsafe {
        let _: usize = base64url_encode_raw(input, out.as_mut_ptr());
        out.set_len(out_len);
        String::from_utf8_unchecked(out)
    }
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
    if ((bad & 0x80) | (c & 0x03)) != 0 {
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
#[inline]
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
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    let rest_after_simd: &[u8] = {
        let blen: usize = bytes.len();
        if blen >= 64 {
            let aligned: usize = blen & !3;
            let dst_base: *mut u8 = dst;
            let src_base: *const u8 = bytes.as_ptr();
            // SAFETY: `out` has capacity `out_len >= (aligned >> 2) * 3` and NEON is baseline on aarch64.
            unsafe {
                let lo_ptr: *const u8 = B64URL_NEON_LO.as_ptr();
                let tbl_lo: uint8x16x4_t = uint8x16x4_t(
                    vld1q_u8(lo_ptr),
                    vld1q_u8(lo_ptr.add(16)),
                    vld1q_u8(lo_ptr.add(32)),
                    vld1q_u8(lo_ptr.add(48)),
                );
                let tbl_hi: uint8x16_t = vld1q_u8(B64URL_NEON_HI.as_ptr());
                let v45: uint8x16_t = vdupq_n_u8(45);
                let v109: uint8x16_t = vdupq_n_u8(109);
                let v80: uint8x16_t = vdupq_n_u8(0x80);
                let mut err: uint8x16_t = vdupq_n_u8(0);
                let mut src_off: usize = 0;
                while src_off + 64 <= aligned {
                    let raw: uint8x16x4_t = vld4q_u8(src_base.add(src_off));
                    let d0: uint8x16_t = veorq_u8(
                        vorrq_u8(
                            vqtbl4q_u8(tbl_lo, vsubq_u8(raw.0, v45)),
                            vqtbl1q_u8(tbl_hi, vsubq_u8(raw.0, v109)),
                        ),
                        v80,
                    );
                    let d1: uint8x16_t = veorq_u8(
                        vorrq_u8(
                            vqtbl4q_u8(tbl_lo, vsubq_u8(raw.1, v45)),
                            vqtbl1q_u8(tbl_hi, vsubq_u8(raw.1, v109)),
                        ),
                        v80,
                    );
                    let d2: uint8x16_t = veorq_u8(
                        vorrq_u8(
                            vqtbl4q_u8(tbl_lo, vsubq_u8(raw.2, v45)),
                            vqtbl1q_u8(tbl_hi, vsubq_u8(raw.2, v109)),
                        ),
                        v80,
                    );
                    let d3: uint8x16_t = veorq_u8(
                        vorrq_u8(
                            vqtbl4q_u8(tbl_lo, vsubq_u8(raw.3, v45)),
                            vqtbl1q_u8(tbl_hi, vsubq_u8(raw.3, v109)),
                        ),
                        v80,
                    );
                    err = vorrq_u8(err, vorrq_u8(vorrq_u8(d0, d1), vorrq_u8(d2, d3)));
                    let b0: uint8x16_t = vsliq_n_u8(vshrq_n_u8(d1, 4), d0, 2);
                    let b1: uint8x16_t = vsliq_n_u8(vshrq_n_u8(d2, 2), d1, 4);
                    let b2: uint8x16_t = vsliq_n_u8(d3, d2, 6);
                    vst3q_u8(dst, uint8x16x3_t(b0, b1, b2));
                    src_off += 64;
                    dst = dst.add(48);
                }
                if src_off < aligned {
                    let tail_src: usize = aligned - 64;
                    let tail_dst: usize = (tail_src >> 2) * 3;
                    let raw: uint8x16x4_t = vld4q_u8(src_base.add(tail_src));
                    let d0: uint8x16_t = veorq_u8(
                        vorrq_u8(
                            vqtbl4q_u8(tbl_lo, vsubq_u8(raw.0, v45)),
                            vqtbl1q_u8(tbl_hi, vsubq_u8(raw.0, v109)),
                        ),
                        v80,
                    );
                    let d1: uint8x16_t = veorq_u8(
                        vorrq_u8(
                            vqtbl4q_u8(tbl_lo, vsubq_u8(raw.1, v45)),
                            vqtbl1q_u8(tbl_hi, vsubq_u8(raw.1, v109)),
                        ),
                        v80,
                    );
                    let d2: uint8x16_t = veorq_u8(
                        vorrq_u8(
                            vqtbl4q_u8(tbl_lo, vsubq_u8(raw.2, v45)),
                            vqtbl1q_u8(tbl_hi, vsubq_u8(raw.2, v109)),
                        ),
                        v80,
                    );
                    let d3: uint8x16_t = veorq_u8(
                        vorrq_u8(
                            vqtbl4q_u8(tbl_lo, vsubq_u8(raw.3, v45)),
                            vqtbl1q_u8(tbl_hi, vsubq_u8(raw.3, v109)),
                        ),
                        v80,
                    );
                    err = vorrq_u8(err, vorrq_u8(vorrq_u8(d0, d1), vorrq_u8(d2, d3)));
                    let b0: uint8x16_t = vsliq_n_u8(vshrq_n_u8(d1, 4), d0, 2);
                    let b1: uint8x16_t = vsliq_n_u8(vshrq_n_u8(d2, 2), d1, 4);
                    let b2: uint8x16_t = vsliq_n_u8(d3, d2, 6);
                    vst3q_u8(dst_base.add(tail_dst), uint8x16x3_t(b0, b1, b2));
                    dst = dst_base.add((aligned >> 2) * 3);
                }
                bad |= vmaxvq_u8(err);
            }
            &bytes[aligned..]
        } else {
            bytes
        }
    };
    #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
    let rest_after_simd: &[u8] = bytes;
    let (blocks16, rest16): (&[[u8; 16]], &[u8]) = rest_after_simd.as_chunks::<16>();
    for blk in blocks16 {
        let mut g: usize = 0;
        while g < 4 {
            let off: usize = g * 4;
            let a: u8 = B64URL_DECODE[blk[off] as usize];
            let b: u8 = B64URL_DECODE[blk[off + 1] as usize];
            let c: u8 = B64URL_DECODE[blk[off + 2] as usize];
            let d: u8 = B64URL_DECODE[blk[off + 3] as usize];
            bad |= (a | b) | (c | d);
            unsafe {
                let d_off: usize = g * 3;
                *dst.add(d_off) = (a << 2) | (b >> 4);
                *dst.add(d_off + 1) = (b << 4) | (c >> 2);
                *dst.add(d_off + 2) = (c << 6) | d;
            }
            g += 1;
        }
        unsafe {
            dst = dst.add(12);
        }
    }
    let (chunks, tail): (&[[u8; 4]], &[u8]) = rest16.as_chunks::<4>();
    for chunk in chunks {
        let a: u8 = B64URL_DECODE[chunk[0] as usize];
        let b: u8 = B64URL_DECODE[chunk[1] as usize];
        let c: u8 = B64URL_DECODE[chunk[2] as usize];
        let d: u8 = B64URL_DECODE[chunk[3] as usize];
        bad |= (a | b) | (c | d);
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
        bad |= u8::from((b & 0x0f) != 0) << 7;
        unsafe {
            *dst = (a << 2) | (b >> 4);
        }
    } else if rem == 3 {
        let a: u8 = B64URL_DECODE[tail[0] as usize];
        let b: u8 = B64URL_DECODE[tail[1] as usize];
        let c: u8 = B64URL_DECODE[tail[2] as usize];
        bad |= a | b;
        bad |= c;
        bad |= u8::from((c & 0x03) != 0) << 7;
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
