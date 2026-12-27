/// Error message emitted when JSON parsing encounters invalid syntax.
pub(crate) const ERROR_JSON_PARSE_FAILED: &str = "invalid JSON syntax";

/// Maximum AST nodes handled by the stack-allocated JSON fast path before delegating to `tidy`.
pub(crate) const JSON_FAST_MAX_NODES: usize = 1024;

/// Maximum object entries handled by the stack-allocated JSON fast path.
pub(crate) const JSON_FAST_MAX_ENTRIES: usize = 1024;

/// Maximum array items handled by the stack-allocated JSON fast path.
pub(crate) const JSON_FAST_MAX_ITEMS: usize = 1024;

/// Maximum container nesting depth handled by the stack-allocated JSON fast path.
pub(crate) const JSON_FAST_MAX_DEPTH: usize = 12;

/// Maximum input byte size handled by the stack-allocated JSON fast path before delegating to `tidy`.
pub(crate) const JSON_FAST_MAX_BYTES: usize = 65_536;

/// ASCII opening brace byte (`{`).
pub(crate) const JSON_BYTE_LBRACE: u8 = b'{';

/// ASCII closing brace byte (`}`).
pub(crate) const JSON_BYTE_RBRACE: u8 = b'}';

/// ASCII opening bracket byte (`[`).
pub(crate) const JSON_BYTE_LBRACKET: u8 = b'[';

/// ASCII closing bracket byte (`]`).
pub(crate) const JSON_BYTE_RBRACKET: u8 = b']';

/// ASCII colon byte (`:`).
pub(crate) const JSON_BYTE_COLON: u8 = b':';

/// ASCII comma byte (`,`).
pub(crate) const JSON_BYTE_COMMA: u8 = b',';

/// ASCII double-quote byte (`"`).
pub(crate) const JSON_BYTE_QUOTE: u8 = b'"';

/// ASCII backslash byte (`\`).
pub(crate) const JSON_BYTE_BACKSLASH: u8 = b'\\';

/// ASCII minus byte (`-`).
pub(crate) const JSON_BYTE_MINUS: u8 = b'-';

/// ASCII digit zero byte (`0`).
pub(crate) const JSON_BYTE_ZERO: u8 = b'0';

/// ASCII digit nine byte (`9`).
pub(crate) const JSON_BYTE_NINE: u8 = b'9';

/// ASCII dot byte (`.`).
pub(crate) const JSON_BYTE_DOT: u8 = b'.';

/// ASCII lowercase `e` byte for JSON exponents.
pub(crate) const JSON_BYTE_LOWER_E: u8 = b'e';

/// ASCII uppercase `E` byte for JSON exponents.
pub(crate) const JSON_BYTE_UPPER_E: u8 = b'E';

/// ASCII lowercase `t` byte starting `true`.
pub(crate) const JSON_BYTE_LOWER_T: u8 = b't';

/// ASCII lowercase `f` byte starting `false`.
pub(crate) const JSON_BYTE_LOWER_F: u8 = b'f';

/// ASCII lowercase `n` byte starting `null`.
pub(crate) const JSON_BYTE_LOWER_N: u8 = b'n';

/// ASCII space byte (` `).
pub(crate) const JSON_BYTE_SPACE: u8 = b' ';

/// ASCII horizontal tab byte (`\t`).
pub(crate) const JSON_BYTE_TAB: u8 = b'\t';

/// ASCII line feed byte (`\n`).
pub(crate) const JSON_BYTE_LF: u8 = b'\n';

/// ASCII carriage return byte (`\r`).
pub(crate) const JSON_BYTE_CR: u8 = b'\r';

/// First non-printable high ASCII byte (`0x7F`).
pub(crate) const JSON_BYTE_DEL: u8 = 0x7F;

/// Canonical JSON `true` literal bytes.
pub(crate) const JSON_BYTES_TRUE: &[u8] = b"true";

/// Canonical JSON `false` literal bytes.
pub(crate) const JSON_BYTES_FALSE: &[u8] = b"false";

/// Canonical JSON `null` literal bytes.
pub(crate) const JSON_BYTES_NULL: &[u8] = b"null";

/// Empty JSON object literal.
pub(crate) const JSON_EMPTY_OBJECT: &str = "{}";

/// Empty JSON array literal.
pub(crate) const JSON_EMPTY_ARRAY: &str = "[]";

/// Inline JSON object opening delimiter with bracket spacing (`{ `).
pub(crate) const JSON_INLINE_OBJ_OPEN: &str = "{ ";

/// Inline JSON object closing delimiter with bracket spacing (` }`).
pub(crate) const JSON_INLINE_OBJ_CLOSE: &str = " }";

/// JSON key-value separator (`: `).
pub(crate) const JSON_COLON_SPACE: &str = ": ";

/// JSON inline element separator (`, `).
pub(crate) const JSON_COMMA_SPACE: &str = ", ";

/// Expanded JSON object opening delimiter (`{\n`).
pub(crate) const JSON_EXPANDED_OBJ_OPEN: &str = "{\n";

/// Expanded JSON array opening delimiter (`[\n`).
pub(crate) const JSON_EXPANDED_ARR_OPEN: &str = "[\n";
