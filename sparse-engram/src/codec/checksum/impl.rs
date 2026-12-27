use super::*;

/// IEEE 802.3 CRC32 checksum routines.
impl Crc32 {
    /// Computes the IEEE 802.3 CRC32 checksum of `first` concatenated with `second`.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Leading byte slice.
    /// - `&[u8]` - Trailing byte slice.
    ///
    /// # Returns
    ///
    /// - `u32` - Finalized IEEE 802.3 CRC32 checksum of both slices in sequence.
    #[inline(always)]
    #[must_use]
    pub(crate) fn checksum_pair(first: &[u8], second: &[u8]) -> u32 {
        let mid: u32 = Self::update(CRC32_INIT, first);
        Self::update(mid, second) ^ CRC32_FINAL
    }

    /// Feeds a byte slice into a running unfinalized CRC32 state using ARMv8 hardware CRC32 instructions.
    ///
    /// # Arguments
    ///
    /// - `u32` - Running CRC32 state.
    /// - `&[u8]` - Input byte slice.
    ///
    /// # Returns
    ///
    /// - `u32` - Updated CRC32 state.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "crc", target_os = "macos"))]
    #[cfg_attr(not(target_feature = "crc"), target_feature(enable = "crc"))]
    unsafe fn update_hw(mut crc: u32, data: &[u8]) -> u32 {
        let (chunks, remainder): (&[[u8; SLICE_COUNT]], &[u8]) = data.as_chunks::<SLICE_COUNT>();
        for chunk in chunks {
            let word: u64 = u64::from_le_bytes(*chunk);
            crc = unsafe { __crc32d(crc, word) };
        }
        for &byte in remainder {
            crc = unsafe { __crc32b(crc, byte) };
        }
        crc
    }

    /// Feeds a byte slice into a running unfinalized CRC32 state using ARMv8 hardware CRC32 dispatch.
    ///
    /// # Arguments
    ///
    /// - `u32` - Running CRC32 state.
    /// - `&[u8]` - Input byte slice.
    ///
    /// # Returns
    ///
    /// - `u32` - Updated CRC32 state.
    #[cfg(target_arch = "aarch64")]
    #[cfg(any(target_feature = "crc", target_os = "macos"))]
    fn update(crc: u32, data: &[u8]) -> u32 {
        unsafe { Self::update_hw(crc, data) }
    }

    /// Feeds a byte slice into a running unfinalized CRC32 state.
    ///
    /// # Arguments
    ///
    /// - `u32` - Running CRC32 state.
    /// - `&[u8]` - Input byte slice.
    ///
    /// # Returns
    ///
    /// - `u32` - Updated CRC32 state.
    #[cfg(not(all(target_arch = "aarch64", target_feature = "crc")))]
    #[cfg(not(all(target_arch = "aarch64", target_os = "macos")))]
    fn update(mut crc: u32, data: &[u8]) -> u32 {
        let (chunks, remainder): (&[[u8; SLICE_COUNT]], &[u8]) = data.as_chunks::<SLICE_COUNT>();
        for chunk in chunks {
            let low: u32 = crc ^ u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let high: u32 = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            crc = CRC32_TABLES[7][(low & BYTE_MASK) as usize]
                ^ CRC32_TABLES[6][((low >> BYTE_SHIFT) & BYTE_MASK) as usize]
                ^ CRC32_TABLES[5][((low >> WORD_SHIFT_16) & BYTE_MASK) as usize]
                ^ CRC32_TABLES[4][(low >> WORD_SHIFT_24) as usize]
                ^ CRC32_TABLES[3][(high & BYTE_MASK) as usize]
                ^ CRC32_TABLES[2][((high >> BYTE_SHIFT) & BYTE_MASK) as usize]
                ^ CRC32_TABLES[1][((high >> WORD_SHIFT_16) & BYTE_MASK) as usize]
                ^ CRC32_TABLES[0][(high >> WORD_SHIFT_24) as usize];
        }
        for &byte in remainder {
            let index: usize = ((crc ^ u32::from(byte)) & BYTE_MASK) as usize;
            crc = (crc >> BYTE_SHIFT) ^ CRC32_TABLES[0][index];
        }
        crc
    }
}
