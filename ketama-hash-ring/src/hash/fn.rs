#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(target_arch = "x86_64", not(debug_assertions))
))]
use super::*;

/// Computes a 128-bit folded multiplication mix (`(a * b) ^ ((a * b) >> 64)`).
///
/// # Arguments
///
/// - `u64` - First 64-bit word.
/// - `u64` - Second 64-bit word.
///
/// # Returns
///
/// - `u64` - Folded 64-bit mixed output.
#[inline(always)]
pub(crate) fn wymix(a: u64, b: u64) -> u64 {
    let prod: u128 = (a as u128).wrapping_mul(b as u128);
    (prod as u64) ^ ((prod >> 64) as u64)
}

/// Reads an unaligned little-endian `u64` from `ptr`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 8 valid bytes.
///
/// # Returns
///
/// - `u64` - Little-endian 64-bit word.
#[inline(always)]
pub(crate) unsafe fn read_u64_le(ptr: *const u8) -> u64 {
    u64::from_le(unsafe { ptr.cast::<u64>().read_unaligned() })
}

/// Reads an unaligned little-endian `u32` from `ptr` zero-extended to `u64`.
///
/// # Arguments
///
/// - `*const u8` - Pointer to at least 4 valid bytes.
///
/// # Returns
///
/// - `u64` - Zero-extended 32-bit word.
#[inline(always)]
pub(crate) unsafe fn read_u32_le(ptr: *const u8) -> u64 {
    u32::from_le(unsafe { ptr.cast::<u32>().read_unaligned() }) as u64
}

/// Scans CSR `offsets[..=count]` in 8-wide AVX2 vectors on x86_64 release builds to verify monotonicity and uniform stride.
///
/// # Arguments
///
/// - `*const u32` - Pointer to `offsets[0]`.
/// - `usize` - Number of items (`offsets.len() - 1`).
/// - `u32` - Expected uniform stride `offsets[1].wrapping_sub(offsets[0])`.
///
/// # Returns
///
/// - `(usize, bool, bool)` - `(processed_count, monotonic, uniform)` for the vectorized prefix.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[target_feature(enable = "avx2")]
unsafe fn validate_flat_offsets_avx2(
    ptr: *const u32,
    count: usize,
    expected_u32: u32,
) -> (usize, bool, bool) {
    unsafe {
        let v_exp: __m256i = _mm256_set1_epi32(expected_u32 as i32);
        let mut mono_acc: __m256i = _mm256_set1_epi32(-1);
        let mut unif_acc: __m256i = _mm256_set1_epi32(-1);
        let mut idx: usize = 0;
        while idx + 8 <= count {
            let v0: __m256i = _mm256_loadu_si256(ptr.add(idx).cast::<__m256i>());
            let v1: __m256i = _mm256_loadu_si256(ptr.add(idx + 1).cast::<__m256i>());
            let diff: __m256i = _mm256_sub_epi32(v1, v0);
            mono_acc = _mm256_and_si256(mono_acc, _mm256_cmpeq_epi32(_mm256_min_epu32(v0, v1), v0));
            unif_acc = _mm256_and_si256(unif_acc, _mm256_cmpeq_epi32(diff, v_exp));
            idx += 8;
        }
        (
            idx,
            _mm256_movemask_epi8(mono_acc) == -1,
            _mm256_movemask_epi8(unif_acc) == -1,
        )
    }
}

/// Returns whether AVX2 instructions are available at compile time or runtime in non-debug x86_64 builds.
///
/// # Returns
///
/// - `bool` - `true` when AVX2 is available.
#[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
#[inline(always)]
fn has_x86_avx2_offsets() -> bool {
    #[cfg(target_feature = "avx2")]
    {
        true
    }
    #[cfg(not(target_feature = "avx2"))]
    {
        is_x86_feature_detected!("avx2")
    }
}

