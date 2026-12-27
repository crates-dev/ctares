use super::*;

/// Returns `true` when `code` falls inside East Asian Wide, Fullwidth, or wide Emoji Unicode ranges.
///
/// # Arguments
///
/// - `u32` - Unicode code point.
///
/// # Returns
///
/// - `bool` - Whether the character occupies two display columns.
#[inline]
pub(crate) fn is_wide_codepoint(code: u32) -> bool {
    (0x1100..=0x115F).contains(&code)
        || (0x2329..=0x232A).contains(&code)
        || (0x2E80..=0x303E).contains(&code)
        || (0x3040..=0xA4CF).contains(&code)
        || (0xAC00..=0xD7A3).contains(&code)
        || (0xF900..=0xFAFF).contains(&code)
        || (0xFE10..=0xFE19).contains(&code)
        || (0xFE30..=0xFE6F).contains(&code)
        || (0xFF00..=0xFF60).contains(&code)
        || (0xFFE0..=0xFFE6).contains(&code)
        || (0x1F300..=0x1FAFF).contains(&code)
        || (0x20000..=0x2FFFD).contains(&code)
        || (0x30000..=0x3FFFD).contains(&code)
}

/// Repeats spaces `count` times into `out`.
///
/// # Arguments
///
/// - `&mut String` - Destination string buffer.
/// - `usize` - Number of ASCII space characters to append.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(crate) fn push_spaces(out: &mut String, count: usize) {
    let mut remaining: usize = count;
    while remaining >= TEXT_SPACES_CHUNK.len() {
        out.push_str(TEXT_SPACES_CHUNK);
        remaining -= TEXT_SPACES_CHUNK.len();
    }
    if remaining > 0 {
        out.push_str(&TEXT_SPACES_CHUNK[..remaining]);
    }
}

/// Scans `bytes[start..]` for the first line-ending byte (`\n` or `\r`) using a scalar loop.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `usize` - First index `>= start` matching `\n` or `\r`, or `bytes.len()`.
#[inline(always)]
fn find_line_end_scalar(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut p: usize = start;
    while p < len {
        // SAFETY: `p < len == bytes.len()`.
        let b: u8 = unsafe { *ptr.add(p) };
        if b == b'\n' || b == b'\r' {
            return p;
        }
        p += 1;
    }
    len
}

/// Scans `bytes[start..]` for the first line-ending byte (`\n` or `\r`) using NEON SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `usize` - First index `>= start` matching `\n` or `\r`, or `bytes.len()`.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
#[inline]
pub(crate) fn find_line_end_simd(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut p: usize = start;
    // SAFETY: NEON is baseline on little-endian aarch64 and all loads stay within `bytes.len()`.
    unsafe {
        let v_lf: uint8x16_t = vdupq_n_u8(b'\n');
        let v_cr: uint8x16_t = vdupq_n_u8(b'\r');
        while p + 32 <= len {
            let c0: uint8x16_t = vld1q_u8(ptr.add(p));
            let c1: uint8x16_t = vld1q_u8(ptr.add(p + 16));
            let m0: uint8x16_t = vorrq_u8(vceqq_u8(c0, v_lf), vceqq_u8(c0, v_cr));
            let m1: uint8x16_t = vorrq_u8(vceqq_u8(c1, v_lf), vceqq_u8(c1, v_cr));
            if vmaxvq_u8(vorrq_u8(m0, m1)) != 0 {
                let b0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(m0),
                )));
                if b0 != 0 {
                    return p + ((b0.trailing_zeros() as usize) >> 2);
                }
                let b1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(m1),
                )));
                return p + 16 + ((b1.trailing_zeros() as usize) >> 2);
            }
            p += 32;
        }
        while p + 16 <= len {
            let c0: uint8x16_t = vld1q_u8(ptr.add(p));
            let m0: uint8x16_t = vorrq_u8(vceqq_u8(c0, v_lf), vceqq_u8(c0, v_cr));
            let b0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(m0),
            )));
            if b0 != 0 {
                return p + ((b0.trailing_zeros() as usize) >> 2);
            }
            p += 16;
        }
    }
    find_line_end_scalar(bytes, p)
}

