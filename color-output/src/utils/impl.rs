use super::*;

/// Timestamped colored terminal printing methods for [`ColorPrinter`].
impl ColorPrinter {
    /// Prints a colored, timestamped block to the terminal.
    ///
    /// # Arguments
    ///
    /// - `ColorType` - The foreground color applied to every line of the block.
    /// - `ColorType` - The background color applied to every line of the block.
    /// - `&str` - The text to print, one output entry per line.
    pub fn println_text(color: ColorType, bg_color: ColorType, text: &str) {
        let mut lines: Lines<'_> = text.lines();
        let Some(first_line) = lines.next() else {
            return;
        };
        let (year, month, day, hour, minute, second, _, _): (
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
        ) = SystemClock::calculate_time();
        let clamped_year: u64 = year.min(MAX_FOUR_DIGIT_YEAR);
        let mut time_buf: [u8; 21] = [0u8; 21];
        time_buf[0] = OPEN_BRACKET_BYTE;
        write_two_digits(&mut time_buf, 1, clamped_year / 100);
        write_two_digits(&mut time_buf, 3, clamped_year % 100);
        time_buf[5] = DATE_DASH_BYTE;
        write_two_digits(&mut time_buf, 6, month);
        time_buf[8] = DATE_DASH_BYTE;
        write_two_digits(&mut time_buf, 9, day);
        time_buf[11] = SPACE_BYTE;
        write_two_digits(&mut time_buf, 12, hour);
        time_buf[14] = TIME_COLON_BYTE;
        write_two_digits(&mut time_buf, 15, minute);
        time_buf[17] = TIME_COLON_BYTE;
        write_two_digits(&mut time_buf, 18, second);
        time_buf[20] = CLOSE_BRACKET_BYTE;
        let time_tag: &str = unsafe { from_utf8_unchecked(&time_buf) };
        with_output_scratch(|output_buf: &mut String| {
            write_styled_segment(output_buf, time_tag, &color, &bg_color, true, false);
            let time_seg_len: usize = output_buf.len();
            output_buf.push_str(DEFAULT_BOLD_PREFIX);
            output_buf.push_str(first_line);
            output_buf.push_str(SGR_RESET);
            output_buf.push(LINE_FEED);
            for line in lines {
                unsafe {
                    output_buf.as_mut_vec().extend_from_within(0..time_seg_len);
                }
                output_buf.push_str(DEFAULT_BOLD_PREFIX);
                output_buf.push_str(line);
                output_buf.push_str(SGR_RESET);
                output_buf.push(LINE_FEED);
            }
        });
    }

