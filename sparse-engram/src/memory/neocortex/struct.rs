use super::*;

/// Slow hierarchical semantic memory combining ART-gated concepts, relational facts, Horn rules, and SBC bundles.
#[derive(Clone, Debug, Default, Eq, Getter, GetterMut, PartialEq)]
pub struct Neocortex {
    /// Fixed SDR and sparse block-code geometry enforced across concepts and bundles.
    #[get_mut(skip)]
    pub(crate) sdr_config: SdrConfig,
    /// ART vigilance, support-capacity, and traversal parameters.
    #[get_mut(skip)]
    pub(crate) config: NeocortexConfig,
    /// Next monotonically assigned concept assembly identifier.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    pub(crate) next_concept_id: u32,
    /// Concept assemblies across levels `0..=2` ordered by ascending identifier.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) concepts: BTreeMap<u32, ConceptAssembly>,
    /// Derived inverted posting-list index over concept `prototype` SDRs.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) index: InvertedBitIndex,
    /// Canonical semantic facts keyed by `(subject, relation, object)`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) facts: BTreeMap<FactTriple, SemanticFact>,
    /// Set of fact triples currently accumulated into `bundles` to prevent double counting.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) bundled_facts: BTreeSet<FactTriple>,
    /// Derived per-relation in-memory sparse block-code superposition bundles.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) bundles: BTreeMap<u32, SparseBundle>,
    /// Induced two-hop Horn rules keyed by `(first_rel, second_rel, inferred_rel)`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) rules: BTreeMap<RuleKey, LearnedRule>,
    /// Relation identifiers traversed as taxonomy inheritance edges during queries.
    #[get_mut(pub(crate))]
    pub(crate) inheritance_relations: BTreeSet<u32>,
    /// Relation identifiers traversed transitively during queries.
    #[get_mut(pub(crate))]
    pub(crate) transitive_relations: BTreeSet<u32>,
}

/// Temporary deterministic adjacency index built once per multi-hop relational query.
#[derive(Clone, Debug, Default, Getter)]
pub(crate) struct QueryIndex {
    /// Outgoing facts grouped by subject identifier.
    #[get(pub(crate))]
    pub(crate) by_sub: NodeFactIndex,
    /// Incoming facts grouped by object identifier.
    #[get(pub(crate))]
    pub(crate) by_obj: NodeFactIndex,
    /// Outgoing neighbors grouped by `(subject, relation)`.
    #[get(pub(crate))]
    pub(crate) by_sub_rel: PairRelIndex,
    /// Incoming neighbors grouped by `(object, relation)`.
    #[get(pub(crate))]
    pub(crate) by_obj_rel: PairRelIndex,
    /// All canonical facts grouped by relation identifier.
    #[get(pub(crate))]
    pub(crate) by_rel: NodeFactIndex,
}
