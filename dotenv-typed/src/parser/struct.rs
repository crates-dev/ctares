use super::*;

/// Namespace for stateless `.env` document parsing utilities.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DotenvParser;

/// Zero-copy borrowed `.env` view backed directly by the input `&'a str` with lazy expansion storage.
#[derive(Clone, Debug)]
pub struct EnvView<'a> {
    /// Original `.env` source slice borrowed without copying.
    pub(crate) source: &'a str,
    /// Lazy overflow storage populated only for escaped or interpolated values.
    pub(crate) expanded: String,
    /// Unique parsed entries indexing into `source` (`< source.len()`) or `expanded` (`>= source.len()`).
    pub(crate) entries: EntryStore,
    /// Compact SIMD tag table (`<= 32` entries) or open-addressing heap hash index.
    pub(crate) buckets: BucketTable,
}
