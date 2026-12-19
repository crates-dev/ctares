use super::*;

/// Single piece of stored or derived evidence attached to a [`GroundVerdict`].
#[derive(Clone, Debug, Eq, Getter, Hash, New, PartialEq)]
pub struct Citation {
    /// Answer text or stored note body represented by this citation.
    pub(crate) text: String,
    /// Originating [`EngramBrain`] subsystem that produced the evidence.
    #[get(type(copy))]
    pub(crate) source: AnswerSource,
    /// Evidence confidence score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// `true` when backed by an unverified REM-induced hypothesis fact.
    #[get(type(copy))]
    pub(crate) is_hypothesis: bool,
    /// `true` when the citation is a non-hypothesis direct semantic fact or episode.
    #[get(type(copy))]
    pub(crate) verified: bool,
    /// Human-readable provenance note or multi-hop derivation chain.
    pub(crate) explanation: String,
}