/// Scans `bytes[start..]` for the first line-ending byte (`\n` or `\r`) using SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `usize` - First index `>= start` matching `\n` or `\r`, or `bytes.len()`.
#[cfg(target_arch = "x86_64")]
#[inline]
pub(crate) fn find_line_end_simd(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut p: usize = start;
    // SAFETY: SSE2 is baseline on x86_64 and all loads stay within `bytes.len()`.
    unsafe {
        let v_lf: __m128i = _mm_set1_epi8(b'\n' as i8);
        let v_cr: __m128i = _mm_set1_epi8(b'\r' as i8);
        while p + 32 <= len {
            let c0: __m128i = _mm_loadu_si128(ptr.add(p).cast::<__m128i>());
            let m0: i32 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(c0, v_lf),
                _mm_cmpeq_epi8(c0, v_cr),
            ));
            if m0 != 0 {
                return p + (m0.trailing_zeros() as usize);
            }
            let c1: __m128i = _mm_loadu_si128(ptr.add(p + 16).cast::<__m128i>());
            let m1: i32 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(c1, v_lf),
                _mm_cmpeq_epi8(c1, v_cr),
            ));
            if m1 != 0 {
                return p + 16 + (m1.trailing_zeros() as usize);
            }
            p += 32;
        }
        while p + 16 <= len {
            let c0: __m128i = _mm_loadu_si128(ptr.add(p).cast::<__m128i>());
            let m0: i32 = _mm_movemask_epi8(_mm_or_si128(
                _mm_cmpeq_epi8(c0, v_lf),
                _mm_cmpeq_epi8(c0, v_cr),
            ));
            if m0 != 0 {
                return p + (m0.trailing_zeros() as usize);
            }
            p += 16;
        }
    }
    find_line_end_scalar(bytes, p)
}

/// Scans `bytes[start..]` for the first line-ending byte (`\n` or `\r`) on non-SIMD targets.
///
/// # Arguments
///
/// - `&[u8]` - Input byte slice.
/// - `usize` - Starting byte offset.
///
/// # Returns
///
/// - `usize` - First index `>= start` matching `\n` or `\r`, or `bytes.len()`.
#[cfg(not(target_arch = "x86_64"))]
#[cfg(not(all(target_arch = "aarch64", target_endian = "little")))]
#[inline]
pub(crate) fn find_line_end_simd(bytes: &[u8], start: usize) -> usize {
    find_line_end_scalar(bytes, start)
}

