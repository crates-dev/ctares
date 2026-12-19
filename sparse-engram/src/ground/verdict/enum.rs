/// Explicit reason explaining why [`GroundedQuery`](crate::GroundedQuery) abstained.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AbstainReason {
    /// The query or required claim field was empty or contained only whitespace.
    EmptyQuery,
    /// No stored evidence matched the query before or after direct lookup.
    NoMatchingEvidence,
    /// The highest-scoring eligible candidate fell below `min_confidence_bps`.
    BelowConfidenceThreshold {
        /// Confidence of the top eligible candidate in basis points.
        best_bps: u16,
        /// Minimum confidence required by the policy in basis points.
        required_bps: u16,
    },
    /// At least two distinct normalized answers scored closer than `min_margin_bps`.
    AmbiguousConflict {
        /// Confidence of the top candidate in basis points.
        top_bps: u16,
        /// Confidence of the highest distinct competing candidate in basis points.
        runner_up_bps: u16,
    },
    /// Candidates existed, but all were predictions, disallowed inferences, or disallowed hypotheses.
    OnlyUnverifiedOrHypothesis,
    /// Eligible candidates existed, but none shared a required normalized query token.
    NoTokenOverlap,
    /// Eligible candidates matched query terms, but all carried opposite negation polarity.
    NegationMismatch,
    /// The supplied [`GroundPolicy`](crate::GroundPolicy) failed invariant validation.
    InvalidPolicy,
}
