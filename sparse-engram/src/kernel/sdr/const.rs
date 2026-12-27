/// Maximum SDR width handled on the stack during [`Sdr::bundle_blocks`].
pub(crate) const BUNDLE_STACK_WIDTH: usize = 4_096;

/// Lane bit weights mapping an 8-lane NEON `u16` match mask to an 8-bit bitmask.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const SDR_LANE_BITS_8: [u16; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

/// Error message returned when sparse block-code geometry parameters are invalid.
pub(crate) const ERR_INVALID_BLOCK_GEOMETRY: &str = "invalid sparse block-code geometry";
