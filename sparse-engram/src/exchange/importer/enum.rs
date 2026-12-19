use super::*;

/// Parsed exchange record borrowing unescaped fields directly from the source line.
pub(crate) enum BorrowedRecord<'a> {
    /// Relational triple recorded in neocortical semantic memory.
    Triple {
        /// Subject symbol text.
        subject: Cow<'a, str>,
        /// Relation symbol text.
        relation: Cow<'a, str>,
        /// Object symbol text.
        object: Cow<'a, str>,
    },
    /// Free-form text utterance observed in the temporal stream.
    Text {
        /// Raw utterance text.
        text: Cow<'a, str>,
    },
    /// Supervised text example stored as a labelled hippocampal SDR episode on import.
    Labelled {
        /// Target class label text.
        label: Cow<'a, str>,
        /// Input utterance text.
        text: Cow<'a, str>,
    },
    /// Discrete symbol stepped through the temporal stream.
    Symbol {
        /// Symbol text.
        symbol: Cow<'a, str>,
    },
    /// Quantized channel-tagged scalar reading in milli-units.
    Scalar {
        /// Scalar channel identifier.
        channel: Cow<'a, str>,
        /// Signed scalar value scaled by `1_000`.
        value_milli: i64,
    },
}
