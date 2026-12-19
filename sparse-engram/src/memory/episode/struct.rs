use super::*;

/// Stored hippocampal episodic memory trace with optional temporal links and statistics.
#[derive(Clone, Data, Debug, Default, Eq, Hash, PartialEq)]
pub struct Episode {
    /// Unique monotonically assigned episode identifier.
    #[get(type(copy))]
    pub(crate) id: u32,
    /// Logical step or timestamp when the episode was recorded or reconsolidated.
    #[get(type(copy))]
    pub(crate) timestamp: u64,
    /// Primary sparse distributed representation of the event.
    pub(crate) pattern: Sdr,
    /// Optional contextual SDR present at encoding time.
    #[get(skip)]
    pub(crate) context: Option<Sdr>,
    /// Structured metadata payload describing the event.
    #[get(type(copy))]
    pub(crate) payload: EpisodePayload,
    /// Optional immediately preceding episode identifier in a temporal chain.
    #[get(type(copy))]
    pub(crate) prev_episode: Option<u32>,
    /// Optional immediately following episode identifier in a temporal chain.
    #[get(type(copy))]
    pub(crate) next_episode: Option<u32>,
    /// Salience or arousal tag in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) salience_bps: u16,
    /// Cumulative signed reward attached to this episode in basis points.
    #[get(type(copy))]
    pub(crate) reward_sum_bps: i32,
    /// Number of times this episode has been reinforced via recall.
    #[get(type(copy))]
    pub(crate) recall_count: u32,
    /// Number of offline NREM replay passes that included this episode.
    #[get(type(copy))]
    pub(crate) replay_count: u32,
    /// Whether this episode has been consolidated into long-term memory.
    #[get(type(copy))]
    pub(crate) consolidated: bool,
}

/// Input specification for recording a new or reconsolidated [`Episode`].
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct EpisodeDraft {
    /// Logical step or timestamp of the observation.
    #[get(type(copy))]
    pub(crate) timestamp: u64,
    /// Primary sparse distributed representation to store.
    pub(crate) pattern: Sdr,
    /// Optional contextual SDR accompanying the observation.
    #[get(skip)]
    pub(crate) context: Option<Sdr>,
    /// Structured payload attached to the episode.
    #[get(type(copy))]
    pub(crate) payload: EpisodePayload,
    /// Optional predecessor episode identifier for CA1 temporal chaining.
    #[get(type(copy))]
    pub(crate) prev_episode: Option<u32>,
    /// Initial salience score in basis points (clamped to `0..=10_000`).
    #[get(type(copy))]
    pub(crate) salience_bps: u16,
}

/// Ranked episodic recall hit returned by [`Hippocampus::recall`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, Ord, PartialEq, PartialOrd)]
#[new(pub(crate))]
pub struct EpisodeMatch {
    /// Identifier of the matched episode.
    #[get(type(copy))]
    pub(crate) episode_id: u32,
    /// Final blended recall score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) score_bps: u16,
    /// Pattern cue similarity in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) cue_bps: u16,
    /// Context similarity in basis points (`0` when either context is absent).
    #[get(type(copy))]
    pub(crate) context_bps: u16,
}

/// Summary returned after recording an episode draft into [`Hippocampus`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, PartialEq)]
#[new(pub(crate))]
pub struct RecordOutcome {
    /// Identifier of the newly inserted or reconsolidated episode.
    #[get(type(copy))]
    pub(crate) episode_id: u32,
    /// Inverse maximum similarity (`10_000 - best_similarity_bps`) prior to storage.
    #[get(type(copy))]
    pub(crate) novelty_bps: u16,
    /// `true` when an existing episode was reconsolidated in place.
    #[get(type(copy))]
    pub(crate) reconsolidated: bool,
    /// `true` when one or more episodes were evicted to stay within capacity.
    #[get(type(copy))]
    pub(crate) evicted: bool,
}

/// Serializable canonical snapshot of [`Hippocampus`] state.
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct HippocampusState {
    /// Next episode identifier to allocate on insertion.
    #[get(type(copy))]
    pub(crate) next_id: u32,
    /// Episodes sorted by ascending identifier.
    pub(crate) episodes: Vec<Episode>,
}

/// Diagnostic counts and memory footprint summary for [`Hippocampus`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, Hash, New, PartialEq)]
#[new(pub(crate))]
pub struct HippocampusStats {
    /// Total retained episode count.
    #[get(type(copy))]
    pub(crate) episode_count: u32,
    /// Number of retained episodes marked consolidated.
    #[get(type(copy))]
    pub(crate) consolidated_count: u32,
    /// Number of retained episodes participating in a temporal chain.
    #[get(type(copy))]
    pub(crate) chained_count: u32,
    /// Approximate resident memory footprint in bytes.
    #[get(type(copy))]
    pub(crate) estimated_ram_bytes: usize,
}
