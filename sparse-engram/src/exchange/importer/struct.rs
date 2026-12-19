use super::*;

/// Zero-sized namespace for bounded TSV and JSONL batch parsing and ingestion.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DataImporter;

/// Stack-allocated scratch slots holding the nine known flat RFC-8259 JSON record fields.
#[derive(Default)]
pub(crate) struct JsonFields<'a> {
    /// Record variant tag (`kind`).
    pub(crate) kind: Option<Cow<'a, str>>,
    /// Triple subject symbol (`subject`).
    pub(crate) subject: Option<Cow<'a, str>>,
    /// Triple relation symbol (`relation`).
    pub(crate) relation: Option<Cow<'a, str>>,
    /// Triple object symbol (`object`).
    pub(crate) object: Option<Cow<'a, str>>,
    /// Free-form or labelled utterance text (`text`).
    pub(crate) text: Option<Cow<'a, str>>,
    /// Supervised class label (`label`).
    pub(crate) label: Option<Cow<'a, str>>,
    /// Discrete symbol text (`symbol`).
    pub(crate) symbol: Option<Cow<'a, str>>,
    /// Scalar channel identifier (`channel`).
    pub(crate) channel: Option<Cow<'a, str>>,
    /// Signed scalar reading in milli-units (`value_milli`).
    pub(crate) value_milli: Option<i64>,
    /// Count of distinct known keys populated in this object.
    pub(crate) count: usize,
}
