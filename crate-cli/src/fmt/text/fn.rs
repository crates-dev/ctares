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
