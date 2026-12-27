use super::*;

/// Accessors and codecs for [`SnowflakeId`].
impl SnowflakeId {
    /// Wraps a raw 64-bit integer as a [`SnowflakeId`].
    ///
    /// # Arguments
    ///
    /// - `u64` - The raw 64-bit Snowflake integer.
    ///
    /// # Returns
    ///
    /// - `Self` - The typed Snowflake ID wrapper.
    #[inline(always)]
    pub const fn from_u64(raw: u64) -> Self {
        Self { raw }
    }

    /// Extracts the raw 64-bit integer value.
    ///
    /// # Returns
    ///
    /// - `u64` - The underlying 64-bit value.
    #[inline(always)]
    pub const fn as_u64(self) -> u64 {
        let Self { raw } = self;
        raw
    }

    /// Composes a [`SnowflakeId`] directly from its fields.
    ///
    /// # Arguments
    ///
    /// - `u64` - Milliseconds elapsed since the generator's custom epoch (masked to 41 bits).
    /// - `u16` - 10-bit node identifier (`0..=1023`).
    /// - `u16` - 12-bit sequence counter (`0..=4095`).
    ///
    /// # Returns
    ///
    /// - `Self` - The composed Snowflake identifier.
    #[inline(always)]
    pub const fn from_parts(relative_ms: u64, node_id: u16, sequence: u16) -> Self {
        let raw: u64 = ((relative_ms & TIMESTAMP_MASK) << TIMESTAMP_SHIFT)
            | ((node_id as u64 & NODE_MASK) << SEQUENCE_BITS)
            | (sequence as u64 & SEQUENCE_MASK);
        Self { raw }
    }

    /// Returns the 41-bit timestamp offset in milliseconds relative to the custom epoch.
    ///
    /// # Returns
    ///
    /// - `u64` - Elapsed milliseconds since custom epoch.
    #[inline(always)]
    pub const fn timestamp_offset_ms(self) -> u64 {
        (self.as_u64() >> TIMESTAMP_SHIFT) & TIMESTAMP_MASK
    }

    /// Returns the Unix timestamp in milliseconds given the custom epoch.
    ///
    /// # Arguments
    ///
    /// - `u64` - The custom epoch in Unix milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - The absolute Unix timestamp in milliseconds.
    #[inline(always)]
    pub const fn timestamp_ms(self, epoch_ms: u64) -> u64 {
        epoch_ms.saturating_add(self.timestamp_offset_ms())
    }

    /// Returns the 10-bit node identifier embedded in the Snowflake ID.
    ///
    /// # Returns
    ///
    /// - `u16` - Node identifier in `0..=1023`.
    #[inline(always)]
    pub const fn node_id(self) -> u16 {
        ((self.as_u64() >> SEQUENCE_BITS) & NODE_MASK) as u16
    }

    /// Returns the 12-bit sequence counter embedded in the Snowflake ID.
    ///
    /// # Returns
    ///
    /// - `u16` - Sequence number in `0..=4095`.
    #[inline(always)]
    pub const fn sequence(self) -> u16 {
        (self.as_u64() & SEQUENCE_MASK) as u16
    }

    /// Encodes the 64-bit Snowflake ID into a zero-allocation stack Base62 ASCII buffer.
    ///
    /// # Returns
    ///
    /// - `([u8; 11], usize)` - Left-aligned ASCII Base62 bytes and active byte length (`1..=11`).
    #[inline]
    pub fn encode_base62_stack(self) -> ([u8; 11], usize) {
        let value: u64 = self.as_u64();
        if value >= BASE62_RADIX_SIX {
            let hi: u32 = (value / BASE62_RADIX_SIX) as u32;
            let lo: u64 = value - u64::from(hi) * BASE62_RADIX_SIX;
            let lo_q: u32 = (lo / BASE62_RADIX_SQ) as u32;
            let lo_q2: u32 = (lo / BASE62_RADIX_QUAD) as u32;
            let lo_r0: usize = (lo - u64::from(lo_q) * BASE62_RADIX_SQ) as usize;
            let lo_r1: usize = (lo_q - lo_q2 * (BASE62_RADIX_SQ as u32)) as usize;
            if hi >= BASE62_RADIX_QUAD as u32 {
                let h4: u32 = hi / (BASE62_RADIX_QUAD as u32);
                let h_rem: u32 = hi - h4 * (BASE62_RADIX_QUAD as u32);
                let h23: u32 = h_rem / (BASE62_RADIX_SQ as u32);
                let h01: u32 = h_rem - h23 * (BASE62_RADIX_SQ as u32);
                let mut uninit: MaybeUninit<[u8; 11]> = MaybeUninit::uninit();
                let dst: *mut u8 = uninit.as_mut_ptr().cast::<u8>();
                let tbl: *const u16 = BASE62_PAIRS_U16.as_ptr();
                unsafe {
                    let p0: u64 = u64::from(*tbl.add(h23 as usize));
                    let p1: u64 = u64::from(*tbl.add(h01 as usize));
                    let p2: u64 = u64::from(*tbl.add(lo_q2 as usize));
                    let p3: u64 = u64::from(*tbl.add(lo_r1));
                    let p4: u16 = *tbl.add(lo_r0);
                    dst.write(BASE62_ALPHABET[h4 as usize]);
                    #[cfg(target_endian = "little")]
                    dst.add(1)
                        .cast::<u64>()
                        .write_unaligned(p0 | (p1 << 16) | (p2 << 32) | (p3 << 48));
                    #[cfg(target_endian = "big")]
                    dst.add(1)
                        .cast::<u64>()
                        .write_unaligned((p0 << 48) | (p1 << 32) | (p2 << 16) | p3);
                    dst.add(9).cast::<u16>().write_unaligned(p4);
                    return (uninit.assume_init(), BASE62_STACK_CAP);
                }
            }
            if hi >= BASE62_RADIX_CUBE {
                let h_hi: u32 = hi / (BASE62_RADIX_SQ as u32);
                let h_lo: u32 = hi - h_hi * (BASE62_RADIX_SQ as u32);
                let mut uninit: MaybeUninit<[u8; 11]> = MaybeUninit::uninit();
                let dst: *mut u8 = uninit.as_mut_ptr().cast::<u8>();
                let tbl: *const u16 = BASE62_PAIRS_U16.as_ptr();
                unsafe {
                    let p0: u64 = u64::from(*tbl.add(h_hi as usize));
                    let p1: u64 = u64::from(*tbl.add(h_lo as usize));
                    let p2: u64 = u64::from(*tbl.add(lo_q2 as usize));
                    let p3: u64 = u64::from(*tbl.add(lo_r1));
                    let p4: u16 = *tbl.add(lo_r0);
                    #[cfg(target_endian = "little")]
                    dst.cast::<u64>()
                        .write_unaligned(p0 | (p1 << 16) | (p2 << 32) | (p3 << 48));
                    #[cfg(target_endian = "big")]
                    dst.cast::<u64>()
                        .write_unaligned((p0 << 48) | (p1 << 32) | (p2 << 16) | p3);
                    dst.add(8).cast::<u16>().write_unaligned(p4);
                    dst.add(10).write(0);
                    return (uninit.assume_init(), 10);
                }
            }
            let mut out: [u8; 11] = [0u8; 11];
            let dst: *mut u8 = out.as_mut_ptr();
            let hi_len: usize = if hi >= BASE62_RADIX_SQ as u32 {
                let h_hi: u32 = hi / (BASE62_RADIX_SQ as u32);
                let h_lo: u32 = hi - h_hi * (BASE62_RADIX_SQ as u32);
                unsafe {
                    dst.write(BASE62_ALPHABET[h_hi as usize]);
                    dst.add(1)
                        .cast::<u16>()
                        .write_unaligned(BASE62_PAIRS_U16[h_lo as usize]);
                }
                3
            } else if hi >= 62 {
                unsafe {
                    dst.cast::<u16>()
                        .write_unaligned(BASE62_PAIRS_U16[hi as usize]);
                }
                2
            } else {
                out[0] = BASE62_ALPHABET[hi as usize];
                1
            };
            unsafe {
                let lo_dst: *mut u16 = dst.add(hi_len).cast::<u16>();
                lo_dst.write_unaligned(BASE62_PAIRS_U16[lo_q2 as usize]);
                lo_dst.add(1).write_unaligned(BASE62_PAIRS_U16[lo_r1]);
                lo_dst.add(2).write_unaligned(BASE62_PAIRS_U16[lo_r0]);
            }
            return (out, hi_len + 6);
        }
        let mut out: [u8; 11] = [0u8; 11];
        if value >= BASE62_RADIX_QUAD {
            let hi2: usize = (value / BASE62_RADIX_QUAD) as usize;
            let hi4: u64 = value / BASE62_RADIX_SQ;
            let lo2: usize = (value - hi4 * BASE62_RADIX_SQ) as usize;
            let mid2: usize = (hi4 - (hi2 as u64) * BASE62_RADIX_SQ) as usize;
            let dst: *mut u8 = out.as_mut_ptr();
            if hi2 >= 62 {
                unsafe {
                    let pairs: *mut u16 = dst.cast::<u16>();
                    pairs.write_unaligned(BASE62_PAIRS_U16[hi2]);
                    pairs.add(1).write_unaligned(BASE62_PAIRS_U16[mid2]);
                    pairs.add(2).write_unaligned(BASE62_PAIRS_U16[lo2]);
                }
                return (out, 6);
            }
            unsafe {
                dst.write(BASE62_ALPHABET[hi2]);
                dst.add(1)
                    .cast::<u16>()
                    .write_unaligned(BASE62_PAIRS_U16[mid2]);
                dst.add(3)
                    .cast::<u16>()
                    .write_unaligned(BASE62_PAIRS_U16[lo2]);
            }
            return (out, 5);
        }
        if value == 0 {
            out[0] = ASCII_ZERO_BYTE;
            return (out, 1);
        }
        let mut tmp: [u8; 4] = [0u8; 4];
        let mut pos: usize = 4;
        let mut rem: u32 = value as u32;
        if rem >= BASE62_RADIX_SQ as u32 {
            let q: u32 = rem / (BASE62_RADIX_SQ as u32);
            let r: usize = (rem - q * (BASE62_RADIX_SQ as u32)) as usize;
            rem = q;
            pos -= 2;
            unsafe {
                tmp.as_mut_ptr()
                    .add(pos)
                    .cast::<u16>()
                    .write_unaligned(BASE62_PAIRS_U16[r]);
            }
        }
        if rem >= 62 {
            pos -= 2;
            unsafe {
                tmp.as_mut_ptr()
                    .add(pos)
                    .cast::<u16>()
                    .write_unaligned(BASE62_PAIRS_U16[rem as usize]);
            }
        } else {
            pos -= 1;
            tmp[pos] = BASE62_ALPHABET[rem as usize];
        }
        let len: usize = 4 - pos;
        out[..len].copy_from_slice(&tmp[pos..]);
        (out, len)
    }

