/// Canonical binary tag for [`FactStatus::Observed`].
pub(crate) const TAG_OBSERVED: u8 = 0;

/// Canonical binary tag for [`FactStatus::Hypothesis`].
pub(crate) const TAG_HYPOTHESIS: u8 = 2;

/// Priority rank for [`FactStatus::Observed`].
pub(crate) const RANK_OBSERVED: u8 = 1;

/// Priority rank for [`FactStatus::Hypothesis`].
pub(crate) const RANK_HYPOTHESIS: u8 = 0;

/// Canonical binary tag for [`FactStatus::Consolidated`].
pub(crate) const TAG_CONSOLIDATED: u8 = 1;

/// Priority rank for [`FactStatus::Consolidated`].
pub(crate) const RANK_CONSOLIDATED: u8 = 2;

/// Error message returned when decoding an unrecognized [`FactStatus`] tag.
pub(crate) const ERR_INVALID_FACT_STATUS: &str = "invalid fact status tag";
