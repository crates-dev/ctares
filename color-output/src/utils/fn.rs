use super::*;

/// Writes a two-digit decimal integer (`00`..=`99`) into `buf` starting at `pos`.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination ASCII byte buffer.
/// - `usize` - Starting write index.
/// - `u64` - Value in `0..=99` to format.
#[inline(always)]
pub(crate) fn write_two_digits(buf: &mut [u8], pos: usize, value: u64) {
    let idx: usize = (value as usize) * 2;
    buf[pos] = DIGIT_PAIRS[idx];
    buf[pos + 1] = DIGIT_PAIRS[idx + 1];
}

/// Copies `len <= 64` bytes inline without calling libc `memcpy` for short plain runs.
///
/// # Arguments
///
/// - `*const u8` - Source byte pointer.
/// - `*mut u8` - Non-overlapping destination byte pointer.
/// - `usize` - Number of bytes to copy (`<= 64`).
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline(always)]
pub(crate) unsafe fn copy_short_le64(src: *const u8, dst: *mut u8, len: usize) {
    // SAFETY: Caller guarantees `len <= 64`, `src` readable for `len`, and `dst` writable for `len`.
    unsafe {
        if len >= 32 {
            copy_nonoverlapping(src, dst, 32);
            copy_nonoverlapping(src.add(len - 32), dst.add(len - 32), 32);
        } else if len >= 16 {
            copy_nonoverlapping(src, dst, 16);
            copy_nonoverlapping(src.add(len - 16), dst.add(len - 16), 16);
        } else if len >= 8 {
            write_unaligned(dst.cast::<u64>(), read_unaligned(src.cast::<u64>()));
            write_unaligned(
                dst.add(len - 8).cast::<u64>(),
                read_unaligned(src.add(len - 8).cast::<u64>()),
            );
        } else if len >= 4 {
            write_unaligned(dst.cast::<u32>(), read_unaligned(src.cast::<u32>()));
            write_unaligned(
                dst.add(len - 4).cast::<u32>(),
                read_unaligned(src.add(len - 4).cast::<u32>()),
            );
        } else {
            *dst = *src;
            *dst.add(len >> 1) = *src.add(len >> 1);
            *dst.add(len - 1) = *src.add(len - 1);
        }
    }
}

/// Scans `bytes[start..]` for the next ASCII ESC (`0x1B`) byte using 32B/16B NEON/SSE2 SIMD.
///
/// # Arguments
///
/// - `&[u8]` - Input UTF-8 byte slice.
/// - `usize` - Starting scan offset.
///
/// # Returns
///
/// - `usize` - Byte offset of the next ESC byte, or `bytes.len()` if none remains.
#[inline(always)]
pub(crate) fn find_esc_simd(bytes: &[u8], start: usize) -> usize {
    let len: usize = bytes.len();
    let ptr: *const u8 = bytes.as_ptr();
    let mut i: usize = start;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    unsafe {
        let v_esc: uint8x16_t = vdupq_n_u8(ESC_BYTE);
        while i + 64 <= len {
            let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i)), v_esc);
            let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i + 16)), v_esc);
            let e2: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i + 32)), v_esc);
            let e3: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i + 48)), v_esc);
            if vmaxvq_u8(vorrq_u8(vorrq_u8(e0, e1), vorrq_u8(e2, e3))) != 0 {
                let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e0),
                )));
                if m0 != 0 {
                    return i + ((m0.trailing_zeros() as usize) >> 2);
                }
                let m1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e1),
                )));
                if m1 != 0 {
                    return i + 16 + ((m1.trailing_zeros() as usize) >> 2);
                }
                let m2: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e2),
                )));
                if m2 != 0 {
                    return i + 32 + ((m2.trailing_zeros() as usize) >> 2);
                }
                let m3: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e3),
                )));
                return i + 48 + ((m3.trailing_zeros() as usize) >> 2);
            }
            i += 64;
        }
        while i + 32 <= len {
            let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i)), v_esc);
            let e1: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i + 16)), v_esc);
            if vmaxvq_u8(vorrq_u8(e0, e1)) != 0 {
                let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e0),
                )));
                if m0 != 0 {
                    return i + ((m0.trailing_zeros() as usize) >> 2);
                }
                let m1: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                    vreinterpretq_u16_u8(e1),
                )));
                return i + 16 + ((m1.trailing_zeros() as usize) >> 2);
            }
            i += 32;
        }
        while i + 16 <= len {
            let e0: uint8x16_t = vceqq_u8(vld1q_u8(ptr.add(i)), v_esc);
            let m0: u64 = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(
                vreinterpretq_u16_u8(e0),
            )));
            if m0 != 0 {
                return i + ((m0.trailing_zeros() as usize) >> 2);
            }
            i += 16;
        }
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let v_esc: __m128i = _mm_set1_epi8(ESC_BYTE as i8);
        while i + 64 <= len {
            let e0: __m128i = _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(i).cast::<__m128i>()), v_esc);
            let e1: __m128i =
                _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(i + 16).cast::<__m128i>()), v_esc);
            let e2: __m128i =
                _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(i + 32).cast::<__m128i>()), v_esc);
            let e3: __m128i =
                _mm_cmpeq_epi8(_mm_loadu_si128(ptr.add(i + 48).cast::<__m128i>()), v_esc);
            if _mm_movemask_epi8(_mm_or_si128(_mm_or_si128(e0, e1), _mm_or_si128(e2, e3))) != 0 {
                let m0: i32 = _mm_movemask_epi8(e0);
                if m0 != 0 {
                    return i + (m0.trailing_zeros() as usize);
                }
                let m1: i32 = _mm_movemask_epi8(e1);
                if m1 != 0 {
                    return i + 16 + (m1.trailing_zeros() as usize);
                }
                let m2: i32 = _mm_movemask_epi8(e2);
                if m2 != 0 {
                    return i + 32 + (m2.trailing_zeros() as usize);
                }
                let m3: i32 = _mm_movemask_epi8(e3);
                return i + 48 + (m3.trailing_zeros() as usize);
            }
            i += 64;
        }
        while i + 32 <= len {
            let m0: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(i).cast::<__m128i>()),
                v_esc,
            ));
            if m0 != 0 {
                return i + (m0.trailing_zeros() as usize);
            }
            let m1: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(i + 16).cast::<__m128i>()),
                v_esc,
            ));
            if m1 != 0 {
                return i + 16 + (m1.trailing_zeros() as usize);
            }
            i += 32;
        }
        while i + 16 <= len {
            let m0: i32 = _mm_movemask_epi8(_mm_cmpeq_epi8(
                _mm_loadu_si128(ptr.add(i).cast::<__m128i>()),
                v_esc,
            ));
            if m0 != 0 {
                return i + (m0.trailing_zeros() as usize);
            }
            i += 16;
        }
    }
    while i < len {
        if unsafe { *ptr.add(i) } == ESC_BYTE {
            return i;
        }
        i += 1;
    }
    len
}
