use super::*;

/// Young-tier eviction heap entry ordered by ascending `(base_retention + timestamp, timestamp, episode_id)`.
pub(crate) type YoungEvictEntry = Reverse<(i128, u64, u32)>;

/// Aged-tier eviction heap entry ordered by ascending `(base_retention, timestamp, episode_id)`.
pub(crate) type AgedEvictEntry = Reverse<(i64, u64, u32)>;

/// Promotion queue entry ordered by ascending `(timestamp, episode_id)` for aging transitions.
pub(crate) type AgeQueueEntry = Reverse<(u64, u32)>;

/// Candidate eviction key `(retention_score, timestamp, episode_id)`.
pub(crate) type EvictCandidate = (i64, u64, u32);

/// Recall sort key `(Reverse(score), Reverse(cue), Reverse(context), episode_id)`.
pub(crate) type RecallSortKey = (Reverse<u16>, Reverse<u16>, Reverse<u16>, u32);

/// Replay priority sort key `(consolidated, Reverse(salience), Reverse(abs_reward), replay_count, episode_id)`.
pub(crate) type ReplaySortKey = (bool, Reverse<u16>, Reverse<u32>, u32, u32);

/// Evicted episode metadata `(episode_id, text_lexicon_id)` captured before removal.
pub(crate) type EvictedEpisode = (u32, Option<u32>);

/// Disjoint mutable view of the episode table and lazy eviction heaps.
pub(crate) type EvictParts<'a> = (
    &'a BTreeMap<u32, Episode>,
    &'a mut BinaryHeap<YoungEvictEntry>,
    &'a mut BinaryHeap<AgedEvictEntry>,
    &'a mut BinaryHeap<AgeQueueEntry>,
);
