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

/// Number of `u64` words in the 1-word-blocked stack Bloom uniqueness certifier (`4,096` bits = 512 B).
pub(crate) const BLOOM_WORDS: usize = 64;

/// Fibonacci multiplicative constant for fast stack Bloom key hashing.
pub(crate) const BLOOM_HASH_MULT: u64 = 0x9e37_79b9_7f4a_7c15;

/// SWAR broadcast mask for ASCII newline (`\n`).
pub(crate) const SWAR_LF: u64 = 0x0a0a_0a0a_0a0a_0a0a;

/// SWAR broadcast mask for ASCII hash (`#`).
pub(crate) const SWAR_HASH: u64 = 0x2323_2323_2323_2323;

/// SWAR broadcast mask for ASCII closing brace (`}`).
pub(crate) const SWAR_RBRACE: u64 = 0x7d7d_7d7d_7d7d_7d7d;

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

/// ASCII digit `'9'` upper bound for single-compare leading-key validation (`> '9'` within `[A-Za-z0-9_]`).
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[cfg(target_endian = "little")]
pub(crate) const BYTE_ASCII_NINE: u8 = b'9';

/// ASCII case-folding bit (`0x20`).
#[cfg(target_arch = "x86_64")]
pub(crate) const ASCII_CASE_BIT: u8 = 0x20;

/// Low-nibble bitset LUT matching clean-block bytes `[A-Za-z0-9_=\n]` across all 128 ASCII bytes.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_CLEAN_LO: [u8; 16] = {
    let mut lut: [u8; 16] = [0u8; 16];
    let mut b: usize = 0;
    while b < 128 {
        let ch: u8 = b as u8;
        if ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'=' || ch == b'\n' {
            lut[b & 0x0F] |= 1u8 << (b >> 4);
        }
        b += 1;
    }
    lut
};

/// Low-nibble bitset LUT matching plain unquoted `.env` bytes (`\n` or `0x21..=0x7E` excluding `"`, `'`, `#`, `$`).
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_PLAIN_LO: [u8; 16] = {
    let mut lut: [u8; 16] = [0u8; 16];
    let mut b: usize = 0;
    while b < 128 {
        let ch: u8 = b as u8;
        if ch == b'\n'
            || (matches!(ch, 0x21..=0x7E) && ch != b'"' && ch != b'\'' && ch != b'#' && ch != b'$')
        {
            lut[b & 0x0F] |= 1u8 << (b >> 4);
        }
        b += 1;
    }
    lut
};

/// Lower bound `'('` (`0x28`) of the contiguous 87-byte plain-ASCII span `0x28..=0x7E`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_PLAIN_CONTIG_LO: u8 = 0x28;

/// Width `0x7E - 0x28` (`0x56`) of the contiguous plain-ASCII span `0x28..=0x7E`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_PLAIN_CONTIG_SPAN: u8 = 0x56;

/// Signed `i8` threshold immediately below `'!'` (`0x20`) for SSE2 printable-ASCII checks.
#[cfg(target_arch = "x86_64")]
pub(crate) const SSE2_ASCII_SPACE: i8 = 0x20;

/// Signed `i8` threshold immediately above `'~'` (`0x7F`) for SSE2 printable-ASCII checks.
#[cfg(target_arch = "x86_64")]
pub(crate) const SSE2_ASCII_DEL: i8 = 0x7F;

/// Minimum non-ASCII UTF-8 leading byte (`0x80`).
pub(crate) const BYTE_UTF8_MIN: u8 = 0x80;

/// Signed `i8` threshold immediately below `'0'` (`47`) for SSE2 range checks.
#[cfg(target_arch = "x86_64")]
pub(crate) const SSE2_BELOW_ZERO: i8 = 47;

/// Signed `i8` threshold immediately above `'9'` (`58`) for SSE2 range checks.
#[cfg(target_arch = "x86_64")]
pub(crate) const SSE2_ABOVE_NINE: i8 = 58;

/// Signed `i8` threshold immediately below `'a'` (`96`) for SSE2 range checks.
#[cfg(target_arch = "x86_64")]
pub(crate) const SSE2_BELOW_LOWER_A: i8 = 96;

/// Signed `i8` threshold immediately above `'z'` (`123`) for SSE2 range checks.
#[cfg(target_arch = "x86_64")]
pub(crate) const SSE2_ABOVE_LOWER_Z: i8 = 123;

/// Per-lane bit weights packing four 16-byte NEON masks into one `u64` via `vpaddq_u8`.
#[cfg(all(target_arch = "aarch64", target_endian = "little"))]
pub(crate) const NEON_BIT_WEIGHTS: [u8; 16] =
    [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];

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
