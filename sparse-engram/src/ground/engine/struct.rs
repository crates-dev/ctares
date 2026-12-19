use super::*;

/// Closed-world, deterministic query evaluator enforcing a [`GroundPolicy`] over [`EngramBrain`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, New, PartialEq)]
pub struct GroundedQuery {
    /// Active verification, overlap, confidence, and conflict-margin policy.
    pub(crate) policy: GroundPolicy,
}

/// Pre-extracted grounding terms, identifiers, numeric tokens, and polarity for a free-form query.
pub(crate) struct QueryProfile {
    /// Ordered non-stopword, non-negation content terms.
    pub(crate) terms: Vec<String>,
    /// Deduplicated set of content terms.
    pub(crate) unique_set: BTreeSet<String>,
    /// Deduplicated compound identifiers containing `-` or `.`.
    pub(crate) compound_ids: Vec<String>,
    /// Deduplicated digit-bearing content terms requiring exact presence.
    pub(crate) numeric_terms: Vec<String>,
    /// Explicit negation polarity of the query.
    pub(crate) negated: bool,
}