    /// Encodes the Snowflake ID into a compact Base62 string using 2-digit pair lookup.
    ///
    /// # Returns
    ///
    /// - `String` - Base62 textual encoding (1 to 11 ASCII characters).
    #[inline(always)]
    pub fn to_base62(self) -> String {
        let value: u64 = self.as_u64();
        if (BASE62_RADIX_QUAD..BASE62_RADIX_SIX).contains(&value) {
            let hi2: usize = (value / BASE62_RADIX_QUAD) as usize;
            let hi4: u64 = value / BASE62_RADIX_SQ;
            let lo2: usize = (value - hi4 * BASE62_RADIX_SQ) as usize;
            let mid2: usize = (hi4 - (hi2 as u64) * BASE62_RADIX_SQ) as usize;
            if hi2 >= 62 {
                let mut out: Vec<u8> = Vec::with_capacity(6);
                unsafe {
                    let dst: *mut u16 = out.as_mut_ptr().cast::<u16>();
                    dst.write_unaligned(BASE62_PAIRS_U16[hi2]);
                    dst.add(1).write_unaligned(BASE62_PAIRS_U16[mid2]);
                    dst.add(2).write_unaligned(BASE62_PAIRS_U16[lo2]);
                    out.set_len(6);
                    return String::from_utf8_unchecked(out);
                }
            }
            let mut out: Vec<u8> = Vec::with_capacity(5);
            unsafe {
                let dst: *mut u8 = out.as_mut_ptr();
                dst.write(BASE62_ALPHABET[hi2]);
                dst.add(1)
                    .cast::<u16>()
                    .write_unaligned(BASE62_PAIRS_U16[mid2]);
                dst.add(3)
                    .cast::<u16>()
                    .write_unaligned(BASE62_PAIRS_U16[lo2]);
                out.set_len(5);
                return String::from_utf8_unchecked(out);
            }
        }
        if value == 0 {
            return String::from(ZERO_STR);
        }
        let mut buf: [u8; 12] = [0u8; 12];
        let mut idx: usize = 12;
        if value >= BASE62_RADIX_SIX {
            let hi_val: u32 = (value / BASE62_RADIX_SIX) as u32;
            let lo_val: u64 = value - u64::from(hi_val) * BASE62_RADIX_SIX;
            let lo_q: u32 = (lo_val / BASE62_RADIX_SQ) as u32;
            let lo_q2: u32 = (lo_val / BASE62_RADIX_QUAD) as u32;
            let lo_r0: usize = (lo_val - u64::from(lo_q) * BASE62_RADIX_SQ) as usize;
            let lo_r1: usize = (lo_q - lo_q2 * (BASE62_RADIX_SQ as u32)) as usize;
            if hi_val >= BASE62_RADIX_QUAD as u32 {
                let h4: u32 = hi_val / (BASE62_RADIX_QUAD as u32);
                let h_rem: u32 = hi_val - h4 * (BASE62_RADIX_QUAD as u32);
                let h23: u32 = h_rem / (BASE62_RADIX_SQ as u32);
                let h01: u32 = h_rem - h23 * (BASE62_RADIX_SQ as u32);
                let mut out: Vec<u8> = Vec::with_capacity(BASE62_STACK_CAP);
                unsafe {
                    let dst: *mut u8 = out.as_mut_ptr();
                    dst.write(BASE62_ALPHABET[h4 as usize]);
                    let pairs: *mut u16 = dst.add(1).cast::<u16>();
                    pairs.write_unaligned(BASE62_PAIRS_U16[h23 as usize]);
                    pairs.add(1).write_unaligned(BASE62_PAIRS_U16[h01 as usize]);
                    pairs
                        .add(2)
                        .write_unaligned(BASE62_PAIRS_U16[lo_q2 as usize]);
                    pairs.add(3).write_unaligned(BASE62_PAIRS_U16[lo_r1]);
                    pairs.add(4).write_unaligned(BASE62_PAIRS_U16[lo_r0]);
                    out.set_len(BASE62_STACK_CAP);
                    return String::from_utf8_unchecked(out);
                }
            }
            if hi_val >= BASE62_RADIX_CUBE {
                let h_hi: u32 = hi_val / (BASE62_RADIX_SQ as u32);
                let h_lo: u32 = hi_val - h_hi * (BASE62_RADIX_SQ as u32);
                let mut out: Vec<u8> = Vec::with_capacity(10);
                unsafe {
                    let pairs: *mut u16 = out.as_mut_ptr().cast::<u16>();
                    pairs.write_unaligned(BASE62_PAIRS_U16[h_hi as usize]);
                    pairs
                        .add(1)
                        .write_unaligned(BASE62_PAIRS_U16[h_lo as usize]);
                    pairs
                        .add(2)
                        .write_unaligned(BASE62_PAIRS_U16[lo_q2 as usize]);
                    pairs.add(3).write_unaligned(BASE62_PAIRS_U16[lo_r1]);
                    pairs.add(4).write_unaligned(BASE62_PAIRS_U16[lo_r0]);
                    out.set_len(10);
                    return String::from_utf8_unchecked(out);
                }
            }
            if hi_val >= BASE62_RADIX_SQ as u32 {
                let h_hi: u32 = hi_val / (BASE62_RADIX_SQ as u32);
                let h_lo: u32 = hi_val - h_hi * (BASE62_RADIX_SQ as u32);
                let mut out: Vec<u8> = Vec::with_capacity(9);
                unsafe {
                    let dst: *mut u8 = out.as_mut_ptr();
                    dst.write(BASE62_ALPHABET[h_hi as usize]);
                    let pairs: *mut u16 = dst.add(1).cast::<u16>();
                    pairs.write_unaligned(BASE62_PAIRS_U16[h_lo as usize]);
                    pairs
                        .add(1)
                        .write_unaligned(BASE62_PAIRS_U16[lo_q2 as usize]);
                    pairs.add(2).write_unaligned(BASE62_PAIRS_U16[lo_r1]);
                    pairs.add(3).write_unaligned(BASE62_PAIRS_U16[lo_r0]);
                    out.set_len(9);
                    return String::from_utf8_unchecked(out);
                }
            }
            unsafe {
                let dst: *mut u16 = buf.as_mut_ptr().add(6).cast::<u16>();
                dst.write_unaligned(BASE62_PAIRS_U16[lo_q2 as usize]);
                dst.add(1).write_unaligned(BASE62_PAIRS_U16[lo_r1]);
                dst.add(2).write_unaligned(BASE62_PAIRS_U16[lo_r0]);
            }
            idx = 6;
            let rem_hi: u32 = hi_val;
            if rem_hi >= 62 {
                idx -= 2;
                unsafe {
                    buf.as_mut_ptr()
                        .add(idx)
                        .cast::<u16>()
                        .write_unaligned(BASE62_PAIRS_U16[rem_hi as usize]);
                }
            } else {
                idx -= 1;
                buf[idx] = BASE62_ALPHABET[rem_hi as usize];
            }
        } else {
            let mut rem_val: u32 = value as u32;
            if rem_val >= BASE62_RADIX_SQ as u32 {
                let q1: u32 = rem_val / (BASE62_RADIX_SQ as u32);
                let r0: usize = (rem_val - q1 * (BASE62_RADIX_SQ as u32)) as usize;
                unsafe {
                    buf.as_mut_ptr()
                        .add(10)
                        .cast::<u16>()
                        .write_unaligned(BASE62_PAIRS_U16[r0]);
                }
                idx = 10;
                rem_val = q1;
            }
            if rem_val >= 62 {
                idx -= 2;
                unsafe {
                    buf.as_mut_ptr()
                        .add(idx)
                        .cast::<u16>()
                        .write_unaligned(BASE62_PAIRS_U16[rem_val as usize]);
                }
            } else {
                idx -= 1;
                buf[idx] = BASE62_ALPHABET[rem_val as usize];
            }
        }
        let len: usize = 12 - idx;
        let mut out: Vec<u8> = Vec::with_capacity(len);
        unsafe {
            copy_nonoverlapping(buf.as_ptr().add(idx), out.as_mut_ptr(), len);
            out.set_len(len);
            String::from_utf8_unchecked(out)
        }
    }

