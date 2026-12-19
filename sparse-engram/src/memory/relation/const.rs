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

/// Fixed-point probability scale (`10^18`) for exact binomial baseline arithmetic.
pub(crate) const BUNDLE_PROB_SCALE: u128 = 1_000_000_000_000_000_000;

/// Half-probability fallback (`0.5 * 10^18`) when exact zero-hit mass underflows at extreme load.
pub(crate) const BUNDLE_HALF_PROB: u128 = BUNDLE_PROB_SCALE / 2;