/// Validates monotonic CSR flat-buffer `offsets` against `data_len` and detects uniform-length slices.
///
/// # Arguments
///
/// - `usize` - Byte length of the backing contiguous `data` buffer.
/// - `&[u32]` - Prefix-sum byte offsets (`len == count + 1`).
///
/// # Returns
///
/// - `(usize, Option<(usize, usize)>)` - `(item_count, Some((first_start, uniform_len)))` when all items share one length, else `(item_count, None)`.
#[inline]
pub(crate) fn validate_flat_offsets(
    data_len: usize,
    offsets: &[u32],
) -> (usize, Option<(usize, usize)>) {
    if offsets.len() < 2 {
        return (0, None);
    }
    let count: usize = offsets.len() - 1;
    let first_u32: u32 = offsets[0];
    let first_start: usize = first_u32 as usize;
    let expected_u32: u32 = offsets[1].wrapping_sub(first_u32);
    let mut monotonic: bool = true;
    let mut uniform: bool = true;
    let mut idx: usize = 1;
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if count >= 16 {
        let ptr: *const u32 = offsets.as_ptr();
        let no_overflow: bool = expected_u32
            .checked_mul(count as u32)
            .and_then(|span: u32| first_u32.checked_add(span))
            .is_some();
        if no_overflow {
            unsafe {
                let d: u32 = expected_u32;
                let step4: uint32x4_t = vdupq_n_u32(d.wrapping_mul(4));
                let step16: uint32x4_t = vdupq_n_u32(d.wrapping_mul(16));
                let init_arr: [u32; 4] = [
                    first_u32,
                    first_u32.wrapping_add(d),
                    first_u32.wrapping_add(d.wrapping_mul(2)),
                    first_u32.wrapping_add(d.wrapping_mul(3)),
                ];
                let mut e0: uint32x4_t = vld1q_u32(init_arr.as_ptr());
                let mut e1: uint32x4_t = vaddq_u32(e0, step4);
                let mut e2: uint32x4_t = vaddq_u32(e1, step4);
                let mut e3: uint32x4_t = vaddq_u32(e2, step4);
                let mut diff0: uint32x4_t = vdupq_n_u32(0);
                let mut diff1: uint32x4_t = vdupq_n_u32(0);
                let mut pos: usize = 0;
                while pos + 16 <= count + 1 {
                    let a0: uint32x4_t = vld1q_u32(ptr.add(pos));
                    let a1: uint32x4_t = vld1q_u32(ptr.add(pos + 4));
                    let a2: uint32x4_t = vld1q_u32(ptr.add(pos + 8));
                    let a3: uint32x4_t = vld1q_u32(ptr.add(pos + 12));
                    diff0 = vorrq_u32(diff0, vorrq_u32(veorq_u32(a0, e0), veorq_u32(a1, e1)));
                    diff1 = vorrq_u32(diff1, vorrq_u32(veorq_u32(a2, e2), veorq_u32(a3, e3)));
                    e0 = vaddq_u32(e0, step16);
                    e1 = vaddq_u32(e1, step16);
                    e2 = vaddq_u32(e2, step16);
                    e3 = vaddq_u32(e3, step16);
                    pos += 16;
                }
                if vmaxvq_u32(vorrq_u32(diff0, diff1)) == 0 {
                    idx = pos;
                }
            }
        }
    }
    #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
    if count >= 8 && has_x86_avx2_offsets() {
        let (done, m_ok, u_ok): (usize, bool, bool) =
            unsafe { validate_flat_offsets_avx2(offsets.as_ptr(), count, expected_u32) };
        monotonic = m_ok;
        uniform = u_ok;
        idx = done + 1;
    }
    let mut prev: u32 = unsafe { *offsets.get_unchecked(idx - 1) };
    while idx <= count {
        // SAFETY: `idx <= count == offsets.len() - 1 < offsets.len()`.
        let cur: u32 = unsafe { *offsets.get_unchecked(idx) };
        monotonic &= cur >= prev;
        uniform &= cur.wrapping_sub(prev) == expected_u32;
        prev = cur;
        idx += 1;
    }
    assert!(monotonic, "flat batch offsets must be non-decreasing");
    assert!(
        (prev as usize) <= data_len,
        "flat batch offset exceeds backing data length"
    );
    let uniform_info: Option<(usize, usize)> = if uniform {
        Some((first_start, expected_u32 as usize))
    } else {
        None
    };
    (count, uniform_info)
}