/// Scans `bytes[start..]` for the first byte terminating or disqualifying a plain ASCII JSON string (`"`, `\`, `< 0x20`, or `>= 0x7F`) using NEON/SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - JSON input byte buffer.
/// - `usize` - Starting byte offset inside the string literal.
///
/// # Returns
///
/// - `usize` - Index of the first special or closing quote byte, or `bytes.len()` if none remains.
#[inline(always)]
pub(crate) fn find_json_string_special_simd(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut p: usize = start;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let v_quote: uint8x16_t = vdupq_n_u8(JSON_BYTE_QUOTE);
        let v_bs: uint8x16_t = vdupq_n_u8(JSON_BYTE_BACKSLASH);
        let v_space: uint8x16_t = vdupq_n_u8(JSON_BYTE_SPACE);
        let v_span: uint8x16_t = vdupq_n_u8(JSON_BYTE_DEL - JSON_BYTE_SPACE);
        if p + 16 <= len {
            let chunk: uint8x16_t = vld1q_u8(ptr.add(p));
            let bad_range: uint8x16_t = vcgeq_u8(vsubq_u8(chunk, v_space), v_span);
            let bad_esc: uint8x16_t = vorrq_u8(vceqq_u8(chunk, v_quote), vceqq_u8(chunk, v_bs));
            let any: uint8x16_t = vorrq_u8(bad_range, bad_esc);
            let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(any),
            )));
            if mask != 0 {
                return p + ((mask.trailing_zeros() as usize) >> 2);
            }
            p += 16;
        }
        while p + 32 <= len {
            let c0: uint8x16_t = vld1q_u8(ptr.add(p));
            let c1: uint8x16_t = vld1q_u8(ptr.add(p + 16));
            let a0: uint8x16_t = vorrq_u8(
                vcgeq_u8(vsubq_u8(c0, v_space), v_span),
                vorrq_u8(vceqq_u8(c0, v_quote), vceqq_u8(c0, v_bs)),
            );
            let a1: uint8x16_t = vorrq_u8(
                vcgeq_u8(vsubq_u8(c1, v_space), v_span),
                vorrq_u8(vceqq_u8(c1, v_quote), vceqq_u8(c1, v_bs)),
            );
            let any: uint8x16_t = vorrq_u8(a0, a1);
            if vmaxvq_u8(any) != 0 {
                let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(a0),
                )));
                if m0 != 0 {
                    return p + ((m0.trailing_zeros() as usize) >> 2);
                }
                let m1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(a1),
                )));
                return p + 16 + ((m1.trailing_zeros() as usize) >> 2);
            }
            p += 32;
        }
        while p + 16 <= len {
            let chunk: uint8x16_t = vld1q_u8(ptr.add(p));
            let bad_range: uint8x16_t = vcgeq_u8(vsubq_u8(chunk, v_space), v_span);
            let bad_esc: uint8x16_t = vorrq_u8(vceqq_u8(chunk, v_quote), vceqq_u8(chunk, v_bs));
            let any: uint8x16_t = vorrq_u8(bad_range, bad_esc);
            let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(any),
            )));
            if mask != 0 {
                return p + ((mask.trailing_zeros() as usize) >> 2);
            }
            p += 16;
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let v_quote: __m128i = _mm_set1_epi8(JSON_BYTE_QUOTE as i8);
        let v_bs: __m128i = _mm_set1_epi8(JSON_BYTE_BACKSLASH as i8);
        let v_space: __m128i = _mm_set1_epi8(JSON_BYTE_SPACE as i8);
        let v_del: __m128i = _mm_set1_epi8(JSON_BYTE_DEL as i8);
        while p + 32 <= len {
            let c0: __m128i = _mm_loadu_si128(ptr.add(p).cast::<__m128i>());
            let c1: __m128i = _mm_loadu_si128(ptr.add(p + 16).cast::<__m128i>());
            let a0: __m128i = _mm_or_si128(
                _mm_or_si128(_mm_cmpgt_epi8(v_space, c0), _mm_cmpeq_epi8(c0, v_del)),
                _mm_or_si128(_mm_cmpeq_epi8(c0, v_quote), _mm_cmpeq_epi8(c0, v_bs)),
            );
            let a1: __m128i = _mm_or_si128(
                _mm_or_si128(_mm_cmpgt_epi8(v_space, c1), _mm_cmpeq_epi8(c1, v_del)),
                _mm_or_si128(_mm_cmpeq_epi8(c1, v_quote), _mm_cmpeq_epi8(c1, v_bs)),
            );
            let m0: i32 = _mm_movemask_epi8(a0);
            if m0 != 0 {
                return p + (m0.trailing_zeros() as usize);
            }
            let m1: i32 = _mm_movemask_epi8(a1);
            if m1 != 0 {
                return p + 16 + (m1.trailing_zeros() as usize);
            }
            p += 32;
        }
        while p + 16 <= len {
            let chunk: __m128i = _mm_loadu_si128(ptr.add(p).cast::<__m128i>());
            let bad_ctrl_hi: __m128i = _mm_cmpgt_epi8(v_space, chunk);
            let bad_del: __m128i = _mm_cmpeq_epi8(chunk, v_del);
            let bad_esc: __m128i =
                _mm_or_si128(_mm_cmpeq_epi8(chunk, v_quote), _mm_cmpeq_epi8(chunk, v_bs));
            let mask: i32 =
                _mm_movemask_epi8(_mm_or_si128(_mm_or_si128(bad_ctrl_hi, bad_del), bad_esc));
            if mask != 0 {
                return p + (mask.trailing_zeros() as usize);
            }
            p += 16;
        }
    }
    while p < len {
        let b: u8 = unsafe { *ptr.add(p) };
        if b == JSON_BYTE_QUOTE
            || b == JSON_BYTE_BACKSLASH
            || !(JSON_BYTE_SPACE..JSON_BYTE_DEL).contains(&b)
        {
            return p;
        }
        p += 1;
    }
    len
}

