/// Single typed observation record exchanged in TSV or JSONL batches.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ExchangeRecord {
    /// Relational triple recorded in neocortical semantic memory.
    Triple {
        /// Subject symbol text.
        subject: String,
        /// Relation symbol text.
        relation: String,
        /// Object symbol text.
        object: String,
    },
    /// Free-form text utterance observed in the temporal stream.
    Text {
        /// Raw utterance text.
        text: String,
    },
    /// Supervised text example stored as a labelled hippocampal SDR episode on import.
    Labelled {
        /// Target class label text.
        label: String,
        /// Input utterance text encoded into an SDR on import.
        text: String,
    },
    /// Discrete symbol stepped through the temporal stream.
    Symbol {
        /// Symbol text.
        symbol: String,
    },
    /// Quantized channel-tagged scalar reading in milli-units.
    Scalar {
        /// Scalar channel identifier.
        channel: String,
        /// Signed scalar value scaled by `1_000`.
        value_milli: i64,
    },
}
