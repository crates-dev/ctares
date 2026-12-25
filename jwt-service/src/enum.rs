use super::*;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum JwtValidationError {
    Expired,
    InvalidSignature,
    InvalidIssuer,
    InvalidSubject,
    NotYetValid,
    Malformed,
    Other(String),
}

/// Stack-staged flat JSON value captured during single-pass extra-claims scanning.
#[derive(Clone, Copy)]
pub(crate) enum FastExtraVal<'a> {
    /// Borrowed unescaped UTF-8 string slice.
    Str(&'a str),
    /// Non-negative 64-bit integer value.
    U64(u64),
    /// JSON boolean value.
    Bool(bool),
    /// JSON `null` literal.
    Null,
}
