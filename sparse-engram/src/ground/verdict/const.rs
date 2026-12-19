/// Stable code for [`AbstainReason::EmptyQuery`](crate::AbstainReason::EmptyQuery).
pub(crate) const CODE_EMPTY_QUERY: &str = "empty_query";

/// Stable code for [`AbstainReason::NoMatchingEvidence`](crate::AbstainReason::NoMatchingEvidence).
pub(crate) const CODE_NO_MATCHING_EVIDENCE: &str = "no_matching_evidence";

/// Stable code for [`AbstainReason::BelowConfidenceThreshold`](crate::AbstainReason::BelowConfidenceThreshold).
pub(crate) const CODE_BELOW_CONFIDENCE: &str = "below_confidence_threshold";

/// Stable code for [`AbstainReason::AmbiguousConflict`](crate::AbstainReason::AmbiguousConflict).
pub(crate) const CODE_AMBIGUOUS_CONFLICT: &str = "ambiguous_conflict";

/// Stable code for [`AbstainReason::OnlyUnverifiedOrHypothesis`](crate::AbstainReason::OnlyUnverifiedOrHypothesis).
pub(crate) const CODE_ONLY_UNVERIFIED: &str = "only_unverified_or_hypothesis";

/// Stable code for [`AbstainReason::NoTokenOverlap`](crate::AbstainReason::NoTokenOverlap).
pub(crate) const CODE_NO_TOKEN_OVERLAP: &str = "no_token_overlap";

/// Stable code for [`AbstainReason::NegationMismatch`](crate::AbstainReason::NegationMismatch).
pub(crate) const CODE_NEGATION_MISMATCH: &str = "negation_mismatch";

/// Stable code for [`AbstainReason::InvalidPolicy`](crate::AbstainReason::InvalidPolicy).
pub(crate) const CODE_INVALID_POLICY: &str = "invalid_policy";

/// Display message for an empty query abstention.
pub(crate) const MSG_EMPTY_QUERY: &str = "query is empty";

/// Display message when no candidate evidence matched the query.
pub(crate) const MSG_NO_MATCHING_EVIDENCE: &str = "no matching evidence found";

/// Display message when all retrieved candidates were excluded by verification rules.
pub(crate) const MSG_ONLY_UNVERIFIED: &str = "only unverified or hypothesis evidence matched";

/// Display message when candidates failed the required normalized token-overlap check.
pub(crate) const MSG_NO_TOKEN_OVERLAP: &str = "candidates lacked required query token overlap";

/// Display message when all matching candidates had opposite negation polarity.
pub(crate) const MSG_NEGATION_MISMATCH: &str = "candidate evidence has opposite negation polarity";

/// Display message when the active grounding policy failed validation.
pub(crate) const MSG_INVALID_POLICY: &str = "grounding policy is invalid";

/// Confidence reported on abstained verdicts in basis points.
pub(crate) const ABSTAIN_CONFIDENCE_BPS: u16 = 0;
