/// Encoding domain indicating how a lexicon entry maps into a sparse block code.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum EncodingMode {
    /// Atomic symbolic identifier.
    #[default]
    Symbol,
    /// Free-form tokenized text sequence.
    Text,
    /// Categorical label value.
    Category,
    /// Named scalar measurement channel.
    ScalarChannel,
}
