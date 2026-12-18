/// ASCII dot byte (`0x2E`) used to reject fractional JSON numbers.
pub(crate) const BYTE_DOT: u8 = b'.';

/// JSON field name selecting the record variant.
pub(crate) const KEY_KIND: &str = "kind";

/// JSON field name holding a text utterance.
pub(crate) const KEY_TEXT: &str = "text";

/// Unicode backspace character (`U+0008`).
pub(crate) const CHAR_BS: char = '\u{0008}';

/// Unicode carriage-return character (`U+000D`).
pub(crate) const CHAR_CR: char = '\r';

/// Unicode form-feed character (`U+000C`).
pub(crate) const CHAR_FF: char = '\u{000C}';

/// Unicode line-feed character (`U+000A`).
pub(crate) const CHAR_LF: char = '\n';

/// TSV field separator character.
pub(crate) const CHAR_TAB: char = '\t';

/// Leading TSV comment prefix character.
pub(crate) const CHAR_HASH: char = '#';

/// Escaped lowercase `n` indicator in TSV.
pub(crate) const CHAR_N: char = 'n';

/// Escaped lowercase `r` indicator in TSV.
pub(crate) const CHAR_R: char = 'r';

/// Escaped lowercase `t` indicator in TSV.
pub(crate) const CHAR_T: char = 't';

/// Highest single-byte ASCII value (`0x7F`).
pub(crate) const ASCII_MAX: u8 = 0x7F;

/// ASCII colon byte (`0x3A`).
pub(crate) const BYTE_COLON: u8 = b':';

/// ASCII comma byte (`0x2C`).
pub(crate) const BYTE_COMMA: u8 = b',';

/// ASCII minus sign byte (`0x2D`).
pub(crate) const BYTE_MINUS: u8 = b'-';

/// ASCII forward-slash byte (`0x2F`).
pub(crate) const BYTE_SLASH: u8 = b'/';

/// ASCII space byte (`0x20`).
pub(crate) const BYTE_SPACE: u8 = b' ';

/// ASCII lowercase `a` byte (`0x61`).
pub(crate) const BYTE_LOWER_A: u8 = b'a';

/// ASCII lowercase `b` byte (`0x62`).
pub(crate) const BYTE_LOWER_B: u8 = b'b';

/// ASCII lowercase `e` byte (`0x65`).
pub(crate) const BYTE_LOWER_E: u8 = b'e';

/// ASCII lowercase `f` byte (`0x66`).
pub(crate) const BYTE_LOWER_F: u8 = b'f';

/// ASCII lowercase `n` byte (`0x6E`).
pub(crate) const BYTE_LOWER_N: u8 = b'n';

/// ASCII lowercase `r` byte (`0x72`).
pub(crate) const BYTE_LOWER_R: u8 = b'r';

/// ASCII lowercase `t` byte (`0x74`).
pub(crate) const BYTE_LOWER_T: u8 = b't';

/// ASCII lowercase `u` byte (`0x75`).
pub(crate) const BYTE_LOWER_U: u8 = b'u';

/// ASCII uppercase `A` byte (`0x41`).
pub(crate) const BYTE_UPPER_A: u8 = b'A';

/// ASCII uppercase `E` byte (`0x45`).
pub(crate) const BYTE_UPPER_E: u8 = b'E';

/// ASCII uppercase `F` byte (`0x46`).
pub(crate) const BYTE_UPPER_F: u8 = b'F';

/// ASCII closing brace byte (`0x7D`).
pub(crate) const BYTE_RBRACE: u8 = b'}';

/// ASCII opening brace byte (`0x7B`).
pub(crate) const BYTE_LBRACE: u8 = b'{';

/// Unicode double-quote character (`U+0022`).
pub(crate) const CHAR_QUOTE: char = '"';

/// Unicode forward-slash character (`U+002F`).
pub(crate) const CHAR_SLASH: char = '/';

/// Exact column count for a TSV `text` record.
pub(crate) const COLS_TEXT: usize = 2;

/// Exact column count for a TSV `scalar` record.
pub(crate) const COLS_SCALAR: usize = 3;

/// Exact column count for a TSV `symbol` record.
pub(crate) const COLS_SYMBOL: usize = 2;

/// Exact column count for a TSV `triple` record.
pub(crate) const COLS_TRIPLE: usize = 4;

/// Exact column count for a TSV `labelled` record.
pub(crate) const COLS_LABELLED: usize = 3;

/// JSON field name holding a supervised class label.
pub(crate) const KEY_LABEL: &str = "label";

/// JSON field name holding a triple object symbol.
pub(crate) const KEY_OBJECT: &str = "object";

/// JSON field name holding a discrete symbol.
pub(crate) const KEY_SYMBOL: &str = "symbol";

/// JSON field name holding a scalar channel name.
pub(crate) const KEY_CHANNEL: &str = "channel";

/// JSON field name holding a triple subject symbol.
pub(crate) const KEY_SUBJECT: &str = "subject";

/// JSON field name holding a triple relation symbol.
pub(crate) const KEY_RELATION: &str = "relation";

/// JSON field name holding a scalar reading in milli-units.
pub(crate) const KEY_VALUE_MILLI: &str = "value_milli";

