use super::*;

/// RFC 4648 Base64URL encoding and decoding methods for [`Base64Url`].
impl Base64Url {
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
    pub fn encode(input: &[u8]) -> String {
        let mut out: String = String::with_capacity(base64url_encoded_len(input.len()));
        Self::encode_into(input, &mut out);
        out
    }

    /// Appends unpadded RFC 4648 Base64URL text for `input` directly into `out`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw bytes to encode.
    /// - `&mut String` - Destination string buffer appended in place.
    #[inline(always)]
    pub fn encode_into(input: &[u8], out: &mut String) {
        let add_len: usize = base64url_encoded_len(input.len());
        let buf: &mut Vec<u8> = unsafe { out.as_mut_vec() };
        let base_len: usize = buf.len();
        buf.reserve(add_len);
        unsafe {
            let _: usize = base64url_encode_raw(input, buf.as_mut_ptr().add(base_len));
            buf.set_len(base_len + add_len);
        }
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
    pub fn decode(input: &str) -> Option<Vec<u8>> {
        Self::decode_bytes(input.as_bytes())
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
    pub fn decode_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
        let mut out: Vec<u8> = Vec::new();
        if Self::decode_into(bytes, &mut out) {
            Some(out)
        } else {
            None
        }
    }

    /// Appends decoded Base64URL bytes directly into `out`, restoring `out` on invalid input.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw ASCII Base64URL bytes.
    /// - `&mut Vec<u8>` - Destination byte buffer appended on success.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` on valid Base64URL input, `false` otherwise.
    #[inline]
    pub fn decode_into(mut bytes: &[u8], out: &mut Vec<u8>) -> bool {
        while let Some((&b'=', rest)) = bytes.split_last() {
            bytes = rest;
        }
        let rem: usize = bytes.len() & 3;
        if rem == 1 {
            return false;
        }
        let full_groups: usize = bytes.len() >> 2;
        let out_len: usize = full_groups * 3 + if rem == 0 { 0 } else { rem - 1 };
        let base_len: usize = out.len();
        out.reserve(out_len);
        let mut dst: *mut u8 = unsafe { out.as_mut_ptr().add(base_len) };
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
                    while src_off + 128 <= aligned {
                        let r0: uint8x16x4_t = vld4q_u8(src_base.add(src_off));
                        let r1: uint8x16x4_t = vld4q_u8(src_base.add(src_off + 64));
                        let a0: uint8x16_t = veorq_u8(
                            vorrq_u8(
                                vqtbl4q_u8(tbl_lo, vsubq_u8(r0.0, v45)),
                                vqtbl1q_u8(tbl_hi, vsubq_u8(r0.0, v109)),
                            ),
                            v80,
                        );
                        let a1: uint8x16_t = veorq_u8(
                            vorrq_u8(
                                vqtbl4q_u8(tbl_lo, vsubq_u8(r0.1, v45)),
                                vqtbl1q_u8(tbl_hi, vsubq_u8(r0.1, v109)),
                            ),
                            v80,
                        );
                        let a2: uint8x16_t = veorq_u8(
                            vorrq_u8(
                                vqtbl4q_u8(tbl_lo, vsubq_u8(r0.2, v45)),
                                vqtbl1q_u8(tbl_hi, vsubq_u8(r0.2, v109)),
                            ),
                            v80,
                        );
                        let a3: uint8x16_t = veorq_u8(
                            vorrq_u8(
                                vqtbl4q_u8(tbl_lo, vsubq_u8(r0.3, v45)),
                                vqtbl1q_u8(tbl_hi, vsubq_u8(r0.3, v109)),
                            ),
                            v80,
                        );
                        let e0: uint8x16_t = veorq_u8(
                            vorrq_u8(
                                vqtbl4q_u8(tbl_lo, vsubq_u8(r1.0, v45)),
                                vqtbl1q_u8(tbl_hi, vsubq_u8(r1.0, v109)),
                            ),
                            v80,
                        );
                        let e1: uint8x16_t = veorq_u8(
                            vorrq_u8(
                                vqtbl4q_u8(tbl_lo, vsubq_u8(r1.1, v45)),
                                vqtbl1q_u8(tbl_hi, vsubq_u8(r1.1, v109)),
                            ),
                            v80,
                        );
                        let e2: uint8x16_t = veorq_u8(
                            vorrq_u8(
                                vqtbl4q_u8(tbl_lo, vsubq_u8(r1.2, v45)),
                                vqtbl1q_u8(tbl_hi, vsubq_u8(r1.2, v109)),
                            ),
                            v80,
                        );
                        let e3: uint8x16_t = veorq_u8(
                            vorrq_u8(
                                vqtbl4q_u8(tbl_lo, vsubq_u8(r1.3, v45)),
                                vqtbl1q_u8(tbl_hi, vsubq_u8(r1.3, v109)),
                            ),
                            v80,
                        );
                        let err_a: uint8x16_t = vorrq_u8(vorrq_u8(a0, a1), vorrq_u8(a2, a3));
                        let err_e: uint8x16_t = vorrq_u8(vorrq_u8(e0, e1), vorrq_u8(e2, e3));
                        err = vorrq_u8(err, vorrq_u8(err_a, err_e));
                        vst3q_u8(
                            dst,
                            uint8x16x3_t(
                                vsliq_n_u8(vshrq_n_u8(a1, 4), a0, 2),
                                vsliq_n_u8(vshrq_n_u8(a2, 2), a1, 4),
                                vsliq_n_u8(a3, a2, 6),
                            ),
                        );
                        vst3q_u8(
                            dst.add(48),
                            uint8x16x3_t(
                                vsliq_n_u8(vshrq_n_u8(e1, 4), e0, 2),
                                vsliq_n_u8(vshrq_n_u8(e2, 2), e1, 4),
                                vsliq_n_u8(e3, e2, 6),
                            ),
                        );
                        src_off += 128;
                        dst = dst.add(96);
                    }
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
            } else if blen >= 32 {
                let aligned: usize = blen & !3;
                let dst_base: *mut u8 = dst;
                let src_base: *const u8 = bytes.as_ptr();
                // SAFETY: `blen >= 32` ensures both overlapping 32-byte loads stay in bounds.
                unsafe {
                    let lo_ptr: *const u8 = B64URL_NEON_LO.as_ptr();
                    let tbl_lo: uint8x16x4_t = uint8x16x4_t(
                        vld1q_u8(lo_ptr),
                        vld1q_u8(lo_ptr.add(16)),
                        vld1q_u8(lo_ptr.add(32)),
                        vld1q_u8(lo_ptr.add(48)),
                    );
                    let tbl_hi: uint8x16_t = vld1q_u8(B64URL_NEON_HI.as_ptr());
                    let v45: uint8x8_t = vdup_n_u8(45);
                    let v109: uint8x8_t = vdup_n_u8(109);
                    let v80: uint8x8_t = vdup_n_u8(0x80);
                    let r0: uint8x8x4_t = vld4_u8(src_base);
                    let d0: uint8x8_t = veor_u8(
                        vorr_u8(
                            vqtbl4_u8(tbl_lo, vsub_u8(r0.0, v45)),
                            vqtbl1_u8(tbl_hi, vsub_u8(r0.0, v109)),
                        ),
                        v80,
                    );
                    let d1: uint8x8_t = veor_u8(
                        vorr_u8(
                            vqtbl4_u8(tbl_lo, vsub_u8(r0.1, v45)),
                            vqtbl1_u8(tbl_hi, vsub_u8(r0.1, v109)),
                        ),
                        v80,
                    );
                    let d2: uint8x8_t = veor_u8(
                        vorr_u8(
                            vqtbl4_u8(tbl_lo, vsub_u8(r0.2, v45)),
                            vqtbl1_u8(tbl_hi, vsub_u8(r0.2, v109)),
                        ),
                        v80,
                    );
                    let d3: uint8x8_t = veor_u8(
                        vorr_u8(
                            vqtbl4_u8(tbl_lo, vsub_u8(r0.3, v45)),
                            vqtbl1_u8(tbl_hi, vsub_u8(r0.3, v109)),
                        ),
                        v80,
                    );
                    let mut err8: uint8x8_t = vorr_u8(vorr_u8(d0, d1), vorr_u8(d2, d3));
                    vst3_u8(
                        dst_base,
                        uint8x8x3_t(
                            vsli_n_u8(vshr_n_u8(d1, 4), d0, 2),
                            vsli_n_u8(vshr_n_u8(d2, 2), d1, 4),
                            vsli_n_u8(d3, d2, 6),
                        ),
                    );
                    if aligned > 32 {
                        let tail_src: usize = aligned - 32;
                        let tail_dst: usize = (tail_src >> 2) * 3;
                        let r1: uint8x8x4_t = vld4_u8(src_base.add(tail_src));
                        let e0: uint8x8_t = veor_u8(
                            vorr_u8(
                                vqtbl4_u8(tbl_lo, vsub_u8(r1.0, v45)),
                                vqtbl1_u8(tbl_hi, vsub_u8(r1.0, v109)),
                            ),
                            v80,
                        );
                        let e1: uint8x8_t = veor_u8(
                            vorr_u8(
                                vqtbl4_u8(tbl_lo, vsub_u8(r1.1, v45)),
                                vqtbl1_u8(tbl_hi, vsub_u8(r1.1, v109)),
                            ),
                            v80,
                        );
                        let e2: uint8x8_t = veor_u8(
                            vorr_u8(
                                vqtbl4_u8(tbl_lo, vsub_u8(r1.2, v45)),
                                vqtbl1_u8(tbl_hi, vsub_u8(r1.2, v109)),
                            ),
                            v80,
                        );
                        let e3: uint8x8_t = veor_u8(
                            vorr_u8(
                                vqtbl4_u8(tbl_lo, vsub_u8(r1.3, v45)),
                                vqtbl1_u8(tbl_hi, vsub_u8(r1.3, v109)),
                            ),
                            v80,
                        );
                        err8 = vorr_u8(err8, vorr_u8(vorr_u8(e0, e1), vorr_u8(e2, e3)));
                        vst3_u8(
                            dst_base.add(tail_dst),
                            uint8x8x3_t(
                                vsli_n_u8(vshr_n_u8(e1, 4), e0, 2),
                                vsli_n_u8(vshr_n_u8(e2, 2), e1, 4),
                                vsli_n_u8(e3, e2, 6),
                            ),
                        );
                    }
                    dst = dst_base.add((aligned >> 2) * 3);
                    bad |= vmaxv_u8(err8);
                }
                &bytes[aligned..]
            } else {
                bytes
            }
        };
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        let rest_after_simd: &[u8] = {
            #[cfg(all(target_arch = "x86_64", target_feature = "ssse3"))]
            {
                if bytes.len() >= 24 {
                    let (consumed, ok): (usize, bool) =
                        unsafe { base64url_decode_ssse3(bytes, dst) };
                    if !ok {
                        bad |= 0x80;
                    }
                    dst = unsafe { dst.add((consumed >> 2) * 3) };
                    &bytes[consumed..]
                } else {
                    bytes
                }
            }
            #[cfg(not(all(target_arch = "x86_64", target_feature = "ssse3")))]
            {
                bytes
            }
        };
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
            return false;
        }
        unsafe {
            out.set_len(base_len + out_len);
        }
        true
    }
}
