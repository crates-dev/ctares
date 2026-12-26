pub(crate) const WYHASH_S0: u64 = 0xa076_1d64_78bd_642f;
pub(crate) const WYHASH_S1: u64 = 0xe703_7ed1_a0b4_28db;
pub(crate) const WYHASH_S2: u64 = 0x8ebc_6af0_9c88_c6e3;
pub(crate) const JUMP_MULTIPLIER: u64 = 2_862_933_555_777_941_757;
pub(crate) const JUMP_SCALE: f64 = 2_147_483_648.0;
pub(crate) const RADIX_BITS: u32 = 12;
pub(crate) const RADIX_BUCKETS: usize = 1 << RADIX_BITS;
pub(crate) const RADIX_SHIFT: u32 = 64 - RADIX_BITS;
pub(crate) const RADIX_BITS_LARGE: u32 = 15;
pub(crate) const RADIX_BUCKETS_LARGE: usize = 1 << RADIX_BITS_LARGE;
pub(crate) const RADIX_SHIFT_LARGE: u32 = 64 - RADIX_BITS_LARGE;
pub(crate) const RADIX_LARGE_MIN_VNODES: usize = 65_536;
pub(crate) const RADIX_BITS_XLARGE: u32 = 17;
pub(crate) const RADIX_BUCKETS_XLARGE: usize = 1 << RADIX_BITS_XLARGE;
pub(crate) const RADIX_SHIFT_XLARGE: u32 = 64 - RADIX_BITS_XLARGE;
pub(crate) const RADIX_XLARGE_MIN_VNODES: usize = 131_072;
pub(crate) const EYTZINGER_MIN_BUCKET: usize = 24;
pub(crate) const PACKED_PAD_WORDS: usize = 16;
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const LANE_ONES_U32_4: [[u32; 4]; 5] = [
    [0, 0, 0, 0],
    [1, 0, 0, 0],
    [1, 1, 0, 0],
    [1, 1, 1, 0],
    [1, 1, 1, 1],
];
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const LANE_ONES_U16_8: [[u16; 8]; 9] = {
    let mut table: [[u16; 8]; 9] = [[0u16; 8]; 9];
    let mut m: usize = 0;
    while m <= 8 {
        let mut j: usize = 0;
        while j < m {
            table[m][j] = 1;
            j += 1;
        }
        m += 1;
    }
    table
};
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const LANE_ONES_16: [[u8; 16]; 17] = {
    let mut table: [[u8; 16]; 17] = [[0u8; 16]; 17];
    let mut m: usize = 0;
    while m <= 16 {
        let mut j: usize = 0;
        while j < m {
            table[m][j] = 1;
            j += 1;
        }
        m += 1;
    }
    table
};
pub(crate) const PACKED_NODE_MASK: u64 = (1u64 << RADIX_BITS) - 1;
pub(crate) const PACKED_NODE_LIMIT: usize = 1usize << RADIX_BITS;
