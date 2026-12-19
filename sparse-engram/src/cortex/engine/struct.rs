use super::*;

/// Compact lazy-grown inverted index mapping `u16` keys to sorted `u32` posting slices.
#[derive(Clone, Data, Debug, Default, Eq, PartialEq)]
pub(crate) struct SlotIndex {
    /// Direct lookup from key to bucket index in `lists`, or `EMPTY_BUCKET` when absent.
    pub(crate) lookup: Vec<u32>,
    /// Pooled posting-list buckets storing sorted slot indices or packed `(slot << 1) | conn`.
    pub(crate) lists: Vec<Vec<u32>>,
    /// Recycled empty bucket indices available for reuse without growing `lists`.
    pub(crate) free: Vec<u32>,
}

/// Active dendritic predictive coding temporal memory engine.
#[derive(Clone, Data, Debug)]
pub struct Cortex {
    /// SDR geometry configuration shared with the host engine.
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) sdr_config: SdrConfig,
    /// Cortical minicolumn, dendritic, and plasticity parameters.
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) config: CortexConfig,
    /// Neuromodulation and eligibility-trace buffer parameters.
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) neuromod_config: NeuromodConfig,
    /// Total addressable cortical cells (`width * cells_per_column`).
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) total_cells: u16,
    /// Dense-slot storage for allocated dendritic segments; freed slots hold empty `synapses`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) segments: Vec<DendriticSegment>,
    /// Recycled dense slot indices available for subsequent segment allocation.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) free_slots: Vec<u32>,
    /// Canonical mapping from monotonic segment identifier to dense slot index.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) seg_id_to_slot: BTreeMap<u32, u32>,
    /// Inverted index mapping distal presynaptic cell IDs to sorted packed `(slot << 1) | conn`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) distal_index: SlotIndex,
    /// Inverted index mapping apical SDR bit indices to sorted packed `(slot << 1) | conn`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) apical_index: SlotIndex,
    /// Mapping from postsynaptic cell ID to sorted owned dense segment slot indices.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) cell_segments: SlotIndex,
    /// Next monotonic segment identifier to assign.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) next_segment_id: u32,
    /// Total number of cortical steps processed.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) step_count: u64,
    /// Deterministic seed state preserved across canonical snapshot round-trips.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) rng: SeededRng,
    /// Sorted unique active cells from the previous step.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) prev_active_cells: Vec<u16>,
    /// Sorted unique winner cells from the previous step.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) prev_winner_cells: Vec<u16>,
    /// Sorted unique predictive cells awaiting the upcoming step.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) prev_predictive_cells: Vec<u16>,
    /// Sorted `(slot, segment_id)` pairs for distal segments active at the previous step.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) prev_active_segments: Vec<(u32, u32)>,
    /// Sorted `(slot, segment_id, overlap)` tuples for distal segments meeting `min_threshold`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) prev_matching_segments: Vec<(u32, u32, u16)>,
    /// Active three-factor eligibility traces awaiting delayed reward modulation.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) traces: Vec<EligibilityTrace>,
    /// Most recently computed predicted columns sorted ascending by column index.
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) last_predicted_columns: Vec<PredictedColumn>,
    /// Most recently computed predictive SDR matching `last_predicted_columns`.
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) last_predictive_sdr: Sdr,
    /// Reusable per-slot connected overlap counters (all zeros outside depolarization).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_conn_counts: Vec<u16>,
    /// Reusable list of slots touched in `scratch_conn_counts` (empty outside depolarization).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_conn_touched: Vec<u32>,
    /// Reusable per-slot potential overlap counters (all zeros outside depolarization).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_pot_counts: Vec<u16>,
    /// Reusable list of slots touched in `scratch_pot_counts` (empty outside depolarization).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_pot_touched: Vec<u32>,
    /// Cached per-slot total synapse permanence sum (`0` for freed slots), aligned with `segments`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) perm_sums: Vec<u32>,
    /// Lazy min-heap of `(perm_sum, segment_id, slot)` entries for `O(log S)` global segment eviction.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) weakest_heap: BinaryHeap<Reverse<(u32, u32, u32)>>,
    /// Lazily allocated per-cell maximum connected apical overlap scratch buffer (all zeros outside depolarization).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_apical_counts: Vec<u16>,
    /// Reusable list of cells touched in `scratch_apical_counts` (empty outside depolarization).
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_apical_touched: Vec<u16>,
    /// Reusable double-buffer for active cell IDs swapped with `prev_active_cells` each step.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_active_cells: Vec<u16>,
    /// Reusable double-buffer for winner cell IDs swapped with `prev_winner_cells` each step.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_winner_cells: Vec<u16>,
    /// Reusable `(column, score_bps)` hit buffer during predictive column aggregation.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) scratch_col_hits: Vec<(u16, u16)>,
}
