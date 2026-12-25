/// `export ` shell keyword prefix accepted on `.env` assignments.
pub(crate) const EXPORT_PREFIX: &str = "export ";

/// Syntax error detail for lines lacking `=`.
pub(crate) const ERR_MISSING_EQ: &str = "missing '=' separator";

/// Syntax error detail for invalid environment variable identifiers.
pub(crate) const ERR_INVALID_KEY: &str = "invalid environment variable key";

/// Syntax error detail for unterminated single or double quotes.
pub(crate) const ERR_UNCLOSED_QUOTE: &str = "unclosed quoted value";

/// WyHash 64-bit mixing secret 0.
pub(crate) const WYHASH_S0: u64 = 0xa076_1d64_78bd_642f;

/// WyHash 64-bit mixing secret 1.
pub(crate) const WYHASH_S1: u64 = 0xe703_7ed1_a0b4_28db;

/// WyHash 64-bit mixing secret 2.
pub(crate) const WYHASH_S2: u64 = 0x8ebc_6af0_9c88_c6e3;

/// SWAR broadcast mask for ASCII newline (`\n`).
pub(crate) const SWAR_LF: u64 = 0x0a0a_0a0a_0a0a_0a0a;

/// SWAR broadcast mask for ASCII hash (`#`).
pub(crate) const SWAR_HASH: u64 = 0x2323_2323_2323_2323;

/// SWAR broadcast mask for ASCII dollar (`$`).
pub(crate) const SWAR_DOLLAR: u64 = 0x2424_2424_2424_2424;

/// SWAR broadcast mask for ASCII double quote (`"`).
pub(crate) const SWAR_DQUOTE: u64 = 0x2222_2222_2222_2222;

/// SWAR broadcast mask for ASCII single quote (`'`).
pub(crate) const SWAR_SQUOTE: u64 = 0x2727_2727_2727_2727;

/// SWAR broadcast mask for ASCII backslash (`\`).
pub(crate) const SWAR_BSLASH: u64 = 0x5c5c_5c5c_5c5c_5c5c;

/// SWAR low-bit broadcast mask (`0x01` per byte).
pub(crate) const SWAR_LO: u64 = 0x0101_0101_0101_0101;

/// SWAR high-bit broadcast mask (`0x80` per byte).
pub(crate) const SWAR_HI: u64 = 0x8080_8080_8080_8080;

/// ASCII newline byte.
pub(crate) const BYTE_LF: u8 = b'\n';

/// ASCII carriage return byte.
pub(crate) const BYTE_CR: u8 = b'\r';

/// ASCII hash comment byte.
pub(crate) const BYTE_HASH: u8 = b'#';

/// ASCII space byte.
pub(crate) const BYTE_SPACE: u8 = b' ';

/// ASCII equals separator byte.
pub(crate) const BYTE_EQ: u8 = b'=';

/// ASCII double quote byte.
pub(crate) const BYTE_DQUOTE: u8 = b'"';

/// ASCII single quote byte.
pub(crate) const BYTE_SQUOTE: u8 = b'\'';

/// ASCII backslash escape byte.
pub(crate) const BYTE_BSLASH: u8 = b'\\';

/// ASCII dollar interpolation prefix byte.
pub(crate) const BYTE_DOLLAR: u8 = b'$';

/// ASCII opening brace byte for `${VAR}` interpolation.
pub(crate) const BYTE_LBRACE: u8 = b'{';

/// ASCII closing brace byte for `${VAR}` interpolation.
pub(crate) const BYTE_RBRACE: u8 = b'}';

/// ASCII colon byte for `${VAR:-default}` interpolation.
pub(crate) const BYTE_COLON: u8 = b':';

/// ASCII dash byte for `${VAR-default}` interpolation.
pub(crate) const BYTE_DASH: u8 = b'-';

/// ASCII underscore byte valid in env keys.
pub(crate) const BYTE_UNDERSCORE: u8 = b'_';

/// ASCII lowercase `e` first byte of `export `.
pub(crate) const BYTE_LOWER_E: u8 = b'e';

/// Lookup table classifying ASCII bytes valid as non-leading env key characters (`[A-Za-z0-9_]`).
pub(crate) const KEY_CONT_LUT: [bool; 256] = {
    let mut lut: [bool; 256] = [false; 256];
    let mut i: usize = 0;
    while i < 256 {
        let b: u8 = i as u8;
        lut[i] = b.is_ascii_alphanumeric() || b == b'_';
        i += 1;
    }
    lut
};
