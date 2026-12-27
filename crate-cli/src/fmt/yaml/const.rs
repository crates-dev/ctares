/// Maximum nested block scopes supported by the stack-allocated YAML fast path.
pub(crate) const YAML_FAST_MAX_DEPTH: usize = 16;

/// ASCII space byte (` `).
pub(crate) const YAML_BYTE_SPACE: u8 = b' ';

/// ASCII line feed byte (`\n`).
pub(crate) const YAML_BYTE_LF: u8 = b'\n';

/// ASCII colon byte (`:`).
pub(crate) const YAML_BYTE_COLON: u8 = b':';

/// ASCII hyphen byte (`-`).
pub(crate) const YAML_BYTE_DASH: u8 = b'-';

/// ASCII double-quote byte (`"`).
pub(crate) const YAML_BYTE_DQUOTE: u8 = b'"';

/// ASCII single-quote byte (`'`).
pub(crate) const YAML_BYTE_SQUOTE: u8 = b'\'';

/// ASCII opening bracket byte (`[`).
pub(crate) const YAML_BYTE_LBRACKET: u8 = b'[';

/// ASCII closing bracket byte (`]`).
pub(crate) const YAML_BYTE_RBRACKET: u8 = b']';

/// ASCII comma byte (`,`).
pub(crate) const YAML_BYTE_COMMA: u8 = b',';

/// ASCII underscore byte (`_`).
pub(crate) const YAML_BYTE_UNDER: u8 = b'_';

/// ASCII slash byte (`/`).
pub(crate) const YAML_BYTE_SLASH: u8 = b'/';

/// ASCII hash byte (`#`).
pub(crate) const YAML_BYTE_HASH: u8 = b'#';

/// ASCII backslash byte (`\`).
pub(crate) const YAML_BYTE_BACKSLASH: u8 = b'\\';

/// ASCII dollar byte (`$`).
pub(crate) const YAML_BYTE_DOLLAR: u8 = b'$';

/// ASCII percent byte (`%`).
pub(crate) const YAML_BYTE_PERCENT: u8 = b'%';

/// ASCII backtick byte (`` ` ``).
pub(crate) const YAML_BYTE_BACKTICK: u8 = b'`';

/// First non-printable high ASCII byte (`0x7F`).
pub(crate) const YAML_BYTE_DEL: u8 = 0x7F;

/// Formatted YAML mapping separator (`: `).
pub(crate) const YAML_COLON_SPACE: &str = ": ";

/// Formatted YAML sequence item prefix (`- `).
pub(crate) const YAML_SEQ_PREFIX: &str = "- ";

/// Formatted YAML flow-array item separator (`, `).
pub(crate) const YAML_COMMA_SPACE: &str = ", ";

/// 256-byte lookup table marking bytes that disqualify the YAML fast formatter (`1` = forbidden).
pub(crate) const YAML_FORBIDDEN_LUT: [u8; 256] = {
    let mut lut: [u8; 256] = [0u8; 256];
    let mut lo: usize = 0;
    while lo < YAML_BYTE_SPACE as usize {
        lut[lo] = 1;
        lo += 1;
    }
    lut[YAML_BYTE_LF as usize] = 0;
    lut[YAML_BYTE_SQUOTE as usize] = 1;
    lut[YAML_BYTE_BACKSLASH as usize] = 1;
    lut[YAML_BYTE_DOLLAR as usize] = 1;
    lut[b'{' as usize] = 1;
    lut[b'}' as usize] = 1;
    lut[b'|' as usize] = 1;
    lut[b'>' as usize] = 1;
    lut[b'&' as usize] = 1;
    lut[b'*' as usize] = 1;
    lut[b'!' as usize] = 1;
    lut[b'?' as usize] = 1;
    lut[YAML_BYTE_DEL as usize] = 1;
    let mut idx: usize = 0x80;
    while idx < 256 {
        lut[idx] = 1;
        idx += 1;
    }
    lut
};

/// High-nibble class mask table for single-register ARM64 NEON `vqtbl1q_u8` YAML forbidden-byte scanning.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const YAML_FORBIDDEN_HI_LUT: [u8; 16] = [
    0x01, 0x02, 0x04, 0x08, 0x00, 0x10, 0x00, 0x20, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40,
];

/// Low-nibble class mask table paired with [`YAML_FORBIDDEN_HI_LUT`] so `(lo_lut[b & 0xF] & hi_lut[b >> 4]) != 0` matches [`YAML_FORBIDDEN_LUT`] across all 256 byte values.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const YAML_FORBIDDEN_LO_LUT: [u8; 16] = {
    let mut lut: [u8; 16] = [0x40; 16];
    let mut b: usize = 0;
    while b < 128 {
        if YAML_FORBIDDEN_LUT[b] != 0 {
            lut[b & 0x0F] |= YAML_FORBIDDEN_HI_LUT[b >> 4];
        }
        b += 1;
    }
    lut
};

/// 256-byte lookup table marking valid body bytes for unquoted fast-path YAML mapping keys (`A-Za-z0-9_-`).
pub(crate) const YAML_KEY_LUT: [u8; 256] = {
    let mut lut: [u8; 256] = [0u8; 256];
    let mut i: usize = 0;
    while i < 256 {
        let b: u8 = i as u8;
        if b.is_ascii_alphanumeric() || b == YAML_BYTE_UNDER || b == YAML_BYTE_DASH {
            lut[i] = 1;
        }
        i += 1;
    }
    lut
};

/// 256-byte lookup table marking bytes disallowed inside plain fast-path YAML scalars (`1` = disallowed).
pub(crate) const YAML_PLAIN_BAD_LUT: [u8; 256] = {
    let mut lut: [u8; 256] = [0u8; 256];
    lut[YAML_BYTE_DQUOTE as usize] = 1;
    lut[YAML_BYTE_HASH as usize] = 1;
    lut[YAML_BYTE_LBRACKET as usize] = 1;
    lut[YAML_BYTE_RBRACKET as usize] = 1;
    lut[YAML_BYTE_COMMA as usize] = 1;
    lut[YAML_BYTE_PERCENT as usize] = 1;
    lut[YAML_BYTE_BACKTICK as usize] = 1;
    lut
};