    /// Decodes a Base62 string back into a [`SnowflakeId`].
    ///
    /// # Arguments
    ///
    /// - `&str` - The Base62 encoded string.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The decoded Snowflake ID or parse error.
    #[inline(always)]
    pub fn from_base62(input: &str) -> Result<Self, IdError> {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        if len == 11 || len == 10 {
            let p: *const u8 = bytes.as_ptr();
            unsafe {
                let w0: u64 = p.cast::<u64>().read_unaligned();
                let tail4: u32 = p.add(len - 4).cast::<u32>().read_unaligned();
                let hi_word: u64 = if len == 11 {
                    (u64::from(tail4) >> 8) | (0x0030_3030_3030_u64 << 24)
                } else {
                    (u64::from(tail4) >> 16) | (0x3030_3030_3030_u64 << 16)
                };
                let v: uint8x16_t =
                    vreinterpretq_u8_u64(vcombine_u64(vcreate_u64(w0), vcreate_u64(hi_word)));
                let d_num: uint8x16_t = vsubq_u8(v, vdupq_n_u8(b'0'));
                let d_up: uint8x16_t = vsubq_u8(v, vdupq_n_u8(b'A'));
                let d_lo: uint8x16_t = vsubq_u8(v, vdupq_n_u8(b'a'));
                let is_num: uint8x16_t = vcleq_u8(d_num, vdupq_n_u8(9));
                let is_up: uint8x16_t = vcleq_u8(d_up, vdupq_n_u8(25));
                let is_lo: uint8x16_t = vcleq_u8(d_lo, vdupq_n_u8(25));
                let valid: uint8x16_t = vorrq_u8(vorrq_u8(is_num, is_up), is_lo);
                if vminvq_u8(valid) == 0 {
                    return Err(IdError::InvalidSnowflakeString);
                }
                let bias: uint8x16_t = vbslq_u8(
                    is_num,
                    vdupq_n_u8(b'0'),
                    vbslq_u8(is_up, vdupq_n_u8(b'A' - 10), vdupq_n_u8(b'a' - 36)),
                );
                let vals: uint8x16_t = vsubq_u8(v, bias);
                let ev: uint8x8_t = vget_low_u8(vuzp1q_u8(vals, vals));
                let od: uint8x8_t = vget_low_u8(vuzp2q_u8(vals, vals));
                let pairs: uint16x8_t = vmlal_u8(vmovl_u8(od), ev, vdup_n_u8(62));
                let pe: uint16x4_t = vuzp1_u16(vget_low_u16(pairs), vget_high_u16(pairs));
                let po: uint16x4_t = vuzp2_u16(vget_low_u16(pairs), vget_high_u16(pairs));
                let quads: uint32x4_t = vmlal_u16(vmovl_u16(po), pe, vdup_n_u16(3844));
                let q01: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u32(quads));
                let q0: u64 = q01 & 0xffff_ffff;
                let q1: u64 = q01 >> 32;
                let p2: u64 = u64::from(vgetq_lane_u16::<4>(pairs));
                let acc10: u64 = (q0 * BASE62_RADIX_QUAD + q1) * BASE62_RADIX_SQ + p2;
                if len == 10 {
                    return Ok(Self::from_u64(acc10));
                }
                let d10: u8 = vgetq_lane_u8::<10>(vals);
                if acc10 >= BASE62_MAX_PREFIX10
                    && (acc10 > BASE62_MAX_PREFIX10 || d10 > BASE62_MAX_LAST10)
                {
                    return Err(IdError::InvalidSnowflakeString);
                }
                return Ok(Self::from_u64(
                    acc10.wrapping_mul(62).wrapping_add(u64::from(d10)),
                ));
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        if len == 11 {
            let p: *const u8 = bytes.as_ptr();
            let tbl: *const u8 = BASE62_DECODE.as_ptr();
            let (d0, d1, d2, d3, d4, d5, d6, d7, d8, d9, d10): (
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
            ) = unsafe {
                (
                    *tbl.add(*p as usize),
                    *tbl.add(*p.add(1) as usize),
                    *tbl.add(*p.add(2) as usize),
                    *tbl.add(*p.add(3) as usize),
                    *tbl.add(*p.add(4) as usize),
                    *tbl.add(*p.add(5) as usize),
                    *tbl.add(*p.add(6) as usize),
                    *tbl.add(*p.add(7) as usize),
                    *tbl.add(*p.add(8) as usize),
                    *tbl.add(*p.add(9) as usize),
                    *tbl.add(*p.add(10) as usize),
                )
            };
            let bad_a: u8 = (d0 | d1) | (d2 | d3);
            let bad_b: u8 = (d4 | d5) | (d6 | d7);
            let bad_c: u8 = (d8 | d9) | d10;
            let bad: u8 = (bad_a | bad_b) | bad_c;
            if (bad & 0x80) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let q0: u64 = (u64::from(d0) * 62 + u64::from(d1)) * BASE62_RADIX_SQ
                + (u64::from(d2) * 62 + u64::from(d3));
            let q1: u64 = (u64::from(d4) * 62 + u64::from(d5)) * BASE62_RADIX_SQ
                + (u64::from(d6) * 62 + u64::from(d7));
            let p2: u64 = u64::from(d8) * 62 + u64::from(d9);
            let acc10: u64 = (q0 * BASE62_RADIX_QUAD + q1) * BASE62_RADIX_SQ + p2;
            if acc10 >= BASE62_MAX_PREFIX10
                && (acc10 > BASE62_MAX_PREFIX10 || d10 > BASE62_MAX_LAST10)
            {
                return Err(IdError::InvalidSnowflakeString);
            }
            return Ok(Self::from_u64(
                acc10.wrapping_mul(62).wrapping_add(u64::from(d10)),
            ));
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        if len == 10 {
            let p: *const u8 = bytes.as_ptr();
            let tbl: *const u8 = BASE62_DECODE.as_ptr();
            let (d0, d1, d2, d3, d4, d5, d6, d7, d8, d9): (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8) = unsafe {
                (
                    *tbl.add(*p as usize),
                    *tbl.add(*p.add(1) as usize),
                    *tbl.add(*p.add(2) as usize),
                    *tbl.add(*p.add(3) as usize),
                    *tbl.add(*p.add(4) as usize),
                    *tbl.add(*p.add(5) as usize),
                    *tbl.add(*p.add(6) as usize),
                    *tbl.add(*p.add(7) as usize),
                    *tbl.add(*p.add(8) as usize),
                    *tbl.add(*p.add(9) as usize),
                )
            };
            let bad_a: u8 = (d0 | d1) | (d2 | d3);
            let bad_b: u8 = (d4 | d5) | (d6 | d7);
            let bad: u8 = (bad_a | bad_b) | (d8 | d9);
            if (bad & 0x80) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let q0: u64 = (u64::from(d0) * 62 + u64::from(d1)) * BASE62_RADIX_SQ
                + (u64::from(d2) * 62 + u64::from(d3));
            let q1: u64 = (u64::from(d4) * 62 + u64::from(d5)) * BASE62_RADIX_SQ
                + (u64::from(d6) * 62 + u64::from(d7));
            let p2: u64 = u64::from(d8) * 62 + u64::from(d9);
            return Ok(Self::from_u64(
                (q0 * BASE62_RADIX_QUAD + q1) * BASE62_RADIX_SQ + p2,
            ));
        }
        Self::from_base62_short(bytes)
    }

    /// Out-of-line Base62 decoder for 1..=9-character strings keeping the 10/11-char hot path compact.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Raw Base62 ASCII byte slice of length other than 10 or 11.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The decoded Snowflake ID or parse error.
    #[cold]
    #[inline(never)]
    fn from_base62_short(bytes: &[u8]) -> Result<Self, IdError> {
        let len: usize = bytes.len();
        if len == 9 {
            let p: *const u8 = bytes.as_ptr();
            let tbl: *const u8 = BASE62_DECODE.as_ptr();
            let (d0, d1, d2, d3, d4, d5, d6, d7, d8): (u8, u8, u8, u8, u8, u8, u8, u8, u8) = unsafe {
                (
                    *tbl.add(*p as usize),
                    *tbl.add(*p.add(1) as usize),
                    *tbl.add(*p.add(2) as usize),
                    *tbl.add(*p.add(3) as usize),
                    *tbl.add(*p.add(4) as usize),
                    *tbl.add(*p.add(5) as usize),
                    *tbl.add(*p.add(6) as usize),
                    *tbl.add(*p.add(7) as usize),
                    *tbl.add(*p.add(8) as usize),
                )
            };
            let bad_a: u8 = (d0 | d1) | (d2 | d3);
            let bad_b: u8 = (d4 | d5) | (d6 | d7);
            if (((bad_a | bad_b) | d8) & 0x80) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let q0: u64 = (u64::from(d0) * 62 + u64::from(d1)) * BASE62_RADIX_SQ
                + (u64::from(d2) * 62 + u64::from(d3));
            let q1: u64 = (u64::from(d4) * 62 + u64::from(d5)) * BASE62_RADIX_SQ
                + (u64::from(d6) * 62 + u64::from(d7));
            return Ok(Self::from_u64(
                (q0 * BASE62_RADIX_QUAD + q1) * 62 + u64::from(d8),
            ));
        }
        if len == 8 {
            let p: *const u8 = bytes.as_ptr();
            let tbl: *const u8 = BASE62_DECODE.as_ptr();
            let (d0, d1, d2, d3, d4, d5, d6, d7): (u8, u8, u8, u8, u8, u8, u8, u8) = unsafe {
                (
                    *tbl.add(*p as usize),
                    *tbl.add(*p.add(1) as usize),
                    *tbl.add(*p.add(2) as usize),
                    *tbl.add(*p.add(3) as usize),
                    *tbl.add(*p.add(4) as usize),
                    *tbl.add(*p.add(5) as usize),
                    *tbl.add(*p.add(6) as usize),
                    *tbl.add(*p.add(7) as usize),
                )
            };
            if (((d0 | d1) | (d2 | d3) | (d4 | d5) | (d6 | d7)) & 0x80) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let q0: u64 = (u64::from(d0) * 62 + u64::from(d1)) * BASE62_RADIX_SQ
                + (u64::from(d2) * 62 + u64::from(d3));
            let q1: u64 = (u64::from(d4) * 62 + u64::from(d5)) * BASE62_RADIX_SQ
                + (u64::from(d6) * 62 + u64::from(d7));
            return Ok(Self::from_u64(q0 * BASE62_RADIX_QUAD + q1));
        }
        if len == 7 {
            let p: *const u8 = bytes.as_ptr();
            let tbl: *const u8 = BASE62_DECODE.as_ptr();
            let (d0, d1, d2, d3, d4, d5, d6): (u8, u8, u8, u8, u8, u8, u8) = unsafe {
                (
                    *tbl.add(*p as usize),
                    *tbl.add(*p.add(1) as usize),
                    *tbl.add(*p.add(2) as usize),
                    *tbl.add(*p.add(3) as usize),
                    *tbl.add(*p.add(4) as usize),
                    *tbl.add(*p.add(5) as usize),
                    *tbl.add(*p.add(6) as usize),
                )
            };
            if (((d0 | d1) | (d2 | d3) | (d4 | d5) | d6) & 0x80) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let q0: u64 = (u64::from(d0) * 62 + u64::from(d1)) * BASE62_RADIX_SQ
                + (u64::from(d2) * 62 + u64::from(d3));
            let t1: u64 = (u64::from(d4) * 62 + u64::from(d5)) * 62 + u64::from(d6);
            return Ok(Self::from_u64(q0 * u64::from(BASE62_RADIX_CUBE) + t1));
        }
        if len == 6 {
            let (d0, d1, d2, d3, d4, d5): (u8, u8, u8, u8, u8, u8) = unsafe {
                let p: *const u8 = bytes.as_ptr();
                (
                    BASE62_DECODE[*p as usize],
                    BASE62_DECODE[*p.add(1) as usize],
                    BASE62_DECODE[*p.add(2) as usize],
                    BASE62_DECODE[*p.add(3) as usize],
                    BASE62_DECODE[*p.add(4) as usize],
                    BASE62_DECODE[*p.add(5) as usize],
                )
            };
            let bad: u8 = (d0 | d1) | (d2 | d3) | (d4 | d5);
            if (bad & 0x80) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let p0: u64 = u64::from(d0) * 62 + u64::from(d1);
            let p1: u64 = u64::from(d2) * 62 + u64::from(d3);
            let p2: u64 = u64::from(d4) * 62 + u64::from(d5);
            return Ok(Self::from_u64(
                (p0 * BASE62_RADIX_SQ + p1) * BASE62_RADIX_SQ + p2,
            ));
        }
        if len == 0 || len > BASE62_STACK_CAP {
            return Err(IdError::InvalidSnowflakeString);
        }
        let mut acc: u64 = 0;
        let mut bad: u8 = 0;
        let mut i: usize = 0;
        while i + 4 <= len {
            let d0: u8 = BASE62_DECODE[bytes[i] as usize];
            let d1: u8 = BASE62_DECODE[bytes[i + 1] as usize];
            let d2: u8 = BASE62_DECODE[bytes[i + 2] as usize];
            let d3: u8 = BASE62_DECODE[bytes[i + 3] as usize];
            bad |= (d0 | d1) | (d2 | d3);
            let hi: u64 = u64::from(d0) * 62 + u64::from(d1);
            let lo: u64 = u64::from(d2) * 62 + u64::from(d3);
            let quad: u64 = hi * BASE62_RADIX_SQ + lo;
            acc = acc.wrapping_mul(BASE62_RADIX_QUAD).wrapping_add(quad);
            i += 4;
        }
        if i + 2 <= len {
            let d0: u8 = BASE62_DECODE[bytes[i] as usize];
            let d1: u8 = BASE62_DECODE[bytes[i + 1] as usize];
            bad |= d0 | d1;
            let pair: u64 = u64::from(d0) * 62 + u64::from(d1);
            acc = acc.wrapping_mul(BASE62_RADIX_SQ).wrapping_add(pair);
            i += 2;
        }
        if i < len {
            let d: u8 = BASE62_DECODE[bytes[i] as usize];
            bad |= d;
            acc = acc.wrapping_mul(62).wrapping_add(u64::from(d));
        }
        if (bad & 0x80) != 0 {
            return Err(IdError::InvalidSnowflakeString);
        }
        Ok(Self::from_u64(acc))
    }
    /// Parses an 8-byte ASCII decimal chunk into `(value, invalid_mask)` using single-multiply SWAR folding.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Pointer to at least 8 readable bytes.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Parsed 8-digit integer and non-zero validation mask if any byte is not `'0'..='9'`.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn parse_8_digits_swar_raw(ptr: *const u8) -> (u64, u64) {
        let chunk: u64 = u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() });
        let digits: u64 = chunk.wrapping_sub(SWAR_ASCII_ZERO);
        let invalid: u64 = (chunk.wrapping_add(SWAR_ABOVE_NINE_BIAS) | digits) & SWAR_SIGN_BITS;
        let pairs: u64 = (digits.wrapping_mul(SWAR_PAIR_MUL) >> 8) & SWAR_PAIR_MASK;
        let quads: u64 = (pairs.wrapping_mul(SWAR_QUAD_MUL) >> 16) & SWAR_QUAD_MASK;
        let val: u64 = quads.wrapping_mul(SWAR_OCT_MUL) >> 32;
        (val, invalid)
    }

    /// Parses a base-10 unsigned 64-bit string into a [`SnowflakeId`] using 8-digit SWAR chunks.
    ///
    /// # Arguments
    ///
    /// - `&str` - Decimal string representation (`1..=20` ASCII digits).
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - Parsed Snowflake ID or `IdError::InvalidSnowflakeString`.
    #[inline(always)]
    pub fn parse(input: &str) -> Result<Self, IdError> {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if len == 0 || len > U64_MAX_DEC_LEN {
            return Err(IdError::InvalidSnowflakeString);
        }
        let ptr: *const u8 = bytes.as_ptr();
        let extra: usize = len.wrapping_sub(16);
        if extra < 4 {
            let (hi8, inv_hi): (u64, u64) =
                unsafe { Self::parse_8_digits_swar_raw(ptr.add(extra)) };
            let (lo8, inv_lo): (u64, u64) =
                unsafe { Self::parse_8_digits_swar_raw(ptr.add(extra + 8)) };
            let head_raw: u32 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() });
            let head_shift: u32 = ((4 - extra) << 3) as u32;
            let head_padded: u32 = ((u64::from(head_raw) << head_shift) as u32)
                | ((0x3030_3030u64 >> (32 - head_shift)) as u32);
            let head_dig: u32 = head_padded.wrapping_sub(0x3030_3030);
            let inv_head: u32 = (head_padded.wrapping_add(0x4646_4646) | head_dig) & 0x8080_8080;
            if ((inv_hi | inv_lo) | u64::from(inv_head)) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let head_pairs: u32 = (head_dig.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
            let prefix: u64 = u64::from((head_pairs.wrapping_mul(6_553_601) >> 16) & 0xFFFF);
            return Ok(Self::from_u64(prefix * POW10_16 + hi8 * POW10_8 + lo8));
        }
        if len == U64_MAX_DEC_LEN {
            let head_raw: u32 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() });
            let head_dig: u32 = head_raw.wrapping_sub(0x3030_3030);
            let inv_head: u32 = (head_raw.wrapping_add(0x4646_4646) | head_dig) & 0x8080_8080;
            let (mid8, inv_mid): (u64, u64) = unsafe { Self::parse_8_digits_swar_raw(ptr.add(4)) };
            let (lo8, inv_lo): (u64, u64) = unsafe { Self::parse_8_digits_swar_raw(ptr.add(12)) };
            if ((inv_mid | inv_lo) | u64::from(inv_head)) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let head_pairs: u32 = (head_dig.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
            let top4: u64 = u64::from((head_pairs.wrapping_mul(6_553_601) >> 16) & 0xFFFF);
            let tail16: u64 = mid8 * POW10_8 + lo8;
            if top4 > 1_844 || (top4 == 1_844 && tail16 > U64_MAX_TAIL16) {
                return Err(IdError::InvalidSnowflakeString);
            }
            return Ok(Self::from_u64(top4 * POW10_16 + tail16));
        }
        if len >= 8 {
            let (hi8, inv_hi): (u64, u64) = unsafe { Self::parse_8_digits_swar_raw(ptr) };
            if len == 8 {
                if inv_hi != 0 {
                    return Err(IdError::InvalidSnowflakeString);
                }
                return Ok(Self::from_u64(hi8));
            }
            let rem: usize = len - 8;
            let tail_raw: u64 =
                u64::from_le(unsafe { ptr.add(rem).cast::<u64>().read_unaligned() });
            let tail_dig: u64 = tail_raw.wrapping_sub(SWAR_ASCII_ZERO);
            let inv_tail: u64 =
                (tail_raw.wrapping_add(SWAR_ABOVE_NINE_BIAS) | tail_dig) & SWAR_SIGN_BITS;
            if (inv_hi | inv_tail) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let shift: u32 = ((8 - rem) << 3) as u32;
            let masked: u64 = tail_dig & (!0u64 << shift);
            let pairs: u64 = (masked.wrapping_mul(SWAR_PAIR_MUL) >> 8) & SWAR_PAIR_MASK;
            let quads: u64 = (pairs.wrapping_mul(SWAR_QUAD_MUL) >> 16) & SWAR_QUAD_MASK;
            let tail: u64 = quads.wrapping_mul(SWAR_OCT_MUL) >> 32;
            let pow: u64 = unsafe { *POW10_SWAR.get_unchecked(rem) };
            return Ok(Self::from_u64(hi8 * pow + tail));
        }
        if len >= 4 {
            let chunk0: u32 = u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() });
            let dig0: u32 = chunk0.wrapping_sub(0x3030_3030);
            let inv0: u32 = (dig0 | chunk0.wrapping_add(0x4646_4646)) & 0x8080_8080;
            if inv0 != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let pairs0: u32 = (dig0.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
            let acc: u64 = u64::from((pairs0.wrapping_mul(6_553_601) >> 16) & 0xFFFF);
            let rem: usize = len - 4;
            if rem == 0 {
                return Ok(Self::from_u64(acc));
            }
            let chunk1: u32 = u32::from_le(unsafe { ptr.add(rem).cast::<u32>().read_unaligned() });
            let dig1: u32 = chunk1.wrapping_sub(0x3030_3030);
            if ((dig1 | chunk1.wrapping_add(0x4646_4646)) & 0x8080_8080) != 0 {
                return Err(IdError::InvalidSnowflakeString);
            }
            let shift: u32 = ((4 - rem) << 3) as u32;
            let masked: u32 = dig1 & (!0u32 << shift);
            let pairs1: u32 = (masked.wrapping_mul(2561) >> 8) & 0x00FF_00FF;
            let tail: u64 = u64::from((pairs1.wrapping_mul(6_553_601) >> 16) & 0xFFFF);
            let pow: u64 = unsafe { *POW10_SWAR.get_unchecked(rem) };
            return Ok(Self::from_u64(acc * pow + tail));
        }
        let b0: u8 = unsafe { *ptr }.wrapping_sub(ASCII_ZERO_BYTE);
        let b1: u8 = unsafe { *ptr.add(len >> 1) }.wrapping_sub(ASCII_ZERO_BYTE);
        let b2: u8 = unsafe { *ptr.add(len - 1) }.wrapping_sub(ASCII_ZERO_BYTE);
        let mut bad: u8 = b0 | b0.wrapping_add(0x76);
        bad |= b1 | b1.wrapping_add(0x76);
        bad |= b2 | b2.wrapping_add(0x76);
        if (bad & 0x80) != 0 {
            return Err(IdError::InvalidSnowflakeString);
        }
        let d0: u64 = u64::from(b0);
        let d1: u64 = u64::from(b1);
        let d2: u64 = u64::from(b2);
        let acc: u64 = if len == 3 {
            d0 * 100 + d1 * 10 + d2
        } else if len == 2 {
            d0 * 10 + d2
        } else {
            d0
        };
        Ok(Self::from_u64(acc))
    }

    /// Packs four validated 16-digit NEON decimal vectors (`0..=9`) simultaneously into two `uint64x2_t` pairs.
    ///
    /// # Arguments
    ///
    /// - `(uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t)` - Four validated 16-digit vectors (`0..=9`).
    /// - `uint8x16_t` - Broadcast `10`.
    /// - `uint8x16_t` - Broadcast `100`.
    /// - `uint16x8_t` - Broadcast `10_000`.
    /// - `uint32x4_t` - Broadcast `100_000_000`.
    ///
    /// # Returns
    ///
    /// - `(uint64x2_t, uint64x2_t)` - Parsed 16-digit unsigned integers `([lo_a, lo_b], [lo_c, lo_d])`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn pack_4x16_digits_neon(
        digits: (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t),
        v10: uint8x16_t,
        v100: uint8x16_t,
        v10000: uint16x8_t,
        v10_8: uint32x4_t,
    ) -> (uint64x2_t, uint64x2_t) {
        let (da, db, dc, dd): (uint8x16_t, uint8x16_t, uint8x16_t, uint8x16_t) = digits;
        unsafe {
            let p_ab: uint8x16_t = vmlaq_u8(vuzp2q_u8(da, db), vuzp1q_u8(da, db), v10);
            let p_cd: uint8x16_t = vmlaq_u8(vuzp2q_u8(dc, dd), vuzp1q_u8(dc, dd), v10);
            let pe: uint8x16_t = vuzp1q_u8(p_ab, p_cd);
            let po: uint8x16_t = vuzp2q_u8(p_ab, p_cd);
            let quad_ab: uint16x8_t = vmlal_u8(
                vmovl_u8(vget_low_u8(po)),
                vget_low_u8(pe),
                vget_low_u8(v100),
            );
            let quad_cd: uint16x8_t = vmlal_high_u8(vmovl_high_u8(po), pe, v100);
            let qe: uint16x8_t = vuzp1q_u16(quad_ab, quad_cd);
            let qo: uint16x8_t = vuzp2q_u16(quad_ab, quad_cd);
            let oct_ab: uint32x4_t = vmlal_u16(
                vmovl_u16(vget_low_u16(qo)),
                vget_low_u16(qe),
                vget_low_u16(v10000),
            );
            let oct_cd: uint32x4_t = vmlal_high_u16(vmovl_high_u16(qo), qe, v10000);
            let oe: uint32x4_t = vuzp1q_u32(oct_ab, oct_cd);
            let oo: uint32x4_t = vuzp2q_u32(oct_ab, oct_cd);
            let lo_ab: uint64x2_t = vmlal_u32(
                vmovl_u32(vget_low_u32(oo)),
                vget_low_u32(oe),
                vget_low_u32(v10_8),
            );
            let lo_cd: uint64x2_t = vmlal_high_u32(vmovl_high_u32(oo), oe, v10_8);
            (lo_ab, lo_cd)
        }
    }

    /// Parses 4 leading `0..=3`-digit Snowflake prefixes simultaneously on ARM64 NEON from
    /// already-unbiased 4-byte heads (`dh`) and per-lane extra lengths (`0..=3`).
    ///
    /// # Arguments
    ///
    /// - `uint8x16_t` - Four packed 4-byte unbiased decimal digit prefixes (`head - '0'`).
    /// - `(usize, usize, usize, usize)` - Extra prefix digit counts `(ea, eb, ec, ed)` in `0..=3`.
    /// - `uint8x8_t` - Alternating `[100, 1, ...]` byte weight vector.
    /// - `uint16x4_t` - Broadcast `10` middle-digit weight vector.
    ///
    /// # Returns
    ///
    /// - `uint32x4_t` - Four parsed prefix integers in `0..=999`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn parse_prefixes_4_neon(
        dh: uint8x16_t,
        extras: (usize, usize, usize, usize),
        w100_1: uint8x8_t,
        w10_u16: uint16x4_t,
    ) -> uint32x4_t {
        unsafe {
            let sh_ab: u64 =
                (((4 - extras.0) << 3) as u64) | ((((4 - extras.1) << 3) as u64) << 32);
            let sh_cd: u64 =
                (((4 - extras.2) << 3) as u64) | ((((4 - extras.3) << 3) as u64) << 32);
            let shifts: int32x4_t =
                vreinterpretq_s32_u64(vcombine_u64(vcreate_u64(sh_ab), vcreate_u64(sh_cd)));
            let shifted: uint8x16_t =
                vreinterpretq_u8_u32(vshlq_u32(vreinterpretq_u32_u8(dh), shifts));
            let odd: uint8x8_t = vget_low_u8(vuzp2q_u8(shifted, shifted));
            let even: uint8x8_t = vget_low_u8(vuzp1q_u8(shifted, shifted));
            let d1_u16: uint16x4_t = vshr_n_u16::<8>(vreinterpret_u16_u8(even));
            let p02_u32: uint32x4_t = vpaddlq_u16(vmull_u8(odd, w100_1));
            vmlal_u16(p02_u32, d1_u16, w10_u16)
        }
    }

    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    /// Appends `0..=3` trailing ASCII decimal digits from `ptr[16..len]` onto `prefix16`.
    ///
    /// # Arguments
    ///
    /// - `*const u8` - Base string pointer with `16 <= len <= 19`.
    /// - `usize` - Total byte length in `16..=19`.
    /// - `u64` - Parsed value of the first 16 digits.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - Parsed Snowflake ID, or `None` if any tail byte is non-decimal.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn finish_tail_16_to_19(ptr: *const u8, len: usize, prefix16: u64) -> Option<Self> {
        let mut acc: u64 = prefix16;
        let mut pos: usize = 16;
        while pos < len {
            let d: u8 = unsafe { *ptr.add(pos) }.wrapping_sub(ASCII_ZERO_BYTE);
            if d > 9 {
                return None;
            }
            acc = acc * 10 + u64::from(d);
            pos += 1;
        }
        Some(Self::from_u64(acc))
    }

    /// Parses a slice of decimal Snowflake strings into `out` using runtime-dispatched x86_64 AVX2
    /// 4-way `vpmaddubsw`/`vpmaddwd` packing, mirroring the ARM64 NEON 4-way kernel.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Non-empty slice of string-like decimal inputs.
    /// - `&mut Vec<SnowflakeId>` - Cleared destination buffer with capacity `>= inputs.len()`.
    ///
    /// # Returns
    ///
    /// - `Result<(), IdError>` - `Ok(())` when all items parse cleanly, or the first parse error.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn parse_batch_avx2<S>(inputs: &[S], out: &mut Vec<SnowflakeId>) -> Result<(), IdError>
    where
        S: AsRef<str>,
    {
        let len: usize = inputs.len();
        let dst: *mut SnowflakeId = out.as_mut_ptr();
        let v30: __m256i = _mm256_set1_epi8(ASCII_ZERO_BYTE as i8);
        let v9: __m256i = _mm256_set1_epi8(9);
        let mul10: __m256i = _mm256_set1_epi16(0x010a);
        let mul100: __m256i = _mm256_set1_epi32(0x0001_0064);
        let mut quads_ab: [u32; 8] = [0u32; 8];
        let mut quads_cd: [u32; 8] = [0u32; 8];
        let mut idx: usize = 0;
        while idx + 3 < len {
            let ba: &[u8] = unsafe { inputs.get_unchecked(idx) }.as_ref().as_bytes();
            let bb: &[u8] = unsafe { inputs.get_unchecked(idx + 1) }.as_ref().as_bytes();
            let bc: &[u8] = unsafe { inputs.get_unchecked(idx + 2) }.as_ref().as_bytes();
            let bd: &[u8] = unsafe { inputs.get_unchecked(idx + 3) }.as_ref().as_bytes();
            let la: usize = ba.len();
            let lb: usize = bb.len();
            let lc: usize = bc.len();
            let ld: usize = bd.len();
            if ((la.wrapping_sub(16))
                | (lb.wrapping_sub(16))
                | (lc.wrapping_sub(16))
                | (ld.wrapping_sub(16)))
                >= 4
            {
                break;
            }
            let pa: *const u8 = ba.as_ptr();
            let pb: *const u8 = bb.as_ptr();
            let pc: *const u8 = bc.as_ptr();
            let pd: *const u8 = bd.as_ptr();
            let dab: __m256i = _mm256_sub_epi8(
                unsafe {
                    _mm256_set_m128i(
                        _mm_loadu_si128(pb.cast::<__m128i>()),
                        _mm_loadu_si128(pa.cast::<__m128i>()),
                    )
                },
                v30,
            );
            let dcd: __m256i = _mm256_sub_epi8(
                unsafe {
                    _mm256_set_m128i(
                        _mm_loadu_si128(pd.cast::<__m128i>()),
                        _mm_loadu_si128(pc.cast::<__m128i>()),
                    )
                },
                v30,
            );
            let bad: __m256i = _mm256_subs_epu8(_mm256_max_epu8(dab, dcd), v9);
            if _mm256_testz_si256(bad, bad) == 0 {
                break;
            }
            let qab: __m256i = _mm256_madd_epi16(_mm256_maddubs_epi16(dab, mul10), mul100);
            let qcd: __m256i = _mm256_madd_epi16(_mm256_maddubs_epi16(dcd, mul10), mul100);
            unsafe {
                _mm256_storeu_si256(quads_ab.as_mut_ptr().cast::<__m256i>(), qab);
                _mm256_storeu_si256(quads_cd.as_mut_ptr().cast::<__m256i>(), qcd);
            }
            let pre_a: u64 = (u64::from(quads_ab[0]) * 10_000 + u64::from(quads_ab[1]))
                * 100_000_000
                + (u64::from(quads_ab[2]) * 10_000 + u64::from(quads_ab[3]));
            let pre_b: u64 = (u64::from(quads_ab[4]) * 10_000 + u64::from(quads_ab[5]))
                * 100_000_000
                + (u64::from(quads_ab[6]) * 10_000 + u64::from(quads_ab[7]));
            let pre_c: u64 = (u64::from(quads_cd[0]) * 10_000 + u64::from(quads_cd[1]))
                * 100_000_000
                + (u64::from(quads_cd[2]) * 10_000 + u64::from(quads_cd[3]));
            let pre_d: u64 = (u64::from(quads_cd[4]) * 10_000 + u64::from(quads_cd[5]))
                * 100_000_000
                + (u64::from(quads_cd[6]) * 10_000 + u64::from(quads_cd[7]));
            let (Some(sa), Some(sb), Some(sc), Some(sd)): (
                Option<Self>,
                Option<Self>,
                Option<Self>,
                Option<Self>,
            ) = (
                unsafe { Self::finish_tail_16_to_19(pa, la, pre_a) },
                unsafe { Self::finish_tail_16_to_19(pb, lb, pre_b) },
                unsafe { Self::finish_tail_16_to_19(pc, lc, pre_c) },
                unsafe { Self::finish_tail_16_to_19(pd, ld, pre_d) },
            ) else {
                break;
            };
            unsafe {
                dst.add(idx).write(sa);
                dst.add(idx + 1).write(sb);
                dst.add(idx + 2).write(sc);
                dst.add(idx + 3).write(sd);
            }
            idx += 4;
        }
        while idx < len {
            let tail: SnowflakeId = Self::parse(unsafe { inputs.get_unchecked(idx) }.as_ref())?;
            unsafe {
                dst.add(idx).write(tail);
            }
            idx += 1;
        }
        unsafe {
            out.set_len(len);
        }
        Ok(())
    }

    /// Writes an 8-digit decimal integer (`0..99_999_999`) directly into `dst[0..8]` using 4-way pair lookups.
    ///
    /// # Arguments
    ///
    /// - `u32` - 8-digit unsigned integer (`< 100_000_000`).
    /// - `*mut u8` - Destination pointer with at least `8` writable bytes.
    #[inline(always)]
    unsafe fn write_8_digits_ptr(val: u32, dst: *mut u8) {
        let hi4: u32 = val / 10_000;
        let lo4: u32 = val - hi4 * 10_000;
        let p0: usize = ((hi4 * 5_243) >> 19) as usize;
        let p1: usize = (hi4 as usize) - p0 * 100;
        let p2: usize = ((lo4 * 5_243) >> 19) as usize;
        let p3: usize = (lo4 as usize) - p2 * 100;
        unsafe {
            let table: *const u16 = DEC_PAIRS_U16.as_ptr();
            let w0: u64 = u64::from(*table.add(p0));
            let w1: u64 = u64::from(*table.add(p1));
            let w2: u64 = u64::from(*table.add(p2));
            let w3: u64 = u64::from(*table.add(p3));
            #[cfg(target_endian = "little")]
            {
                let packed: u64 = w0 | (w1 << 16) | (w2 << 32) | (w3 << 48);
                dst.cast::<u64>().write_unaligned(packed);
            }
            #[cfg(target_endian = "big")]
            {
                let packed: u64 = (w0 << 48) | (w1 << 32) | (w2 << 16) | w3;
                dst.cast::<u64>().write_unaligned(packed);
            }
        }
    }

    /// Writes the 1..=4 leading decimal digits of `top` (`0..=9999`) into `dst` and returns digit length.
    ///
    /// # Arguments
    ///
    /// - `u32` - Leading decimal prefix (`0..=9999`).
    /// - `*mut u8` - Destination pointer with at least `4` writable bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII decimal digits written (`1..=4`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn write_top_digits_ptr(top: u32, dst: *mut u8) -> usize {
        if top >= 1_000 {
            let t_hi: usize = ((top * 5_243) >> 19) as usize;
            let t_lo: usize = (top as usize) - t_hi * 100;
            unsafe {
                let table: *const u16 = DEC_PAIRS_U16.as_ptr();
                dst.cast::<u16>().write_unaligned(*table.add(t_hi));
                dst.add(2).cast::<u16>().write_unaligned(*table.add(t_lo));
            }
            4
        } else if top >= 100 {
            let t_hi: usize = ((top * 5_243) >> 19) as usize;
            let t_lo: usize = (top as usize) - t_hi * 100;
            unsafe {
                dst.write(ASCII_ZERO_BYTE + (t_hi as u8));
                dst.add(1)
                    .cast::<u16>()
                    .write_unaligned(*DEC_PAIRS_U16.as_ptr().add(t_lo));
            }
            3
        } else if top >= 10 {
            unsafe {
                dst.cast::<u16>()
                    .write_unaligned(*DEC_PAIRS_U16.as_ptr().add(top as usize));
            }
            2
        } else {
            unsafe {
                dst.write(ASCII_ZERO_BYTE + (top as u8));
            }
            1
        }
    }

    /// Writes 1..=8 decimal digits of `value` (`0..100_000_000`) directly into `dst` without a stack buffer copy.
    ///
    /// # Arguments
    ///
    /// - `u32` - Unsigned value strictly less than `100_000_000`.
    /// - `*mut u8` - Destination pointer with at least `8` writable bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII decimal digits written (`1..=8`).
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn write_u32_up_to_8_ptr(value: u32, dst: *mut u8) -> usize {
        if value >= 10_000 {
            let top: u32 = value / 10_000;
            let rem: u32 = value - top * 10_000;
            let top_len: usize = unsafe { Self::write_top_digits_ptr(top, dst) };
            let r_hi: usize = ((rem * 5_243) >> 19) as usize;
            let r_lo: usize = (rem as usize) - r_hi * 100;
            unsafe {
                let table: *const u16 = DEC_PAIRS_U16.as_ptr();
                let tail: *mut u16 = dst.add(top_len).cast::<u16>();
                tail.write_unaligned(*table.add(r_hi));
                tail.add(1).write_unaligned(*table.add(r_lo));
            }
            return top_len + 4;
        }
        unsafe { Self::write_top_digits_ptr(value, dst) }
    }

    /// Formats `value` directly into `dst` (up to `U64_MAX_DEC_LEN` bytes) and returns the digit length.
    ///
    /// # Arguments
    ///
    /// - `u64` - Unsigned 64-bit Snowflake value.
    /// - `*mut u8` - Destination pointer with at least `U64_MAX_DEC_LEN` writable bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII decimal digits written (`1..=20`).
    #[inline(always)]
    unsafe fn format_u64_into_ptr(value: u64, dst: *mut u8) -> usize {
        if value >= 10_000_000_000_000_000 {
            let top: u32 = (value / 10_000_000_000_000_000) as u32;
            let q1: u64 = value / 100_000_000;
            let lo8: u32 = (value - q1 * 100_000_000) as u32;
            let mid8: u32 = (q1 - u64::from(top) * 100_000_000) as u32;
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            #[cfg(target_endian = "little")]
            let top_len: usize = unsafe {
                let packed: u64 = *TOP_DEC_LUT.get_unchecked(top as usize);
                dst.cast::<u32>().write_unaligned(packed as u32);
                (packed >> 32) as usize
            };
            #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
            #[cfg(not(all(target_arch = "x86_64", target_endian = "little")))]
            let top_len: usize = unsafe { Self::write_top_digits_ptr(top, dst) };
            unsafe {
                Self::write_8_digits_ptr(mid8, dst.add(top_len));
                Self::write_8_digits_ptr(lo8, dst.add(top_len + 8));
            }
            return top_len + 16;
        }
        if value >= 100_000_000 {
            let hi: u32 = (value / 100_000_000) as u32;
            let lo8: u32 = (value - u64::from(hi) * 100_000_000) as u32;
            let hi_len: usize = unsafe { Self::write_u32_up_to_8_ptr(hi, dst) };
            unsafe {
                Self::write_8_digits_ptr(lo8, dst.add(hi_len));
            }
            return hi_len + 8;
        }
        unsafe { Self::write_u32_up_to_8_ptr(value as u32, dst) }
    }

    /// Formats this Snowflake ID into a caller-supplied 20-byte ASCII stack buffer with zero allocation.
    ///
    /// # Arguments
    ///
    /// - `&mut [u8; U64_MAX_DEC_LEN]` - Destination fixed-size ASCII byte array.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of ASCII decimal digits written at `dst[..len]` (`1..=20`).
    #[inline(always)]
    pub fn format_into(self, dst: &mut [u8; U64_MAX_DEC_LEN]) -> usize {
        unsafe { Self::format_u64_into_ptr(self.as_u64(), dst.as_mut_ptr()) }
    }

    /// Converts two 16-digit `(mid8, lo8)` pairs into two 16-byte ASCII NEON vectors with zero LUT lookups.
    ///
    /// # Arguments
    ///
    /// - `(u64, u64)` - Packed `(lo8 << 32) | mid8` words for ID `a` and ID `b`.
    /// - `(int32x4_t, uint32x4_t)` - Broadcast `(NEON_DIV_10000_MAGIC, 10_000)` vectors.
    /// - `(int16x8_t, uint16x8_t)` - Broadcast `(NEON_DIV_100_MAGIC, 100)` vectors.
    /// - `(int16x8_t, uint16x8_t, uint8x16_t)` - Broadcast `(NEON_DIV_10_MAGIC, 10, b'0')` vectors.
    ///
    /// # Returns
    ///
    /// - `(uint8x16_t, uint8x16_t)` - Lower 16 ASCII decimal digits for ID `a` and ID `b`.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn format_16_digits_pair_neon(
        packed: (u64, u64),
        div10000: (int32x4_t, uint32x4_t),
        div100: (int16x8_t, uint16x8_t),
        div10: (int16x8_t, uint16x8_t, uint8x16_t),
    ) -> (uint8x16_t, uint8x16_t) {
        let (packed_a, packed_b): (u64, u64) = packed;
        let (m10000, v10000): (int32x4_t, uint32x4_t) = div10000;
        let (m100, v100): (int16x8_t, uint16x8_t) = div100;
        let (m10, v10, v30): (int16x8_t, uint16x8_t, uint8x16_t) = div10;
        unsafe {
            let v8: uint32x4_t =
                vreinterpretq_u32_u64(vcombine_u64(vcreate_u64(packed_a), vcreate_u64(packed_b)));
            let hi4: uint32x4_t = vshrq_n_u32::<13>(vreinterpretq_u32_s32(vqdmulhq_s32(
                vreinterpretq_s32_u32(v8),
                m10000,
            )));
            let lo4: uint32x4_t = vmlsq_u32(v8, hi4, v10000);
            let chunks4: uint16x8_t =
                vtrn1q_u16(vreinterpretq_u16_u32(hi4), vreinterpretq_u16_u32(lo4));
            let p_hi: uint16x8_t = vshrq_n_u16::<4>(vreinterpretq_u16_s16(vqdmulhq_s16(
                vreinterpretq_s16_u16(chunks4),
                m100,
            )));
            let p_lo: uint16x8_t = vmlsq_u16(chunks4, p_hi, v100);
            let pairs_a: uint16x8_t = vzip1q_u16(p_hi, p_lo);
            let pairs_b: uint16x8_t = vzip2q_u16(p_hi, p_lo);
            let tens_a: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_s16(vreinterpretq_s16_u16(pairs_a), m10));
            let tens_b: uint16x8_t =
                vreinterpretq_u16_s16(vqdmulhq_s16(vreinterpretq_s16_u16(pairs_b), m10));
            let ones_a: uint16x8_t = vmlsq_u16(pairs_a, tens_a, v10);
            let ones_b: uint16x8_t = vmlsq_u16(pairs_b, tens_b, v10);
            let ascii_a: uint8x16_t =
                vaddq_u8(vreinterpretq_u8_u16(vsliq_n_u16::<8>(tens_a, ones_a)), v30);
            let ascii_b: uint8x16_t =
                vaddq_u8(vreinterpretq_u8_u16(vsliq_n_u16::<8>(tens_b, ones_b)), v30);
            (ascii_a, ascii_b)
        }
    }

    /// Formats a slice of Snowflake IDs on ARM64 NEON via 4-way ILP vectorized reciprocal division
    /// (`vqdmulhq_s32` / `vqdmulhq_s16` / `vsliq_n_u16`), writing `<id>\n` lines with zero LUT lookups.
    ///
    /// # Arguments
    ///
    /// - `&[SnowflakeId]` - Non-empty slice of Snowflake IDs to format.
    /// - `*mut u8` - Destination pointer with at least `ids.len() * (U64_MAX_DEC_LEN + 1)` writable bytes.
    ///
    /// # Returns
    ///
    /// - `*mut u8` - End cursor pointer after the final written newline byte.
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    unsafe fn format_batch_neon(ids: &[SnowflakeId], mut cursor: *mut u8) -> *mut u8 {
        unsafe {
            let m10000: int32x4_t = vdupq_n_s32(NEON_DIV_10000_MAGIC);
            let v10000: uint32x4_t = vdupq_n_u32(10_000);
            let m100: int16x8_t = vdupq_n_s16(NEON_DIV_100_MAGIC);
            let v100: uint16x8_t = vdupq_n_u16(100);
            let m10: int16x8_t = vdupq_n_s16(NEON_DIV_10_MAGIC);
            let v10: uint16x8_t = vdupq_n_u16(10);
            let v30: uint8x16_t = vdupq_n_u8(ASCII_ZERO_BYTE);
            let len: usize = ids.len();
            let mut idx: usize = 0;
            while idx + 3 < len {
                let a: u64 = ids.get_unchecked(idx).as_u64();
                let b: u64 = ids.get_unchecked(idx + 1).as_u64();
                let c: u64 = ids.get_unchecked(idx + 2).as_u64();
                let d: u64 = ids.get_unchecked(idx + 3).as_u64();
                if (a >= POW10_16) & (b >= POW10_16) & (c >= POW10_16) & (d >= POW10_16) {
                    let q1_a: u64 = a / POW10_8;
                    let top_a: u32 = (a / POW10_16) as u32;
                    let lo8_a: u64 = a - q1_a * POW10_8;
                    let mid8_a: u64 = q1_a - u64::from(top_a) * POW10_8;
                    let q1_b: u64 = b / POW10_8;
                    let top_b: u32 = (b / POW10_16) as u32;
                    let lo8_b: u64 = b - q1_b * POW10_8;
                    let mid8_b: u64 = q1_b - u64::from(top_b) * POW10_8;
                    let q1_c: u64 = c / POW10_8;
                    let top_c: u32 = (c / POW10_16) as u32;
                    let lo8_c: u64 = c - q1_c * POW10_8;
                    let mid8_c: u64 = q1_c - u64::from(top_c) * POW10_8;
                    let q1_d: u64 = d / POW10_8;
                    let top_d: u32 = (d / POW10_16) as u32;
                    let lo8_d: u64 = d - q1_d * POW10_8;
                    let mid8_d: u64 = q1_d - u64::from(top_d) * POW10_8;
                    let (ascii_a, ascii_b): (uint8x16_t, uint8x16_t) =
                        Self::format_16_digits_pair_neon(
                            (mid8_a | (lo8_a << 32), mid8_b | (lo8_b << 32)),
                            (m10000, v10000),
                            (m100, v100),
                            (m10, v10, v30),
                        );
                    let (ascii_c, ascii_d): (uint8x16_t, uint8x16_t) =
                        Self::format_16_digits_pair_neon(
                            (mid8_c | (lo8_c << 32), mid8_d | (lo8_d << 32)),
                            (m10000, v10000),
                            (m100, v100),
                            (m10, v10, v30),
                        );
                    let lut: *const u64 = TOP_DEC_LUT.as_ptr();
                    let ta: u64 = *lut.add(top_a as usize);
                    let tb: u64 = *lut.add(top_b as usize);
                    let tc: u64 = *lut.add(top_c as usize);
                    let td: u64 = *lut.add(top_d as usize);
                    let len_a: usize = (ta >> 32) as usize;
                    let len_b: usize = (tb >> 32) as usize;
                    let len_c: usize = (tc >> 32) as usize;
                    let len_d: usize = (td >> 32) as usize;
                    let ptr_a: *mut u8 = cursor;
                    let ptr_b: *mut u8 = ptr_a.add(len_a + 17);
                    let ptr_c: *mut u8 = ptr_b.add(len_b + 17);
                    let ptr_d: *mut u8 = ptr_c.add(len_c + 17);
                    cursor = ptr_d.add(len_d + 17);
                    ptr_a.cast::<u32>().write_unaligned(ta as u32);
                    vst1q_u8(ptr_a.add(len_a), ascii_a);
                    ptr_a.add(len_a + 16).write(b'\n');
                    ptr_b.cast::<u32>().write_unaligned(tb as u32);
                    vst1q_u8(ptr_b.add(len_b), ascii_b);
                    ptr_b.add(len_b + 16).write(b'\n');
                    ptr_c.cast::<u32>().write_unaligned(tc as u32);
                    vst1q_u8(ptr_c.add(len_c), ascii_c);
                    ptr_c.add(len_c + 16).write(b'\n');
                    ptr_d.cast::<u32>().write_unaligned(td as u32);
                    vst1q_u8(ptr_d.add(len_d), ascii_d);
                    ptr_d.add(len_d + 16).write(b'\n');
                    idx += 4;
                    continue;
                }
                break;
            }
            while idx < len {
                let id: u64 = ids.get_unchecked(idx).as_u64();
                let n: usize = Self::format_u64_into_ptr(id, cursor);
                cursor.add(n).write(b'\n');
                cursor = cursor.add(n + 1);
                idx += 1;
            }
        }
        cursor
    }

    /// Splits one `>= 10^16` Snowflake ID into `(top_1_to_4_digits, packed_4x_u16_chunks)`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Snowflake ID guaranteed `>= POW10_16`.
    ///
    /// # Returns
    ///
    /// - `(u32, i64)` - Leading `1..=4` digits (`1..=1844`) and four little-endian `u16` chunks (`0..=9999`).
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn split_16_tail_chunks(v: u64) -> (u32, i64) {
        let q1: u64 = v / POW10_8;
        let lo8: u32 = (v - q1 * POW10_8) as u32;
        let top: u32 = (v / POW10_16) as u32;
        let mid8: u32 = (q1 - u64::from(top) * POW10_8) as u32;
        let mhi: u64 = u64::from(mid8 / 10_000);
        let mlo: u64 = u64::from(mid8) - mhi * 10_000;
        let lhi: u64 = u64::from(lo8 / 10_000);
        let llo: u64 = u64::from(lo8) - lhi * 10_000;
        let packed: i64 = (mhi | (mlo << 16) | (lhi << 32) | (llo << 48)) as i64;
        (top, packed)
    }

    /// Formats a slice of Snowflake IDs on x86_64 AVX2 via 4-way vectorized `_mm256_mulhi_epu16`
    /// reciprocal division with zero cross-lane shuffles and zero LUT lookups.
    ///
    /// # Arguments
    ///
    /// - `&[SnowflakeId]` - Non-empty slice of Snowflake IDs to format.
    /// - `*mut u8` - Destination pointer with at least `ids.len() * (U64_MAX_DEC_LEN + 1)` writable bytes.
    ///
    /// # Returns
    ///
    /// - `*mut u8` - End cursor pointer after the final written newline byte.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[target_feature(enable = "avx2")]
    unsafe fn format_batch_avx2(ids: &[SnowflakeId], mut cursor: *mut u8) -> *mut u8 {
        let m100: __m256i = _mm256_set1_epi16(AVX2_DIV_100_MAGIC);
        let v100: __m256i = _mm256_set1_epi16(100);
        let m10: __m256i = _mm256_set1_epi16(AVX2_DIV_10_MAGIC);
        let v10: __m256i = _mm256_set1_epi16(10);
        let v30: __m256i = _mm256_set1_epi8(ASCII_ZERO_BYTE as i8);
        let len: usize = ids.len();
        let mut idx: usize = 0;
        while idx + 3 < len {
            let a: u64 = unsafe { ids.get_unchecked(idx) }.as_u64();
            let b: u64 = unsafe { ids.get_unchecked(idx + 1) }.as_u64();
            let c: u64 = unsafe { ids.get_unchecked(idx + 2) }.as_u64();
            let d: u64 = unsafe { ids.get_unchecked(idx + 3) }.as_u64();
            if (a >= POW10_16) & (b >= POW10_16) & (c >= POW10_16) & (d >= POW10_16) {
                let (top_a, qa): (u32, i64) = Self::split_16_tail_chunks(a);
                let (top_b, qb): (u32, i64) = Self::split_16_tail_chunks(b);
                let (top_c, qc): (u32, i64) = Self::split_16_tail_chunks(c);
                let (top_d, qd): (u32, i64) = Self::split_16_tail_chunks(d);
                let chunks: __m256i = _mm256_set_epi64x(qd, qc, qb, qa);
                let p_hi: __m256i = _mm256_srli_epi16(_mm256_mulhi_epu16(chunks, m100), 6);
                let p_lo: __m256i = _mm256_sub_epi16(chunks, _mm256_mullo_epi16(p_hi, v100));
                let pairs_ac: __m256i = _mm256_unpacklo_epi16(p_hi, p_lo);
                let pairs_bd: __m256i = _mm256_unpackhi_epi16(p_hi, p_lo);
                let tens_ac: __m256i = _mm256_mulhi_epu16(pairs_ac, m10);
                let ones_ac: __m256i = _mm256_sub_epi16(pairs_ac, _mm256_mullo_epi16(tens_ac, v10));
                let ascii_ac: __m256i =
                    _mm256_add_epi8(_mm256_or_si256(tens_ac, _mm256_slli_epi16(ones_ac, 8)), v30);
                let tens_bd: __m256i = _mm256_mulhi_epu16(pairs_bd, m10);
                let ones_bd: __m256i = _mm256_sub_epi16(pairs_bd, _mm256_mullo_epi16(tens_bd, v10));
                let ascii_bd: __m256i =
                    _mm256_add_epi8(_mm256_or_si256(tens_bd, _mm256_slli_epi16(ones_bd, 8)), v30);
                unsafe {
                    let top_lut: *const u64 = TOP_DEC_LUT.as_ptr();
                    let pa: u64 = *top_lut.add(top_a as usize);
                    cursor.cast::<u32>().write_unaligned(pa as u32);
                    let len_a: usize = (pa >> 32) as usize;
                    _mm_storeu_si128(
                        cursor.add(len_a).cast::<__m128i>(),
                        _mm256_castsi256_si128(ascii_ac),
                    );
                    cursor.add(len_a + 16).write(b'\n');
                    cursor = cursor.add(len_a + 17);
                    let pb: u64 = *top_lut.add(top_b as usize);
                    cursor.cast::<u32>().write_unaligned(pb as u32);
                    let len_b: usize = (pb >> 32) as usize;
                    _mm_storeu_si128(
                        cursor.add(len_b).cast::<__m128i>(),
                        _mm256_castsi256_si128(ascii_bd),
                    );
                    cursor.add(len_b + 16).write(b'\n');
                    cursor = cursor.add(len_b + 17);
                    let pc: u64 = *top_lut.add(top_c as usize);
                    cursor.cast::<u32>().write_unaligned(pc as u32);
                    let len_c: usize = (pc >> 32) as usize;
                    _mm_storeu_si128(
                        cursor.add(len_c).cast::<__m128i>(),
                        _mm256_extracti128_si256::<1>(ascii_ac),
                    );
                    cursor.add(len_c + 16).write(b'\n');
                    cursor = cursor.add(len_c + 17);
                    let pd: u64 = *top_lut.add(top_d as usize);
                    cursor.cast::<u32>().write_unaligned(pd as u32);
                    let len_d: usize = (pd >> 32) as usize;
                    _mm_storeu_si128(
                        cursor.add(len_d).cast::<__m128i>(),
                        _mm256_extracti128_si256::<1>(ascii_bd),
                    );
                    cursor.add(len_d + 16).write(b'\n');
                    cursor = cursor.add(len_d + 17);
                }
                idx += 4;
                continue;
            }
            break;
        }
        while idx < len {
            let id: u64 = unsafe { ids.get_unchecked(idx) }.as_u64();
            unsafe {
                let n: usize = Self::format_u64_into_ptr(id, cursor);
                cursor.add(n).write(b'\n');
                cursor = cursor.add(n + 1);
            }
            idx += 1;
        }
        cursor
    }

    /// Returns `true` when the active x86_64 CPU supports AVX2 instructions at runtime.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether AVX2 batch kernels may execute on this host.
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn has_avx2() -> bool {
        is_x86_feature_detected!("avx2")
    }

    /// Formats a slice of Snowflake IDs into newline-delimited decimal ASCII bytes in `out` with a single reserve.
    ///
    /// # Arguments
    ///
    /// - `&[SnowflakeId]` - Slice of Snowflake IDs to format.
    /// - `&mut Vec<u8>` - Reusable byte buffer cleared and populated with `<id>\n` lines.
    #[inline]
    pub fn format_batch_into(ids: &[SnowflakeId], out: &mut Vec<u8>) {
        out.clear();
        let len: usize = ids.len();
        if len == 0 {
            return;
        }
        out.reserve(len * (U64_MAX_DEC_LEN + 1));
        let base: *mut u8 = out.as_mut_ptr();
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        let cursor: *mut u8 = unsafe { Self::format_batch_neon(ids, base) };
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        let cursor: *mut u8 = if Self::has_avx2() {
            unsafe { Self::format_batch_avx2(ids, base) }
        } else {
            let mut ptr: *mut u8 = base;
            let mut idx: usize = 0;
            while idx < len {
                let id: u64 = unsafe { ids.get_unchecked(idx) }.as_u64();
                unsafe {
                    let n: usize = Self::format_u64_into_ptr(id, ptr);
                    ptr.add(n).write(b'\n');
                    ptr = ptr.add(n + 1);
                }
                idx += 1;
            }
            ptr
        };
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        #[cfg(not(all(target_arch = "x86_64", not(debug_assertions))))]
        let cursor: *mut u8 = {
            let mut ptr: *mut u8 = base;
            let mut idx: usize = 0;
            while idx < len {
                let id: u64 = unsafe { ids.get_unchecked(idx) }.as_u64();
                unsafe {
                    let n: usize = Self::format_u64_into_ptr(id, ptr);
                    ptr.add(n).write(b'\n');
                    ptr = ptr.add(n + 1);
                }
                idx += 1;
            }
            ptr
        };
        let written: usize = (cursor as usize) - (base as usize);
        unsafe {
            out.set_len(written);
        }
    }

    /// Parses a slice of decimal Snowflake strings into `out` with 4-way NEON/SWAR vectorization and direct writes.
    ///
    /// # Arguments
    ///
    /// - `&[S]` - Slice of string-like decimal inputs.
    /// - `&mut Vec<SnowflakeId>` - Reusable output buffer cleared and populated in input order.
    ///
    /// # Returns
    ///
    /// - `Result<(), IdError>` - `Ok(())` when all items parse cleanly, or the first parse error.
    #[inline]
    pub fn parse_batch_into<S>(inputs: &[S], out: &mut Vec<SnowflakeId>) -> Result<(), IdError>
    where
        S: AsRef<str>,
    {
        out.clear();
        let len: usize = inputs.len();
        if len == 0 {
            return Ok(());
        }
        out.reserve(len);
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        if Self::has_avx2() {
            return unsafe { Self::parse_batch_avx2(inputs, out) };
        }
        let dst: *mut SnowflakeId = out.as_mut_ptr();
        let mut idx: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let v30: uint8x16_t = vdupq_n_u8(ASCII_ZERO_BYTE);
            let v10: uint8x16_t = vdupq_n_u8(10);
            let v100: uint8x16_t = vdupq_n_u8(100);
            let v10000: uint16x8_t = vdupq_n_u16(10_000);
            let v10_8: uint32x4_t = vdupq_n_u32(POW10_8 as u32);
            let p16_hi: uint32x2_t = vdup_n_u32((POW10_16 >> 32) as u32);
            let p16_lo: uint32x2_t = vdup_n_u32(POW10_16 as u32);
            let w100_1: uint8x8_t = vreinterpret_u8_u16(vdup_n_u16(0x0164));
            let w10_u16: uint16x4_t = vdup_n_u16(10);
            while idx + 3 < len {
                let ba: &[u8] = inputs.get_unchecked(idx).as_ref().as_bytes();
                let bb: &[u8] = inputs.get_unchecked(idx + 1).as_ref().as_bytes();
                let bc: &[u8] = inputs.get_unchecked(idx + 2).as_ref().as_bytes();
                let bd: &[u8] = inputs.get_unchecked(idx + 3).as_ref().as_bytes();
                let la: usize = ba.len();
                let lb: usize = bb.len();
                let lc: usize = bc.len();
                let ld: usize = bd.len();
                let ea: usize = la.wrapping_sub(16);
                let eb: usize = lb.wrapping_sub(16);
                let ec: usize = lc.wrapping_sub(16);
                let ed: usize = ld.wrapping_sub(16);
                if ((ea | eb) | (ec | ed)) >= 4 {
                    break;
                }
                let pa: *const u8 = ba.as_ptr();
                let pb: *const u8 = bb.as_ptr();
                let pc: *const u8 = bc.as_ptr();
                let pd: *const u8 = bd.as_ptr();
                let ha: u32 = pa.cast::<u32>().read_unaligned();
                let hb: u32 = pb.cast::<u32>().read_unaligned();
                let hc: u32 = pc.cast::<u32>().read_unaligned();
                let hd: u32 = pd.cast::<u32>().read_unaligned();
                let heads: uint8x16_t = vreinterpretq_u8_u64(vcombine_u64(
                    vcreate_u64(u64::from(ha) | (u64::from(hb) << 32)),
                    vcreate_u64(u64::from(hc) | (u64::from(hd) << 32)),
                ));
                let dh: uint8x16_t = vsubq_u8(heads, v30);
                let da: uint8x16_t = vsubq_u8(vld1q_u8(pa.add(ea)), v30);
                let db: uint8x16_t = vsubq_u8(vld1q_u8(pb.add(eb)), v30);
                let dc: uint8x16_t = vsubq_u8(vld1q_u8(pc.add(ec)), v30);
                let dd: uint8x16_t = vsubq_u8(vld1q_u8(pd.add(ed)), v30);
                if vmaxvq_u8(vmaxq_u8(vmaxq_u8(vmaxq_u8(da, db), vmaxq_u8(dc, dd)), dh)) > 9 {
                    break;
                }
                let (lo_ab, lo_cd): (uint64x2_t, uint64x2_t) =
                    Self::pack_4x16_digits_neon((da, db, dc, dd), v10, v100, v10000, v10_8);
                let pref: uint32x4_t =
                    Self::parse_prefixes_4_neon(dh, (ea, eb, ec, ed), w100_1, w10_u16);
                let pref_ab: uint32x2_t = vget_low_u32(pref);
                let pref_cd: uint32x2_t = vget_high_u32(pref);
                let hi_ab: uint64x2_t = vshlq_n_u64::<32>(vmull_u32(pref_ab, p16_hi));
                let hi_cd: uint64x2_t = vshlq_n_u64::<32>(vmull_u32(pref_cd, p16_hi));
                let res_ab: uint64x2_t =
                    vaddq_u64(vaddq_u64(lo_ab, vmull_u32(pref_ab, p16_lo)), hi_ab);
                let res_cd: uint64x2_t =
                    vaddq_u64(vaddq_u64(lo_cd, vmull_u32(pref_cd, p16_lo)), hi_cd);
                vst1q_u64(dst.add(idx).cast::<u64>(), res_ab);
                vst1q_u64(dst.add(idx + 2).cast::<u64>(), res_cd);
                idx += 4;
            }
        }
        #[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
        while idx + 3 < len {
            let a: SnowflakeId = Self::parse(unsafe { inputs.get_unchecked(idx) }.as_ref())?;
            let b: SnowflakeId = Self::parse(unsafe { inputs.get_unchecked(idx + 1) }.as_ref())?;
            let c: SnowflakeId = Self::parse(unsafe { inputs.get_unchecked(idx + 2) }.as_ref())?;
            let d: SnowflakeId = Self::parse(unsafe { inputs.get_unchecked(idx + 3) }.as_ref())?;
            unsafe {
                dst.add(idx).write(a);
                dst.add(idx + 1).write(b);
                dst.add(idx + 2).write(c);
                dst.add(idx + 3).write(d);
            }
            idx += 4;
        }
        while idx < len {
            let tail: SnowflakeId = Self::parse(unsafe { inputs.get_unchecked(idx) }.as_ref())?;
            unsafe {
                dst.add(idx).write(tail);
            }
            idx += 1;
        }
        unsafe {
            out.set_len(len);
        }
        Ok(())
    }
}

