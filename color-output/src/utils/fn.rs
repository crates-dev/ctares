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

/// Scans `bytes[start..]` for the next ASCII ESC (`0x1B`) byte using 8-byte SWAR and scalar fallback.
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
    #[cfg(target_endian = "little")]
    while i + 8 <= len {
        let w: u64 = u64::from_le(unsafe { read_unaligned(ptr.add(i).cast::<u64>()) });
        let x: u64 = w ^ 0x1B1B_1B1B_1B1B_1B1B;
        let hit: u64 = x.wrapping_sub(0x0101_0101_0101_0101) & !x & 0x8080_8080_8080_8080;
        if hit != 0 {
            return i + ((hit.trailing_zeros() as usize) >> 3);
        }
        i += 8;
    }
    while i < len {
        if unsafe { *ptr.add(i) } == ESC_BYTE {
            return i;
        }
        i += 1;
    }
    len
}
