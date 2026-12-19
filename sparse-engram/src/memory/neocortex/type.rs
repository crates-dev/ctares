use super::*;

/// Canonical `(subject, relation, object)` triple key.
pub(crate) type FactTriple = (u32, u32, u32);

/// Canonical `(first_rel, second_rel, inferred_rel)` rule key.
pub(crate) type RuleKey = (u32, u32, u32);

/// Wildcard query filter `(subject, relation, object, max_hops)`.
pub(crate) type QueryFilter = (Option<u32>, Option<u32>, Option<u32>, u8);

/// Deduplicated query result map keyed by canonical fact triple.
pub(crate) type MatchTable = BTreeMap<FactTriple, RelationMatch>;

/// Deterministic BFS queue state `(node, depth, confidence_bps, status, path)`.
pub(crate) type BfsState = (u32, u8, u16, FactStatus, Vec<FactTriple>);

/// Map from two-hop relation pair `(r1, r2)` to distinct connected `(x, z)` node pairs.
pub(crate) type RulePairMap = BTreeMap<(u32, u32), BTreeSet<(u32, u32)>>;

/// Ranking key preferring higher status rank, higher confidence, and fewer hops.
pub(crate) type MatchRank = (Reverse<u8>, Reverse<u16>, u8);

/// BFS visited-node rank `(status_priority_rank, confidence_bps)` preventing hypothesis paths from masking observed ones.
pub(crate) type VisitRank = (u8, u16);

/// Derived concept prototype alongside its top-`W` weight sum and full support weight sum.
pub(crate) type SupportMeta = (Sdr, u32, u32);

/// Concept eviction ordering key `(has_children, strength_bps, activation_count, member_count, concept_id)`.
pub(crate) type ConceptEvictKey = (bool, u16, u32, u32, u32);

/// Lazy min-heap entry for [`Neocortex`] weakest-concept eviction.
pub(crate) type EvictConceptEntry = Reverse<ConceptEvictKey>;

/// Lazy max-heap entry `(similarity_bps, Reverse(id_a), Reverse(id_b), ver_a, ver_b)` for L0 merging.
pub(crate) type MergeHeapEntry = (u16, Reverse<u32>, Reverse<u32>, u32, u32);

/// Derived mapping from supervised class label identifier to its L0 concept identifiers.
pub(crate) type LabelConceptMap = BTreeMap<u32, BTreeSet<u32>>;

/// Disjoint borrow of the concept table and lazy concept-eviction min-heap.
pub(crate) type ConceptEvictParts<'a> = (
    &'a BTreeMap<u32, ConceptAssembly>,
    &'a mut BinaryHeap<EvictConceptEntry>,
);

/// Disjoint mutable borrow of the three secondary persisted fact indices.
pub(crate) type FactIndexParts<'a> = (
    &'a mut BTreeSet<FactTriple>,
    &'a mut BTreeSet<FactTriple>,
    &'a mut BTreeSet<FactTriple>,
);

/// Disjoint borrow of canonical facts alongside mutable bundle membership and relation bundles.
pub(crate) type FactStoreParts<'a> = (
    &'a BTreeMap<FactTriple, SemanticFact>,
    &'a mut BTreeSet<FactTriple>,
    &'a mut BTreeMap<u32, SparseBundle>,
);
