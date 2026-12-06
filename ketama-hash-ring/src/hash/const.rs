pub(crate) const WYHASH_S0: u64 = 0xa076_1d64_78bd_642f;
pub(crate) const WYHASH_S1: u64 = 0xe703_7ed1_a0b4_28db;
pub(crate) const WYHASH_S2: u64 = 0x8ebc_6af0_9c88_c6e3;
pub(crate) const JUMP_MULTIPLIER: u64 = 2_862_933_555_777_941_757;
pub(crate) const RADIX_BITS: u32 = 10;
pub(crate) const RADIX_BUCKETS: usize = 1 << RADIX_BITS;
pub(crate) const RADIX_SHIFT: u32 = 64 - RADIX_BITS;
