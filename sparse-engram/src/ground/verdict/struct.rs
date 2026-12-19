use super::*;

/// Result of a closed-world grounded query or claim check.
#[derive(Clone, Debug, Eq, Getter, Hash, PartialEq)]
pub struct GroundVerdict {
    /// Grounded answer text when `is_grounded()` is `true` (read via `get_answer()`).
    #[get(skip)]
    pub(crate) answer: Option<String>,
    /// Winning confidence in basis points (`0` when abstained).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// Explicit abstention reason when the query could not be grounded.
    #[get(type(copy))]
    pub(crate) abstain_reason: Option<AbstainReason>,
    /// Supporting citations backing a grounded answer, truncated to `max_citations`.
    pub(crate) citations: Vec<Citation>,
    /// Competing or filtered-out citations inspected during an abstention, truncated to `max_alternatives`.
    pub(crate) alternatives: Vec<Citation>,
}
