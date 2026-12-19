/// Minimum effective permanence increment after ACh scaling.
pub(crate) const MIN_EFF_INC: u32 = 4;

/// Maximum effective permanence increment after ACh scaling.
pub(crate) const MAX_EFF_INC: u32 = 80;

/// Divisor mapping connected apical overlap into apical depolarization bonus.
pub(crate) const APICAL_DIVISOR: u16 = 4;

/// Number of deterministic interleaved presynaptic motif buckets per transition.
pub(crate) const SUBSET_BUCKETS: usize = 4;

/// Minimum signed reward-modulated value bias stored on a segment.
pub(crate) const VALUE_BIAS_MIN: i8 = -100;

/// Maximum signed reward-modulated value bias stored on a segment.
pub(crate) const VALUE_BIAS_MAX: i8 = 100;

/// Reward scaling multiplier used to convert `rpe * strength` into bias deltas.
pub(crate) const VALUE_BIAS_GAIN: i64 = 40;

/// Base basis-point weight assigned to full distal connected overlap (`0.7000`).
pub(crate) const SCORE_BASE_BPS: i32 = 7_000;

/// Basis-point weight per unit of signed segment `value_bias` (`-2_000..=+2_000`).
pub(crate) const SCORE_BIAS_STEP: i32 = 20;

/// Maximum basis-point weight contributed by apical context feedback (`0.1000`).
pub(crate) const SCORE_APICAL_BPS: i32 = 1_000;

/// Squared basis-point scale used when normalizing three-factor reward products.
pub(crate) const BPS_SCALE_SQ: i64 = 100_000_000;

/// Sentinel bucket index indicating an unpopulated key in [`SlotIndex`].
pub(crate) const EMPTY_BUCKET: u32 = u32::MAX;

/// Bit mask selecting the packed connected-synapse flag in a compartment posting entry.
pub(crate) const SLOT_CONN_MASK: u32 = 1;

/// Bit shift separating the dense segment slot index from the connected-synapse flag.
pub(crate) const SLOT_INDEX_SHIFT: u32 = 1;

/// Minimum effective live segment floor when sizing the lazy weakest-segment heap compaction threshold.
pub(crate) const WEAKEST_HEAP_MIN_LIVE: usize = 64;

/// Maximum lazy weakest-segment heap length multiplier relative to `live.max(WEAKEST_HEAP_MIN_LIVE)` before compaction.
pub(crate) const WEAKEST_HEAP_COMPACT_FACTOR: usize = 4;

/// Diagnostic when a segment has zero synapses.
pub(crate) const ERR_EMPTY_SEG: &str = "dendritic segment has no synapses";

/// Diagnostic when two segments share the same identifier.
pub(crate) const ERR_DUP_SEG_ID: &str = "duplicate dendritic segment identifier";

/// Diagnostic when a segment appears in the wrong compartment list.
pub(crate) const ERR_SEG_KIND: &str = "dendritic segment kind mismatches container";

/// Diagnostic when a segment value bias falls outside `-100..=100`.
pub(crate) const ERR_VALUE_BIAS: &str = "dendritic segment value bias out of range";

/// Diagnostic when a cell exceeds `max_segments_per_cell` for a compartment kind.
pub(crate) const ERR_CORTEX_CELL_SEG_CAP: &str = "cell segment count exceeds max_segments_per_cell";

/// Diagnostic when total restored segments exceed `max_segments`.
pub(crate) const ERR_CORTEX_TOO_MANY_SEG: &str = "restored segment count exceeds max_segments";

/// Diagnostic when `next_segment_id` is not strictly above the highest stored ID.
pub(crate) const ERR_NEXT_SEG_ID: &str = "next_segment_id must exceed stored segment ids";

/// Diagnostic when a segment holds more synapses than `max_synapses_per_segment`.
pub(crate) const ERR_TOO_MANY_SYN: &str = "segment synapse count exceeds configured maximum";

/// Diagnostic when restored `prev_*_cells` are not strictly ascending and unique.
pub(crate) const ERR_PREV_SORTED: &str = "previous cell list must be strictly sorted and unique";

/// Diagnostic when segment synapses are not strictly ascending and unique.
pub(crate) const ERR_SYN_SORTED: &str = "segment synapses must be strictly sorted and unique";