/// Converts [`SnowflakeId`] into `u64`.
impl From<SnowflakeId> for u64 {
    /// Extracts the underlying 64-bit value.
    ///
    /// # Arguments
    ///
    /// - `SnowflakeId` - Source Snowflake identifier.
    ///
    /// # Returns
    ///
    /// - `u64` - Underlying 64-bit integer.
    #[inline(always)]
    fn from(id: SnowflakeId) -> Self {
        id.as_u64()
    }
}

/// Converts `u64` into [`SnowflakeId`].
impl From<u64> for SnowflakeId {
    /// Wraps a raw 64-bit integer.
    ///
    /// # Arguments
    ///
    /// - `u64` - Raw 64-bit integer.
    ///
    /// # Returns
    ///
    /// - `Self` - Typed Snowflake identifier.
    #[inline(always)]
    fn from(raw: u64) -> Self {
        Self::from_u64(raw)
    }
}

/// Formats [`SnowflakeId`] as a base-10 integer string.
impl fmt::Display for SnowflakeId {
    /// Writes the decimal representation of the Snowflake ID using 2-digit stack pair lookups.
    ///
    /// # Arguments
    ///
    /// - `&mut fmt::Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    #[inline(always)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buf: MaybeUninit<[u8; U64_MAX_DEC_LEN]> = MaybeUninit::uninit();
        let ptr: *mut u8 = buf.as_mut_ptr().cast::<u8>();
        let len: usize = unsafe { Self::format_u64_into_ptr(self.as_u64(), ptr) };
        let text: &str = unsafe { from_utf8_unchecked(slice::from_raw_parts(ptr, len)) };
        f.write_str(text)
    }
}

