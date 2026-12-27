use super::*;

/// Byte-vector trimming methods for [`ListUtils`].
impl ListUtils {
    /// Removes trailing zero bytes from a byte vector using 64-byte/16-byte SIMD and 8-byte word scanning.
    ///
    /// This function truncates the vector at the last non-zero byte,
    /// or clears it entirely if all bytes are zero.
    ///
    /// # Arguments
    ///
    /// - `&mut Vec<u8>` - The byte vector to process.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - A clone of the modified vector.
    #[inline]
    pub fn remove_trailing_zeros(data: &mut Vec<u8>) -> Vec<u8> {
        let mut end: usize = data.len();
        let ptr: *const u8 = data.as_ptr();
        #[cfg(target_arch = "aarch64")]
        #[cfg(target_endian = "little")]
        unsafe {
            while end >= 64 {
                let base: *const u8 = ptr.add(end - 64);
                let v0: uint8x16_t = vld1q_u8(base);
                let v1: uint8x16_t = vld1q_u8(base.add(16));
                let v2: uint8x16_t = vld1q_u8(base.add(32));
                let v3: uint8x16_t = vld1q_u8(base.add(48));
                if vmaxvq_u8(vorrq_u8(vorrq_u8(v0, v1), vorrq_u8(v2, v3))) != 0 {
                    break;
                }
                end -= 64;
            }
            while end >= 16 {
                if vmaxvq_u8(vld1q_u8(ptr.add(end - 16))) != 0 {
                    break;
                }
                end -= 16;
            }
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let zero: __m128i = _mm_setzero_si128();
            while end >= 64 {
                let base: *const u8 = ptr.add(end - 64);
                let v0: __m128i = _mm_loadu_si128(base.cast::<__m128i>());
                let v1: __m128i = _mm_loadu_si128(base.add(16).cast::<__m128i>());
                let v2: __m128i = _mm_loadu_si128(base.add(32).cast::<__m128i>());
                let v3: __m128i = _mm_loadu_si128(base.add(48).cast::<__m128i>());
                let any: __m128i = _mm_or_si128(_mm_or_si128(v0, v1), _mm_or_si128(v2, v3));
                if _mm_movemask_epi8(_mm_cmpeq_epi8(any, zero)) != 0xFFFF {
                    break;
                }
                end -= 64;
            }
            while end >= 16 {
                let v: __m128i = _mm_loadu_si128(ptr.add(end - 16).cast::<__m128i>());
                if _mm_movemask_epi8(_mm_cmpeq_epi8(v, zero)) != 0xFFFF {
                    break;
                }
                end -= 16;
            }
        }
        while end >= 8 {
            if unsafe { ptr.add(end - 8).cast::<u64>().read_unaligned() } != 0 {
                break;
            }
            end -= 8;
        }
        while end > 0 && unsafe { *ptr.add(end - 1) } == 0 {
            end -= 1;
        }
        data.truncate(end);
        data.clone()
    }
}
