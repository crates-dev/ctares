/// `export ` shell keyword prefix accepted on `.env` assignments.
pub(crate) const EXPORT_PREFIX: &str = "export ";

/// Syntax error detail for lines lacking `=`.
pub(crate) const ERR_MISSING_EQ: &str = "missing '=' separator";

/// Syntax error detail for invalid environment variable identifiers.
pub(crate) const ERR_INVALID_KEY: &str = "invalid environment variable key";

/// Syntax error detail for unterminated single or double quotes.
pub(crate) const ERR_UNCLOSED_QUOTE: &str = "unclosed quoted value";

/// FNV-1a 64-bit offset basis for fast key hashing.
pub(crate) const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a 64-bit prime multiplier for fast key hashing.
pub(crate) const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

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
