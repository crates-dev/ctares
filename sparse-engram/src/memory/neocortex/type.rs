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

/// Adjacency index mapping a symbol identifier to its sorted incident facts.
pub(crate) type NodeFactIndex = BTreeMap<u32, Vec<SemanticFact>>;

/// Adjacency index mapping `(node, relation)` to `(neighbor, confidence_bps, status)` tuples.
pub(crate) type PairRelIndex = BTreeMap<(u32, u32), Vec<(u32, u16, FactStatus)>>;

/// Map from two-hop relation pair `(r1, r2)` to distinct connected `(x, z)` node pairs.
pub(crate) type RulePairMap = BTreeMap<(u32, u32), BTreeSet<(u32, u32)>>;

/// Ranking key preferring higher status rank, higher confidence, and fewer hops.
pub(crate) type MatchRank = (Reverse<u8>, Reverse<u16>, u8);