/// Scans `bytes[start..]` for the next occurrence of `needle` using 16-byte NEON/SSE2 SIMD and 8-byte SWAR.
///
/// # Arguments
///
/// - `&[u8]` - Input byte buffer.
/// - `usize` - Starting byte offset.
/// - `u8` - Target ASCII byte to locate.
///
/// # Returns
///
/// - `usize` - Index of the next matching byte, or `bytes.len()` if none remains.
#[inline(always)]
pub(crate) fn find_byte_simd(bytes: &[u8], start: usize, needle: u8) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut p: usize = start;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let vneedle: uint8x16_t = vdupq_n_u8(needle);
        while p + 32 <= len {
            let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(p)), vneedle);
            let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(p + 16)), vneedle);
            if vmaxvq_u8(vorrq_u8(e0, e1)) != 0 {
                let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e0),
                )));
                if m0 != 0 {
                    return p + ((m0.trailing_zeros() as usize) >> 2);
                }
                let m1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e1),
                )));
                return p + 16 + ((m1.trailing_zeros() as usize) >> 2);
            }
            p += 32;
        }
        while p + 16 <= len {
            let chunk: uint8x16_t = vld1q_u8(ptr.add(p));
            let eq: uint8x16_t = vceqq_u8(chunk, vneedle);
            let mask: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(eq),
            )));
            if mask != 0 {
                return p + ((mask.trailing_zeros() as usize) >> 2);
            }
            p += 16;
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let vneedle: __m128i = _mm_set1_epi8(needle as i8);
        while p + 32 <= len {
            let m0: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(p).cast::<__m128i>()),
                vneedle,
            ));
            if m0 != 0 {
                return p + (m0.trailing_zeros() as usize);
            }
            let m1: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(p + 16).cast::<__m128i>()),
                vneedle,
            ));
            if m1 != 0 {
                return p + 16 + (m1.trailing_zeros() as usize);
            }
            p += 32;
        }
        while p + 16 <= len {
            let chunk: __m128i = _mm_loadu_si128(ptr.add(p).cast::<__m128i>());
            let mask: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(chunk, vneedle));
            if mask != 0 {
                return p + (mask.trailing_zeros() as usize);
            }
            p += 16;
        }
    }
    #[cfg(target_endian = "little")]
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let swar_needle: u64 = u64::from(needle) * TEXT_SWAR_LO;
        while p + 8 <= len {
            let word: u64 = unsafe { ptr.add(p).cast::<u64>().read_unaligned() };
            let xor: u64 = word ^ swar_needle;
            let has_zero: u64 = xor.wrapping_sub(TEXT_SWAR_LO) & !xor & TEXT_SWAR_HI;
            if has_zero != 0 {
                return p + ((has_zero.trailing_zeros() as usize) >> 3);
            }
            p += 8;
        }
    }
    #[cfg(target_endian = "little")]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    if p + 8 <= len {
        let swar_needle: u64 = u64::from(needle) * TEXT_SWAR_LO;
        let word: u64 = unsafe { ptr.add(p).cast::<u64>().read_unaligned() };
        let xor: u64 = word ^ swar_needle;
        let has_zero: u64 = xor.wrapping_sub(TEXT_SWAR_LO) & !xor & TEXT_SWAR_HI;
        if has_zero != 0 {
            return p + ((has_zero.trailing_zeros() as usize) >> 3);
        }
        p += 8;
    }
    while p < len {
        if unsafe { *ptr.add(p) } == needle {
            return p;
        }
        p += 1;
    }
    len
}
