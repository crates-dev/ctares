use super::*;

/// Deterministic thresholds and epistemic filters governing grounded retrieval and abstention.
#[derive(Clone, Copy, Data, Debug, Eq, PartialEq)]
pub struct GroundPolicy {
    /// Minimum winning confidence in basis points (`0..=10_000`) required to ground an answer.
    #[get(type(copy))]
    pub(crate) min_confidence_bps: u16,
    /// Minimum lead in basis points (`0..=10_000`) required over the highest distinct runner-up.
    #[get(type(copy))]
    pub(crate) min_margin_bps: u16,
    /// Whether non-hypothesis inferred facts and concept matches may satisfy a query.
    #[get(type(copy))]
    pub(crate) allow_inferred: bool,
    /// Whether unverified REM-induced hypothesis facts may satisfy a query.
    #[get(type(copy))]
    pub(crate) allow_hypotheses: bool,
    /// Whether free-form queries must share at least one normalized token with candidate text or explanation.
    #[get(type(copy))]
    pub(crate) require_lexicon_term_match: bool,
    /// Whether free-form queries also scan stored text notes by exact normalized token overlap.
    #[get(type(copy))]
    pub(crate) allow_lexical_fallback: bool,
    /// Maximum number of supporting citations returned with a grounded verdict (`>= 1`).
    #[get(type(copy))]
    pub(crate) max_citations: usize,
    /// Maximum number of competing or rejected citations returned on an abstention verdict.
    #[get(type(copy))]
    pub(crate) max_alternatives: usize,
}
