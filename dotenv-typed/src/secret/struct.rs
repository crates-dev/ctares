/// Wrapper around a sensitive configuration string that always prints `[REDACTED]` in `Debug` and `Display`.
#[derive(Clone, Default, Eq, PartialEq)]
pub struct SecretString {
    /// Underlying secret value; accessed explicitly via [`SecretString::expose`].
    pub(crate) inner: String,
}
