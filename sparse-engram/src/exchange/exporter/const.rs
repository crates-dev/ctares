/// Escaped JSON backspace sequence.
pub(crate) const ESC_BS: &[u8] = b"\\b";

/// Escaped carriage return sequence shared by TSV and JSON.
pub(crate) const ESC_CR: &[u8] = b"\\r";

/// Escaped JSON form-feed sequence.
pub(crate) const ESC_FF: &[u8] = b"\\f";

/// Escaped line-feed sequence shared by TSV and JSON.
pub(crate) const ESC_LF: &[u8] = b"\\n";

/// ASCII backspace control byte (`0x08`).
pub(crate) const BYTE_BS: u8 = 0x08;

/// ASCII form-feed control byte (`0x0C`).
pub(crate) const BYTE_FF: u8 = 0x0C;

/// Single-byte line-feed slice terminating each emitted record.
pub(crate) const BYTE_NL: &[u8] = b"\n";

/// Escaped tab sequence shared by TSV and JSON.
pub(crate) const ESC_TAB: &[u8] = b"\\t";

/// Single ASCII lowercase `u` byte used in JSON Unicode escapes.
pub(crate) const BYTE_U_LOWER: u8 = b'u';

/// Uppercase ASCII hexadecimal alphabet for `\u00XX` JSON escapes.
pub(crate) const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

/// Escaped JSON double-quote sequence.
pub(crate) const ESC_QUOTE: &[u8] = b"\\\"";

/// JSON closing brace followed by a trailing newline.
pub(crate) const JSON_END: &[u8] = b"}\n";

/// Single-byte TSV column separator slice.
pub(crate) const TAB_SLICE: &[u8] = b"\t";

/// Single-byte JSON string delimiter slice.
pub(crate) const QUOTE_SLICE: &[u8] = b"\"";

/// Escaped backslash sequence shared by TSV and JSON.
pub(crate) const ESC_BACKSLASH: &[u8] = b"\\\\";

/// Bit shift isolating the high nibble of an escaped control byte.
pub(crate) const NIBBLE_SHIFT: u8 = 4;

/// Bit mask isolating the low nibble of an escaped control byte.
pub(crate) const NIBBLE_MASK: u8 = 0x0F;

/// TSV tag prefix bytes for a text record.
pub(crate) const TSV_PREFIX_TEXT: &[u8] = b"text\t";

/// TSV tag prefix bytes for a scalar record.
pub(crate) const TSV_PREFIX_SCALAR: &[u8] = b"scalar\t";

/// TSV tag prefix bytes for a symbol record.
pub(crate) const TSV_PREFIX_SYMBOL: &[u8] = b"symbol\t";

/// TSV tag prefix bytes for a triple record.
pub(crate) const TSV_PREFIX_TRIPLE: &[u8] = b"triple\t";

/// TSV tag prefix bytes for a labelled record.
pub(crate) const TSV_PREFIX_LABELLED: &[u8] = b"labelled\t";

/// JSON key separator preceding the `text` field of a labelled record.
pub(crate) const JSON_FIELD_TEXT: &[u8] = b",\"text\":";

/// JSON key separator preceding the `value_milli` field of a scalar record.
pub(crate) const JSON_FIELD_VALUE: &[u8] = b",\"value_milli\":";

/// JSON key separator preceding the `object` field of a triple record.
pub(crate) const JSON_FIELD_OBJECT: &[u8] = b",\"object\":";

/// JSON key separator preceding the `relation` field of a triple record.
pub(crate) const JSON_FIELD_RELATION: &[u8] = b",\"relation\":";

/// JSON object opening bytes for a text record.
pub(crate) const JSON_PREFIX_TEXT: &[u8] = b"{\"kind\":\"text\",\"text\":";

/// JSON object opening bytes for a scalar record.
pub(crate) const JSON_PREFIX_SCALAR: &[u8] = b"{\"kind\":\"scalar\",\"channel\":";

/// JSON object opening bytes for a symbol record.
pub(crate) const JSON_PREFIX_SYMBOL: &[u8] = b"{\"kind\":\"symbol\",\"symbol\":";

/// JSON object opening bytes for a triple record.
pub(crate) const JSON_PREFIX_TRIPLE: &[u8] = b"{\"kind\":\"triple\",\"subject\":";

/// JSON object opening bytes for a labelled record.
pub(crate) const JSON_PREFIX_LABELLED: &[u8] = b"{\"kind\":\"labelled\",\"label\":";

/// Estimated serialized byte length per TSV record for output buffer pre-sizing.
pub(crate) const EST_TSV_RECORD_BYTES: usize = 32;

/// Estimated serialized byte length per JSONL record for output buffer pre-sizing.
pub(crate) const EST_JSONL_RECORD_BYTES: usize = 80;
