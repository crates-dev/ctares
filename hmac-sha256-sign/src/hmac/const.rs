pub(crate) const HMAC_IPAD_BYTE: u8 = 0x36;
pub(crate) const HMAC_OPAD_BYTE: u8 = 0x5c;
pub(crate) const HKDF_ZERO_SALT_INNER_STATE: [u32; 8] = [
    0xf454_dead,
    0x9725_214f,
    0x90da_f2a0,
    0xdf12_28ea,
    0x64e5_750f,
    0xa392_4181,
    0x824a_932b,
    0xf8e0_4e32,
];
pub(crate) const HKDF_ZERO_SALT_OUTER_STATE: [u32; 8] = [
    0xd385_480f,
    0x7abb_6477,
    0x37c9_c538,
    0x5dd8_2467,
    0x8e04_3a72,
    0x7534_34b0,
    0xdeb8_2818,
    0x361d_45a6,
];
