/// Supported line-oriented wire formats for batch import and export.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum DataFormat {
    /// Tab-separated values with strict backslash escaping (default).
    #[default]
    Tsv,
    /// Flat RFC-8259 JSON Lines with one object per record.
    Jsonl,
}
