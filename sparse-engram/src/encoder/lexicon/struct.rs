use super::*;

/// Single interned string record within a [`Lexicon`].
#[derive(Clone, Debug, Default, Eq, Getter, Hash, New, Ord, PartialEq, PartialOrd)]
pub struct LexiconEntry {
    /// Contiguous zero-based lexicon identifier.
    #[get(type(copy))]
    pub(crate) id: u32,
    /// Original UTF-8 string stored for this entry.
    pub(crate) text: String,
    /// Encoding domain separating otherwise identical strings.
    #[get(type(copy))]
    pub(crate) mode: EncodingMode,
}

/// Append-only bidirectional table mapping `(EncodingMode, String)` keys to contiguous `u32` IDs.
#[derive(Clone, Debug, Default, Eq, Getter, GetterMut, PartialEq)]
pub struct Lexicon {
    /// Contiguous entry list indexed directly by `id as usize`.
    #[get_mut(pub(crate))]
    pub(crate) entries: Vec<LexiconEntry>,
    /// Deterministic reverse lookup map from `(mode, text)` to `id`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) index: BTreeMap<(EncodingMode, String), u32>,
}
