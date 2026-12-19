/// Maximum valid hierarchy level for a neocortical [`ConceptAssembly`].
pub(crate) const MAX_CONCEPT_LEVEL: u8 = 2;

/// Minimum allowed `weight_halve_threshold` preventing degenerate halving loops.
pub(crate) const MIN_HALVE_THRESHOLD: u8 = 2;

/// Maximum member count contributing bonus consolidation strength.
pub(crate) const MAX_STRENGTH_MEMBERS: u32 = 10;

/// Per-hop confidence retention multiplier in basis points for multi-hop inference.
pub(crate) const HOP_DECAY_BPS: u64 = 9_500;

/// Maximum confidence in basis points assigned to rule-induced hypothesis facts.
pub(crate) const MAX_HYPOTHESIS_CONF_BPS: u64 = 8_000;

/// Weight in basis points assigned to prototype similarity during concept scoring.
pub(crate) const PROTO_WEIGHT_BPS: u64 = 3_000;

/// Quadratic basis-point divisor (`10_000 * 10_000`) for rule confidence products.
pub(crate) const RULE_CONF_DIVISOR: u64 = 100_000_000;

/// Strength increment in basis points gained per absorbed member up to the cap.
pub(crate) const STRENGTH_STEP_BPS: u16 = 500;

/// Weight in basis points assigned to normalized support-dot similarity during scoring.
pub(crate) const SUPPORT_WEIGHT_BPS: u64 = 7_000;

/// Approximate per-entry overhead in bytes for `BTreeMap` and `BTreeSet` accounting.
pub(crate) const NEO_BTREE_OVERHEAD: usize = 24;

/// Number of histogram buckets covering all `u8` concept support weights (`0..=255`).
pub(crate) const WEIGHT_HIST_LEN: usize = 256;

/// Minimum concept match score in basis points required by [`Neocortex::classify`].
pub(crate) const CLASSIFY_MIN_CONCEPT_BPS: u16 = 2_500;

/// Maximum lazy concept-eviction heap size multiplier relative to live concepts before compaction.
pub(crate) const CONCEPT_HEAP_FACTOR: usize = 4;

/// Minimum live-concept floor used when computing lazy concept-eviction heap compaction thresholds.
pub(crate) const CONCEPT_HEAP_MIN: usize = 64;

/// Error message returned when a basis-point parameter exceeds `BPS_SCALE`.
pub(crate) const ERR_NEO_BPS_OUT_OF_RANGE: &str = "basis-point value exceeds 10000";

/// Error message returned when a concept identifier appears more than once in state.
pub(crate) const ERR_DUPLICATE_CONCEPT: &str = "duplicate concept identifier";

/// Error message returned when a semantic fact triple appears more than once in state.
pub(crate) const ERR_DUPLICATE_FACT: &str = "duplicate semantic fact";

/// Error message returned when a Horn rule key appears more than once in state.
pub(crate) const ERR_DUPLICATE_RULE: &str = "duplicate learned rule";

/// Error message returned when `weight_halve_threshold` is below `2`.
pub(crate) const ERR_HALVE_TOO_SMALL: &str = "weight_halve_threshold must be at least 2";

/// Error message returned when `max_concepts` is zero.
pub(crate) const ERR_MAX_CONCEPTS_ZERO: &str = "max_concepts must be at least 1";

/// Error message returned when `max_query_hops` is zero.
pub(crate) const ERR_MAX_HOPS_ZERO: &str = "max_query_hops must be at least 1";

/// Error message returned when `max_support_bits` is zero.
pub(crate) const ERR_MAX_SUPPORT_ZERO: &str = "max_support_bits must be at least 1";

/// Error message returned when a concept has `level > 2`.
pub(crate) const ERR_INVALID_LEVEL: &str = "concept level must be 0, 1, or 2";

/// Error message returned when a concept parent does not sit at a strictly higher level.
pub(crate) const ERR_INVALID_PARENT_LEVEL: &str = "parent concept level must exceed child level";

/// Error message returned when the supplied `SdrConfig` geometry is invalid.
pub(crate) const ERR_NEO_INVALID_SDR: &str = "invalid SDR configuration geometry";

/// Error message returned when `next_concept_id` does not exceed all concept identifiers.
pub(crate) const ERR_NEXT_CONCEPT_ID_TOO_SMALL: &str =
    "next_concept_id must exceed all concept identifiers";

/// Error message returned when a concept sets `parent_id` to itself.
pub(crate) const ERR_SELF_PARENT: &str = "concept cannot be its own parent";

/// Error message returned when a `bit_support` entry has zero weight.
pub(crate) const ERR_ZERO_SUPPORT_WEIGHT: &str = "concept support weight must be at least 1";

/// Error message returned when restored concept count exceeds `max_concepts`.
pub(crate) const ERR_TOO_MANY_CONCEPTS: &str = "restored concept count exceeds max_concepts";

/// Error message returned when a concept's `bit_support` length exceeds `max_support_bits`.
pub(crate) const ERR_TOO_MANY_SUPPORT_BITS: &str =
    "concept support bit count exceeds max_support_bits";