    /// Strips ANSI CSI escape sequences starting at a precomputed first `ESC` offset into `out_str`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text containing at least one `ESC` byte at `first_esc`.
    /// - `usize` - Byte index of the first `ESC` byte (`< input.len()`).
    /// - `&mut String` - Empty destination buffer with capacity `>= input.len()`.
    #[inline]
    fn strip_ansi_from_esc(input: &str, first_esc: usize, out_str: &mut String) {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        let out: &mut Vec<u8> = unsafe { out_str.as_mut_vec() };
        if out.capacity() < len {
            out.reserve_exact(len);
        }
        let src: *const u8 = bytes.as_ptr();
        let dst: *mut u8 = out.as_mut_ptr();
        let mut written: usize = first_esc;
        if first_esc > 0 {
            unsafe {
                copy_nonoverlapping(src, dst, first_esc);
            }
        }
        let mut i: usize = first_esc;
        #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
        {
            let v_esc: uint8x16_t = unsafe { vdupq_n_u8(ESC_BYTE) };
            let v_40: uint8x16_t = unsafe { vdupq_n_u8(0x40) };
            let v_3e: uint8x16_t = unsafe { vdupq_n_u8(0x3E) };
            let weights: uint8x16_t = unsafe { vld1q_u8(NEON_BIT_WEIGHTS.as_ptr()) };
            while i + 64 <= len {
                let block_base: usize = i;
                let block_end: usize = i + 64;
                let (v0, v1, v2, v3, e0, e1, e2, e3): (
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                    uint8x16_t,
                ) = unsafe {
                    let v0: uint8x16_t = vld1q_u8(src.add(block_base));
                    let v1: uint8x16_t = vld1q_u8(src.add(block_base + 16));
                    let v2: uint8x16_t = vld1q_u8(src.add(block_base + 32));
                    let v3: uint8x16_t = vld1q_u8(src.add(block_base + 48));
                    (
                        v0,
                        v1,
                        v2,
                        v3,
                        vceqq_u8(v0, v_esc),
                        vceqq_u8(v1, v_esc),
                        vceqq_u8(v2, v_esc),
                        vceqq_u8(v3, v_esc),
                    )
                };
                if unsafe { vmaxvq_u8(vorrq_u8(vorrq_u8(e0, e1), vorrq_u8(e2, e3))) } == 0 {
                    unsafe {
                        vst1q_u8(dst.add(written), v0);
                        vst1q_u8(dst.add(written + 16), v1);
                        vst1q_u8(dst.add(written + 32), v2);
                        vst1q_u8(dst.add(written + 48), v3);
                    }
                    written += 64;
                    i = block_end;
                    continue;
                }
                let (mut rem_esc, final_mask): (u64, u64) = unsafe {
                    let t0: uint8x16_t = vpaddq_u8(vandq_u8(e0, weights), vandq_u8(e1, weights));
                    let t1: uint8x16_t = vpaddq_u8(vandq_u8(e2, weights), vandq_u8(e3, weights));
                    let t2: uint8x16_t = vpaddq_u8(t0, t1);
                    let esc_m: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(t2, t2)));
                    let f0: uint8x16_t = vcleq_u8(vsubq_u8(v0, v_40), v_3e);
                    let f1: uint8x16_t = vcleq_u8(vsubq_u8(v1, v_40), v_3e);
                    let f2: uint8x16_t = vcleq_u8(vsubq_u8(v2, v_40), v_3e);
                    let f3: uint8x16_t = vcleq_u8(vsubq_u8(v3, v_40), v_3e);
                    let p0: uint8x16_t = vpaddq_u8(vandq_u8(f0, weights), vandq_u8(f1, weights));
                    let p1: uint8x16_t = vpaddq_u8(vandq_u8(f2, weights), vandq_u8(f3, weights));
                    let p2: uint8x16_t = vpaddq_u8(p0, p1);
                    let fin_m: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(p2, p2)));
                    (esc_m, fin_m)
                };
                while rem_esc != 0 {
                    let esc_pos: usize = block_base + (rem_esc.trailing_zeros() as usize);
                    rem_esc &= rem_esc - 1;
                    if esc_pos < i {
                        continue;
                    }
                    let run_len: usize = esc_pos - i;
                    if run_len > 0 {
                        unsafe {
                            copy_short_le64(src.add(i), dst.add(written), run_len);
                        }
                        written += run_len;
                    }
                    if esc_pos + 1 < len && unsafe { *src.add(esc_pos + 1) } == CSI_LBRACKET_BYTE {
                        let param_rel: usize = esc_pos + 2 - block_base;
                        if param_rel < 64 {
                            let fin_rem: u64 = final_mask & (u64::MAX << param_rel);
                            if fin_rem != 0 {
                                i = block_base + (fin_rem.trailing_zeros() as usize) + 1;
                                if i >= block_end {
                                    break;
                                }
                                continue;
                            }
                            i = block_end;
                        } else {
                            i = esc_pos + 2;
                        }
                        while i < len {
                            let c: u8 = unsafe { *src.add(i) };
                            i += 1;
                            if c.wrapping_sub(0x40) <= 0x3E {
                                break;
                            }
                        }
                    } else {
                        unsafe {
                            *dst.add(written) = ESC_BYTE;
                        }
                        written += 1;
                        i = esc_pos + 1;
                    }
                    if i >= block_end {
                        break;
                    }
                }
                if i < block_end {
                    let tail_len: usize = block_end - i;
                    unsafe {
                        copy_short_le64(src.add(i), dst.add(written), tail_len);
                    }
                    written += tail_len;
                    i = block_end;
                }
            }
            while i + 16 <= len {
                let block_base: usize = i;
                let block_end: usize = i + 16;
                let (v0, e0): (uint8x16_t, uint8x16_t) = unsafe {
                    let v0: uint8x16_t = vld1q_u8(src.add(block_base));
                    (v0, vceqq_u8(v0, v_esc))
                };
                if unsafe { vmaxvq_u8(e0) } == 0 {
                    unsafe {
                        vst1q_u8(dst.add(written), v0);
                    }
                    written += 16;
                    i = block_end;
                    continue;
                }
                let (mut rem_esc, final_mask): (u32, u32) = unsafe {
                    let em: uint8x16_t = vandq_u8(e0, weights);
                    let fm: uint8x16_t = vandq_u8(vcleq_u8(vsubq_u8(v0, v_40), v_3e), weights);
                    let p0: uint8x16_t = vpaddq_u8(em, fm);
                    let p1: uint8x16_t = vpaddq_u8(p0, p0);
                    let p2: uint8x16_t = vpaddq_u8(p1, p1);
                    let packed: u64 = vgetq_lane_u64::<0>(vreinterpretq_u64_u8(p2));
                    ((packed & 0xFFFF) as u32, ((packed >> 16) & 0xFFFF) as u32)
                };
                while rem_esc != 0 {
                    let esc_pos: usize = block_base + (rem_esc.trailing_zeros() as usize);
                    rem_esc &= rem_esc - 1;
                    if esc_pos < i {
                        continue;
                    }
                    let run_len: usize = esc_pos - i;
                    if run_len > 0 {
                        unsafe {
                            copy_short_le64(src.add(i), dst.add(written), run_len);
                        }
                        written += run_len;
                    }
                    if esc_pos + 1 < len && unsafe { *src.add(esc_pos + 1) } == CSI_LBRACKET_BYTE {
                        let param_rel: usize = esc_pos + 2 - block_base;
                        if param_rel < 16 {
                            let fin_rem: u32 = final_mask & (0xFFFFu32 << param_rel);
                            if fin_rem != 0 {
                                i = block_base + (fin_rem.trailing_zeros() as usize) + 1;
                                if i >= block_end {
                                    break;
                                }
                                continue;
                            }
                            i = block_end;
                        } else {
                            i = esc_pos + 2;
                        }
                        while i < len {
                            let c: u8 = unsafe { *src.add(i) };
                            i += 1;
                            if c.wrapping_sub(0x40) <= 0x3E {
                                break;
                            }
                        }
                    } else {
                        unsafe {
                            *dst.add(written) = ESC_BYTE;
                        }
                        written += 1;
                        i = esc_pos + 1;
                    }
                    if i >= block_end {
                        break;
                    }
                }
                if i < block_end {
                    let tail_len: usize = block_end - i;
                    unsafe {
                        copy_short_le64(src.add(i), dst.add(written), tail_len);
                    }
                    written += tail_len;
                    i = block_end;
                }
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            let v_esc: __m128i = unsafe { _mm_set1_epi8(ESC_BYTE as i8) };
            let v_3f: __m128i = unsafe { _mm_set1_epi8(0x3F) };
            let v_7f: __m128i = unsafe { _mm_set1_epi8(0x7F) };
            while i + 64 <= len {
                let block_base: usize = i;
                let block_end: usize = i + 64;
                let (v0, v1, v2, v3, mut rem_esc): (__m128i, __m128i, __m128i, __m128i, u64) = unsafe {
                    let v0: __m128i = _mm_loadu_si128(src.add(block_base).cast::<__m128i>());
                    let v1: __m128i = _mm_loadu_si128(src.add(block_base + 16).cast::<__m128i>());
                    let v2: __m128i = _mm_loadu_si128(src.add(block_base + 32).cast::<__m128i>());
                    let v3: __m128i = _mm_loadu_si128(src.add(block_base + 48).cast::<__m128i>());
                    let m0: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, v_esc)) as u64;
                    let m1: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v1, v_esc)) as u64;
                    let m2: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v2, v_esc)) as u64;
                    let m3: u64 = _mm_movemask_epi8(_mm_cmpeq_epi8(v3, v_esc)) as u64;
                    (
                        v0,
                        v1,
                        v2,
                        v3,
                        (m0 | (m1 << 16)) | ((m2 << 32) | (m3 << 48)),
                    )
                };
                if rem_esc == 0 {
                    unsafe {
                        _mm_storeu_si128(dst.add(written).cast::<__m128i>(), v0);
                        _mm_storeu_si128(dst.add(written + 16).cast::<__m128i>(), v1);
                        _mm_storeu_si128(dst.add(written + 32).cast::<__m128i>(), v2);
                        _mm_storeu_si128(dst.add(written + 48).cast::<__m128i>(), v3);
                    }
                    written += 64;
                    i = block_end;
                    continue;
                }
                let final_mask: u64 = unsafe {
                    let f0: u64 = _mm_movemask_epi8(_mm_and_si128(
                        _mm_cmpgt_epi8(v0, v_3f),
                        _mm_cmpgt_epi8(v_7f, v0),
                    )) as u64;
                    let f1: u64 = _mm_movemask_epi8(_mm_and_si128(
                        _mm_cmpgt_epi8(v1, v_3f),
                        _mm_cmpgt_epi8(v_7f, v1),
                    )) as u64;
                    let f2: u64 = _mm_movemask_epi8(_mm_and_si128(
                        _mm_cmpgt_epi8(v2, v_3f),
                        _mm_cmpgt_epi8(v_7f, v2),
                    )) as u64;
                    let f3: u64 = _mm_movemask_epi8(_mm_and_si128(
                        _mm_cmpgt_epi8(v3, v_3f),
                        _mm_cmpgt_epi8(v_7f, v3),
                    )) as u64;
                    (f0 | (f1 << 16)) | ((f2 << 32) | (f3 << 48))
                };
                while rem_esc != 0 {
                    let esc_pos: usize = block_base + (rem_esc.trailing_zeros() as usize);
                    rem_esc &= rem_esc - 1;
                    if esc_pos < i {
                        continue;
                    }
                    let run_len: usize = esc_pos - i;
                    if run_len > 0 {
                        unsafe {
                            copy_short_le64(src.add(i), dst.add(written), run_len);
                        }
                        written += run_len;
                    }
                    if esc_pos + 1 < len && unsafe { *src.add(esc_pos + 1) } == CSI_LBRACKET_BYTE {
                        let param_rel: usize = esc_pos + 2 - block_base;
                        if param_rel < 64 {
                            let fin_rem: u64 = final_mask & (u64::MAX << param_rel);
                            if fin_rem != 0 {
                                i = block_base + (fin_rem.trailing_zeros() as usize) + 1;
                                if i >= block_end {
                                    break;
                                }
                                continue;
                            }
                            i = block_end;
                        } else {
                            i = esc_pos + 2;
                        }
                        while i < len {
                            let c: u8 = unsafe { *src.add(i) };
                            i += 1;
                            if c.wrapping_sub(0x40) <= 0x3E {
                                break;
                            }
                        }
                    } else {
                        unsafe {
                            *dst.add(written) = ESC_BYTE;
                        }
                        written += 1;
                        i = esc_pos + 1;
                    }
                    if i >= block_end {
                        break;
                    }
                }
                if i < block_end {
                    let tail_len: usize = block_end - i;
                    unsafe {
                        copy_short_le64(src.add(i), dst.add(written), tail_len);
                    }
                    written += tail_len;
                    i = block_end;
                }
            }
            while i + 16 <= len {
                let block_base: usize = i;
                let block_end: usize = i + 16;
                let (v0, mut rem_esc): (__m128i, u32) = unsafe {
                    let v0: __m128i = _mm_loadu_si128(src.add(block_base).cast::<__m128i>());
                    let m0: u32 = _mm_movemask_epi8(_mm_cmpeq_epi8(v0, v_esc)) as u32;
                    (v0, m0)
                };
                if rem_esc == 0 {
                    unsafe {
                        _mm_storeu_si128(dst.add(written).cast::<__m128i>(), v0);
                    }
                    written += 16;
                    i = block_end;
                    continue;
                }
                let final_mask: u32 = unsafe {
                    _mm_movemask_epi8(_mm_and_si128(
                        _mm_cmpgt_epi8(v0, v_3f),
                        _mm_cmpgt_epi8(v_7f, v0),
                    )) as u32
                };
                while rem_esc != 0 {
                    let esc_pos: usize = block_base + (rem_esc.trailing_zeros() as usize);
                    rem_esc &= rem_esc - 1;
                    if esc_pos < i {
                        continue;
                    }
                    let run_len: usize = esc_pos - i;
                    if run_len > 0 {
                        unsafe {
                            copy_short_le64(src.add(i), dst.add(written), run_len);
                        }
                        written += run_len;
                    }
                    if esc_pos + 1 < len && unsafe { *src.add(esc_pos + 1) } == CSI_LBRACKET_BYTE {
                        let param_rel: usize = esc_pos + 2 - block_base;
                        if param_rel < 16 {
                            let fin_rem: u32 = final_mask & (0xFFFFu32 << param_rel);
                            if fin_rem != 0 {
                                i = block_base + (fin_rem.trailing_zeros() as usize) + 1;
                                if i >= block_end {
                                    break;
                                }
                                continue;
                            }
                            i = block_end;
                        } else {
                            i = esc_pos + 2;
                        }
                        while i < len {
                            let c: u8 = unsafe { *src.add(i) };
                            i += 1;
                            if c.wrapping_sub(0x40) <= 0x3E {
                                break;
                            }
                        }
                    } else {
                        unsafe {
                            *dst.add(written) = ESC_BYTE;
                        }
                        written += 1;
                        i = esc_pos + 1;
                    }
                    if i >= block_end {
                        break;
                    }
                }
                if i < block_end {
                    let tail_len: usize = block_end - i;
                    unsafe {
                        copy_short_le64(src.add(i), dst.add(written), tail_len);
                    }
                    written += tail_len;
                    i = block_end;
                }
            }
        }
        while i < len {
            let b: u8 = unsafe { *src.add(i) };
            if b == ESC_BYTE {
                if i + 1 < len && unsafe { *src.add(i + 1) } == CSI_LBRACKET_BYTE {
                    i += 2;
                    while i < len {
                        let c: u8 = unsafe { *src.add(i) };
                        i += 1;
                        if c.wrapping_sub(0x40) <= 0x3E {
                            break;
                        }
                    }
                    continue;
                }
                unsafe {
                    *dst.add(written) = ESC_BYTE;
                }
                written += 1;
                i += 1;
                continue;
            }
            unsafe {
                *dst.add(written) = b;
            }
            written += 1;
            i += 1;
        }
        unsafe {
            out.set_len(written);
        }
    }

    /// Strips ANSI CSI escape sequences (`\x1b[...<final>`) from `input` into a reusable `String` buffer.
    ///
    /// Clears `out` and copies plain runs in bulk via SIMD `ESC` scanning with zero per-call heap allocation.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text possibly containing ANSI CSI escape sequences.
    /// - `&mut String` - Reusable destination buffer cleared before writing.
    #[inline]
    pub fn strip_ansi_into(input: &str, out_str: &mut String) {
        out_str.clear();
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if len == 0 {
            return;
        }
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if len >= 64 {
            Self::strip_ansi_from_esc(input, 0, out_str);
            return;
        }
        let first_esc: usize = if unsafe { *bytes.get_unchecked(0) } == ESC_BYTE {
            0
        } else {
            find_esc_simd(bytes, 0)
        };
        if first_esc == len {
            out_str.push_str(input);
            return;
        }
        Self::strip_ansi_from_esc(input, first_esc, out_str);
    }

    /// Strips ANSI CSI escape sequences (`\x1b[...<final>`) from `input`.
    ///
    /// # Arguments
    ///
    /// - `&str` - Input text possibly containing ANSI CSI escape sequences.
    ///
    /// # Returns
    ///
    /// - `String` - Plain text with all CSI sequences removed.
    #[inline]
    pub fn strip_ansi(input: &str) -> String {
        let bytes: &[u8] = input.as_bytes();
        let len: usize = bytes.len();
        if len == 0 {
            return String::new();
        }
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        if len >= 64 {
            let mut out: String = String::with_capacity(len);
            Self::strip_ansi_from_esc(input, 0, &mut out);
            return out;
        }
        let first_esc: usize = if unsafe { *bytes.get_unchecked(0) } == ESC_BYTE {
            0
        } else {
            find_esc_simd(bytes, 0)
        };
        if first_esc == len {
            return input.to_owned();
        }
        let mut out: String = String::with_capacity(len);
        Self::strip_ansi_from_esc(input, first_esc, &mut out);
        out
    }
}
