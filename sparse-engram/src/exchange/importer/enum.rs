/// Parsed scalar value inside a flat RFC-8259 JSON object record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum JsonValue {
    /// Unescaped UTF-8 JSON string value.
    Str(String),
    /// Signed 64-bit integer JSON number value.
    Int(i64),
}
