use super::*;

/// Deduplication key `(normalized_text, source, is_hypothesis, explanation)` for citations.
pub(crate) type CitationKey = (String, AnswerSource, bool, String);

/// Ranked candidate group `(best_bps, normalized_text, display_text, supporting_citations)`.
pub(crate) type CandidateGroup = (u16, String, String, Vec<Citation>);

/// Optional resolved `(subject, relation, object)` lexicon identifier mask.
pub(crate) type SymbolMask = (Option<u32>, Option<u32>, Option<u32>);

/// Partition `(matched, negation_rejected, term_rejected)` emitted by grounding validation.
pub(crate) type GroundingSplit = (Vec<Citation>, Vec<Citation>, Vec<Citation>);
