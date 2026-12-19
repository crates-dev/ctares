/// Byte offset of the 2-byte little-endian format version inside the `.eng` header.
pub(crate) const HEADER_VERSION_OFFSET: usize = 4;

/// Byte offset of the 2-byte little-endian feature flags inside the `.eng` header.
pub(crate) const HEADER_FLAGS_OFFSET: usize = 6;

/// Byte offset of the 4-byte little-endian payload length inside the `.eng` header.
pub(crate) const HEADER_LEN_OFFSET: usize = 8;

/// Number of section boundary offsets (`config`, `state`, `lexicon`, `hip`, `neo`, `cortex`, `end`).
pub(crate) const SECTION_BOUNDARY_COUNT: usize = 7;

/// Episode flag bit indicating an optional context SDR is present.
pub(crate) const EP_HAS_CTX: u8 = 0x01;

/// Concept flag bit indicating an optional `label_id` is present.
pub(crate) const CON_HAS_LABEL: u8 = 0x01;

/// Episode flag bit indicating an optional predecessor episode ID is present.
pub(crate) const EP_HAS_PREV: u8 = 0x02;

/// Episode flag bit indicating an optional successor episode ID is present.
pub(crate) const EP_HAS_NEXT: u8 = 0x04;

/// Concept flag bit indicating an optional `parent_id` is present.
pub(crate) const CON_HAS_PARENT: u8 = 0x02;

/// Mask of all defined concept flag bits.
pub(crate) const CON_FLAGS_MASK: u8 = 0x03;

/// Episode flag bit indicating the episode has been consolidated.
pub(crate) const EP_CONSOLIDATED: u8 = 0x08;

/// Bit shift locating the 4-bit `EpisodePayload` tag inside episode flags.
pub(crate) const EP_TAG_SHIFT: u32 = 4;

/// Segment permanence encoding flag storing a single uniform `u8` permanence.
pub(crate) const PERM_UNIFORM: u8 = 0;

/// Segment permanence encoding flag storing one raw `u8` permanence per synapse.
pub(crate) const PERM_RAW: u8 = 1;

/// Payload tag for [`EpisodePayload::Raw`].
pub(crate) const PAYLOAD_RAW: u8 = 0;

/// Payload tag for [`EpisodePayload::Symbol`].
pub(crate) const PAYLOAD_SYMBOL: u8 = 1;

/// Payload tag for [`EpisodePayload::Text`].
pub(crate) const PAYLOAD_TEXT: u8 = 2;

/// Payload tag for [`EpisodePayload::Triple`].
pub(crate) const PAYLOAD_TRIPLE: u8 = 3;

/// Payload tag for [`EpisodePayload::Scalar`].
pub(crate) const PAYLOAD_SCALAR: u8 = 4;

/// Payload tag for [`EpisodePayload::Labelled`].
pub(crate) const PAYLOAD_LABELLED: u8 = 5;

/// Minimum encoded byte length of one [`LexiconEntry`] (`mode` + empty-string length varint).
pub(crate) const MIN_LEXICON_ENTRY_BYTES: usize = 2;

/// Minimum encoded byte length of one non-empty presynaptic motif (`len` + first delta varint).
pub(crate) const MIN_MOTIF_BYTES: usize = 2;

/// Minimum encoded byte length of one [`LearnedRule`] (five varint fields).
pub(crate) const MIN_RULE_BYTES: usize = 5;

/// Minimum encoded byte length of one [`SemanticFact`] (five varints + status byte).
pub(crate) const MIN_FACT_BYTES: usize = 6;

/// Minimum encoded byte length of one [`DendriticSegment`] (uniform permanence, no raw list).
pub(crate) const MIN_SEGMENT_BYTES: usize = 6;

/// Minimum encoded byte length of one [`ConceptAssembly`] (no optional IDs, empty `bit_support`).
pub(crate) const MIN_CONCEPT_BYTES: usize = 7;

/// Minimum encoded byte length of one [`Episode`] (`Raw` payload, no optionals, empty `pattern`).
pub(crate) const MIN_EPISODE_BYTES: usize = 8;

/// Base payload buffer reservation in bytes for snapshot headers and scalar state.
pub(crate) const EST_BASE_PAYLOAD_BYTES: usize = 256;

/// Estimated encoded bytes per lexicon entry for initial payload buffer sizing.
pub(crate) const EST_LEXICON_ENTRY_BYTES: usize = 12;

/// Estimated encoded bytes per semantic fact for initial payload buffer sizing.
pub(crate) const EST_FACT_BYTES: usize = 12;

/// Estimated encoded bytes per dendritic segment for initial payload buffer sizing.
pub(crate) const EST_SEGMENT_BYTES: usize = 16;

/// Estimated encoded bytes per episode or concept assembly for initial payload buffer sizing.
pub(crate) const EST_RECORD_BYTES: usize = 64;

/// Hard cumulative cap on expanded cortical synapses encoded or decoded in one snapshot.
pub(crate) const MAX_DECODED_SYNAPSES: usize = 1_048_576;

/// Error message when a concept flags byte sets undefined reserved bits.
pub(crate) const ERR_CONCEPT_FLAGS: &str = "reserved concept flags bits set";

/// Error message when an episode payload tag is outside `0..=5`.
pub(crate) const ERR_PAYLOAD_TAG: &str = "unknown episode payload tag";

/// Error message when a segment permanence flag is neither `0` nor `1`.
pub(crate) const ERR_PERM_FLAG: &str = "invalid segment permanence flag";

/// Error message when a raw permanence block is actually uniform and non-canonical.
pub(crate) const ERR_PERM_CANON: &str = "non-canonical raw uniform permanences";

/// Error message when an episode `reward_sum_bps` varint overflows `i32`.
pub(crate) const ERR_REWARD_I32: &str = "episode reward_sum_bps overflows i32";

/// Error message when a delta-encoded identifier or index overflows `u32` or `u16`.
pub(crate) const ERR_ID_OVERFLOW: &str = "delta-encoded identifier overflow";

/// Error message when episode or concept IDs are not strictly ascending in the stream.
pub(crate) const ERR_ID_ORDER: &str = "delta-encoded identifier must increase";

/// Error message when a segment contains zero synapses during encoding or decoding.
pub(crate) const ERR_EMPTY_SEGMENT: &str = "dendritic segment has no synapses";

/// Error message when a snapshot neuromodulator value is outside valid basis-point range.
pub(crate) const ERR_MODULATOR: &str = "neuromodulator value out of range";

/// Error message when a snapshot `reward_baseline_bps` lies outside `-10_000..=10_000`.
pub(crate) const ERR_REWARD_BASE: &str = "reward_baseline_bps value out of range";

/// Error message when total decoded or pool motifs exceed `max_segments`.
pub(crate) const ERR_CODEC_TOO_MANY_SEG: &str = "segment count exceeds max_segments";

/// Error message when a single `(cell, kind)` exceeds `max_segments_per_cell`.
pub(crate) const ERR_CODEC_CELL_SEG_CAP: &str = "cell segment count exceeds max_segments_per_cell";

/// Error message when expanded synapses exceed `MAX_DECODED_SYNAPSES`.
pub(crate) const ERR_SYNAPSE_BUDGET: &str = "decoded synapse count exceeds allowed maximum";

/// Error message when a decoded motif pool entry is not referenced by any segment.
pub(crate) const ERR_UNUSED_MOTIF: &str = "unreferenced motif entry in pool";
