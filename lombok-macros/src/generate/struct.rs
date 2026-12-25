/// Fixed-capacity stack UTF-8 formatting buffer that avoids heap allocations
/// when formatting identifiers and short generated string literals.
pub(crate) struct StackFmtBuf {
    /// Backing UTF-8 byte storage.
    pub(crate) buf: [u8; 128],
    /// Number of initialized UTF-8 bytes currently written to `buf`.
    pub(crate) len: usize,
    /// Set to `true` if a write exceeded the 128-byte stack capacity.
    pub(crate) overflow: bool,
}
