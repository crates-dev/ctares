/// Structured payload metadata attached to a hippocampal [`Episode`](crate::Episode).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum EpisodePayload {
    /// Unlabelled raw sparse pattern with no attached lexicon symbol.
    #[default]
    Raw,
    /// Discrete lexicon symbol identifier.
    Symbol(u32),
    /// Lexicon text entry identifier.
    Text(u32),
    /// Relational triple referencing lexicon identifiers.
    Triple {
        /// Subject symbol identifier.
        subject: u32,
        /// Relation symbol identifier.
        relation: u32,
        /// Object symbol identifier.
        object: u32,
    },
    /// Quantized scalar reading in milli-units attached to a channel symbol.
    Scalar {
        /// Scalar channel symbol identifier.
        channel: u32,
        /// Signed scalar value scaled by `1_000`.
        value_milli: i64,
    },
    /// Supervised training example associating a pattern with a class identifier.
    Labelled {
        /// Optional human-readable lexicon identifier for the label.
        label: Option<u32>,
        /// Stable numeric class identifier used by the neocortex.
        class_id: u32,
    },
}
