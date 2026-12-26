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

/// Zero-allocation borrowed JSON value for validated extra JWT claims.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExtraClaimValueRef<'a> {
    /// Borrowed UTF-8 string value.
    Str(&'a str),
    /// Non-negative 64-bit integer value.
    U64(u64),
    /// Signed 64-bit integer value.
    I64(i64),
    /// 64-bit floating-point value.
    F64(f64),
    /// JSON boolean value.
    Bool(bool),
    /// JSON `null` value.
    Null,
    /// Borrowed fallback `serde_json::Value` for nested containers.
    Json(&'a Value),
}
