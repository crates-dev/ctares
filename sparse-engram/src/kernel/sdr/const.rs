/// Maximum SDR width handled on the stack during [`Sdr::bundle_blocks`].
pub(crate) const BUNDLE_STACK_WIDTH: usize = 4_096;

/// Lane bit weights mapping an 8-lane NEON `u16` match mask to an 8-bit bitmask.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
pub(crate) const SDR_LANE_BITS_8: [u16; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

/// 256-entry NEON `vqtbl1q_u8` byte-shuffle table compacting up to 8 selected `u16` lanes contiguously.
#[cfg(target_arch = "aarch64")]
#[cfg(target_endian = "little")]
pub(crate) const SDR_COMPRESS_U16_LUT: [[u8; 16]; 256] = {
    let mut lut: [[u8; 16]; 256] = [[0xFF; 16]; 256];
    let mut mask: usize = 0;
    while mask < 256 {
        let mut dst: usize = 0;
        let mut lane: usize = 0;
        while lane < 8 {
            if (mask & (1usize << lane)) != 0 {
                lut[mask][dst] = (lane * 2) as u8;
                lut[mask][dst + 1] = (lane * 2 + 1) as u8;
                dst += 2;
            }
            lane += 1;
        }
        mask += 1;
    }
    lut
};

/// Error message returned when sparse block-code geometry parameters are invalid.
pub(crate) const ERR_INVALID_BLOCK_GEOMETRY: &str = "invalid sparse block-code geometry";
