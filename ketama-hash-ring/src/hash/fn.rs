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
