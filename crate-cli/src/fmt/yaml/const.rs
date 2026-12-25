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
    let mut idx: usize = 0x80;
    while idx < 256 {
        lut[idx] = 1;
        idx += 1;
    }
    lut[b'\r' as usize] = 1;
    lut[b'\t' as usize] = 1;
    lut[YAML_BYTE_HASH as usize] = 1;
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
    lut
};
