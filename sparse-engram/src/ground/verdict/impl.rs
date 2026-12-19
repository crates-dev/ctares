use super::*;

/// Stable symbolic codes for [`AbstainReason`].
impl AbstainReason {
    /// Returns a stable snake-case machine-readable identifier for this abstention reason.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Stable ASCII code naming the variant.
    #[inline(always)]
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match *self {
            Self::EmptyQuery => CODE_EMPTY_QUERY,
            Self::NoMatchingEvidence => CODE_NO_MATCHING_EVIDENCE,
            Self::BelowConfidenceThreshold { .. } => CODE_BELOW_CONFIDENCE,
            Self::AmbiguousConflict { .. } => CODE_AMBIGUOUS_CONFLICT,
            Self::OnlyUnverifiedOrHypothesis => CODE_ONLY_UNVERIFIED,
            Self::NoTokenOverlap => CODE_NO_TOKEN_OVERLAP,
            Self::NegationMismatch => CODE_NEGATION_MISMATCH,
            Self::InvalidPolicy => CODE_INVALID_POLICY,
        }
    }
}

/// Human-readable diagnostic formatting for [`AbstainReason`].
impl Display for AbstainReason {
    /// Formats a concise English explanation of this abstention reason.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Destination formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting outcome.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match *self {
            Self::EmptyQuery => f.write_str(MSG_EMPTY_QUERY),
            Self::NoMatchingEvidence => f.write_str(MSG_NO_MATCHING_EVIDENCE),
            Self::BelowConfidenceThreshold {
                best_bps,
                required_bps,
            } => write!(
                f,
                "best confidence {best_bps} bps is below required {required_bps} bps"
            ),
            Self::AmbiguousConflict {
                top_bps,
                runner_up_bps,
            } => write!(
                f,
                "ambiguous conflict between top {top_bps} bps and runner-up {runner_up_bps} bps"
            ),
            Self::OnlyUnverifiedOrHypothesis => f.write_str(MSG_ONLY_UNVERIFIED),
            Self::NoTokenOverlap => f.write_str(MSG_NO_TOKEN_OVERLAP),
            Self::NegationMismatch => f.write_str(MSG_NEGATION_MISMATCH),
            Self::InvalidPolicy => f.write_str(MSG_INVALID_POLICY),
        }
    }
}

/// Constructors and status predicates for [`GroundVerdict`].
impl GroundVerdict {
    /// Returns the winning grounded answer text when `is_grounded()` is `true`.
    ///
    /// # Returns
    ///
    /// - `Option<&str>` - Borrowed grounded answer text, or `None` when abstained.
    #[inline(always)]
    #[must_use]
    pub fn get_answer(&self) -> Option<&str> {
        self.answer.as_deref()
    }

    /// Returns `true` when this verdict contains a grounded answer with no abstention reason.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if grounded, `false` otherwise.
    #[inline(always)]
    #[must_use]
    pub const fn is_grounded(&self) -> bool {
        let Self {
            answer,
            abstain_reason,
            ..
        }: &Self = self;
        answer.is_some() && abstain_reason.is_none()
    }

    /// Returns `true` when this verdict did not produce a grounded answer.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if abstained, `false` otherwise.
    #[inline(always)]
    #[must_use]
    pub const fn is_abstained(&self) -> bool {
        !self.is_grounded()
    }

    /// Constructs a grounded verdict carrying the winning answer, confidence, and citations.
    ///
    /// # Arguments
    ///
    /// - `String` - Winning grounded answer text.
    /// - `u16` - Winning confidence score in basis points.
    /// - `Vec<Citation>` - Supporting citations for the winning answer.
    ///
    /// # Returns
    ///
    /// - `Self` - Grounded verdict with empty alternatives and no abstention reason.
    #[inline(always)]
    #[must_use]
    pub fn grounded(answer: String, confidence_bps: u16, citations: Vec<Citation>) -> Self {
        Self {
            answer: Some(answer),
            confidence_bps,
            abstain_reason: None,
            citations,
            alternatives: Vec::new(),
        }
    }

    /// Constructs an abstained verdict carrying an explicit reason and optional diagnostic citations.
    ///
    /// # Arguments
    ///
    /// - `AbstainReason` - Reason grounding was refused.
    /// - `Vec<Citation>` - Supporting citations, if any.
    /// - `Vec<Citation>` - Competing or rejected citations for caller inspection.
    ///
    /// # Returns
    ///
    /// - `Self` - Abstained verdict with no answer and `0` bps confidence.
    #[inline(always)]
    #[must_use]
    pub fn abstained(
        reason: AbstainReason,
        citations: Vec<Citation>,
        alternatives: Vec<Citation>,
    ) -> Self {
        Self {
            answer: None,
            confidence_bps: ABSTAIN_CONFIDENCE_BPS,
            abstain_reason: Some(reason),
            citations,
            alternatives,
        }
    }
}
