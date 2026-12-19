use super::*;

/// Canonical relational triple stored in neocortical semantic memory.
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct SemanticFact {
    /// Subject symbol identifier.
    #[get(type(copy))]
    pub(crate) subject: u32,
    /// Relation symbol identifier.
    #[get(type(copy))]
    pub(crate) relation: u32,
    /// Object symbol identifier.
    #[get(type(copy))]
    pub(crate) object: u32,
    /// Confidence score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// Number of observations or confirmations supporting this fact.
    #[get(type(copy))]
    pub(crate) support: u32,
    /// Epistemic status of the fact.
    #[get(type(copy))]
    pub(crate) status: FactStatus,
}

/// Input specification for recording or upgrading a [`SemanticFact`] and its sparse bundle entry.
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct FactInput {
    /// Subject symbol identifier.
    #[get(type(copy))]
    pub(crate) subject: u32,
    /// Relation symbol identifier.
    #[get(type(copy))]
    pub(crate) relation: u32,
    /// Object symbol identifier.
    #[get(type(copy))]
    pub(crate) object: u32,
    /// Optional subject SDR used to populate the relation's sparse block-code bundle.
    #[get(skip)]
    pub(crate) subject_sdr: Option<Sdr>,
    /// Optional object SDR used to populate the relation's sparse block-code bundle.
    #[get(skip)]
    pub(crate) object_sdr: Option<Sdr>,
    /// Confidence score in basis points (clamped to `0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// Epistemic status attached to this assertion.
    #[get(type(copy))]
    pub(crate) status: FactStatus,
}

/// Data-driven two-hop Horn rule `(first_rel, second_rel) => inferred_rel` induced during REM.
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct LearnedRule {
    /// First relation identifier in the two-hop premise.
    #[get(type(copy))]
    pub(crate) first_rel: u32,
    /// Second relation identifier in the two-hop premise.
    #[get(type(copy))]
    pub(crate) second_rel: u32,
    /// Inferred direct relation identifier closing the triangle.
    #[get(type(copy))]
    pub(crate) inferred_rel: u32,
    /// Count of distinct observed `(x, z)` triangles supporting this rule.
    #[get(type(copy))]
    pub(crate) support: u32,
    /// Empirical precision in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
}

/// Direct or inferred relational match returned by [`Neocortex::query_facts`] or analogies.
#[derive(Clone, Debug, Default, Eq, Getter, Hash, New, PartialEq)]
#[new(pub(crate))]
pub struct RelationMatch {
    /// Subject symbol identifier.
    #[get(type(copy))]
    pub(crate) subject: u32,
    /// Relation symbol identifier.
    #[get(type(copy))]
    pub(crate) relation: u32,
    /// Object symbol identifier.
    #[get(type(copy))]
    pub(crate) object: u32,
    /// Combined match confidence in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// Epistemic status of the matched fact or derivation.
    #[get(type(copy))]
    pub(crate) status: FactStatus,
    /// Hop count (`1` for direct facts, `>= 2` for inferred paths).
    #[get(type(copy))]
    pub(crate) hops: u8,
    /// Sequence of supporting `(subject, relation, object)` triples along the derivation path.
    pub(crate) path: Vec<(u32, u32, u32)>,
}

/// Parameters controlling REM Horn-rule induction and hypothesis emission.
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct RuleInductionParams {
    /// Minimum triangle support count required to induce a rule.
    #[get(type(copy))]
    pub(crate) min_support: u32,
    /// Minimum empirical precision in basis points required to induce a rule.
    #[get(type(copy))]
    pub(crate) min_precision_bps: u16,
    /// Maximum number of novel hypothesis facts emitted in one pass.
    #[get(type(copy))]
    pub(crate) max_new: u32,
    /// Minimum confidence in basis points required to emit or retain a hypothesis.
    #[get(type(copy))]
    pub(crate) min_hypothesis_bps: u16,
}

/// Summary returned by [`Neocortex::induce_rules_and_hypotheses`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, PartialEq)]
#[new(pub(crate))]
pub struct InferenceReport {
    /// Number of newly induced Horn rules added during the pass.
    #[get(type(copy))]
    pub(crate) rules_induced: u32,
    /// Number of novel hypothesis facts created during the pass.
    #[get(type(copy))]
    pub(crate) hypotheses_created: u32,
    /// Number of weak hypothesis facts pruned during the pass.
    #[get(type(copy))]
    pub(crate) hypotheses_pruned: u32,
}

/// In-memory sparse block-code superposition accumulator rebuilt from canonical semantic facts.
#[derive(Clone, Debug, Default, Eq, Getter, GetterMut)]
pub struct SparseBundle {
    /// Signed per-bit superposition counts of length equal to the SDR width.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) counts: Vec<i16>,
    /// Number of currently superposed bound SDR entries.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) entry_count: u32,
    /// Block size associated with `block_pos_sums` (`0` when uncached).
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) block_size: u16,
    /// Derived per-block sum of positive entries in `counts`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) block_pos_sums: Vec<i32>,
}