/// Record kind tag for free-form text utterances.
pub(crate) const KIND_TEXT: &str = "text";

/// Record kind tag for channel-tagged scalar readings.
pub(crate) const KIND_SCALAR: &str = "scalar";

/// Record kind tag for discrete symbols.
pub(crate) const KIND_SYMBOL: &str = "symbol";

/// Record kind tag for relational triples.
pub(crate) const KIND_TRIPLE: &str = "triple";

/// Record kind tag for supervised labelled text examples.
pub(crate) const KIND_LABELLED: &str = "labelled";

/// Unicode backslash character (`U+005C`).
pub(crate) const CHAR_BACKSLASH: char = '\\';

/// Numeric offset added to alphabetic hexadecimal digits (`a..=f` / `A..=F`).
pub(crate) const HEX_ALPHA_BASE: u8 = 10;

/// Number of hexadecimal digits inside a `\uXXXX` JSON escape.
pub(crate) const HEX_ESCAPE_DIGITS: usize = 4;

/// Bit shift per hexadecimal nibble when accumulating a UTF-16 code unit.
pub(crate) const HEX_NIBBLE_SHIFT: u8 = 4;

/// Bit shift applied to the high-surrogate payload during UTF-16 decoding.
pub(crate) const SURROGATE_SHIFT: u8 = 10;

/// Inclusive lower bound of UTF-16 high-surrogate code units.
pub(crate) const HIGH_SURROGATE_MIN: u16 = 0xD800;

/// Inclusive upper bound of UTF-16 high-surrogate code units.
pub(crate) const HIGH_SURROGATE_MAX: u16 = 0xDBFF;

/// Inclusive lower bound of UTF-16 low-surrogate code units.
pub(crate) const LOW_SURROGATE_MIN: u16 = 0xDC00;

/// Inclusive upper bound of UTF-16 low-surrogate code units.
pub(crate) const LOW_SURROGATE_MAX: u16 = 0xDFFF;

/// Base Unicode scalar value for decoded UTF-16 surrogate pairs.
pub(crate) const SUPPLEMENTARY_BASE: u32 = 0x1_0000;

/// Error message returned when `max_line_bytes` is zero.
pub(crate) const ERR_ZERO_LINE_BYTES: &str = "max_line_bytes must be at least 1";

/// Error message returned when accepted records exceed `max_records`.
pub(crate) const ERR_MAX_RECORDS: &str = "record count exceeded max_records limit";

/// Error message returned when a required text field is empty or whitespace-only.
pub(crate) const ERR_EMPTY_FIELD: &str = "exchange record field must not be empty";

/// Error message returned when a TSV line has the wrong column count.
pub(crate) const ERR_TSV_COLUMNS: &str = "invalid TSV column count";

/// Error message returned when a TSV field contains an invalid backslash escape.
pub(crate) const ERR_TSV_ESCAPE: &str = "invalid TSV escape sequence";

/// Error message returned when a TSV scalar value is not a valid `i64`.
pub(crate) const ERR_TSV_SCALAR: &str = "invalid TSV i64 scalar value";

/// Error message returned when a record kind is unrecognized.
pub(crate) const ERR_UNKNOWN_KIND: &str = "unknown exchange record kind";

/// Error message returned when a JSON line lacks a valid opening or closing object token.
pub(crate) const ERR_JSON_OBJECT: &str = "expected flat JSON object";

/// Error message returned when a JSON object omits a required colon or comma.
pub(crate) const ERR_JSON_SYNTAX: &str = "malformed JSON object syntax";

/// Error message returned when unexpected bytes follow a JSON object.
pub(crate) const ERR_JSON_TRAILING: &str = "trailing characters after JSON object";

/// Error message returned when a JSON object contains duplicate keys.
pub(crate) const ERR_JSON_DUPLICATE_KEY: &str = "duplicate key in JSON object";

/// Error message returned when a JSON object contains an unclosed string literal.
pub(crate) const ERR_JSON_UNCLOSED: &str = "unclosed JSON string literal";

/// Error message returned when a JSON string contains an unsupported escape.
pub(crate) const ERR_JSON_ESCAPE: &str = "invalid JSON string escape";

/// Error message returned when a JSON string contains an invalid `\uXXXX` or lone surrogate.
pub(crate) const ERR_JSON_UNICODE: &str = "invalid JSON unicode escape";

/// Error message returned when a JSON string contains an unescaped control character.
pub(crate) const ERR_JSON_CONTROL: &str = "unescaped control character in JSON string";

/// Error message returned when a JSON integer token is malformed or overflows `i64`.
pub(crate) const ERR_JSON_INT: &str = "invalid JSON i64 integer";

/// Error message returned when a JSON value is neither a string nor an integer.
pub(crate) const ERR_JSON_VALUE: &str = "unsupported JSON value type; expected string or i64";

/// Error message returned when a JSON object is missing a required field or has the wrong type.
pub(crate) const ERR_JSON_FIELD: &str = "missing or mistyped JSON record field";

/// Error message returned when a JSON object contains unexpected extra keys.
pub(crate) const ERR_JSON_EXTRA_KEY: &str = "unexpected extra key in JSON object";
