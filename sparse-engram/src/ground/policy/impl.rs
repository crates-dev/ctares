use super::*;

/// Defaults [`GroundPolicy`] to [`GroundPolicy::strict`].
impl Default for GroundPolicy {
    /// Returns the strict default grounding policy.
    ///
    /// # Returns
    ///
    /// - `Self` - Strict default grounding policy.
    #[inline(always)]
    fn default() -> Self {
        Self::strict()
    }
}

/// Presets and invariant validation for [`GroundPolicy`].
impl GroundPolicy {
    /// Creates a new [`GroundPolicy`] configured with [`Self::strict`].
    ///
    /// # Returns
    ///
    /// - `Self` - Strict default grounding policy.
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self::strict()
    }

    /// Returns the conservative default policy allowing only verified direct facts and episodes.
    ///
    /// # Returns
    ///
    /// - `Self` - Strict grounding policy with `5_000` bps confidence and `800` bps margin.
    #[inline(always)]
    #[must_use]
    pub fn strict() -> Self {
        Self {
            min_confidence_bps: DEFAULT_MIN_CONFIDENCE_BPS,
            min_margin_bps: DEFAULT_MIN_MARGIN_BPS,
            allow_inferred: false,
            allow_hypotheses: false,
            require_lexicon_term_match: true,
            allow_lexical_fallback: true,
            max_citations: DEFAULT_MAX_CITATIONS,
            max_alternatives: DEFAULT_MAX_ALTERNATIVES,
            min_content_overlap_bps: DEFAULT_MIN_CONTENT_OVERLAP_BPS,
            reject_conflicting_claims: true,
        }
    }

    /// Returns a policy based on [`Self::strict`] that permits non-hypothesis inferred evidence.
    ///
    /// # Returns
    ///
    /// - `Self` - Grounding policy with `allow_inferred = true` and `allow_hypotheses = false`.
    #[inline(always)]
    #[must_use]
    pub fn inferred() -> Self {
        let mut policy: Self = Self::strict();
        let _: &mut Self = policy.set_allow_inferred(true).set_allow_hypotheses(false);
        policy
    }

    /// Validates that all basis-point bounds and citation limits lie within valid ranges.
    ///
    /// # Returns
    ///
    /// - `Result<(), EngramError>` - `Ok(())` when valid, or `Err(EngramError::InvalidConfig(_))`.
    pub fn validate(&self) -> Result<(), EngramError> {
        if self.get_min_confidence_bps() > BPS_SCALE {
            return Err(EngramError::InvalidConfig(
                ERR_MIN_CONFIDENCE_RANGE.to_string(),
            ));
        }
        if self.get_min_margin_bps() > BPS_SCALE {
            return Err(EngramError::InvalidConfig(ERR_MIN_MARGIN_RANGE.to_string()));
        }
        if self.get_min_content_overlap_bps() > BPS_SCALE {
            return Err(EngramError::InvalidConfig(
                ERR_MIN_OVERLAP_RANGE.to_string(),
            ));
        }
        if self.get_max_citations() < MIN_CITATIONS {
            return Err(EngramError::InvalidConfig(
                ERR_MAX_CITATIONS_ZERO.to_string(),
            ));
        }
        Ok(())
    }
}
