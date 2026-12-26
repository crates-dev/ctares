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
    /// Stored parsed entries indexing into `source` (`< source.len()`) or `expanded` (`>= source.len()`).
    pub(crate) entries: Vec<EnvEntry>,
    /// Lazily materialized lookup index built on first lookup or `$VAR` interpolation.
    pub(crate) index: OnceLock<Box<LazyIndex>>,
    /// `true` when lazy parsing observed a potential duplicate key requiring deduplication.
    pub(crate) possible_dups: bool,
}
