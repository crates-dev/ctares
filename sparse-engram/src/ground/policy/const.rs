use super::*;

/// Default minimum confidence in basis points required to return a grounded answer.
pub(crate) const DEFAULT_MIN_CONFIDENCE_BPS: u16 = BPS_HALF;

/// Default minimum gap in basis points between the top answer and a distinct runner-up.
pub(crate) const DEFAULT_MIN_MARGIN_BPS: u16 = 800;

/// Default maximum number of supporting citations retained on a grounded verdict.
pub(crate) const DEFAULT_MAX_CITATIONS: usize = 5;

/// Default maximum number of alternative or rejected citations retained on an abstention.
pub(crate) const DEFAULT_MAX_ALTERNATIVES: usize = 3;

/// Minimum allowed citation cap on a valid [`GroundPolicy`].
pub(crate) const MIN_CITATIONS: usize = 1;

/// Validation error emitted when `min_confidence_bps` exceeds `BPS_SCALE`.
pub(crate) const ERR_MIN_CONFIDENCE_RANGE: &str = "min_confidence_bps must not exceed 10_000";

/// Validation error emitted when `min_margin_bps` exceeds `BPS_SCALE`.
pub(crate) const ERR_MIN_MARGIN_RANGE: &str = "min_margin_bps must not exceed 10_000";

/// Default minimum content-term coverage in basis points required by strict grounding (`100%`).
pub(crate) const DEFAULT_MIN_CONTENT_OVERLAP_BPS: u16 = BPS_SCALE;

/// Validation error emitted when `min_content_overlap_bps` exceeds `BPS_SCALE`.
pub(crate) const ERR_MIN_OVERLAP_RANGE: &str = "min_content_overlap_bps must not exceed 10_000";

/// Validation error emitted when `max_citations` is zero.
pub(crate) const ERR_MAX_CITATIONS_ZERO: &str = "max_citations must be at least 1";
