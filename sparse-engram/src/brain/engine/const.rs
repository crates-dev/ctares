use super::*;

/// Single-token wildcard marker used in `ask` relational queries.
pub(crate) const QUERY_WILDCARD: &str = "?";

/// Diagnostic label used when an episodic recall hit carries a raw unlabelled SDR.
pub(crate) const LABEL_RAW_SDR: &str = "raw_sdr";

/// Maximum candidate tokens paired during free-form relational matching in `ask`.
pub(crate) const ASK_TOKEN_PAIR_CAP: usize = 8;

/// Maximum number of top hippocampal neighbor votes averaged per class.
pub(crate) const CLASSIFY_TOP_VOTES: usize = 3;

/// Maximum number of supporting neighbor votes awarded a density bonus.
pub(crate) const CLASSIFY_VOTE_CAP: usize = 5;

/// Provenance note attached to direct episodic recall answers.
pub(crate) const EXPL_EPISODE_RECALL: &str = "episodic recall";

/// Default confidence in basis points for directly observed semantic triples.
pub(crate) const OBSERVED_FACT_BPS: u16 = 9_000;

/// Maximum hippocampal candidates retrieved when predicting via CA1 chains.
pub(crate) const PRED_EPISODIC_LIMIT: usize = 16;

/// Divisor mapping cumulative episodic reward into an episodic prediction bonus.
pub(crate) const PRED_EPISODIC_REWARD_DIV: i32 = 5;

/// Maximum magnitude of the episodic prediction reward adjustment in basis points.
pub(crate) const PRED_EPISODIC_REWARD_CAP: i32 = 2_500;

/// Base confidence in basis points for an unrewarded one-shot CA1 episodic transition.
pub(crate) const PRED_EPISODIC_BASE: i32 = 3_500;

/// Minimum cue similarity in basis points for CA1 episodic sequence recall.
pub(crate) const PRED_EPISODIC_MIN_SIM_BPS: u16 = 5_000;

/// Divisor scaling the secondary prediction boost above the stronger cortical/episodic signal.
pub(crate) const PRED_BLEND_DIV: u32 = 4;

/// Maximum episode-ID span accumulated in a stack `u32` buffer during union text-index scoring.
pub(crate) const TEXT_INDEX_STACK_SPAN: usize = 4_096;

/// Maximum episode-ID span accumulated in a dense heap `Vec<u32>` before falling back to `BTreeMap`.
pub(crate) const TEXT_INDEX_DENSE_MAX_SPAN: usize = 16_384;

/// English preposition permitting `(R, E)` -> `(E, R)` reversal when immediately preceding `E`.
pub(crate) const QUERY_PREP_OF: &str = "of";

/// Approximate per-entry overhead in bytes for `text_token_index` `BTreeMap` accounting.
pub(crate) const TEXT_INDEX_ENTRY_OVERHEAD: usize = 24;

/// Minimum candidate limit requested from `find_text_episodes_by_tokens` during `recall_text`.
pub(crate) const RECALL_TOKEN_MIN_LIMIT: usize = 16;

/// Minimum containment in basis points for decoding a lexicon entry from predicted columns.
pub(crate) const PRED_MIN_CONTAINMENT_BPS: u16 = 3_000;

/// Maximum hippocampal episodes retrieved during supervised `classify_sdr`.
pub(crate) const CLASSIFY_RECALL_LIMIT: usize = 64;

/// Minimum similarity in basis points for hippocampal candidates during classification.
pub(crate) const CLASSIFY_MIN_RECALL_BPS: u16 = 2_500;

/// Extra confidence in basis points per supporting neighbor vote beyond the first.
pub(crate) const CLASSIFY_SUPPORT_BONUS: u32 = 50;

/// Minimum similarity in basis points required for vector-algebra analogy candidates.
pub(crate) const ANALOGY_MIN_VECTOR_BPS: u16 = 5_000;

/// Minimum score in basis points required for neocortical concept matches in `ask`.
pub(crate) const CONCEPT_MATCH_MIN_BPS: u16 = 2_000;

/// Provenance note attached to concept prototype matches.
pub(crate) const EXPL_CONCEPT_MATCH: &str = "concept assembly match";

/// Default relation names automatically registered as taxonomic inheritance when interned.
pub(crate) const INHERITANCE_RELATIONS: [&str; 3] = ["is_a", "type_of", "subclass_of"];

/// Default relation names automatically registered as transitive when interned.
pub(crate) const TRANSITIVE_RELATIONS: [&str; 4] = ["is_a", "part_of", "located_in", "causes"];

/// Deterministic tie-break priority table mapping each provenance source to its rank.
pub(crate) const BRAIN_SOURCE_PRIORITIES: [(AnswerSource, u8); 5] = [
    (AnswerSource::SemanticFact, 4),
    (AnswerSource::InferredFact, 3),
    (AnswerSource::Episode, 2),
    (AnswerSource::Concept, 1),
    (AnswerSource::Prediction, 0),
];
