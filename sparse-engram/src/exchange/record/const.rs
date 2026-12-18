/// ASCII carriage-return byte (`0x0D`).
pub(crate) const BYTE_CR: u8 = b'\r';

/// ASCII line-feed byte (`0x0A`).
pub(crate) const BYTE_LF: u8 = b'\n';

/// ASCII horizontal tab byte (`0x09`).
pub(crate) const BYTE_TAB: u8 = b'\t';

/// Highest ASCII control byte requiring escaping in JSON strings.
pub(crate) const CTRL_MAX: u8 = 0x1F;

/// ASCII digit zero byte (`0x30`).
pub(crate) const BYTE_ZERO: u8 = b'0';

/// ASCII double-quote byte (`0x22`).
pub(crate) const BYTE_QUOTE: u8 = b'"';

/// ASCII backslash byte (`0x5C`).
pub(crate) const BYTE_BACKSLASH: u8 = b'\\';

/// Default upper bound on records accepted by a single import operation.
pub(crate) const DEFAULT_MAX_RECORDS: usize = 100_000;

/// Default upper bound on raw bytes permitted per input line (including terminator).
pub(crate) const DEFAULT_MAX_LINE_BYTES: usize = 65_536;
