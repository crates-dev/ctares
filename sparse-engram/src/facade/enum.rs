/// High-level closed-world grounding verdict returned by [`GroundedMemory::ask_grounded`](crate::GroundedMemory::ask_grounded).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum GroundedVerdictKind {
    /// Query matched verified evidence with sufficient confidence and no ambiguity.
    Grounded,
    /// Candidate evidence existed, but fell below strict confidence or verification thresholds.
    Uncertain,
    /// Query was empty or no matching evidence existed in stored memory.
    #[default]
    Unknown,
    /// Evidence conflicted ambiguously or contradicted the query's negation polarity.
    Contradicted,
}