/// Parses a base-10 string into a [`SnowflakeId`].
impl FromStr for SnowflakeId {
    type Err = IdError;

    /// Parses a decimal string into a [`SnowflakeId`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Decimal string representation.
    ///
    /// # Returns
    ///
    /// - `Result<Self, Self::Err>` - Parsed Snowflake ID or error.
    #[inline(always)]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Lock-free ID generation methods for [`SnowflakeGenerator`].
impl SnowflakeGenerator {
    /// Creates a new generator with the default custom epoch (`2020-01-01T00:00:00Z`).
    ///
    /// # Arguments
    ///
    /// - `u16` - Unique node identifier in `0..=1023`.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The ready generator or `IdError::NodeIdOutOfRange`.
    pub fn new(node_id: u16) -> Result<Self, IdError> {
        Self::with_epoch(node_id, DEFAULT_SNOWFLAKE_EPOCH_MS)
    }

    /// Creates a new generator with an explicit custom epoch in Unix milliseconds.
    ///
    /// # Arguments
    ///
    /// - `u16` - Unique node identifier in `0..=1023`.
    /// - `u64` - Custom epoch in Unix milliseconds.
    ///
    /// # Returns
    ///
    /// - `Result<Self, IdError>` - The ready generator or `IdError::NodeIdOutOfRange`.
    pub fn with_epoch(node_id: u16, epoch_ms: u64) -> Result<Self, IdError> {
        if node_id > MAX_NODE_ID {
            return Err(IdError::NodeIdOutOfRange);
        }
        let shifted_node: u64 = ((node_id as u64) & NODE_MASK) << SEQUENCE_BITS;
        let instance_id: u64 = NEXT_GENERATOR_ID.fetch_add(1, Ordering::Relaxed);
        Ok(Self {
            epoch_ms,
            node_id,
            shifted_node,
            instance_id,
            state: PaddedAtomicU64 {
                inner: AtomicU64::new(0),
            },
        })
    }

