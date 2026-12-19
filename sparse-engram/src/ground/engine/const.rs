use super::*;

/// Maximum candidate rows fetched per underlying [`EngramBrain`] retrieval call.
pub(crate) const QUERY_CANDIDATE_LIMIT: usize = 32;

/// Maximum indexed text episodes inspected by the lexical fallback pass.
pub(crate) const LEXICAL_CANDIDATE_LIMIT: usize = 64;

/// Single-token wildcard marker indicating an open slot in a relational query.
pub(crate) const WILDCARD_TOKEN: &str = "?";

/// Alternate single-token wildcard marker excluded from three-token claim dispatch.
pub(crate) const WILDCARD_STAR: &str = "*";

/// Trailing question-mark character stripped from endpoint tokens before claim dispatch.
pub(crate) const CHAR_QUESTION: char = '?';

/// Direct single-hop query limit used before falling back to multi-hop diagnostics.
pub(crate) const DIRECT_QUERY_HOPS: u8 = 1;

/// Exact whitespace-separated token count for a wildcard triple query.
pub(crate) const TRIPLE_TOKEN_COUNT: usize = 3;

/// Exact wildcard count required to dispatch a three-token query to `answer_relation`.
pub(crate) const SINGLE_WILDCARD_COUNT: usize = 1;

/// Fixed-point basis-point scale widened to `usize` for lexical overlap arithmetic.
pub(crate) const LEXICAL_SCALE: usize = BPS_SCALE as usize;

/// Maximum basis-point contribution from query-token coverage in lexical note fallback.
pub(crate) const LEXICAL_COVERAGE_WEIGHT: usize = 8_000;

/// Maximum basis-point contribution from note-token precision in lexical note fallback.
pub(crate) const LEXICAL_PRECISION_WEIGHT: usize = 1_500;

/// Upper confidence cap in basis points for lexical note fallback citations.
pub(crate) const LEXICAL_MAX_BPS: usize = 9_500;

/// Lower-bound denominator guard for integer division.
pub(crate) const MIN_DENOMINATOR: usize = 1;

/// Tie-break source priority assigned to direct semantic facts.
pub(crate) const PRIO_SEMANTIC_FACT: u8 = 4;

/// Tie-break source priority assigned to inferred facts.
pub(crate) const PRIO_INFERRED_FACT: u8 = 3;

/// Tie-break source priority assigned to episodic citations.
pub(crate) const PRIO_EPISODE: u8 = 2;

/// Tie-break source priority assigned to concept matches.
pub(crate) const PRIO_CONCEPT: u8 = 1;

/// Tie-break source priority assigned to predictions.
pub(crate) const PRIO_PREDICTION: u8 = 0;

/// Provenance explanation attached to exact lexical note-fallback citations.
pub(crate) const EXPL_LEXICAL_MATCH: &str = "lexical note token match";

/// Separator between derivation edges inside structured fact explanations.
pub(crate) const EXPL_PATH_SEP: &str = "; ";

/// Opening edge delimiter preceding a relation name in a derivation explanation.
pub(crate) const EXPL_ARROW_LEFT: &str = " -[";

/// Closing edge delimiter following a relation name in a derivation explanation.
pub(crate) const EXPL_ARROW_RIGHT: &str = "]-> ";

/// Provenance prefix attached to directly observed or consolidated semantic claims.
pub(crate) const EXPL_DIRECT_FACT: &str = "direct semantic fact";

/// Provenance prefix attached to unverified hypothesis claims.
pub(crate) const EXPL_HYPOTHESIS_FACT: &str = "unverified hypothesis fact";

/// Direct verified provenance categories permitted even under strict grounding policies.
pub(crate) const GROUND_ALLOWED_VERIFIED: [AnswerSource; 2] =
    [AnswerSource::Episode, AnswerSource::SemanticFact];

/// All non-predictive provenance categories (predictions are always excluded from grounding).
pub(crate) const GROUND_ALLOWED_NON_PREDICTION: [AnswerSource; 4] = [
    AnswerSource::Episode,
    AnswerSource::SemanticFact,
    AnswerSource::InferredFact,
    AnswerSource::Concept,
];

/// Deterministic tie-break priority table ordered by provenance category.
pub(crate) const GROUND_SOURCE_PRIORITIES: [(AnswerSource, u8); 5] = [
    (AnswerSource::SemanticFact, PRIO_SEMANTIC_FACT),
    (AnswerSource::InferredFact, PRIO_INFERRED_FACT),
    (AnswerSource::Episode, PRIO_EPISODE),
    (AnswerSource::Concept, PRIO_CONCEPT),
    (AnswerSource::Prediction, PRIO_PREDICTION),
];
