/// Approximate per-entry overhead in bytes for `BTreeMap` storage accounting.
pub(crate) const BTREE_ENTRY_OVERHEAD: usize = 24;

/// Maximum episode identifier indexed in the dense `episode_meta` side-table.
pub(crate) const EPISODE_META_MAX_ID: usize = 262_144;

/// Bit mask extracting the 16-bit pattern active-bit count from a packed `episode_meta` word.
pub(crate) const EPISODE_PAT_LEN_MASK: u32 = 0xFFFF;

/// Bit flag in `episode_meta` indicating that the episode stores a non-empty context SDR.
pub(crate) const EPISODE_HAS_CTX_FLAG: u32 = 1u32 << 16;

/// Bit flag in `episode_meta` marking an occupied live episode slot (supports empty patterns safely).
pub(crate) const EPISODE_LIVE_FLAG: u32 = 1u32 << 17;

/// Maximum lazy-heap size multiplier relative to live episodes before compaction.
pub(crate) const HEAP_COMPACT_FACTOR: usize = 4;

/// Minimum live-episode floor used when computing lazy-heap compaction thresholds.
pub(crate) const HEAP_COMPACT_MIN: usize = 64;

/// Maximum age penalty in basis points subtracted from episode retention.
pub(crate) const AGE_PENALTY_CAP: u64 = 5_000;

/// Retention penalty in basis points applied to consolidated episodes.
pub(crate) const CONSOLIDATED_PENALTY: i64 = 6_000;

/// Upper bound on the minimum shared active-bit overlap required for recall.
pub(crate) const MIN_OVERLAP_CAP: u32 = 3;

/// Maximum retention bonus in basis points contributed by recall frequency.
pub(crate) const RECALL_BONUS_CAP: i64 = 5_000;

/// Retention bonus in basis points awarded per recall count.
pub(crate) const RECALL_BONUS_STEP: i64 = 500;

/// Maximum retention bonus in basis points contributed by absolute reward.
pub(crate) const REWARD_BONUS_CAP: i64 = 5_000;

/// Divisor converting absolute cumulative reward into retention bonus.
pub(crate) const REWARD_BONUS_DIV: i64 = 2;

/// Error message returned when an episode link disagrees between neighbor episodes.
pub(crate) const ERR_ASYMMETRIC_LINK: &str = "asymmetric episode chain link";

/// Error message returned when a configured basis-point threshold exceeds `BPS_SCALE`.
pub(crate) const ERR_BPS_OUT_OF_RANGE: &str = "basis-point value exceeds 10000";

/// Error message returned when an episode identifier appears more than once in state.
pub(crate) const ERR_DUPLICATE_EPISODE: &str = "duplicate episode identifier";

/// Error message returned when allocating a new episode identifier would overflow `u32`.
pub(crate) const ERR_EPISODE_ID_OVERFLOW: &str = "episode identifier overflow";

/// Error message returned when `max_episodes` is zero.
pub(crate) const ERR_MAX_EPISODES_ZERO: &str = "max_episodes must be at least 1";

/// Error message returned when `next_id` is not strictly greater than all episode identifiers.
pub(crate) const ERR_NEXT_ID_TOO_SMALL: &str = "next_id must exceed all episode identifiers";

/// Error message returned when `cue_weight_bps + context_weight_bps != BPS_SCALE`.
pub(crate) const ERR_RECALL_WEIGHT_SUM: &str = "cue and context recall weights must sum to 10000";

/// Error message returned when an episode links to itself via `prev_episode` or `next_episode`.
pub(crate) const ERR_SELF_LINK: &str = "episode cannot link to itself";

/// Error message returned when the supplied `SdrConfig` geometry is invalid.
pub(crate) const ERR_INVALID_SDR_CONFIG: &str = "invalid SDR configuration geometry";

/// Error message returned when restored episode count exceeds `max_episodes`.
pub(crate) const ERR_TOO_MANY_EPISODES: &str = "restored episode count exceeds max_episodes";