    /// Returns the configured custom epoch in Unix milliseconds.
    ///
    /// # Returns
    ///
    /// - `u64` - Custom epoch timestamp in milliseconds.
    #[inline(always)]
    pub fn get_epoch_ms(&self) -> u64 {
        let Self { epoch_ms, .. } = self;
        *epoch_ms
    }

    /// Returns the configured 10-bit node identifier.
    ///
    /// # Returns
    ///
    /// - `u16` - Node identifier (`0..=1023`).
    #[inline(always)]
    pub fn get_node_id(&self) -> u16 {
        let Self { node_id, .. } = self;
        *node_id
    }

    /// Attempts to consume one pre-composed Snowflake ID from the per-thread 2-slot lease cache.
    ///
    /// # Arguments
    ///
    /// - `&mut ThreadIdCache` - Unified thread-local clock and lease cache.
    /// - `u64` - Unique generator instance identity.
    /// - `u64` - Current Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Pre-composed 64-bit Snowflake ID on hit, or `None` on miss.
    #[cfg_attr(not(debug_assertions), inline(always))]
    #[cfg_attr(debug_assertions, inline)]
    fn take_lease_slot(cache: &mut ThreadIdCache, gen_id: u64, now_unix_ms: u64) -> Option<u64> {
        if cache.sf_slot0.0 == gen_id
            && cache.sf_slot0.1 < cache.sf_slot0.2
            && now_unix_ms <= cache.sf_slot0.3
        {
            let id: u64 = cache.sf_slot0.1;
            cache.sf_slot0.1 = id + 1;
            return Some(id);
        }
        if cache.sf_slot1.0 == gen_id
            && cache.sf_slot1.1 < cache.sf_slot1.2
            && now_unix_ms <= cache.sf_slot1.3
        {
            let id: u64 = cache.sf_slot1.1;
            cache.sf_slot1.1 = id + 1;
            swap(&mut cache.sf_slot0, &mut cache.sf_slot1);
            return Some(id);
        }
        None
    }

