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
    let first_start: usize = offsets[0] as usize;
    let expected_u32: u32 = offsets[1].wrapping_sub(offsets[0]);
    let mut monotonic: bool = true;
    let mut uniform: bool = true;
    let mut prev: u32 = offsets[0];
    let mut idx: usize = 1;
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
