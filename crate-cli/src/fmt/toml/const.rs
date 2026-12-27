/// ASCII hash byte indicating a TOML comment (`#`).
pub(crate) const TOML_BYTE_HASH: u8 = b'#';

/// ASCII single-quote byte indicating a TOML literal string (`'`).
pub(crate) const TOML_BYTE_SQUOTE: u8 = b'\'';

/// ASCII backslash byte indicating a TOML escape sequence (`\`).
pub(crate) const TOML_BYTE_BACKSLASH: u8 = b'\\';

/// ASCII space byte (` `).
pub(crate) const TOML_BYTE_SPACE: u8 = b' ';

/// ASCII line feed byte (`\n`).
pub(crate) const TOML_BYTE_LF: u8 = b'\n';

/// ASCII carriage return byte (`\r`).
pub(crate) const TOML_BYTE_CR: u8 = b'\r';

/// ASCII opening bracket byte (`[`).
pub(crate) const TOML_BYTE_LBRACKET: u8 = b'[';

/// ASCII closing bracket byte (`]`).
pub(crate) const TOML_BYTE_RBRACKET: u8 = b']';

/// ASCII opening brace byte (`{`).
pub(crate) const TOML_BYTE_LBRACE: u8 = b'{';

/// ASCII closing brace byte (`}`).
pub(crate) const TOML_BYTE_RBRACE: u8 = b'}';

/// ASCII equals byte (`=`).
pub(crate) const TOML_BYTE_EQ: u8 = b'=';

/// ASCII comma byte (`,`).
pub(crate) const TOML_BYTE_COMMA: u8 = b',';

/// ASCII dot byte (`.`).
pub(crate) const TOML_BYTE_DOT: u8 = b'.';

/// ASCII double-quote byte (`"`).
pub(crate) const TOML_BYTE_DQUOTE: u8 = b'"';

/// ASCII underscore byte (`_`).
pub(crate) const TOML_BYTE_UNDER: u8 = b'_';

/// ASCII hyphen byte (`-`).
pub(crate) const TOML_BYTE_DASH: u8 = b'-';

/// ASCII digit zero byte (`0`).
pub(crate) const TOML_BYTE_ZERO: u8 = b'0';

/// ASCII digit nine byte (`9`).
pub(crate) const TOML_BYTE_NINE: u8 = b'9';

/// Lowercase ASCII `t` byte starting the `true` boolean literal.
pub(crate) const TOML_BYTE_LOWER_T: u8 = b't';

/// Lowercase ASCII `f` byte starting the `false` boolean literal.
pub(crate) const TOML_BYTE_LOWER_F: u8 = b'f';

/// ASCII colon byte (`:`) distinguishing TOML date/time literals from integers.
pub(crate) const TOML_BYTE_COLON: u8 = b':';

/// ASCII plus byte (`+`) distinguishing TOML signed/offset literals from plain integers.
pub(crate) const TOML_BYTE_PLUS: u8 = b'+';

/// First non-printable high ASCII byte (`0x7F`).
pub(crate) const TOML_BYTE_DEL: u8 = 0x7F;

/// TOML `true` literal bytes.
pub(crate) const TOML_BYTES_TRUE: &[u8] = b"true";

/// TOML `false` literal bytes.
pub(crate) const TOML_BYTES_FALSE: &[u8] = b"false";

/// Taplo formatted assignment separator (` = `).
pub(crate) const TOML_EQ_SEP: &str = " = ";

/// Taplo formatted comma separator (`, `).
pub(crate) const TOML_COMMA_SEP: &str = ", ";

/// Taplo inline table opening delimiter with space (`{ `).
pub(crate) const TOML_INLINE_TABLE_OPEN: &str = "{ ";

/// Taplo inline table closing delimiter with space (` }`).
pub(crate) const TOML_INLINE_TABLE_CLOSE: &str = " }";

/// Taplo 4-space indentation prefix for multi-line array elements.
pub(crate) const TOML_INDENT_4: &str = "    ";

/// Taplo multi-line array opening suffix (` = [\n`).
pub(crate) const TOML_MULTILINE_ARRAY_OPEN: &str = " = [\n";

/// Taplo multi-line array element trailing comma and newline (`,\n`).
pub(crate) const TOML_MULTILINE_ITEM_END: &str = ",\n";

/// Taplo multi-line array closing bracket and newline (`]\n`).
pub(crate) const TOML_MULTILINE_ARRAY_CLOSE: &str = "]\n";

/// 256-byte lookup table marking valid unquoted TOML bare key bytes (`A-Za-z0-9_-`).
pub(crate) const TOML_BARE_KEY_LUT: [u8; 256] = {
    let mut lut: [u8; 256] = [0; 256];
    let mut i: usize = 0;
    while i < 256 {
        let b: u8 = i as u8;
        if b.is_ascii_alphanumeric() || b == TOML_BYTE_UNDER || b == TOML_BYTE_DASH {
            lut[i] = 1;
        }
        i += 1;
    }
    lut
};

/// 256-byte lookup table marking bytes that disqualify the TOML fast formatter (`1` = slow fallback).
pub(crate) const TOML_SLOW_LUT: [u8; 256] = {
    let mut lut: [u8; 256] = [0; 256];
    let mut lo: usize = 0;
    while lo < TOML_BYTE_SPACE as usize {
        lut[lo] = 1;
        lo += 1;
    }
    lut[TOML_BYTE_LF as usize] = 0;
    lut[TOML_BYTE_SQUOTE as usize] = 1;
    lut[TOML_BYTE_BACKSLASH as usize] = 1;
    lut[TOML_BYTE_DEL as usize] = 1;
    let mut hi: usize = 0x80;
    while hi < 256 {
        lut[hi] = 1;
        hi += 1;
    }
    lut
};