    /// Generates the next strictly monotonic 64-bit Snowflake ID using wall-clock time.
    ///
    /// Uses a single lock-free `AtomicU64` compare-exchange loop; clock rollbacks or
    /// intra-millisecond sequence exhaustion advance the logical millisecond monotonically
    /// without blocking or panicking.
    ///
    /// # Returns
    ///
    /// - `SnowflakeId` - A unique, strictly increasing Snowflake identifier.
    #[inline(always)]
    pub fn next_id(&self) -> SnowflakeId {
        let Self {
            epoch_ms,
            instance_id,
            ..
        } = self;
        let gen_id: u64 = *instance_id;
        let (hit, now_unix_ms): (Option<u64>, u64) =
            THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
                let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
                let now_unix_ms: u64 = current_unix_ms_in_cache(cache);
                (
                    Self::take_lease_slot(cache, gen_id, now_unix_ms),
                    now_unix_ms,
                )
            });
        if let Some(raw) = hit {
            return SnowflakeId::from_u64(raw);
        }
        let rel_now: u64 = now_unix_ms.saturating_sub(*epoch_ms) & TIMESTAMP_MASK;
        self.next_id_at_slow(rel_now, gen_id)
    }

    /// Generates `count` strictly monotonic Snowflake IDs using the current wall clock.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of identifiers to generate.
    ///
    /// # Returns
    ///
    /// - `Vec<SnowflakeId>` - Strictly increasing Snowflake IDs.
    pub fn next_batch(&self, count: usize) -> Vec<SnowflakeId> {
        let mut out: Vec<SnowflakeId> = Vec::with_capacity(count);
        self.next_batch_into(count, &mut out);
        out
    }

    /// Atomically reserves `count` consecutive `(timestamp, sequence)` slots in one CAS.
    ///
    /// # Arguments
    ///
    /// - `&AtomicU64` - Shared packed `(timestamp << 12) | sequence` state cell.
    /// - `u64` - Masked relative timestamp in milliseconds.
    /// - `u64` - Non-zero number of IDs to reserve.
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple of `(first_slot, reserved_count)` with optional same-millisecond lease refill.
    #[inline]
    fn reserve_batch_atomic(atomic: &AtomicU64, rel_now: u64, count: u64) -> (u64, u64) {
        let mut out_first: u64 = 0;
        let mut out_reserved: u64 = count;
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |observed: u64| {
                let last_ts: u64 = observed >> SEQUENCE_BITS;
                let last_seq: u64 = observed & SEQUENCE_MASK;
                let (next_ts, next_seq): (u64, u64) = if rel_now > last_ts {
                    (rel_now, 0)
                } else if last_seq < SEQUENCE_MASK {
                    (last_ts, last_seq + 1)
                } else {
                    ((last_ts + 1) & TIMESTAMP_MASK, 0)
                };
                let first: u64 = (next_ts << SEQUENCE_BITS) | next_seq;
                let avail: u64 = (SEQUENCE_MASK + 1) - next_seq;
                let reserve: u64 = if count < SNOWFLAKE_OWNER_BATCH
                    && avail >= count
                    && next_ts < TIMESTAMP_MASK - 65_536
                {
                    avail.min(SNOWFLAKE_OWNER_BATCH)
                } else {
                    count
                };
                out_first = first;
                out_reserved = reserve;
                Some(first.wrapping_add(reserve - 1))
            });
        (out_first, out_reserved)
    }

    /// Writes `count` contiguous Snowflake IDs starting at `base` into `dst`.
    ///
    /// # Arguments
    ///
    /// - `*mut SnowflakeId` - Destination buffer with capacity for at least `count` elements.
    /// - `u64` - Starting Snowflake raw ID.
    /// - `usize` - Number of contiguous IDs to write.
    #[inline(always)]
    unsafe fn write_snowflake_run(dst: *mut SnowflakeId, base: u64, count: usize) {
        let mut k: usize = 0;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        unsafe {
            let mut v0: uint64x2_t = vcombine_u64(vcreate_u64(base), vcreate_u64(base + 1));
            let mut v1: uint64x2_t = vcombine_u64(vcreate_u64(base + 2), vcreate_u64(base + 3));
            let mut v2: uint64x2_t = vcombine_u64(vcreate_u64(base + 4), vcreate_u64(base + 5));
            let mut v3: uint64x2_t = vcombine_u64(vcreate_u64(base + 6), vcreate_u64(base + 7));
            let step8: uint64x2_t = vdupq_n_u64(8);
            let out_u64: *mut u64 = dst.cast::<u64>();
            while k + 7 < count {
                vst1q_u64(out_u64.add(k), v0);
                vst1q_u64(out_u64.add(k + 2), v1);
                vst1q_u64(out_u64.add(k + 4), v2);
                vst1q_u64(out_u64.add(k + 6), v3);
                v0 = vaddq_u64(v0, step8);
                v1 = vaddq_u64(v1, step8);
                v2 = vaddq_u64(v2, step8);
                v3 = vaddq_u64(v3, step8);
                k += 8;
            }
        }
        while k < count {
            unsafe {
                dst.add(k).write(SnowflakeId::from_u64(base + (k as u64)));
            }
            k += 1;
        }
    }

    /// Generates `count` strictly monotonic Snowflake IDs using the current wall clock into reusable `out`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of identifiers to generate.
    /// - `&mut Vec<SnowflakeId>` - Reusable output buffer cleared and filled in order.
    #[inline]
    pub fn next_batch_into(&self, count: usize, out: &mut Vec<SnowflakeId>) {
        out.clear();
        if count == 0 {
            return;
        }
        let Self { instance_id, .. } = self;
        let gen_id: u64 = *instance_id;
        let tls_res: Result<u64, u64> = THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
            let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
            let now_unix_ms: u64 = current_unix_ms_in_cache(cache);
            if cache.sf_slot0.0 == gen_id {
                let want_end: u64 = cache.sf_slot0.1.saturating_add(count as u64);
                if want_end <= cache.sf_slot0.2 && now_unix_ms <= cache.sf_slot0.3 {
                    let first_id: u64 = cache.sf_slot0.1;
                    cache.sf_slot0.1 = want_end;
                    return Ok(first_id);
                }
            }
            Err(now_unix_ms)
        });
        match tls_res {
            Ok(base) => {
                out.reserve(count);
                unsafe {
                    Self::write_snowflake_run(out.as_mut_ptr(), base, count);
                    out.set_len(count);
                }
            }
            Err(now_unix_ms) => self.next_batch_at_into(count, now_unix_ms, out),
        }
    }

    /// Generates `count` strictly monotonic Snowflake IDs at an explicit Unix millisecond timestamp into reusable `out`.
    ///
    /// Uses chunked no-rollover direct writes so each millisecond slice emits contiguous `base + offset`
    /// IDs without per-element bit-shifting or `Vec::push` capacity checks.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of identifiers to generate.
    /// - `u64` - Current Unix timestamp in milliseconds.
    /// - `&mut Vec<SnowflakeId>` - Reusable output buffer cleared and filled in order.
    pub fn next_batch_at_into(&self, count: usize, now_unix_ms: u64, out: &mut Vec<SnowflakeId>) {
        out.clear();
        if count == 0 {
            return;
        }
        let Self {
            epoch_ms,
            shifted_node,
            instance_id,
            state,
            ..
        } = self;
        let rel_now: u64 = now_unix_ms.saturating_sub(*epoch_ms) & TIMESTAMP_MASK;
        let gen_id: u64 = *instance_id;
        let tls_base_id: Option<u64> = THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
            let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
            if cache.sf_slot0.0 == gen_id {
                let want_end: u64 = cache.sf_slot0.1.saturating_add(count as u64);
                if want_end <= cache.sf_slot0.2 && now_unix_ms <= cache.sf_slot0.3 {
                    let first_id: u64 = cache.sf_slot0.1;
                    cache.sf_slot0.1 = want_end;
                    return Some(first_id);
                }
                cache.sf_slot0.1 = cache.sf_slot0.2;
            } else if cache.sf_slot1.0 == gen_id {
                cache.sf_slot1.1 = cache.sf_slot1.2;
            }
            None
        });
        if let Some(base) = tls_base_id {
            out.reserve(count);
            unsafe {
                Self::write_snowflake_run(out.as_mut_ptr(), base, count);
                out.set_len(count);
            }
            return;
        }
        let (first, reserved): (u64, u64) =
            Self::reserve_batch_atomic(&state.inner, rel_now, count as u64);
        let node_bits: u64 = *shifted_node;
        if reserved > (count as u64) {
            let out_ts: u64 = (first >> SEQUENCE_BITS) & TIMESTAMP_MASK;
            let out_seq: u64 = first & SEQUENCE_MASK;
            let base: u64 = ((out_ts << TIMESTAMP_SHIFT) | node_bits) | out_seq;
            if let Some(valid_unix_ms) = epoch_ms.checked_add(out_ts) {
                THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
                    let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
                    let next_slot: (u64, u64, u64, u64) = (
                        gen_id,
                        base + (count as u64),
                        base + reserved,
                        valid_unix_ms,
                    );
                    if cache.sf_slot0.0 != gen_id {
                        cache.sf_slot1 = cache.sf_slot0;
                    }
                    cache.sf_slot0 = next_slot;
                });
            }
        }
        out.reserve(count);
        let dst: *mut SnowflakeId = out.as_mut_ptr();
        let mut written: usize = 0;
        let mut cur_slot: u64 = first;
        while written < count {
            let ts: u64 = (cur_slot >> SEQUENCE_BITS) & TIMESTAMP_MASK;
            let seq: u64 = cur_slot & SEQUENCE_MASK;
            let avail: usize = ((SEQUENCE_MASK + 1) - seq) as usize;
            let chunk: usize = (count - written).min(avail);
            let base: u64 = ((ts << TIMESTAMP_SHIFT) | node_bits) | seq;
            unsafe {
                Self::write_snowflake_run(dst.add(written), base, chunk);
            }
            written += chunk;
            cur_slot = cur_slot.wrapping_add(chunk as u64);
        }
        // SAFETY: All `count` elements in `0..count` were initialized above.
        unsafe {
            out.set_len(count);
        }
    }

    /// Generates `count` strictly monotonic Snowflake IDs at an explicit Unix millisecond timestamp.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of identifiers to generate.
    /// - `u64` - Current Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `Vec<SnowflakeId>` - Strictly increasing Snowflake IDs.
    #[inline]
    pub fn next_batch_at(&self, count: usize, now_unix_ms: u64) -> Vec<SnowflakeId> {
        let mut out: Vec<SnowflakeId> = Vec::with_capacity(count);
        self.next_batch_at_into(count, now_unix_ms, &mut out);
        out
    }

    /// Generates the next strictly monotonic 64-bit Snowflake ID at an explicit Unix timestamp.
    ///
    /// # Arguments
    ///
    /// - `u64` - Current Unix timestamp in milliseconds.
    ///
    /// # Returns
    ///
    /// - `SnowflakeId` - A unique, strictly increasing Snowflake identifier.
    #[inline(always)]
    pub fn next_id_at(&self, now_unix_ms: u64) -> SnowflakeId {
        let Self {
            epoch_ms,
            instance_id,
            ..
        } = self;
        let gen_id: u64 = *instance_id;
        let hit: Option<u64> = THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
            let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
            Self::take_lease_slot(cache, gen_id, now_unix_ms)
        });
        if let Some(raw) = hit {
            return SnowflakeId::from_u64(raw);
        }
        let rel_now: u64 = now_unix_ms.saturating_sub(*epoch_ms) & TIMESTAMP_MASK;
        self.next_id_at_slow(rel_now, gen_id)
    }

    /// Cold CAS transition path refilling a per-thread batch lease from the shared atomic state.
    ///
    /// # Arguments
    ///
    /// - `u64` - Masked relative timestamp in milliseconds.
    /// - `u64` - Unique generator instance identity.
    ///
    /// # Returns
    ///
    /// - `SnowflakeId` - Strictly increasing Snowflake identifier.
    #[cold]
    #[inline(never)]
    fn next_id_at_slow(&self, rel_now: u64, gen_id: u64) -> SnowflakeId {
        let Self {
            epoch_ms,
            shifted_node,
            state,
            ..
        } = self;
        let atomic: &AtomicU64 = &state.inner;
        let mut out_first: u64 = 0;
        let mut batch_len: u64 = 1;
        let _: Result<u64, u64> =
            atomic.try_update(Ordering::Relaxed, Ordering::Relaxed, |observed: u64| {
                let last_ts: u64 = observed >> SEQUENCE_BITS;
                let last_seq: u64 = observed & SEQUENCE_MASK;
                let (next_ts, next_seq): (u64, u64) = if rel_now > last_ts {
                    (rel_now, 0)
                } else if last_seq < SEQUENCE_MASK {
                    (last_ts, last_seq + 1)
                } else {
                    ((last_ts + 1) & TIMESTAMP_MASK, 0)
                };
                let first: u64 = (next_ts << SEQUENCE_BITS) | next_seq;
                let count: u64 = if next_ts < TIMESTAMP_MASK - 65_536 {
                    ((SEQUENCE_MASK + 1) - next_seq).min(SNOWFLAKE_OWNER_BATCH)
                } else {
                    1
                };
                out_first = first;
                batch_len = count;
                Some(first + count - 1)
            });
        let out_ts: u64 = (out_first >> SEQUENCE_BITS) & TIMESTAMP_MASK;
        let out_seq: u64 = out_first & SEQUENCE_MASK;
        let first_id: u64 = ((out_ts << TIMESTAMP_SHIFT) | *shifted_node) | out_seq;
        if let Some(valid_unix_ms) = epoch_ms.checked_add(out_ts)
            && batch_len > 1
        {
            THREAD_ID_CACHE.with(|cell: &UnsafeCell<ThreadIdCache>| {
                let cache: &mut ThreadIdCache = unsafe { &mut *cell.get() };
                let next_slot: (u64, u64, u64, u64) =
                    (gen_id, first_id + 1, first_id + batch_len, valid_unix_ms);
                if cache.sf_slot0.0 != gen_id {
                    cache.sf_slot1 = cache.sf_slot0;
                }
                cache.sf_slot0 = next_slot;
            });
        }
        SnowflakeId::from_u64(first_id)
    }
}
