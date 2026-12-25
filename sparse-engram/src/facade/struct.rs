use super::*;

/// Single ranked match returned by [`TextSparseRouter`] or [`AliasRouter`].
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, Ord, PartialEq, PartialOrd)]
pub struct SparseSearchHit {
    /// External string identifier associated with the matched document.
    pub(crate) id: String,
    /// Raw number of overlapping active SDR bits.
    #[get(type(copy))]
    pub(crate) overlap: u16,
    /// Normalized match score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) score_bps: u16,
}

/// Startup configuration aggregate for [`TextSparseRouter`] and [`AliasRouter`].
#[derive(Clone, Copy, Data, Debug, Eq, Hash, PartialEq)]
pub struct TextSparseRouterConfig {
    /// SDR and sparse block-code geometry used to encode documents and queries.
    #[get(type(copy))]
    pub(crate) sdr: SdrConfig,
    /// Stateless deterministic encoder settings.
    #[get(type(copy))]
    pub(crate) encoder: EncoderConfig,
    /// Three-tier execution policy and [`ComputeMode`] governing batch dispatch.
    #[get(type(copy))]
    pub(crate) dispatch_policy: DispatchPolicy,
}

/// Cross-platform inverted-bit SDR router mapping string identifiers to sparse overlap scores.
#[derive(Clone, Data, Debug)]
pub struct TextSparseRouter {
    /// Stateless deterministic SDR encoder configured with compact or custom block-code geometry.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) encoder: SdrEncoder,
    /// Underlying inverted posting-list index over active SDR bit indices.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) index: InvertedBitIndex,
    /// Forward O(1) mapping from external string identifier to compact numeric slot.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) id_to_slot: HashMap<String, u32>,
    /// Dense slot table storing `(external_id, cached_sdr)` for live entries or `None` when recycled.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) slots: Vec<Option<(String, Sdr)>>,
    /// Free-list of vacated slot indices recycled by subsequent insertions.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) free_slots: Vec<u32>,
    /// Sorted metadata tags associated with live slot indices for filtered queries.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) slot_tags: HashMap<u32, BTreeSet<String>>,
    /// Inverted tag index mapping metadata tags to live slot indices for fast tag presence checks and enumeration.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) tag_to_slots: HashMap<String, BTreeSet<u32>>,
    /// Threshold policy governing single-thread CPU, multi-thread CPU, and GPU batch dispatch.
    pub(crate) dispatch_policy: DispatchPolicy,
}

/// Closed-world grounded query outcome returned by [`GroundedMemory::ask_grounded`].
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct GroundedMemoryResult {
    /// Classified grounding status (`Grounded`, `Uncertain`, `Unknown`, or `Contradicted`).
    #[get(type(copy))]
    pub(crate) verdict: GroundedVerdictKind,
    /// Winning grounded answer text (empty when abstained).
    pub(crate) answer: String,
    /// Winning confidence score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) confidence_bps: u16,
    /// Human-readable supporting evidence citations.
    pub(crate) citations: Vec<String>,
    /// Human-readable abstention reason when not grounded (empty when grounded).
    pub(crate) abstain_reason: String,
    /// Detailed conflict explanation when `verdict` is [`GroundedVerdictKind::Contradicted`].
    pub(crate) conflict_detail: String,
}

/// Single ranked episodic or semantic recall hit returned by [`GroundedMemory::recall_text`].
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, PartialEq)]
pub struct MemoryRecallHit {
    /// Associated episode identifier (or deterministic fallback rank index when unavailable).
    #[get(type(copy))]
    pub(crate) episode_id: u64,
    /// Recalled text or formatted semantic triple.
    pub(crate) text: String,
    /// Match confidence score in basis points (`0..=10_000`).
    #[get(type(copy))]
    pub(crate) score_bps: u16,
    /// Category or provenance tag associated with the recalled entry.
    pub(crate) tag: String,
}

/// Redactable export record representing either a semantic triple or a text memory entry.
#[derive(Clone, Data, Debug, Default, Eq, Hash, New, Ord, PartialEq, PartialOrd)]
pub struct MemoryExchangeRecord {
    /// Subject symbol when representing a semantic triple (empty for text-only entries).
    pub(crate) subject: String,
    /// Relation symbol when representing a semantic triple (empty for text-only entries).
    pub(crate) relation: String,
    /// Object symbol when representing a semantic triple (empty for text-only entries).
    pub(crate) object: String,
    /// Stored utterance text when representing an episodic text entry (empty for triples).
    pub(crate) text: String,
    /// Category or provenance tag attached to this record.
    pub(crate) tag: String,
}

/// Turnkey associative memory facade wrapping [`EngramBrain`] with triple extraction, conflict detection, and `.eng` persistence.
#[derive(Clone, Data, Debug)]
pub struct GroundedMemory {
    /// Underlying predictive sparse engram cognitive engine.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) brain: EngramBrain,
    /// Mapping from stored text payload to `(episode_id, tag)` for fast recall annotation.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) text_metadata: BTreeMap<String, (u64, String)>,
    /// Mapping from caller-supplied logical key to its latest observed content string.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) key_entries: BTreeMap<String, String>,
}

/// Domain-agnostic synonym and bilingual query router backed by [`TextSparseRouter`].
#[derive(Clone, Debug, Getter, GetterMut)]
pub struct AliasRouter {
    /// Underlying sparse SDR router indexing expanded item descriptors.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) router: TextSparseRouter,
    /// Ordered lowercase trigger to expansion alias rules applied during registration and query.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) aliases: Vec<(String, String)>,
    /// O(1) token index mapping single ASCII word triggers to rule indices in `aliases`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) token_aliases: HashMap<String, Vec<usize>>,
    /// Rule indices in `aliases` whose triggers span multiple words or non-ASCII text.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    pub(crate) phrase_aliases: Vec<usize>,
}
