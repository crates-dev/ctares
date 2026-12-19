use super::*;

/// Unified Predictive Sparse Engram Cortex (PSEC) cognitive engine.
#[derive(Clone, Data, Debug, Eq)]
pub struct EngramBrain {
    /// Validated configuration snapshot governing all subsystems.
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) config: BrainConfig,
    /// Stateless deterministic sparse block-code encoder.
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) encoder: SdrEncoder,
    /// Bidirectional symbol/text lexicon keyed by `(EncodingMode, String)`.
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) lexicon: Lexicon,
    /// Active dendritic predictive coding minicolumn temporal memory.
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) cortex: Cortex,
    /// Fast one-shot hippocampal episodic memory with CA1 temporal chaining.
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) hippocampus: Hippocampus,
    /// Slow hierarchical neocortical semantic memory and relational bundles.
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) neocortex: Neocortex,
    /// Current neuromodulatory tone (`ACh`, `NE`, `DA`).
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) modulator: NeuromodulatorState,
    /// Logical learning step counter.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) step_count: u64,
    /// Top-level deterministic PRNG state preserved in `.eng` snapshots.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) rng_state: u64,
    /// Running exponential moving-average reward baseline in signed basis points.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) reward_baseline_bps: i16,
    /// Most recently recorded temporal episode identifier, if still resident.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) last_episode_id: Option<u32>,
    /// Most recently stepped temporal pattern SDR (transient; used for CA1 prediction).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) last_cue_sdr: Option<Sdr>,
    /// Optional top-down apical context SDR applied to subsequent cortical steps.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) apical_sdr: Option<Sdr>,
    /// Rebuilt inverted bit index for sub-microsecond lexicon reverse decoding.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) lexicon_index: InvertedBitIndex,
    /// Cached encoded SDR per lexicon identifier (rebuilt on load).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) lexicon_sdrs: Vec<Sdr>,
    /// Derived inverted token-hash index mapping hashed lowercase tokens to sorted live text episode IDs.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) text_token_index: BTreeMap<u64, Vec<u32>>,
    /// Count of live `EpisodePayload::Text` episodes and their text lexicon IDs (derived from `hippocampus`).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) text_episode_lex: BTreeMap<u32, u32>,
    /// Second-most-recent temporal pattern SDR (transient; used as CA1 context in `predict`).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) prev_prev_cue: Option<Sdr>,
}
