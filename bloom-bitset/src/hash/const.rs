pub(crate) const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
pub(crate) const MIX_INC: u64 = 0x9e37_79b9_7f4a_7c15;
pub(crate) const MIX_M1: u64 = 0xbf58_476d_1ce4_e5b9;
pub(crate) const MIX_M2: u64 = 0x94d0_49bb_1331_11eb;
pub(crate) const SECOND_SEED: u64 = 0x517c_c1b7_2722_0a95;
pub(crate) const BLOOM_SALT: [u32; 16] = [
    0x47b6_137b,
    0x4497_4d91,
    0x8824_ad5b,
    0xa2b7_289d,
    0x7054_95c7,
    0x2df1_424b,
    0x9efc_4947,
    0x5c6b_fb31,
    0x9e37_79b1,
    0x85eb_ca77,
    0xc2b2_ae3d,
    0x27d4_eb2f,
    0x1656_67b1,
    0xd6e8_feb9,
    0xa5a3_564d,
    0x6c62_272d,
];
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const LANE_INDICES: [u32; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(
        target_arch = "x86_64",
        any(target_feature = "avx2", not(debug_assertions))
    )
))]
pub(crate) const ACTIVE_ONE_8: [[[u32; 8]; 8]; 8] = {
    let mut table: [[[u32; 8]; 8]; 8] = [[[0u32; 8]; 8]; 8];
    let mut k_idx: usize = 0;
    while k_idx < 8 {
        let k: usize = k_idx + 1;
        let mut rot: usize = 0;
        while rot < 8 {
            let mut step: usize = 0;
            while step < k {
                table[k_idx][rot][(rot + step) & 7] = 1;
                step += 1;
            }
            rot += 1;
        }
        k_idx += 1;
    }
    table
};
#[cfg(any(
    all(target_arch = "aarch64", target_endian = "little"),
    all(
        target_arch = "x86_64",
        any(target_feature = "avx2", not(debug_assertions))
    )
))]
pub(crate) const ACTIVE_NIBBLE_8: [[[u32; 8]; 8]; 8] = {
    let mut table: [[[u32; 8]; 8]; 8] = [[[0u32; 8]; 8]; 8];
    let mut k_idx: usize = 0;
    while k_idx < 8 {
        let k: usize = k_idx + 1;
        let mut rot: usize = 0;
        while rot < 8 {
            let mut step: usize = 0;
            while step < k {
                table[k_idx][rot][(rot + step) & 7] = 0x0f;
                step += 1;
            }
            rot += 1;
        }
        k_idx += 1;
    }
    table
};
