use super::*;

/// Slow hierarchical semantic memory combining ART-gated concepts, relational facts, Horn rules, and SBC bundles.
#[derive(Clone, Debug, Getter, GetterMut)]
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
    /// Derived lazy min-heap tracking weakest concepts for `O(log C)` eviction at capacity.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) evict_heap: BinaryHeap<EvictConceptEntry>,
    /// Derived per-label index of live level-0 concept identifiers.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) label_l0_index: LabelConceptMap,
    /// Canonical semantic facts keyed by `(subject, relation, object)`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) facts: BTreeMap<FactTriple, SemanticFact>,
    /// Derived persisted index storing `(object, relation, subject)` for reverse lookups.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) facts_by_obj: BTreeSet<FactTriple>,
    /// Derived persisted index storing `(relation, subject, object)` for relation-scoped scans.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) facts_by_rel: BTreeSet<FactTriple>,
    /// Derived persisted index storing `(subject, object, relation)` for pair lookups and REM induction.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) facts_by_sub_obj: BTreeSet<FactTriple>,
    /// Set of non-hypothesis fact triples currently accumulated into `bundles` to prevent double counting.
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
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) inheritance_relations: BTreeSet<u32>,
    /// Relation identifiers traversed transitively during queries.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) transitive_relations: BTreeSet<u32>,
}
