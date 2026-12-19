use super::*;

/// Hierarchical neocortical concept assembly gated by Adaptive Resonance Theory vigilance.
#[derive(Clone, Data, Debug, Default, Eq)]
pub struct ConceptAssembly {
    /// Unique monotonically assigned concept identifier.
    #[get(type(copy))]
    pub(crate) id: u32,
    /// Hierarchy level (`0` exemplar, `1` intermediate abstraction, `2` superordinate).
    #[get(type(copy))]
    pub(crate) level: u8,
    /// Optional class label identifier associated with this assembly.
    #[get(type(copy))]
    pub(crate) label_id: Option<u32>,
    /// Derived top-`W` sparse prototype rebuilt from `bit_support`.
    pub(crate) prototype: Sdr,
    /// Strictly sorted weighted active-bit support entries (`weight >= 1`).
    pub(crate) bit_support: Vec<BitWeight>,
    /// Total number of training members absorbed into this assembly.
    #[get(type(copy))]
    pub(crate) member_count: u32,
    /// Optional parent assembly identifier at a strictly higher hierarchy level.
    #[get(type(copy))]
    pub(crate) parent_id: Option<u32>,
    /// Sorted direct child assembly identifiers rebuilt from `parent_id` links.
    pub(crate) child_ids: Vec<u32>,
    /// Cumulative activation count recorded for this assembly.
    #[get(type(copy))]
    pub(crate) activation_count: u32,
    /// Consolidation strength in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) strength_bps: u16,
    /// Derived sum of top-`W` prototype support weights.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) proto_weight_sum: u32,
    /// Derived sum of all weights stored in `bit_support`.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) total_weight_sum: u32,
}

/// Ranked concept classification or matching hit returned by [`Neocortex`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, PartialEq)]
#[new(pub(crate))]
pub struct ConceptMatch {
    /// Identifier of the matched concept assembly.
    #[get(type(copy))]
    pub(crate) concept_id: u32,
    /// Optional class label identifier of the matched assembly.
    #[get(type(copy))]
    pub(crate) label_id: Option<u32>,
    /// Hierarchy level (`0..=2`) of the matched assembly.
    #[get(type(copy))]
    pub(crate) level: u8,
    /// Combined support-dot and prototype similarity score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) score_bps: u16,
}

/// Summary of assembly merges and abstractions performed during NREM consolidation.
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, PartialEq)]
#[new(pub(crate))]
pub struct HierarchyReport {
    /// Number of redundant same-label L0 assemblies merged.
    #[get(type(copy))]
    pub(crate) assemblies_merged: u32,
    /// Number of new L1 and L2 superordinate assemblies created.
    #[get(type(copy))]
    pub(crate) abstractions_created: u32,
}

/// Serializable canonical snapshot of [`Neocortex`] state.
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct NeocortexState {
    /// Next concept identifier to allocate on creation.
    #[get(type(copy))]
    pub(crate) next_concept_id: u32,
    /// Concept assemblies sorted by ascending identifier.
    pub(crate) concepts: Vec<ConceptAssembly>,
    /// Semantic facts sorted by ascending `(subject, relation, object)`.
    pub(crate) facts: Vec<SemanticFact>,
    /// Induced Horn rules sorted by ascending `(first_rel, second_rel, inferred_rel)`.
    pub(crate) rules: Vec<LearnedRule>,
}

/// Diagnostic counts and memory footprint summary for [`Neocortex`].
#[derive(Clone, Copy, Data, Debug, Default, Eq, Hash, PartialEq)]
pub struct NeocortexStats {
    /// Total number of concept assemblies across all levels.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) concept_count: u32,
    /// Number of level-0 concept assemblies.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) l0_count: u32,
    /// Number of level-1 concept assemblies.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) l1_count: u32,
    /// Number of level-2 concept assemblies.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) l2_count: u32,
    /// Total number of stored semantic facts including hypotheses.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) fact_count: u32,
    /// Number of stored facts tagged with [`FactStatus::Hypothesis`].
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) hypothesis_count: u32,
    /// Number of induced Horn rules.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) rule_count: u32,
    /// Number of active per-relation in-memory sparse bundles.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) bundle_count: u32,
    /// Approximate resident memory footprint in bytes.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) estimated_ram_bytes: usize,
}
